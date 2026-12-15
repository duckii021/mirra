# -*- mode: python ; coding: utf-8 -*-
from PyInstaller.utils.hooks import collect_data_files, collect_submodules, copy_metadata

datas = []
datas += collect_data_files("mediapipe")
datas += copy_metadata("PySide6-Essentials") + copy_metadata("shiboken6")
datas += [
    ("build_assets/app.ico", "build_assets"),
    ("build_assets/logo.png", "build_assets"),
    ("mirra/ui/qt/qml", "mirra/ui/qt/qml"),
    ("mirra/modes/fog_mirror/qml", "mirra/modes/fog_mirror/qml"),
    ("mirra/modes/fog_mirror/shaders", "mirra/modes/fog_mirror/shaders"),
]

hiddenimports = []
hiddenimports += collect_submodules("pyvirtualcam")
hiddenimports += collect_submodules("mirra.modes")

excludes = [
    "customtkinter",
    "tkinter",
    "_tkinter",
    "scipy",
    "jax",
    "jaxlib",
    "sentencepiece",
    "pytest",
    "IPython",
    "jupyter",
    "notebook",
    "PyQt5",
    "PyQt6",
    "PySide2",
    "PySide6.QtWebEngineCore",
    "PySide6.QtWebEngineWidgets",
    "PySide6.QtWebEngineQuick",
    "PySide6.QtWebChannel",
    "PySide6.QtPositioning",
    "PySide6.QtPdf",
    "PySide6.QtPdfWidgets",
]

a = Analysis(
    ["app.py"],
    pathex=["."],
    binaries=[],
    datas=datas,
    hiddenimports=hiddenimports,
    hookspath=["build_assets/qt_hooks"],
    hooksconfig={},
    runtime_hooks=[],
    excludes=excludes,
    noarchive=False,
    optimize=0,
)

pyz = PYZ(a.pure)

exe = EXE(
    pyz,
    a.scripts,
    [],
    exclude_binaries=True,
    name="Mirra",
    debug=False,
    bootloader_ignore_signals=False,
    strip=False,
    upx=False,
    console=False,
    disable_windowed_traceback=False,
    argv_emulation=False,
    target_arch=None,
    codesign_identity=None,
    entitlements_file=None,
    icon="build_assets/app.ico",
)

coll = COLLECT(
    exe,
    a.binaries,
    a.datas,
    strip=False,
    upx=False,
    upx_exclude=[],
    name="Mirra_Portable",
)
