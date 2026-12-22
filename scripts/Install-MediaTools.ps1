# Windows PowerShell 5.1. Developer builds only. Run after cargo build --release.
# Ordinary builds and player launches never download anything.
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$release = Join-Path (Split-Path -Parent $PSScriptRoot) 'target\release'
function Assert-OpenPlayerHash([string]$Path, [string]$Expected) {
    if ((Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash -ne $Expected) {
        throw "SHA-256 verification failed for $Path. Stopping without launching."
    }
}

# The two pinned media runtimes import the Vulkan loader even with D3D11.
# Never download a loose DLL or replace a user's own runtime.
$installed = Join-Path $env:LOCALAPPDATA 'Programs\OpenPlayer\app'
$loader = Join-Path $release 'vulkan-1.dll'
if (!(Test-Path -LiteralPath $loader) -and !(Test-Path -LiteralPath "$env:SystemRoot\System32\vulkan-1.dll")) {
    $provided = Join-Path $installed 'vulkan-1.dll'
    $loaderHash = '2fb4d7966c3fb0ebe6c2eb6f2b7a6db48375db976744ae707c0457fb3e31c993'
    if ((Test-Path -LiteralPath $provided -PathType Leaf) -and
        (Get-FileHash -LiteralPath $provided).Hash -eq $loaderHash) {
        [IO.File]::Copy($provided, $loader, $false)
        Assert-OpenPlayerHash $loader $loaderHash
    } else {
        Write-Warning 'No x64 Vulkan loader found. Install the supplied Beta 2 package or update the graphics driver from its manufacturer before running this build.'
    }
}

$destination = Join-Path $release 'ffmpeg.exe'
$expected = 'deb13419085b6467d2dc8893313acb50b4dcbad79b1528ae53c9ae9f811d9e51'
if (Test-Path -LiteralPath $destination) {
    Assert-OpenPlayerHash $destination $expected
    return
}
$provided = Join-Path $installed 'ffmpeg.exe'
if ((Test-Path -LiteralPath $provided -PathType Leaf) -and
    (Get-FileHash -LiteralPath $provided).Hash -eq $expected) {
    [IO.File]::Copy($provided, $destination, $false)
    Assert-OpenPlayerHash $destination $expected
    return
}
$stage = Join-Path $release ([Guid]::NewGuid().ToString('N'))
[void][IO.Directory]::CreateDirectory($stage)
try {
    $archive = Join-Path $stage 'ffmpeg.7z'
    $extractor = Join-Path $stage '7zr.exe'
    $binary = Join-Path $stage 'ffmpeg.exe'
    Invoke-WebRequest -UseBasicParsing -OutFile $archive -Uri 'https://github.com/shinchiro/mpv-winbuild-cmake/releases/download/20261210/ffmpeg-x86_64-git-a08586ab6.7z'
    Assert-OpenPlayerHash $archive '88538a10a86184e29afbeae821af0939fef3bcbd4e704c018876a3c2d24a8cee'
    # Windows 11 ships bsdtar. Older builds may lack 7z support.
    $tar = Join-Path $env:SystemRoot 'System32\tar.exe'
    $extracted = $false
    if (Test-Path -LiteralPath $tar -PathType Leaf) {
        try {
            & $tar -xf $archive -C $stage 'ffmpeg.exe' 2>$null
            $extracted = ($LASTEXITCODE -eq 0 -and (Test-Path -LiteralPath $binary -PathType Leaf))
        } catch {
            $extracted = $false
        }
    }
    if (-not $extracted) {
        Write-Host 'Using a temporary verified 7-Zip extractor from GitHub.'
        Invoke-WebRequest -UseBasicParsing -OutFile $extractor -Uri 'https://github.com/ip7z/7zip/releases/download/26.06/7zr.exe'
        Assert-OpenPlayerHash $extractor 'e80db2dad715a6c5adabe292d31ed54e11f4e9b99ca349827b50573b175891bc'
        & $extractor e -y "-o$stage" $archive 'ffmpeg.exe'
        if ($LASTEXITCODE -ne 0) { throw "7-Zip failed with exit code $LASTEXITCODE." }
    }
    Assert-OpenPlayerHash $binary $expected
    [IO.File]::Move($binary, $destination)
} finally {
    Remove-Item -LiteralPath $stage -Recurse -Force
}
