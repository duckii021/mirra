"""Publishing a build must not replace unchanged registered driver DLLs."""

from pathlib import Path
import subprocess
import sys

import pytest


@pytest.mark.skipif(sys.platform != "win32", reason="Windows PowerShell and file sharing semantics")
def test_publish_preserves_locked_driver_and_personal_calibration(tmp_path):
    source = tmp_path / "staged" / "Mirra_Portable"
    destination = tmp_path / "installed" / "Mirra_Portable"
    for folder in (source, destination):
        (folder / "driver").mkdir(parents=True)
        (folder / "driver" / "UnityCapture.dll").write_bytes(b"unchanged driver")
    (source / "Mirra.exe").write_bytes(b"updated executable")
    (destination / "Mirra.exe").write_bytes(b"previous executable")
    calibration = destination / "calibration_personal.json"
    calibration.write_text('{"personal": true}', encoding="utf-8")
    build_script = Path(__file__).resolve().parents[2] / "build_portable.ps1"

    def quote(path):
        return "'" + str(path).replace("'", "''") + "'"

    script = f"""
$ErrorActionPreference = 'Stop'
$tokens = $null
$parseErrors = $null
$tree = [System.Management.Automation.Language.Parser]::ParseFile({quote(build_script)}, [ref]$tokens, [ref]$parseErrors)
if ($parseErrors.Count) {{ throw 'Build script parse failure' }}
$publish = $tree.Find({{ param($node)
    $node -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -eq 'Copy-PortableTree'
}}, $true)
if ($null -eq $publish) {{ throw 'Publish helper not found' }}
. ([scriptblock]::Create($publish.Extent.Text))
$driver = [IO.File]::Open({quote(destination / 'driver' / 'UnityCapture.dll')}, [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]::Read)
try {{
    Copy-PortableTree -Source {quote(source)} -Destination {quote(destination)}
}} finally {{
    $driver.Dispose()
}}
"""
    result = subprocess.run(["powershell", "-NoProfile", "-Command", script],
                            capture_output=True, text=True, timeout=30)
    assert result.returncode == 0, result.stdout + result.stderr
    assert (destination / "Mirra.exe").read_bytes() == b"updated executable"
    assert (destination / "driver" / "UnityCapture.dll").read_bytes() == b"unchanged driver"
    assert calibration.read_text(encoding="utf-8") == '{"personal": true}'
