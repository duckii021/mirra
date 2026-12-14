//! Windows Media Foundation. All COM objects stay on the capture thread.
use anyhow::{bail, ensure, Context, Result};
use std::ptr;
use windows::{
    core::PWSTR,
    Win32::{Media::MediaFoundation::*, System::Com::*},
};

const STREAM: u32 = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;

pub struct Session;
impl Session {
    pub fn start() -> Result<Self> {
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
            if let Err(e) = MFStartup(MF_VERSION, MFSTARTUP_FULL) {
                CoUninitialize();
                return Err(e.into());
            }
        }
        Ok(Self)
    }

    pub fn devices(&self) -> Result<Vec<IMFActivate>> {
        unsafe {
            let attr = attributes()?;
            attr.SetGUID(
                &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE,
                &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID,
            )?;
            let mut array = ptr::null_mut();
            let mut count = 0;
            MFEnumDeviceSources(&attr, &mut array, &mut count)?;
            // MF allocates the array and transfers one COM reference per entry.
            let devices = (0..count as usize)
                .filter_map(|i| array.add(i).read())
                .collect();
            CoTaskMemFree(Some(array.cast()));
            Ok(devices)
        }
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        unsafe {
            let _ = MFShutdown();
            CoUninitialize()
        }
    }
}
unsafe fn attributes() -> Result<IMFAttributes> {
    let mut out = None;
    MFCreateAttributes(&mut out, 2)?;
    out.context("MF attributes unavailable")
}
pub fn name(device: &IMFActivate) -> Result<String> {
    unsafe {
        let mut text = PWSTR::null();
        let mut len = 0;
        device.GetAllocatedString(&MF_DEVSOURCE_ATTRIBUTE_FRIENDLY_NAME, &mut text, &mut len)?;
        let result = text.to_string();
        CoTaskMemFree(Some(text.0.cast()));
        Ok(result?)
    }
}

pub fn formats(device: &IMFActivate) -> Result<Vec<(u32, u32, u32)>> {
    let source = Source::open(device)?;
    let reader = source.reader()?;
    let mut modes = vec![];
    for (_, size, rate) in native_types(&reader) {
        modes.push((size.0, size.1, rate.round() as u32))
    }
    modes.sort_unstable();
    modes.dedup();
    Ok(modes)
}

struct Source(IMFMediaSource);
impl Source {
    fn open(device: &IMFActivate) -> Result<Self> {
        Ok(Self(unsafe { device.ActivateObject()? }))
    }
    fn reader(&self) -> Result<IMFSourceReader> {
        unsafe {
            let attrs = attributes()?;
            attrs.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1)?;
            Ok(MFCreateSourceReaderFromMediaSource(&self.0, &attrs)?)
        }
    }
}
impl Drop for Source {
    fn drop(&mut self) {
        unsafe {
            let _ = self.0.Shutdown();
        }
    }
}

fn pair(value: u64) -> (u32, u32) {
    ((value >> 32) as u32, value as u32)
}
fn native_types(reader: &IMFSourceReader) -> Vec<(IMFMediaType, (u32, u32), f64)> {
    let mut out = vec![];
    for index in 0..512 {
        unsafe {
            let Ok(t) = reader.GetNativeMediaType(STREAM, index) else {
                break;
            };
            if let Ok(size) = t.GetUINT64(&MF_MT_FRAME_SIZE) {
                let (num, den) = pair(t.GetUINT64(&MF_MT_FRAME_RATE).unwrap_or(0));
                out.push((t, pair(size), num as f64 / den.max(1) as f64));
            }
        }
    }
    out
}

pub struct Camera {
    reader: IMFSourceReader,
    _source: Source,
    size: (u32, u32),
    stride: i32,
    pub pixel_aspect: (u32, u32),
}
impl Camera {
    pub fn open(device: &IMFActivate, size: (u32, u32)) -> Result<Self> {
        let source = Source::open(device)?;
        let reader = source.reader()?;
        let mut types = native_types(&reader);
        types.retain(|(_, s, _)| *s == size);
        types.sort_by(|a, b| (a.2 - 30.).abs().total_cmp(&(b.2 - 30.).abs()));
        for (native, _, _) in types {
            unsafe {
                if reader.SetCurrentMediaType(STREAM, None, &native).is_err() {
                    continue;
                }
                let target = MFCreateMediaType()?;
                target.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
                target.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)?;
                if reader.SetCurrentMediaType(STREAM, None, &target).is_err() {
                    continue;
                }
                let actual = reader.GetCurrentMediaType(STREAM)?;
                if pair(actual.GetUINT64(&MF_MT_FRAME_SIZE)?) != size
                    || actual.GetGUID(&MF_MT_SUBTYPE)? != MFVideoFormat_RGB32
                {
                    continue;
                }
                let stride = actual
                    .GetUINT32(&MF_MT_DEFAULT_STRIDE)
                    .map(|x| x as i32)
                    .unwrap_or(-(size.0 as i32) * 4);
                let pixel_aspect = [&actual, &native]
                    .into_iter()
                    .filter_map(|t| t.GetUINT64(&MF_MT_PIXEL_ASPECT_RATIO).ok().map(pair))
                    .find(|&(x, y)| x > 0 && y > 0)
                    .unwrap_or((1, 1));
                return Ok(Self {
                    reader,
                    _source: source,
                    size,
                    stride,
                    pixel_aspect,
                });
            }
        }
        bail!(
            "Camera cannot supply {}x{} RGB32. Check --list.",
            size.0,
            size.1
        )
    }
    pub fn read(&self, dest: &mut [u8]) -> Result<bool> {
        unsafe {
            let mut sample = None;
            let mut flags = 0;
            self.reader
                .ReadSample(STREAM, 0, None, Some(&mut flags), None, Some(&mut sample))?;
            let fatal = MF_SOURCE_READERF_ERROR.0
                | MF_SOURCE_READERF_ENDOFSTREAM.0
                | MF_SOURCE_READERF_NATIVEMEDIATYPECHANGED.0
                | MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED.0;
            ensure!(
                flags & fatal as u32 == 0,
                "Camera stopped or format changed ({flags:#x})"
            );
            let Some(sample) = sample else {
                return Ok(false);
            };
            let buffer = sample.ConvertToContiguousBuffer()?;
            let mut data = ptr::null_mut();
            let mut len = 0;
            buffer.Lock(&mut data, None, Some(&mut len))?;
            // The buffer remains locked for the duration of this borrow.
            let result = if data.is_null() {
                Err(anyhow::anyhow!("Empty camera buffer"))
            } else {
                copy_rows(
                    std::slice::from_raw_parts(data, len as usize),
                    dest,
                    self.size,
                    self.stride,
                )
            };
            buffer.Unlock()?;
            result?;
            Ok(true)
        }
    }
}
fn copy_rows(src: &[u8], dst: &mut [u8], (w, h): (u32, u32), stride: i32) -> Result<()> {
    let row = w as usize * 4;
    let pitch = stride.unsigned_abs() as usize;
    ensure!(
        pitch >= row
            && src.len() >= pitch * (h as usize - 1) + row
            && dst.len() == row * h as usize,
        "Invalid RGB32 stride"
    );
    for (i, out) in dst.chunks_exact_mut(row).enumerate() {
        let y = if stride < 0 { h as usize - 1 - i } else { i };
        out.copy_from_slice(&src[y * pitch..y * pitch + row]);
    }
    Ok(())
}
#[test]
fn bottom_up_padding() {
    let mut dst = [0; 8];
    copy_rows(&[1, 2, 3, 4, 0, 0, 5, 6, 7, 8], &mut dst, (1, 2), -6).unwrap();
    assert_eq!(dst, [5, 6, 7, 8, 1, 2, 3, 4]);
}
#[test]
fn invalid_stride_or_short_frame() {
    assert!(copy_rows(&[0; 8], &mut [0; 8], (1, 2), 2).is_err());
    assert!(copy_rows(&[0; 7], &mut [0; 8], (1, 2), 4).is_err());
}
