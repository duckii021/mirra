"""Windows virtual camera driver detection and installer helpers."""

from dataclasses import dataclass
import ctypes
from ctypes import wintypes
import os
import sys
from typing import Optional

if sys.platform == "win32":
    import winreg
else:  # pragma: no cover - non-Windows fallback
    winreg = None

UNITY_CAPTURE_CLSID = "{5C2CD55C-92AD-4999-8666-912BD3E70010}"
OBS_VCAM_CLSID = "{A3FCE0F5-3493-419F-958A-ABA1250EC20B}"


@dataclass(frozen=True)
class DriverStatus:
    """Resolved virtual camera driver status on Windows."""

    installed: bool
    backend: Optional[str]
    device_name: Optional[str]
    dll_path: Optional[str]
    broken_registration: bool
    summary_text: str


def _query_clsid_dll(clsid: str) -> Optional[str]:
    """Return the registered COM InprocServer32 DLL path for a DirectShow CLSID."""
    if winreg is None:
        return None
    subkey = rf"CLSID\{clsid}\InprocServer32"
    flags = [winreg.KEY_READ]
    if hasattr(winreg, "KEY_WOW64_64KEY"):
        flags.append(winreg.KEY_READ | winreg.KEY_WOW64_64KEY)
    if hasattr(winreg, "KEY_WOW64_32KEY"):
        flags.append(winreg.KEY_READ | winreg.KEY_WOW64_32KEY)
    seen = set()
    for access in flags:
        if access in seen:
            continue
        seen.add(access)
        try:
            with winreg.OpenKey(winreg.HKEY_CLASSES_ROOT, subkey, 0, access) as key:
                value, _ = winreg.QueryValueEx(key, None)
                if isinstance(value, str) and value.strip():
                    return os.path.expandvars(value.strip().strip('"'))
        except OSError:
            continue
    return None


def detect_virtual_camera_driver() -> DriverStatus:
    """Detect whether OBS Virtual Camera or Unity Video Capture is ready in Windows."""
    obs_dll = _query_clsid_dll(OBS_VCAM_CLSID)
    if obs_dll and os.path.isfile(obs_dll):
        return DriverStatus(
            installed=True,
            backend="obs",
            device_name="OBS Virtual Camera",
            dll_path=obs_dll,
            broken_registration=False,
            summary_text="Sẵn sàng (OBS Virtual Camera)",
        )

    unity_dll = _query_clsid_dll(UNITY_CAPTURE_CLSID)
    if unity_dll and os.path.isfile(unity_dll):
        return DriverStatus(
            installed=True,
            backend="unitycapture",
            device_name="Unity Video Capture",
            dll_path=unity_dll,
            broken_registration=False,
            summary_text="Sẵn sàng (Unity Video Capture)",
        )

    stale_dll = unity_dll or obs_dll
    if stale_dll:
        return DriverStatus(
            installed=False,
            backend=None,
            device_name=None,
            dll_path=stale_dll,
            broken_registration=True,
            summary_text="Driver lệch đường dẫn (cần cài lại)",
        )

    return DriverStatus(
        installed=False,
        backend=None,
        device_name=None,
        dll_path=None,
        broken_registration=False,
        summary_text="Chưa cài Driver Camera Ảo",
    )


def get_driver_scripts(app_dir: str) -> tuple[str, str]:
    """Return expected paths to install_driver.bat and uninstall_driver.bat."""
    driver_dir = os.path.join(app_dir, "driver")
    return (
        os.path.join(driver_dir, "install_driver.bat"),
        os.path.join(driver_dir, "uninstall_driver.bat"),
    )


class _ShellExecuteInfo(ctypes.Structure):
    _fields_ = [
        ("cbSize", wintypes.DWORD),
        ("fMask", wintypes.ULONG),
        ("hwnd", wintypes.HWND),
        ("lpVerb", wintypes.LPCWSTR),
        ("lpFile", wintypes.LPCWSTR),
        ("lpParameters", wintypes.LPCWSTR),
        ("lpDirectory", wintypes.LPCWSTR),
        ("nShow", ctypes.c_int),
        ("hInstApp", wintypes.HINSTANCE),
        ("lpIDList", ctypes.c_void_p),
        ("lpClass", wintypes.LPCWSTR),
        ("hkeyClass", wintypes.HKEY),
        ("dwHotKey", wintypes.DWORD),
        ("hIconOrMonitor", wintypes.HANDLE),
        ("hProcess", wintypes.HANDLE),
    ]


def run_elevated_batch(script_path: str) -> tuple[bool, str]:
    """Run a driver batch script with UAC elevation and wait for it to close."""
    if sys.platform != "win32":
        return False, "Chỉ hỗ trợ trên Windows."
    if not os.path.isfile(script_path):
        return False, f"Không tìm thấy file: {script_path}"

    see_mask_nocloseprocess = 0x00000040
    infinite = 0xFFFFFFFF
    sw_shownormal = 1

    info = _ShellExecuteInfo()
    info.cbSize = ctypes.sizeof(_ShellExecuteInfo)
    info.fMask = see_mask_nocloseprocess
    info.lpVerb = "runas"
    info.lpFile = script_path
    info.lpDirectory = os.path.dirname(script_path)
    info.nShow = sw_shownormal

    shell32 = ctypes.windll.shell32
    kernel32 = ctypes.windll.kernel32
    ok = shell32.ShellExecuteExW(ctypes.byref(info))
    if not ok:
        return False, "Bạn đã huỷ cấp quyền Administrator hoặc không mở được script."

    if info.hProcess:
        try:
            kernel32.WaitForSingleObject(info.hProcess, infinite)
        finally:
            kernel32.CloseHandle(info.hProcess)
    return True, "Đã chạy xong script driver."
