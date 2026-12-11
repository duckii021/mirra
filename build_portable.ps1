param(
    [switch]$CreateZip
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $MyInvocation.MyCommand.Path
$venvPy = Join-Path $root ".venv\Scripts\python.exe"
$distDir = Join-Path $root "dist\Mirra_Portable"
$buildDir = Join-Path $root "build"
$workTmp = Join-Path $root "_pyi_tmp"
$buildDist = Join-Path $workTmp "dist"
$stagedPortable = Join-Path $buildDist "Mirra_Portable"

# Keep every build/cleanup target inside this project.
$root = [IO.Path]::GetFullPath($root)
foreach ($target in @($distDir, $buildDir, $workTmp, $buildDist, $stagedPortable)) {
    $resolvedTarget = [IO.Path]::GetFullPath($target)
    if (-not $resolvedTarget.StartsWith($root + [IO.Path]::DirectorySeparatorChar, [StringComparison]::OrdinalIgnoreCase)) {
        throw "Unsafe build path: $resolvedTarget"
    }
}

function Copy-PortableTree {
    param([string]$Source, [string]$Destination)

    New-Item -ItemType Directory -Force -Path $Destination | Out-Null
    foreach ($portableFile in Get-ChildItem -LiteralPath $Source -Recurse -File -Force) {
        $relativePath = $portableFile.FullName.Substring($Source.Length + 1)
        $destinationFile = Join-Path $Destination $relativePath
        if (Test-Path -LiteralPath $destinationFile -PathType Leaf) {
            $existingFile = Get-Item -LiteralPath $destinationFile
            if ($existingFile.Length -eq $portableFile.Length) {
                $sourceHash = (Get-FileHash -LiteralPath $portableFile.FullName -Algorithm SHA256).Hash
                $destinationHash = (Get-FileHash -LiteralPath $destinationFile -Algorithm SHA256).Hash
                if ($sourceHash -eq $destinationHash) { continue }
            }
        }
        New-Item -ItemType Directory -Force -Path (Split-Path -Parent $destinationFile) | Out-Null
        Copy-Item -LiteralPath $portableFile.FullName -Destination $destinationFile -Force
    }
}

if (-not (Test-Path $venvPy)) {
    throw "Khong tim thay venv Python tai: $venvPy"
}

& $venvPy -c "import sys; sys.exit(0 if sys.version_info[:2] == (3, 14) and sys.maxsize > 2**32 else 1)"
if ($LASTEXITCODE -ne 0) { throw "Can tao lai .venv bang Python 3.14 x64 va cai requirements-dev.txt" }

$previousTemp = $env:TEMP
$previousTmp = $env:TMP
New-Item -ItemType Directory -Force -Path $workTmp | Out-Null
$env:TEMP = $workTmp
$env:TMP = $workTmp
Push-Location -LiteralPath $root

try {
    Write-Host "[1/4] Tao icon va logo..."
    & $venvPy (Join-Path $root "build_assets\make_icon.py")
    if ($LASTEXITCODE -ne 0) { throw "Tao icon that bai" }

    Write-Host "[2/4] Dong goi bang PyInstaller (--onedir)..."
    if (Test-Path -LiteralPath $buildDir) { Remove-Item -LiteralPath $buildDir -Recurse -Force }

    # Build separately: Windows may hold registered UnityCapture DLLs in the old output.
    & $venvPy -m PyInstaller --noconfirm --clean --distpath $buildDist (Join-Path $root "Mirra.spec")
    if ($LASTEXITCODE -ne 0) { throw "PyInstaller build that bai" }

    Write-Host "[3/4] Copy assets, models, driver va huong dan vao thu muc portable..."
    foreach ($folder in @("assets", "models", "driver")) {
        $src = Join-Path $root $folder
        $dst = Join-Path $stagedPortable $folder
        if (-not (Test-Path $src)) { throw "Thieu thu muc bat buoc: $src" }
        Copy-Item -Path $src -Destination $dst -Recurse -Force
    }

    foreach ($releaseDoc in @("LICENSE", "CHANGELOG.md")) {
        Copy-Item -LiteralPath (Join-Path $root $releaseDoc) -Destination $stagedPortable -Force
    }
    $releaseVersion = & $venvPy -c "from mirra import __version__; print(__version__)"
    if ($LASTEXITCODE -ne 0) { throw "Khong doc duoc phien ban Mirra" }
    Set-Content -LiteralPath (Join-Path $stagedPortable "VERSION.txt") -Value $releaseVersion.Trim() -Encoding UTF8

    # Dam bao khong dinh file calibration mau cua may build
    Get-ChildItem -LiteralPath $stagedPortable -Filter "calibration*.json" -File -ErrorAction SilentlyContinue | Remove-Item -Force

    $readmeText = @"
MIRRA PORTABLE - HUONG DAN NHANH
================================

1. CAI DRIVER CAMERA AO (chi lam 1 lan khi dung tren may moi):
   - Vao thu muc "driver" -> nhap dup "install_driver.bat" (hoac bam nut "Cai Driver" trong app)
   - Chon Yes khi Windows hoi quyen Administrator.
   - Luu y: Khong di chuyen hoac xoa thu muc sau khi cai driver neu chua chay "uninstall_driver.bat".

2. CHAY UNG DUNG:
   - Nhap dup "Mirra.exe".
   - Chon che do o thanh ben trai (hien co: Reaction).
   - Trong Reaction:
     * Buoc 1: Hieu chinh khuon mat (nhin thang webcam 7 giay, giu mat binh thuong).
     * Buoc 2: Preview (thu truoc tren man hinh).
     * Buoc 3: Bat Camera Ao (chay that -> chon "Unity Video Capture" trong Zoom / Google Meet / Discord).

3. TUY BIEN MEME (Che do Reaction):
   - Thay anh/GIF cung ten vao thu muc "assets\reaction" (ho tro .png, .jpg, .jpeg, .gif).
"@
    Set-Content -Path (Join-Path $stagedPortable "HUONG_DAN.txt") -Value $readmeText -Encoding UTF8

    Write-Host "Cap nhat ban portable (giu nguyen file khong doi, bao gom DLL driver dang dung)..."
    Copy-PortableTree -Source $stagedPortable -Destination $distDir

    if ($CreateZip) {
        Write-Host "[4/4] Nen file zip portable..."
        $zipPath = Join-Path $root "dist\Mirra_Portable.zip"
        if (Test-Path $zipPath) { Remove-Item -Force $zipPath }
        # Archive only clean staged output, never personal files in the installed copy.
        Compress-Archive -Path $stagedPortable -DestinationPath $zipPath -CompressionLevel Optimal
        Write-Host "Da tao zip: $zipPath"
    } else {
        Write-Host "[4/4] Hoan tat build thu muc portable (khong nen zip)."
    }
} finally {
    $env:TEMP = $previousTemp
    $env:TMP = $previousTmp
    Pop-Location
    if (Test-Path -LiteralPath $buildDir) { Remove-Item -LiteralPath $buildDir -Recurse -Force -ErrorAction SilentlyContinue }
    if (Test-Path -LiteralPath $workTmp) { Remove-Item -LiteralPath $workTmp -Recurse -Force -ErrorAction SilentlyContinue }
}

$totalBytes = (Get-ChildItem $distDir -Recurse -Force | Measure-Object -Property Length -Sum).Sum
Write-Host ("Thu muc portable: {0} ({1:N1} MB)" -f $distDir, ($totalBytes / 1MB))
