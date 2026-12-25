# Fetch pinned MediaPipe 1.3.0 Windows x64 C library (libmediapipe.dll) without Python.
$ErrorActionPreference = "Stop"

$expectedHash = "18987559ca8c666e379bba11cb769c2ef37d1eea29bf5dbf2b48808598a9de0b"
$root = [IO.Path]::GetFullPath((Join-Path (Split-Path -Parent $MyInvocation.MyCommand.Path) ".."))
$destDir = Join-Path $root "third_party\mediapipe"
$destDll = Join-Path $destDir "libmediapipe.dll"

New-Item -ItemType Directory -Force -Path $destDir | Out-Null

if (Test-Path -LiteralPath $destDll -PathType Leaf) {
    $currentHash = (Get-FileHash -LiteralPath $destDll -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($currentHash -eq $expectedHash) {
        Write-Host "MediaPipe DLL da san sang va khop SHA-256: $destDll"
        exit 0
    }
    Write-Warning "libmediapipe.dll hien tai khong khop SHA-256 ($currentHash); se tai lai ban 1.3.0."
}

if ($env:MIRRA_MEDIAPIPE_DLL -and (Test-Path -LiteralPath $env:MIRRA_MEDIAPIPE_DLL -PathType Leaf)) {
    $overrideHash = (Get-FileHash -LiteralPath $env:MIRRA_MEDIAPIPE_DLL -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($overrideHash -eq $expectedHash) {
        Copy-Item -LiteralPath $env:MIRRA_MEDIAPIPE_DLL -Destination $destDll -Force
        Write-Host "Da sao chep libmediapipe.dll tu MIRRA_MEDIAPIPE_DLL: $destDll"
        exit 0
    }
    throw "MIRRA_MEDIAPIPE_DLL khong khop SHA-256 pinned ($overrideHash)."
}

Write-Host "Dang tim wheel MediaPipe 1.3.0 (win_amd64) tren PyPI..."
$meta = Invoke-RestMethod -Uri "https://pypi.org/pypi/mediapipe/1.3.0/json" -UseBasicParsing
$wheel = $meta.urls | Where-Object { $_.packagetype -eq "bdist_wheel" -and $_.filename -like "*win_amd64.whl" } | Select-Object -First 1
if (-not $wheel) {
    throw "Khong tim thay wheel MediaPipe 1.3.0 win_amd64 tren PyPI."
}

$tmpWheel = Join-Path ([IO.Path]::GetTempPath()) ("mirra-" + [Guid]::NewGuid().ToString("N") + ".whl")
try {
    Write-Host "Dang tai $($wheel.filename)..."
    Invoke-WebRequest -Uri $wheel.url -OutFile $tmpWheel -UseBasicParsing

    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $zip = [IO.Compression.ZipFile]::OpenRead($tmpWheel)
    try {
        $dllEntry = $zip.Entries | Where-Object { $_.FullName -eq "mediapipe/tasks/c/libmediapipe.dll" } | Select-Object -First 1
        if (-not $dllEntry) {
            throw "Khong tim thay mediapipe/tasks/c/libmediapipe.dll trong wheel."
        }
        [IO.Compression.ZipFileExtensions]::ExtractToFile($dllEntry, $destDll, $true)

        foreach ($name in @("LICENSE", "NOTICE")) {
            $target = Join-Path $destDir $name
            if (-not (Test-Path -LiteralPath $target -PathType Leaf)) {
                $licEntry = $zip.Entries | Where-Object { $_.FullName -eq "mediapipe-1.3.0.dist-info/licenses/$name" } | Select-Object -First 1
                if ($licEntry) {
                    [IO.Compression.ZipFileExtensions]::ExtractToFile($licEntry, $target, $true)
                }
            }
        }
    } finally {
        $zip.Dispose()
    }

    $downloadedHash = (Get-FileHash -LiteralPath $destDll -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($downloadedHash -ne $expectedHash) {
        Remove-Item -LiteralPath $destDll -Force -ErrorAction SilentlyContinue
        throw "SHA-256 khong khop sau khi tai: $downloadedHash"
    }
    Write-Host "Da tai va xac minh libmediapipe.dll: $destDll"
} finally {
    if (Test-Path -LiteralPath $tmpWheel) {
        Remove-Item -LiteralPath $tmpWheel -Force -ErrorAction SilentlyContinue
    }
}
