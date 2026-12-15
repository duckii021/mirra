param(
    [switch]$CreateZip,
    [switch]$WithCore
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
& $venvPy -c "import PySide6; assert PySide6.__version__ == '6.12.1'"
if ($LASTEXITCODE -ne 0) { throw "Can cai lai requirements-dev.txt (bao gom PySide6-Essentials)" }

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
    & $venvPy (Join-Path $root "tools\build_fog_shaders.py")
    if ($LASTEXITCODE -ne 0) { throw "Bien dich shader Fog Mirror that bai" }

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

    if ($WithCore) {
        & (Join-Path $root 'build_core.ps1')
        $core = Join-Path $root 'dist-native\MirraCore'
        $targetCore = Join-Path $stagedPortable 'MirraCore'
        New-Item -ItemType Directory -Force -Path (Join-Path $targetCore 'models') | Out-Null
        foreach ($name in @('mirra-core.exe','libmediapipe.dll','models\hand_landmarker.task',
                            'models\pose_landmarker_lite.task','models\face_landmarker.task',
                            'models\selfie_segmenter_landscape.tflite')) {
            Copy-Item -LiteralPath (Join-Path $core $name) -Destination (Join-Path $targetCore $name)
        }
    }
    Copy-Item -LiteralPath (Join-Path $root "LICENSE") -Destination $stagedPortable -Force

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
   - Nhap dup "Mirra.exe" de mo giao dien Qt Quick.
   - Chon che do o thanh ben trai: Reaction, Fog Mirror, Christmas Tree hoac Snowman.
   - Christmas Tree va Snowman chay truc tiep tren Mirra Rust Core (DirectX 12).
   - Reaction va Fog Mirror mac dinh bat "Dung Rust Core" neu co MirraCore (co the tat de dung engine Python cu khi thieu DX12).
   - Trong Christmas Tree va Snowman: chum 5 dau ngon tay de gap, xoe tay de tha.
     * Bam D de xem HUD/FPS, bam L (hoac nut Khoa (L) tren Qt) de khoa/mo khoa trang thai cay hoac nguoi tuyet.
     * Bam T (hoac nut Bat/Tat den (T) / Lam tan (T) tren Qt) de bat/tat den phong hoac lam tan nguoi tuyet.
     * Giu cua so hieu ung mo khi phat camera ao.
   - Trong Reaction:
     * Buoc 1: Hieu chinh khuon mat (nhin thang webcam 7 giay, giu mat binh thuong).
     * Buoc 2: Preview (thu truoc tren man hinh).
     * Buoc 3: Bat Camera Ao (chay that -> chon "Unity Video Capture" trong Zoom / Google Meet / Discord).
   - Trong Fog Mirror: chon do phan giai truoc khi chay Preview / Camera Ao.
     * Duoi rieng ngon tro (hoac giu chuot trai) de viet chu, nam tay de nghi. Mo ca hai ban tay (hoac giu chuot phai) de lau suong.
     * Bat dau voi camera ro. Mo mot ban tay de phu suong toan man hinh, khong can micro.
     * Chinh thong so truc tiep, giu nut tao suong, xoa/phu lai va bam Luu PNG trong app.
     * Bam Z de hoan tac net viet gan nhat.
     * Cau hinh luu vao fog_mirror_config.json; khong luu net ve hoac ghi am.

3. TUY BIEN MEME (Che do Reaction):
   - Thay anh/GIF cung ten vao thu muc "assets\reaction" (ho tro .png, .jpg, .jpeg, .gif).
   - Bam "Lam moi anh" trong app sau khi thay file.

Qt/PySide6 va shiboken6 la thanh phan ben thu ba, co giay phep rieng:
https://doc.qt.io/qtforpython-6/licenses.html
https://code.qt.io/pyside/pyside-setup.git/
"@
    Set-Content -Path (Join-Path $stagedPortable "HUONG_DAN.txt") -Value $readmeText -Encoding UTF8

    Write-Host "Cap nhat ban portable (giu nguyen file khong doi, bao gom DLL driver dang dung)..."
    Copy-PortableTree -Source $stagedPortable -Destination $distDir
    # Drop obsolete bundled dependencies (for example Tk); keep personal files outside _internal.
    $installedInternal = Join-Path $distDir "_internal"
    if (Test-Path -LiteralPath $installedInternal) {
        foreach ($installedFile in Get-ChildItem -LiteralPath $installedInternal -Recurse -File -Force) {
            $relativeFile = $installedFile.FullName.Substring($distDir.Length + 1)
            $stagedFile = Join-Path $stagedPortable $relativeFile
            if (-not (Test-Path -LiteralPath $stagedFile -PathType Leaf)) {
                Remove-Item -LiteralPath $installedFile.FullName -Force
            }
        }
        foreach ($installedFolder in Get-ChildItem -LiteralPath $installedInternal -Recurse -Directory -Force | Sort-Object { $_.FullName.Length } -Descending) {
            if (-not (Get-ChildItem -LiteralPath $installedFolder.FullName -Force | Select-Object -First 1)) {
                Remove-Item -LiteralPath $installedFolder.FullName -Force
            }
        }
    }
    # These generated release documents and removed WebEngine assets are no longer part of the portable package.
    foreach ($obsoleteDoc in @("CHANGELOG.md", "VERSION.txt")) {
        $obsoletePath = Join-Path $distDir $obsoleteDoc
        if (Test-Path -LiteralPath $obsoletePath -PathType Leaf) {
            Remove-Item -LiteralPath $obsoletePath -Force
        }
    }
    foreach ($obsoleteAssetDir in @("assets\shared", "assets\christmas_tree", "assets\snowman")) {
        $obsoleteAssetPath = Join-Path $distDir $obsoleteAssetDir
        if (Test-Path -LiteralPath $obsoleteAssetPath -PathType Container) {
            Remove-Item -LiteralPath $obsoleteAssetPath -Recurse -Force
        }
    }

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
