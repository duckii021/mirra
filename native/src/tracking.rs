//! Synchronous MediaPipe Tasks C ABI (Windows x64, mediapipe 1.3.0).
//! Each detector and its results stay on one inference thread.
use anyhow::{bail, ensure, Context, Result};
use libloading::Library;
use sha2::{Digest, Sha256};
use std::{
    ffi::{c_char, c_void, CStr, CString},
    fs,
    mem::size_of,
    path::PathBuf,
    ptr, slice,
    sync::Arc,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Hands,
    Face,
    Pose,
    Mask,
}
impl Kind {
    pub const ALL: [Self; 4] = [Self::Hands, Self::Face, Self::Pose, Self::Mask];
    pub fn name(self) -> &'static str {
        match self {
            Self::Hands => "hands",
            Self::Face => "face",
            Self::Pose => "pose",
            Self::Mask => "mask",
        }
    }
    pub(crate) fn filename(self) -> &'static str {
        self.task().1
    }
    fn task(self) -> (&'static str, &'static str) {
        match self {
            Self::Hands => ("HandLandmarker", "hand_landmarker.task"),
            Self::Face => ("FaceLandmarker", "face_landmarker.task"),
            Self::Pose => ("PoseLandmarker", "pose_landmarker_lite.task"),
            Self::Mask => ("ImageSegmenter", "selfie_segmenter_landscape.tflite"),
        }
    }
}

type Handle = *mut c_void;
type Error = *mut c_char;
#[repr(C)]
struct Options {
    model: *const u8,
    bytes: u32,
    path: *const c_char,
    fd: i32,
    base_tail: [u8; 116],
    mode: i32,
    instances: i32,
    parameters: Parameters,
    callback: Handle,
    user: Handle,
}
#[repr(C)]
union Parameters {
    face: FaceParameters,
    thresholds: [f32; 4],
    segment: Segment,
}
#[repr(C)]
#[derive(Clone, Copy)]
struct Segment {
    locale: *const c_char,
    confidence: u8,
    category: u8,
    reserved: [u8; 6],
}
#[repr(C)]
struct List {
    data: *const c_void,
    count: u32,
}
type Results = [List; 3];
#[repr(C)]
struct Category {
    index: i32,
    score: f32,
    name: *const c_char,
    display: *const c_char,
}
#[repr(C)]
#[derive(Clone, Copy)]
struct FaceParameters {
    thresholds: [f32; 3],
    blendshapes: u8,
    matrices: u8,
    padding: [u8; 2],
}
#[repr(C)]
struct Landmark {
    xyz: [f32; 3],
    has_visibility: u8,
    visibility: f32,
    has_presence: u8,
    presence: f32,
    name: *const c_char,
}
const _: () = {
    assert!(size_of::<Options>() == 184);
    assert!(std::mem::offset_of!(Options, mode) == 144);
    assert!(std::mem::offset_of!(Options, parameters) == 152);
    assert!(size_of::<Results>() == 48);
    assert!(size_of::<Landmark>() == 40);
};
type Create = unsafe extern "C" fn(*const Options, *mut Handle, *mut Error) -> i32;
type Detect = unsafe extern "C" fn(Handle, Handle, Handle, i64, *mut Results, *mut Error) -> i32;
type CloseResult = unsafe extern "C" fn(*mut Results);
type Close = unsafe extern "C" fn(Handle, *mut Error) -> i32;
type MakeImage =
    unsafe extern "C" fn(i32, i32, i32, *const u8, i32, *mut Handle, *mut Error) -> i32;
type ImageSize = unsafe extern "C" fn(Handle) -> i32;
type FloatData = unsafe extern "C" fn(Handle, *mut *const f32, *mut Error) -> i32;

pub(crate) const MEDIAPIPE_SHA256: &str =
    "18987559ca8c666e379bba11cb769c2ef37d1eea29bf5dbf2b48808598a9de0b";

pub(crate) fn sha256_file(path: &std::path::Path) -> Result<String> {
    let mut file = fs::File::open(path).with_context(|| format!("Missing {}", path.display()))?;
    let mut hash = Sha256::new();
    std::io::copy(&mut file, &mut hash)?;
    Ok(format!("{:x}", hash.finalize()))
}

pub struct Runtime {
    lib: Library,
    root: PathBuf,
    make: MakeImage,
    free: unsafe extern "C" fn(Handle),
    free_error: unsafe extern "C" fn(Error),
    width: ImageSize,
    height: ImageSize,
    step: ImageSize,
    data: FloatData,
}
impl Runtime {
    pub fn load() -> Result<Arc<Self>> {
        let dir = std::env::current_exe()?.parent().unwrap().to_owned();
        let dev = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .to_owned();
        let (root, path) =
            if dir == dev.join("native/target/release") || dir == dev.join("native/target/debug") {
                let candidate = std::env::var_os("MIRRA_MEDIAPIPE_DLL")
                    .map(PathBuf::from)
                    .filter(|p| p.is_file())
                    .or_else(|| {
                        [
                            dev.join("third_party/mediapipe/libmediapipe.dll"),
                            dev.join("dist-native/MirraCore/libmediapipe.dll"),
                        ]
                        .into_iter()
                        .find(|p| p.is_file())
                    })
                    .unwrap_or_else(|| dev.join("third_party/mediapipe/libmediapipe.dll"));
                (dev.clone(), candidate)
            } else {
                (dir.clone(), dir.join("libmediapipe.dll"))
            };
        ensure!(
            sha256_file(&path)? == MEDIAPIPE_SHA256,
            "Unsupported MediaPipe DLL. Use the pinned Windows x64 build."
        );
        // Function pointers cannot outlive lib, owned by the shared runtime.
        unsafe {
            let lib = Library::new(path)?;
            Ok(Arc::new(Self {
                make: *lib.get(b"MpImageCreateFromUint8Data")?,
                free: *lib.get(b"MpImageFree")?,
                free_error: *lib.get(b"MpErrorFree")?,
                width: *lib.get(b"MpImageGetWidth")?,
                height: *lib.get(b"MpImageGetHeight")?,
                step: *lib.get(b"MpImageGetWidthStep")?,
                data: *lib.get(b"MpImageDataFloat32")?,
                lib,
                root,
            }))
        }
    }
    unsafe fn check(&self, status: i32, err: Error) -> Result<()> {
        if !err.is_null() {
            let text = CStr::from_ptr(err).to_string_lossy().into_owned();
            (self.free_error)(err);
            bail!("MediaPipe {status}: {text}")
        }
        ensure!(status == 0, "MediaPipe status {status}");
        Ok(())
    }
}
pub struct Detector {
    rt: Arc<Runtime>,
    kind: Kind,
    handle: Handle,
    detect: Detect,
    release: CloseResult,
    close: Close,
    _model: Vec<u8>,
    _path: Option<CString>,
}
#[derive(Default)]
pub struct Detection {
    pub scores: std::collections::BTreeMap<String, f32>,
    pub visible: bool,
    pub tongue: f32,
    pub world: Vec<Vec<[f32; 3]>>,
    pub landmarks: Vec<Vec<[f32; 3]>>,
    pub mask: Option<(usize, usize, Vec<f32>)>,
}
impl Detector {
    pub fn new(rt: Arc<Runtime>, kind: Kind, expressions: bool) -> Result<Self> {
        let (task, filename) = kind.task();
        let path = rt.root.join("models").join(filename);
        // Let MediaPipe open models directly instead of retaining another
        // full copy. Keep the buffer fallback for non-ASCII Windows paths.
        ensure!(path.is_file(), "Missing {}", path.display());
        let file = path
            .to_str()
            .filter(|s| s.is_ascii())
            .map(CString::new)
            .transpose()?;
        let model = if file.is_none() {
            fs::read(&path)?
        } else {
            Vec::new()
        };
        let parameters = if kind == Kind::Face && expressions {
            Parameters {
                face: FaceParameters {
                    thresholds: [0.5; 3],
                    blendshapes: 1,
                    matrices: 0,
                    padding: [0; 2],
                },
            }
        } else if kind == Kind::Mask {
            Parameters {
                segment: Segment {
                    locale: c"en".as_ptr(),
                    confidence: 1,
                    category: 0,
                    reserved: [0; 6],
                },
            }
        } else if kind == Kind::Hands {
            Parameters {
                thresholds: [0.40, 0.38, 0.38, 0.],
            }
        } else {
            Parameters {
                thresholds: [0.42, 0.42, 0.5, 0.],
            }
        };
        let options = Options {
            model: if model.is_empty() {
                ptr::null()
            } else {
                model.as_ptr()
            },
            bytes: model.len().try_into()?,
            path: file.as_ref().map_or(ptr::null(), |s| s.as_ptr()),
            fd: -1,
            base_tail: [0; 116],
            mode: 2,
            instances: if kind == Kind::Hands { 2 } else { 1 },
            parameters,
            callback: ptr::null_mut(),
            user: ptr::null_mut(),
        };
        let op = if kind == Kind::Mask {
            "SegmentForVideo"
        } else {
            "DetectForVideo"
        };
        let sym = |suffix: &str| format!("Mp{task}{suffix}").into_bytes();
        unsafe {
            let create: Create = *rt.lib.get(&sym("Create"))?;
            let detect = *rt.lib.get(&sym(op))?;
            let release = *rt.lib.get(&sym("CloseResult"))?;
            let close = *rt.lib.get(&sym("Close"))?;
            let mut handle = ptr::null_mut();
            let mut err = ptr::null_mut();
            rt.check(create(&options, &mut handle, &mut err), err)?;
            ensure!(!handle.is_null(), "No {task} handle");
            Ok(Self {
                rt,
                kind,
                handle,
                detect,
                release,
                close,
                _model: model,
                _path: file,
            })
        }
    }
    pub fn run(&self, rgb: &[u8], w: i32, h: i32, ms: i64) -> Result<Detection> {
        ensure!(
            w > 0 && h > 0 && rgb.len() == w as usize * h as usize * 3,
            "Bad RGB input"
        );
        let mut err = ptr::null_mut();
        let mut image = ptr::null_mut();
        unsafe {
            let mut result: Results = std::mem::zeroed();
            self.rt.check(
                (self.rt.make)(
                    1,
                    w,
                    h,
                    rgb.as_ptr(),
                    rgb.len().try_into()?,
                    &mut image,
                    &mut err,
                ),
                err,
            )?;
            let status = (self.detect)(
                self.handle,
                image,
                ptr::null_mut(),
                ms,
                &mut result,
                &mut err,
            );
            (self.rt.free)(image);
            self.rt.check(status, err)?;
            // Copy all borrowed output before CloseResult, including on conversion errors.
            let out = self.copy(&result);
            (self.release)(&mut result);
            out
        }
    }
    unsafe fn copy(&self, r: &Results) -> Result<Detection> {
        let mut out = Detection::default();
        if self.kind == Kind::Mask {
            ensure!(
                r[0].count == 1 && !r[0].data.is_null(),
                "Missing confidence mask"
            );
            let mask = *r[0].data.cast::<Handle>();
            ensure!(!mask.is_null(), "Invalid mask");
            let rt = &self.rt;
            let (w, h, step) = ((rt.width)(mask), (rt.height)(mask), (rt.step)(mask));
            ensure!(
                (1..=4096).contains(&w)
                    && (1..=4096).contains(&h)
                    && step >= w * 4
                    && step % 4 == 0,
                "Bad mask stride {w}x{h} {step}"
            );
            let mut data = ptr::null();
            let mut err = ptr::null_mut();
            rt.check((rt.data)(mask, &mut data, &mut err), err)?;
            ensure!(!data.is_null(), "Empty mask");
            let mut pixels = Vec::with_capacity((w * h) as usize);
            for y in 0..h {
                pixels.extend_from_slice(slice::from_raw_parts(
                    data.add(y as usize * (step as usize / 4)),
                    w as usize,
                ));
            }
            out.mask = Some((w as usize, h as usize, pixels));
        } else {
            if self.kind == Kind::Face && r[1].count > 0 {
                ensure!(
                    r[1].count == 1 && !r[1].data.is_null(),
                    "Invalid face categories"
                );
                let list = &*r[1].data.cast::<List>();
                ensure!(
                    !list.data.is_null() && list.count <= 128,
                    "Invalid face scores"
                );
                for cat in slice::from_raw_parts(list.data.cast::<Category>(), list.count as usize)
                {
                    if !cat.name.is_null() && cat.score.is_finite() {
                        out.scores.insert(
                            CStr::from_ptr(cat.name).to_string_lossy().into_owned(),
                            cat.score,
                        );
                    }
                }
            }
            let mut copy_groups = |index: usize, dest: &mut Vec<Vec<[f32; 3]>>| -> Result<()> {
                let list = &r[index];
                ensure!(list.count <= 2, "Invalid landmark count");
                for i in 0..list.count {
                    ensure!(!list.data.is_null(), "Missing landmarks");
                    let group = &*list.data.cast::<List>().add(i as usize);
                    ensure!(
                        !group.data.is_null() && group.count <= 512,
                        "Invalid landmarks"
                    );
                    let points =
                        slice::from_raw_parts(group.data.cast::<Landmark>(), group.count as usize);
                    if self.kind == Kind::Pose && points.len() > 14 {
                        out.visible = points[11..15]
                            .iter()
                            .all(|p| p.has_visibility == 0 || p.visibility > 0.5);
                    }
                    dest.push(points.iter().map(|p| p.xyz).collect());
                }
                Ok(())
            };
            copy_groups(usize::from(self.kind != Kind::Face), &mut out.landmarks)?;
            if self.kind == Kind::Hands {
                copy_groups(2, &mut out.world)?;
            }
        }
        Ok(out)
    }
}
impl Drop for Detector {
    fn drop(&mut self) {
        let mut err = ptr::null_mut();
        unsafe {
            let _ = self.rt.check((self.close)(self.handle, &mut err), err);
        }
    }
}
