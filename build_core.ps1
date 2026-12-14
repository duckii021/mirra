# Build the standalone Windows x64 worker alongside the existing Qt package.
$ErrorActionPreference = 'Stop'
$cargo = Get-Command cargo.exe -ErrorAction SilentlyContinue
if (-not $cargo) {
    $cargo = Get-Command "$env:USERPROFILE\.cargo\bin\cargo.exe"
}
$manifest = Join-Path $PSScriptRoot 'native\Cargo.toml'
& $cargo.Source build --release --locked --manifest-path $manifest
if ($LASTEXITCODE -ne 0) { throw 'Rust build failed' }

$dest = Join-Path $PSScriptRoot 'dist-native\MirraCore'
$models = Join-Path $dest 'models'
$dll = Join-Path $PSScriptRoot '.venv\Lib\site-packages\mediapipe\tasks\c\libmediapipe.dll'
if ((Get-FileHash -LiteralPath $dll).Hash -ne '18987559ca8c666e379bba11cb769c2ef37d1eea29bf5dbf2b48808598a9de0b') {
    throw 'Expected mediapipe 1.3.0 for Windows x64 in .venv'
}
New-Item -ItemType Directory -Force -Path $models | Out-Null
Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'native\target\release\mirra-core.exe'), $dll -Destination $dest -Force
foreach ($resource in @(
    'models\face_landmarker.task',
    'models\pose_landmarker_lite.task',
    'models\hand_landmarker.task',
    'assets\christmas_tree\mediapipe\models\selfie_segmenter_landscape.tflite'
)) {
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot $resource) -Destination $models -Force
}
Write-Output "Mirra Core: $dest\mirra-core.exe"
