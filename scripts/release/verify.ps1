# Use only in a disposable Windows test account. Never replace a user's installation.
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$dir = Join-Path $env:LOCALAPPDATA 'Programs\OpenPlayer'
$arp = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\org.openplayer.desktop'
if ((Test-Path $dir) -or (Test-Path $arp)) { throw 'Use a fresh Windows test account.' }
$setup = (Resolve-Path 'target\beta\out\OpenPlayer-Beta-2-Setup-x64.exe').Path
$desktopLink = Join-Path ([Environment]::GetFolderPath('DesktopDirectory')) 'OpenPlayer.lnk'
$startLink = Join-Path ([Environment]::GetFolderPath('Programs')) 'OpenPlayer.lnk'
function Invoke-Setup([string]$program, [string]$options) {
    $p = Start-Process -FilePath $program -ArgumentList $options -Wait -PassThru
    if ($p.ExitCode) { throw "Installer exit code $($p.ExitCode)" }
}
function Test-Payload {
    if (!(Test-Path $arp)) { throw 'Missing Installed Apps registration' }
    $files = @(Get-ChildItem 'target\beta\app' -File)
    if (@(Get-ChildItem "$dir\app" -Force).Count -ne ($files.Count + 1)) { throw 'Unexpected files' }
    foreach ($item in $files) {
        $installed = Join-Path "$dir\app" $item.Name
        if ((Get-FileHash $installed).Hash -ne (Get-FileHash $item.FullName).Hash) {
            throw "Installed file differs from staging: $installed"
        }
    }
    if ($env:OPENPLAYER_SIGN_MODE) {
        foreach ($name in 'openplayer.exe','uninstall.exe',$setup) {
            $file = if ($name -eq $setup) { $setup } else { Join-Path "$dir\app" $name }
            $signature = Get-AuthenticodeSignature -LiteralPath $file
            if ($signature.Status -ne 'Valid' -or !$signature.TimeStamperCertificate) {
                throw "Missing valid signature or timestamp on $name"
            }
        }
    }
}
Get-Content 'target\beta\out\SHA256SUMS.txt' | ForEach-Object {
    if ($_ -notmatch '^([a-f0-9]{64})  ([a-zA-Z0-9_.-]+)$') { throw 'Invalid manifest entry' }
    if ((Get-FileHash "target\beta\out\$($Matches[2])").Hash -ne $Matches[1]) { throw 'Bad checksum' }
}
Invoke-Setup $setup '/S /DESKTOP /OPENWITH'
Test-Payload
$shell = New-Object -ComObject WScript.Shell
foreach ($link in $startLink,$desktopLink) {
    if ($shell.CreateShortcut($link).TargetPath -ne "$dir\app\openplayer.exe") { throw "Broken link $link" }
}
$command = (Get-Item 'HKCU:\Software\Classes\OpenPlayer.Media\shell\open\command').GetValue('')
if ($command -ne ('"{0}\app\openplayer.exe" "%1"' -f $dir)) { throw 'Incorrect file handler' }
Set-Content -LiteralPath "$dir\sample video.mp4" -Value 'must survive'
Invoke-Setup $setup '/S'
Test-Payload
Invoke-Setup "$dir\app\uninstall.exe" '/S'
foreach ($item in $startLink,$desktopLink,$arp,"$dir\app",'HKCU:\Software\Classes\OpenPlayer.Media') {
    if (Test-Path $item) { throw "Unexpected leftover $item" }
}
if ((Get-Content -LiteralPath "$dir\sample video.mp4") -ne 'must survive') { throw 'Lost user file' }
Invoke-Setup $setup '/S'
Test-Payload
Invoke-Setup "$dir\app\uninstall.exe" '/S'
