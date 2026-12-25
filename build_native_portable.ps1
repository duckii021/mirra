# Build the pure-Rust standalone Windows x64 portable package (zero Python/Qt).
param([switch]$CreateZip)

$ErrorActionPreference = "Stop"
$root = [IO.Path]::GetFullPath((Split-Path -Parent $MyInvocation.MyCommand.Path))
$manifest = Join-Path $root "native\Cargo.toml"
$version = (Select-String -LiteralPath $manifest -Pattern '^version = "([^"]+)"$').Matches[0].Groups[1].Value

$cargo = Get-Command cargo.exe -ErrorAction SilentlyContinue
if (-not $cargo) {
    $cargo = Get-Command "$env:USERPROFILE\.cargo\bin\cargo.exe"
}

$distRoot = Join-Path $root "dist-native"
$stageRoot = Join-Path $distRoot "_stage_portable"
$stagedPortable = Join-Path $stageRoot "Mirra_Native_Portable"
$distDir = Join-Path $distRoot "Mirra_Native_Portable"

foreach ($target in @($stageRoot, $stagedPortable, $distDir)) {
    $resolved = [IO.Path]::GetFullPath($target)
    if (-not $resolved.StartsWith($root + [IO.Path]::DirectorySeparatorChar, [StringComparison]::OrdinalIgnoreCase)) {
        throw "Unsafe build path: $resolved"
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

$expectedDllHash = "18987559ca8c666e379bba11cb769c2ef37d1eea29bf5dbf2b48808598a9de0b"
$dllCandidates = @(
    $env:MIRRA_MEDIAPIPE_DLL,
    (Join-Path $root "third_party\mediapipe\libmediapipe.dll"),
    (Join-Path $distRoot "MirraCore\libmediapipe.dll")
) | Where-Object { $_ }
$dll = $dllCandidates | Where-Object { Test-Path -LiteralPath $_ -PathType Leaf } | Select-Object -First 1
if (-not $dll) {
    & (Join-Path $root "scripts\fetch_mediapipe.ps1")
    $dll = Join-Path $root "third_party\mediapipe\libmediapipe.dll"
}
if ((Get-FileHash -LiteralPath $dll -Algorithm SHA256).Hash.ToLowerInvariant() -ne $expectedDllHash) {
    throw "Expected pinned MediaPipe 1.3.0 Windows x64 DLL (got mismatch at $dll)"
}

Write-Host "[1/3] Build mirra-core & mirra-app (release, locked)..."
& $cargo.Source build --release --locked --manifest-path $manifest --bin mirra-core --bin mirra-app
if ($LASTEXITCODE -ne 0) { throw "Rust build failed" }

if (Test-Path -LiteralPath $stageRoot) {
    Remove-Item -LiteralPath $stageRoot -Recurse -Force
}

try {
    Write-Host "[2/3] Tao staging Mirra_Native_Portable..."
    New-Item -ItemType Directory -Force -Path $stagedPortable | Out-Null

    $releaseDir = Join-Path $root "native\target\release"
    Copy-Item -LiteralPath (Join-Path $releaseDir "mirra-app.exe") -Destination (Join-Path $stagedPortable "Mirra.exe") -Force

    $coreDir = Join-Path $stagedPortable "MirraCore"
    $modelsDir = Join-Path $coreDir "models"
    New-Item -ItemType Directory -Force -Path $modelsDir | Out-Null
    Copy-Item -LiteralPath (Join-Path $releaseDir "mirra-core.exe"), $dll -Destination $coreDir -Force

    foreach ($modelName in @(
        "face_landmarker.task",
        "hand_landmarker.task",
        "pose_landmarker_lite.task",
        "selfie_segmenter_landscape.tflite"
    )) {
        $srcModel = Join-Path $root "models\$modelName"
        if (-not (Test-Path -LiteralPath $srcModel -PathType Leaf)) { throw "Thieu model: $srcModel" }
        Copy-Item -LiteralPath $srcModel -Destination (Join-Path $modelsDir $modelName) -Force
    }

    $artSrc = Join-Path $root "assets\reaction"
    $artDst = Join-Path $stagedPortable "assets\reaction"
    New-Item -ItemType Directory -Force -Path $artDst | Out-Null
    Get-ChildItem -LiteralPath $artSrc -File |
        Where-Object { $_.Extension -in ".gif", ".png", ".jpg", ".jpeg" } |
        Copy-Item -Destination $artDst -Force

    $driverSrc = Join-Path $root "driver"
    $driverDst = Join-Path $stagedPortable "driver"
    New-Item -ItemType Directory -Force -Path $driverDst | Out-Null
    foreach ($drvFile in @("UnityCaptureFilter64.dll", "install_driver.bat", "uninstall_driver.bat")) {
        $src = Join-Path $driverSrc $drvFile
        if (-not (Test-Path -LiteralPath $src -PathType Leaf)) { throw "Thieu driver file: $src" }
        Copy-Item -LiteralPath $src -Destination (Join-Path $driverDst $drvFile) -Force
    }

    Copy-Item -LiteralPath (Join-Path $root "LICENSE") -Destination (Join-Path $stagedPortable "LICENSE") -Force
    $mpLicenseSrc = Join-Path $root "third_party\mediapipe"
    $mpLicenseDst = Join-Path $stagedPortable "licenses\mediapipe"
    New-Item -ItemType Directory -Force -Path $mpLicenseDst | Out-Null
    Copy-Item -LiteralPath (Join-Path $mpLicenseSrc "LICENSE"), (Join-Path $mpLicenseSrc "NOTICE") -Destination $mpLicenseDst -Force

    $readmeText = @"
MIRRA NATIVE PORTABLE v$version - HUONG DAN NHANH
=================================================

Ban dong goi thuan Rust (UI OpenGL/Glow voi fallback DX12, xu ly video wgpu/DirectX 12, khong can Python/Qt).

1. CAI DRIVER CAMERA AO (chi lam 1 lan khi dung tren may moi):
   - Chay "driver\install_driver.bat" bang quyen Administrator (hoac bam "Cai Driver" trong app).
   - Khong di chuyen hoac xoa thu muc sau khi cai driver neu chua chay "driver\uninstall_driver.bat".

2. CHAY UNG DUNG:
   - Nhap dup "Mirra.exe" de mo giao dien Mirra (Studio Console).
   - Chon che do o thanh ben trai: Reaction, Fog Mirror, Christmas Tree hoac Snowman.
   - Bam Preview de xem truoc hoac Camera Ao -> chon "Unity Video Capture" trong Zoom / Meet / Discord.
   - Trong Christmas Tree & Snowman: bam D xem HUD/FPS, bam L (hoac Khoa (L)) de khoa trang thai, bam T de bat/tat den hoac lam tan.
   - Trong Fog Mirror: keo chuot trai de viet, keo chuot phai de lau, bam Z hoac nut Hoan tac, hoac Luu PNG.

3. TUY BIEN MEME (Reaction):
   - Thay anh/GIF cung ten vao "assets\reaction" (.png, .jpg, .jpeg, .gif) roi bam "Lam moi anh".
"@
    Set-Content -Path (Join-Path $stagedPortable "HUONG_DAN.txt") -Value $readmeText -Encoding UTF8

    Copy-PortableTree -Source $stagedPortable -Destination $distDir

    $totalBytes = (Get-ChildItem -LiteralPath $distDir -Recurse -File -Force | Measure-Object -Property Length -Sum).Sum
    Write-Host ("Thu muc portable thuan Rust: {0} ({1:N1} MB)" -f $distDir, ($totalBytes / 1MB))

    if ($CreateZip) {
        Write-Host "[3/3] Nen file zip Mirra_Native_Portable..."
        $zipName = "Mirra_Native_Portable-$version-windows-x64.zip"
        $zipPath = Join-Path $distRoot $zipName
        if (Test-Path -LiteralPath $zipPath) { Remove-Item -LiteralPath $zipPath -Force }
        Compress-Archive -Path $stagedPortable -DestinationPath $zipPath -CompressionLevel Optimal
        $hash = (Get-FileHash -LiteralPath $zipPath -Algorithm SHA256).Hash.ToLowerInvariant()
        "$hash  $zipName" | Set-Content -LiteralPath "$zipPath.sha256" -Encoding ascii
        $zipMb = (Get-Item -LiteralPath $zipPath).Length / 1MB
        Write-Host ("Da tao zip: {0} ({1:N2} MB) SHA256={2}" -f $zipPath, $zipMb, $hash)
    } else {
        Write-Host "[3/3] Hoan tat build thu muc portable thuan Rust (khong nen zip)."
    }
} finally {
    if (Test-Path -LiteralPath $stageRoot) {
        Remove-Item -LiteralPath $stageRoot -Recurse -Force -ErrorAction SilentlyContinue
    }
}
