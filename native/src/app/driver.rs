//! Windows virtual camera driver detection and install script lookup.

use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use windows::{
    core::{w, PCWSTR},
    Win32::{
        Foundation::{CloseHandle, HANDLE},
        System::{
            Registry::{
                RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CLASSES_ROOT, KEY_READ,
                KEY_WOW64_32KEY, KEY_WOW64_64KEY, REG_EXPAND_SZ, REG_SZ, REG_VALUE_TYPE,
            },
            Threading::{WaitForSingleObject, INFINITE},
        },
        UI::Shell::{ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW},
    },
};

pub const UNITY_CAPTURE_CLSID: &str = "{5C2CD55C-92AD-4999-8666-912BD3E70010}";
pub const OBS_VCAM_CLSID: &str = "{A3FCE0F5-3493-419F-958A-ABA1250EC20B}";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DriverStatus {
    pub installed: bool,
    pub backend: Option<&'static str>,
    pub device_name: Option<&'static str>,
    pub dll_path: Option<PathBuf>,
    pub broken_registration: bool,
    pub unity_installed: bool,
    pub obs_installed: bool,
    pub summary_text: &'static str,
}

impl DriverStatus {
    pub fn to_json(&self) -> Value {
        json!({
            "installed": self.installed,
            "backend": self.backend,
            "device_name": self.device_name,
            "dll_path": self.dll_path.as_ref().map(|p| p.to_string_lossy().into_owned()),
            "broken_registration": self.broken_registration,
            "unity_installed": self.unity_installed,
            "obs_installed": self.obs_installed,
            "summary_text": self.summary_text,
        })
    }

    pub fn to_event_json(&self) -> Value {
        json!({
            "type": "driver_status",
            "installed": self.installed,
            "backend": self.backend,
            "device_name": self.device_name,
            "dll_path": self.dll_path.as_ref().map(|p| p.to_string_lossy().into_owned()),
            "broken_registration": self.broken_registration,
            "unity_installed": self.unity_installed,
            "obs_installed": self.obs_installed,
            "summary_text": self.summary_text,
        })
    }
}

struct RegKey(HKEY);

impl Drop for RegKey {
    fn drop(&mut self) {
        unsafe {
            let _ = RegCloseKey(self.0);
        }
    }
}

/// Expand `%VAR%` placeholders using process environment variables (case-insensitive on Windows).
pub fn expand_env_vars(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let Some(end) = after.find('%') else {
            out.push('%');
            out.push_str(after);
            return out;
        };
        let name = &after[..end];
        if name.is_empty() {
            out.push('%');
        } else if let Some(val) = lookup_env_case_insensitive(name) {
            out.push_str(&val);
        } else {
            out.push('%');
            out.push_str(name);
            out.push('%');
        }
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    out
}

fn lookup_env_case_insensitive(name: &str) -> Option<String> {
    std::env::var(name).ok().or_else(|| {
        std::env::vars()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v)
    })
}

fn query_clsid_dll(clsid: &str) -> Option<PathBuf> {
    let subkey: Vec<u16> = format!(r"CLSID\{clsid}\InprocServer32")
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    for access in [
        KEY_READ,
        KEY_READ | KEY_WOW64_64KEY,
        KEY_READ | KEY_WOW64_32KEY,
    ] {
        let mut handle = HKEY::default();
        let opened = unsafe {
            RegOpenKeyExW(
                HKEY_CLASSES_ROOT,
                PCWSTR(subkey.as_ptr()),
                0,
                access,
                &mut handle,
            )
        };
        if opened.is_err() {
            continue;
        }
        let _guard = RegKey(handle);
        let mut kind = REG_VALUE_TYPE::default();
        let mut bytes: u32 = 0;
        let sized = unsafe {
            RegQueryValueExW(
                handle,
                PCWSTR::null(),
                None,
                Some(&mut kind),
                None,
                Some(&mut bytes),
            )
        };
        if sized.is_err() || bytes == 0 || (kind != REG_SZ && kind != REG_EXPAND_SZ) {
            continue;
        }
        let mut buf = vec![0u16; (bytes as usize).div_ceil(2)];
        let mut read_bytes = (buf.len() * 2) as u32;
        let read = unsafe {
            RegQueryValueExW(
                handle,
                PCWSTR::null(),
                None,
                Some(&mut kind),
                Some(buf.as_mut_ptr().cast()),
                Some(&mut read_bytes),
            )
        };
        if read.is_err() {
            continue;
        }
        let wchar_len = (read_bytes as usize / 2).min(buf.len());
        let decoded = String::from_utf16_lossy(&buf[..wchar_len]);
        let trimmed = decoded.trim_end_matches('\0').trim().trim_matches('"');
        if !trimmed.is_empty() {
            return Some(PathBuf::from(expand_env_vars(trimmed)));
        }
    }
    None
}

/// Resolve virtual-camera driver state from registered COM DLL paths.
pub fn resolve_driver_status(obs_dll: Option<PathBuf>, unity_dll: Option<PathBuf>) -> DriverStatus {
    let obs_installed = obs_dll.as_ref().is_some_and(|p| p.is_file());
    let unity_installed = unity_dll.as_ref().is_some_and(|p| p.is_file());

    if obs_installed {
        return DriverStatus {
            installed: true,
            backend: Some("obs"),
            device_name: Some("OBS Virtual Camera"),
            dll_path: obs_dll,
            broken_registration: false,
            unity_installed,
            obs_installed,
            summary_text: "Sẵn sàng (OBS Virtual Camera)",
        };
    }

    if unity_installed {
        return DriverStatus {
            installed: true,
            backend: Some("unitycapture"),
            device_name: Some("Unity Video Capture"),
            dll_path: unity_dll,
            broken_registration: false,
            unity_installed,
            obs_installed,
            summary_text: "Sẵn sàng (Unity Video Capture)",
        };
    }

    if let Some(stale) = unity_dll.or(obs_dll) {
        return DriverStatus {
            installed: false,
            backend: None,
            device_name: None,
            dll_path: Some(stale),
            broken_registration: true,
            unity_installed: false,
            obs_installed: false,
            summary_text: "Driver lệch đường dẫn (cần cài lại)",
        };
    }

    DriverStatus {
        installed: false,
        backend: None,
        device_name: None,
        dll_path: None,
        broken_registration: false,
        unity_installed: false,
        obs_installed: false,
        summary_text: "Chưa cài Driver Camera Ảo",
    }
}

/// Detect installed virtual camera drivers via Windows Registry.
pub fn detect_driver() -> DriverStatus {
    resolve_driver_status(
        query_clsid_dll(OBS_VCAM_CLSID),
        query_clsid_dll(UNITY_CAPTURE_CLSID),
    )
}

struct ProcessHandle(HANDLE);

impl Drop for ProcessHandle {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

/// Return expected install and uninstall batch script paths under `app_dir/driver`.
pub fn driver_scripts(app_dir: &Path) -> (PathBuf, PathBuf) {
    let dir = app_dir.join("driver");
    (
        dir.join("install_driver.bat"),
        dir.join("uninstall_driver.bat"),
    )
}

/// Run a driver batch script with UAC elevation (`runas`) and wait for it to finish.
pub fn run_elevated_batch(script_path: &Path) -> Result<(), String> {
    if !script_path.is_file() {
        return Err(format!("Không tìm thấy file: {}", script_path.display()));
    }
    let dir = script_path.parent().unwrap_or_else(|| Path::new("."));
    let file_w: Vec<u16> = script_path
        .as_os_str()
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let dir_w: Vec<u16> = dir
        .as_os_str()
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();

    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS,
        lpVerb: w!("runas"),
        lpFile: PCWSTR(file_w.as_ptr()),
        lpDirectory: PCWSTR(dir_w.as_ptr()),
        nShow: 1,
        ..Default::default()
    };

    if unsafe { ShellExecuteExW(&mut info) }.is_err() {
        return Err("Bạn đã huỷ cấp quyền Administrator hoặc không mở được script.".into());
    }
    if !info.hProcess.is_invalid() {
        let guard = ProcessHandle(info.hProcess);
        unsafe {
            WaitForSingleObject(guard.0, INFINITE);
        }
    }
    Ok(())
}

/// Install (`install = true`) or uninstall (`install = false`) the bundled virtual camera driver and refresh status.
pub fn change_driver(app_dir: &Path, install: bool) -> (bool, String, DriverStatus) {
    let (install_bat, uninstall_bat) = driver_scripts(app_dir);
    let target = if install { install_bat } else { uninstall_bat };
    let outcome = run_elevated_batch(&target);
    let status = detect_driver();
    match outcome {
        Ok(()) => (true, "Đã chạy xong script driver.".into(), status),
        Err(msg) => (false, msg, status),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dll(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("mirra-driver-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join(name);
        std::fs::write(&path, b"dll").unwrap();
        path
    }

    #[test]
    fn expand_env_vars_handles_known_unknown_and_double_percent() {
        let key = "MIRRA_TEST_DRIVER_DIR";
        std::env::set_var(key, r"C:\Drivers\Unity");
        assert_eq!(
            expand_env_vars(r"%mirra_test_driver_dir%\UnityCapture.dll"),
            r"C:\Drivers\Unity\UnityCapture.dll"
        );
        assert_eq!(
            expand_env_vars(r"%MIRRA_MISSING_VAR_XYZ%\x.dll"),
            r"%MIRRA_MISSING_VAR_XYZ%\x.dll"
        );
        assert_eq!(expand_env_vars("100%%ok%"), "100%ok%");
        std::env::remove_var(key);
    }

    #[test]
    fn resolve_driver_status_handles_valid_stale_and_missing() {
        let obs = temp_dll("obs.dll");
        let unity = temp_dll("unity.dll");

        let both = resolve_driver_status(Some(obs.clone()), Some(unity.clone()));
        assert!(both.installed && both.obs_installed && both.unity_installed);
        assert_eq!(both.backend, Some("obs"));
        assert!(!both.broken_registration);

        let unity_only = resolve_driver_status(None, Some(unity.clone()));
        assert!(unity_only.installed && !unity_only.obs_installed && unity_only.unity_installed);
        assert_eq!(unity_only.backend, Some("unitycapture"));
        assert_eq!(unity_only.device_name, Some("Unity Video Capture"));

        let missing_path = unity.with_file_name("does_not_exist_12345.dll");
        let stale = resolve_driver_status(None, Some(missing_path.clone()));
        assert!(!stale.installed && stale.broken_registration);
        assert_eq!(stale.dll_path, Some(missing_path));

        let none = resolve_driver_status(None, None);
        assert!(!none.installed && !none.broken_registration && none.dll_path.is_none());

        let _ = std::fs::remove_file(obs);
        let _ = std::fs::remove_file(unity);
    }

    #[test]
    fn driver_scripts_resolves_expected_batch_files() {
        let (install, uninstall) = driver_scripts(Path::new(r"C:\Mirra"));
        assert_eq!(
            install,
            PathBuf::from(r"C:\Mirra\driver\install_driver.bat")
        );
        assert_eq!(
            uninstall,
            PathBuf::from(r"C:\Mirra\driver\uninstall_driver.bat")
        );
    }

    #[test]
    fn change_driver_reports_missing_script_without_uac() {
        let dir = std::env::temp_dir().join(format!("mirra-driver-missing-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let (ok, message, _) = change_driver(&dir, true);
        assert!(!ok);
        assert!(message.contains("Không tìm thấy file"));

        let (ok_un, msg_un, _) = change_driver(&dir, false);
        assert!(!ok_un);
        assert!(msg_un.contains("uninstall_driver.bat"));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
