# Windows PowerShell 5.1. Run explicitly from Start-OpenPlayer.cmd.
# Ordinary builds and player launches never download anything.
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$release = Join-Path (Split-Path -Parent $PSScriptRoot) 'target\release'
$player = Join-Path $release 'openplayer.exe'
if (-not (Test-Path -LiteralPath $player -PathType Leaf)) {
    throw 'Build the OpenPlayer release executable first. See README.md.'
}

# Pin the same x64 build as the Stage 3 playback tests. Verify both downloads
# and the extracted DLL before using any downloaded code.
$runtime = Join-Path $env:LOCALAPPDATA 'OpenPlayer\runtime\afd386480c'
$library = Join-Path $runtime 'libmpv-2.dll'
$dllHash = '0cdea144d82472c0fa7b74e6184d30cbea123d2bcad9f4f8dec9bded4fccb62a'

function Assert-OpenPlayerHash([string]$Path, [string]$Expected) {
    if ((Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash -ne $Expected) {
        throw "SHA-256 verification failed for $Path. Stopping without launching."
    }
}

function Install-OpenPlayerRuntime {
    if (Test-Path -LiteralPath $library -PathType Leaf) {
        Assert-OpenPlayerHash $library $dllHash
        return
    }

    # Keep the developer cache independent of future repair or uninstall.
    $installed = Join-Path $env:LOCALAPPDATA 'Programs\OpenPlayer\app\libmpv-2.dll'
    if ((Test-Path -LiteralPath $installed -PathType Leaf) -and
        (Get-FileHash -LiteralPath $installed).Hash -eq $dllHash) {
        [void][IO.Directory]::CreateDirectory($runtime)
        [IO.File]::Copy($installed, $library, $false)
        Assert-OpenPlayerHash $library $dllHash
        return
    }

    Write-Host 'Downloading the pinned x64 libmpv runtime from GitHub...'
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
    $stage = Join-Path $runtime ([Guid]::NewGuid().ToString('N'))
    [void][IO.Directory]::CreateDirectory($stage)
    try {
        $archive = Join-Path $stage 'mpv.7z'
        $extractor = Join-Path $stage '7zr.exe'
        $dll = Join-Path $stage 'libmpv-2.dll'
        Invoke-WebRequest -UseBasicParsing -OutFile $archive -Uri 'https://github.com/shinchiro/mpv-winbuild-cmake/releases/download/20261210/mpv-dev-x86_64-20261210-git-afd386480c.7z'
        Assert-OpenPlayerHash $archive '9f7cb0c52e4e1297aa5ab2e33fe59273b81646a8d93b9361042d8d4c875d3af5'
        # Windows 11 ships bsdtar. Older builds may lack 7z support.
        $tar = Join-Path $env:SystemRoot 'System32\tar.exe'
        $extracted = $false
        if (Test-Path -LiteralPath $tar -PathType Leaf) {
            try {
                & $tar -xf $archive -C $stage 'libmpv-2.dll' 2>$null
                $extracted = ($LASTEXITCODE -eq 0 -and (Test-Path -LiteralPath $dll -PathType Leaf))
            } catch {
                $extracted = $false
            }
        }
        if (-not $extracted) {
            Write-Host 'Using a temporary verified 7-Zip extractor from GitHub.'
            Invoke-WebRequest -UseBasicParsing -OutFile $extractor -Uri 'https://github.com/ip7z/7zip/releases/download/26.06/7zr.exe'
            Assert-OpenPlayerHash $extractor 'e80db2dad715a6c5adabe292d31ed54e11f4e9b99ca349827b50573b175891bc'
            & $extractor e -y "-o$stage" $archive 'libmpv-2.dll'
            if ($LASTEXITCODE -ne 0) { throw "7-Zip failed with exit code $LASTEXITCODE." }
        }
        Assert-OpenPlayerHash $dll $dllHash
        [IO.File]::Move($dll, $library)
    } finally {
        Remove-Item -LiteralPath $stage -Recurse -Force
    }
}

# Only reuse a path the user explicitly configured or placed next to the
# player. Never load an arbitrary DLL found by scanning Downloads or PATH.
$saved = [Environment]::GetEnvironmentVariable('OPENPLAYER_MPV_DLL', 'User')
$candidates = @(
    $env:OPENPLAYER_MPV_DLL
    $saved
    (Join-Path $release 'mpv-2.dll')
    (Join-Path $release 'libmpv-2.dll')
)
$selected = $null
foreach ($candidate in $candidates) {
    if ($candidate -and [IO.Path]::IsPathRooted($candidate) -and
        (Test-Path -LiteralPath $candidate -PathType Leaf)) {
        $selected = $candidate
        break
    }
}
if (-not $selected -or $selected -eq $library) {
    Install-OpenPlayerRuntime
    $selected = $library
    if ($saved -ne $library) {
        [Environment]::SetEnvironmentVariable('OPENPLAYER_MPV_DLL', $library, 'User')
        Write-Host 'Saved OPENPLAYER_MPV_DLL for your Windows account.'
    }
}
$env:OPENPLAYER_MPV_DLL = $selected
Write-Host "Starting OpenPlayer with $selected"
Start-Process -FilePath $player -WorkingDirectory $release
