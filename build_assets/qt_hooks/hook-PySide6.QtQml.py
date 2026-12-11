"""Collect Mirra's Qt Quick modules without WebEngine/3D."""

from PyInstaller.utils.hooks.qt import add_qt6_dependencies, pyside6_library_info

hiddenimports, binaries, datas = add_qt6_dependencies(__file__)
qml_binaries, qml_datas = pyside6_library_info.collect_qtqml_files()


def used_module(entry):
    destination = entry[1].replace("\\", "/")
    relative = destination.partition("/qml/")[2]
    parts = relative.split("/")
    if parts[0] in ("QtQml", "QtCore"):
        return True
    return parts[0] == "QtQuick" and (len(parts) == 1 or parts[1] in {
        "Controls", "Templates", "Layouts", "Window", "Effects", "Shapes", "NativeStyle", "Dialogs",
    })


binaries += [entry for entry in qml_binaries if used_module(entry)]
datas += [entry for entry in qml_datas if used_module(entry)]
