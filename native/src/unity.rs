//! UnityCapture shared.inl protocol, camera 0. The filter owns the mapping.
use anyhow::{ensure, Context, Result};
use windows::{
    core::{s, w, PCWSTR},
    Win32::{
        Foundation::*,
        System::{Memory::*, Registry::*, Threading::*},
    },
};

struct Owned(HANDLE);
impl Drop for Owned {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}
struct Channel {
    mutex: Owned,
    sent: Owned,
    _file: Owned,
    view: MEMORY_MAPPED_VIEW_ADDRESS,
}
impl Drop for Channel {
    fn drop(&mut self) {
        unsafe {
            let _ = UnmapViewOfFile(self.view);
        }
    }
}
pub struct Sender {
    want: Owned,
    channel: Option<Channel>,
    size: (u32, u32),
    idle: u32,
    warned_small_buffer: bool,
}
impl Sender {
    pub fn new(size: (u32, u32)) -> Result<Self> {
        let mut path = [0u16; 32768];
        let mut bytes = std::mem::size_of_val(&path) as u32;
        unsafe {
            RegGetValueW(
                HKEY_CLASSES_ROOT,
                w!(r"CLSID\{5C2CD55C-92AD-4999-8666-912BD3E70010}\InprocServer32"),
                PCWSTR::null(),
                RRF_RT_REG_SZ,
                None,
                Some(path.as_mut_ptr().cast()),
                Some(&mut bytes),
            )
            .ok()
            .context("Unity Video Capture x64 is not registered")?;
        }
        let dll = String::from_utf16(&path[..(bytes as usize / 2).saturating_sub(1)])?;
        ensure!(
            std::path::Path::new(dll.trim_matches('"')).is_file(),
            "Unity Video Capture DLL missing"
        );
        let want = Owned(unsafe { CreateEventA(None, false, false, s!("UnityCapture_Want"))? });
        Ok(Self {
            want,
            channel: None,
            size,
            idle: 0,
            warned_small_buffer: false,
        })
    }
    fn warn_buffer_once(&mut self) {
        if !self.warned_small_buffer {
            self.warned_small_buffer = true;
            crate::emit(serde_json::json!({
                "type": "warning",
                "message": format!(
                    "Ứng dụng nhận Camera Ảo đang cấp bộ đệm nhỏ hơn {}x{} hoặc vừa ngắt kết nối; đang chờ đồng bộ lại…",
                    self.size.0, self.size.1
                )
            }));
        }
    }
    pub fn ready(&mut self) -> Result<bool> {
        if self.channel.is_some() {
            return Ok(true);
        }
        unsafe {
            let Ok(sent) =
                OpenEventA(EVENT_MODIFY_STATE, false, s!("UnityCapture_Sent")).map(Owned)
            else {
                return Ok(false);
            };
            let Ok(mutex) = CreateMutexA(None, false, s!("UnityCapture_Mutx")).map(Owned) else {
                return Ok(false);
            };
            let Ok(file) =
                OpenFileMappingA(FILE_MAP_WRITE.0, false, s!("UnityCapture_Data")).map(Owned)
            else {
                return Ok(false);
            };
            let bytes = 32 + (self.size.0 * self.size.1 * 4) as usize;
            let view = MapViewOfFile(file.0, FILE_MAP_WRITE, 0, 0, bytes);
            if view.Value.is_null() {
                self.warn_buffer_once();
                return Ok(false);
            }
            self.channel = Some(Channel {
                mutex,
                sent,
                _file: file,
                view,
            });
            Ok(true)
        }
    }
    // Return whether a consumer requested a frame. Never queue behind a slow filter.
    pub fn send(&mut self, rgba: &[u8], pitch: usize) -> Result<bool> {
        let Some(c) = &self.channel else {
            return Ok(false);
        };
        let (w, h) = self.size;
        let row = w as usize * 4;
        ensure!(
            pitch >= row && rgba.len() == pitch * h as usize,
            "Bad RGBA frame"
        );
        unsafe {
            match WaitForSingleObject(c.mutex.0, 2) {
                WAIT_TIMEOUT => return Ok(false),
                WAIT_OBJECT_0 | WAIT_ABANDONED => {}
                _ => {
                    self.channel = None;
                    self.idle = 0;
                    return Ok(false);
                }
            }
            // Mapping length is checked in ready(). First DWORD belongs to the filter.
            let addr = c.view.Value.cast::<u32>();
            let fits = addr.read_volatile() >= w * h * 4;
            if fits {
                let header = [w, h, w, 0, 1, 0, 1000];
                addr.add(1).copy_from_nonoverlapping(header.as_ptr(), 7);
                let dest =
                    std::slice::from_raw_parts_mut(addr.add(8).cast::<u8>(), row * h as usize);
                pack_rows(rgba, pitch, dest, row);
            }
            let _ = ReleaseMutex(c.mutex.0);
            if !fits {
                self.channel = None;
                self.idle = 0;
                self.warn_buffer_once();
                return Ok(false);
            }
            if SetEvent(c.sent.0).is_err() {
                self.channel = None;
                self.idle = 0;
                return Ok(false);
            }
            self.warned_small_buffer = false;
            let requested = WaitForSingleObject(self.want.0, 0) == WAIT_OBJECT_0;
            self.idle = if requested { 0 } else { self.idle + 1 };
            if self.idle >= 30 {
                self.channel = None;
                self.idle = 0;
            }
            Ok(requested)
        }
    }
}

// DirectShow's RGB bitmap has its first row at the bottom. Skip GPU row padding.
fn pack_rows(rgba: &[u8], pitch: usize, dest: &mut [u8], row: usize) {
    for (out, src) in dest
        .chunks_exact_mut(row)
        .zip(rgba.chunks_exact(pitch).rev())
    {
        out.copy_from_slice(&src[..row]);
    }
}
#[test]
fn unity_bottom_up_no_padding() {
    let mut dest = [0u8; 8];
    pack_rows(&[1, 2, 3, 255, 0, 0, 4, 5, 6, 255, 0, 0], 6, &mut dest, 4);
    assert_eq!(dest, [4, 5, 6, 255, 1, 2, 3, 255]);
}

#[test]
fn send_without_channel_is_non_fatal() {
    let mut sender = Sender {
        want: Owned(HANDLE::default()),
        channel: None,
        size: (2, 2),
        idle: 0,
        warned_small_buffer: false,
    };
    let frame = [0u8; 16];
    assert!(!sender.send(&frame, 8).unwrap());
}
