# Build the standalone Windows x64 pure-Rust camera worker (MirraCore).
param([switch]$CreateZip)
$ErrorActionPreference = 'Stop'
$expectedDllHash = '18987559ca8c666e379bba11cb769c2ef37d1eea29bf5dbf2b48808598a9de0b'
$cargo = Get-Command cargo.exe -ErrorAction SilentlyContinue
if (-not $cargo) {
    $cargo = Get-Command "$env:USERPROFILE\.cargo\bin\cargo.exe"
}
$manifest = Join-Path $PSScriptRoot 'native\Cargo.toml'
& $cargo.Source build --release --locked --manifest-path $manifest
if ($LASTEXITCODE -ne 0) { throw 'Rust build failed' }

$dest = Join-Path $PSScriptRoot 'dist-native\MirraCore'
$models = Join-Path $dest 'models'
$candidates = @(
    $env:MIRRA_MEDIAPIPE_DLL,
    (Join-Path $PSScriptRoot 'third_party\mediapipe\libmediapipe.dll'),
    (Join-Path $dest 'libmediapipe.dll')
) | Where-Object { $_ }
$dll = $candidates | Where-Object { Test-Path -LiteralPath $_ -PathType Leaf } | Select-Object -First 1
if (-not $dll) {
    & (Join-Path $PSScriptRoot 'scripts\fetch_mediapipe.ps1')
    $dll = Join-Path $PSScriptRoot 'third_party\mediapipe\libmediapipe.dll'
}
if ((Get-FileHash -LiteralPath $dll -Algorithm SHA256).Hash.ToLowerInvariant() -ne $expectedDllHash) {
    throw "Expected pinned MediaPipe 1.3.0 Windows x64 DLL (got mismatch at $dll)"
}
New-Item -ItemType Directory -Force -Path $models | Out-Null
Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'native\target\release\mirra-core.exe') -Destination $dest -Force
if ([IO.Path]::GetFullPath($dll) -ne [IO.Path]::GetFullPath((Join-Path $dest 'libmediapipe.dll'))) {
    Copy-Item -LiteralPath $dll -Destination $dest -Force
}
foreach ($resource in @(
    'models\face_landmarker.task',
    'models\pose_landmarker_lite.task',
    'models\hand_landmarker.task',
    'models\selfie_segmenter_landscape.tflite'
)) {
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot $resource) -Destination $models -Force
}
$art = Join-Path $dest 'assets\reaction'
New-Item -ItemType Directory -Force -Path $art | Out-Null
$images = Get-ChildItem -LiteralPath (Join-Path $PSScriptRoot 'assets\reaction') -File |
    Where-Object { $_.Extension -in '.gif', '.png', '.jpg', '.jpeg' }
$images | Copy-Item -Destination $art -Force
Write-Output "Mirra Core: $dest\mirra-core.exe"

if ($CreateZip) {
    $version = (Select-String -LiteralPath $manifest -Pattern '^version = "([^"]+)"$').Matches[0].Groups[1].Value
    $zip = Join-Path $PSScriptRoot "dist-native\MirraCore-$version-windows-x64.zip"
    $mp = Join-Path $PSScriptRoot 'third_party\mediapipe'
    # Explicit entries keep local configs, captures and old build files out of the package.
    $files = [ordered]@{
        'mirra-core.exe' = (Join-Path $dest 'mirra-core.exe')
        'libmediapipe.dll' = (Join-Path $dest 'libmediapipe.dll')
        'README.md' = (Join-Path $PSScriptRoot 'native\README.md')
        'LICENSE' = (Join-Path $PSScriptRoot 'LICENSE')
        'licenses/mediapipe/LICENSE' = (Join-Path $mp 'LICENSE')
        'licenses/mediapipe/NOTICE' = (Join-Path $mp 'NOTICE')
    }
    foreach ($name in @('face_landmarker.task','hand_landmarker.task','pose_landmarker_lite.task','selfie_segmenter_landscape.tflite')) {
        $files["models/$name"] = Join-Path $models $name
    }
    foreach ($item in $images) {
        $files["assets/reaction/$($item.Name)"] = Join-Path $art $item.Name
    }
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    if (Test-Path -LiteralPath $zip) { throw "Archive already exists: $zip" }
    $archive = [IO.Compression.ZipFile]::Open($zip, 'Create')
    try {
        foreach ($entry in $files.GetEnumerator()) {
            [IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive, $entry.Value, "MirraCore/$($entry.Key)") | Out-Null
        }
    } finally {
        $archive.Dispose()
    }
    $hash = (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash.ToLowerInvariant()
    "$hash  $([IO.Path]::GetFileName($zip))" | Set-Content -LiteralPath "$zip.sha256" -Encoding ascii
    Write-Output "$zip $hash"
}
