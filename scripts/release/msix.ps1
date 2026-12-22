# Run after package.py with the approved publisher signing environment.
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path "$PSScriptRoot\..\..").Path
$work = "$root\target\beta"
$out = "$work\out"
$app = "$work\app"
$meta = Get-Content -LiteralPath "$out\MANIFEST.json" -Raw | ConvertFrom-Json
$cert = Get-AuthenticodeSignature -LiteralPath "$app\openplayer.exe"
if (!$env:OPENPLAYER_SIGN_MODE -or $meta.signing -ne $env:OPENPLAYER_SIGN_MODE -or
    $cert.Status -ne 'Valid' -or !$cert.TimeStamperCertificate -or
    $cert.SignerCertificate.Subject -eq $cert.SignerCertificate.Issuer) {
    throw 'Sign the executable with the trusted publisher before packaging.'
}
if ($meta.version -ne '0.2.0-beta.2+2') { throw 'Update the MSIX version for this release.' }
$make = Get-ChildItem -Path "${env:ProgramFiles(x86)}\Windows Kits\10\bin\10.*\x64\makeappx.exe" |
    Sort-Object { [version]$_.Directory.Parent.Name } -Descending |
    Select-Object -First 1 -ExpandProperty FullName
if (!$make) { throw 'Install Windows SDK x64 packaging tools.' }
$stage = Join-Path $work ("msix-" + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path "$stage\Assets" | Out-Null
foreach ($entry in $meta.payload.PSObject.Properties) {
    $name = $entry.Name
    if ($name -notmatch '^[A-Za-z0-9_-]+\.(dll|exe|md|txt)$' -or
        (Get-FileHash -LiteralPath "$app\$name").Hash -ne $entry.Value.sha256) {
        throw "Invalid file in payload $name"
    }
    Copy-Item -LiteralPath "$app\$name" -Destination $stage
}
[xml]$manifest = Get-Content -LiteralPath "$PSScriptRoot\AppxManifest.xml" -Raw
$manifest.Package.Identity.SetAttribute('Publisher', $cert.SignerCertificate.Subject)
$manifest.Save("$stage\AppxManifest.xml")
Add-Type -AssemblyName System.Drawing
$icon = [Drawing.Icon]::new("$root\apps\desktop\icons\icon.ico",256,256)
$bitmap = $icon.ToBitmap()
try {
    foreach ($pair in @{Small=44;Medium=150;StoreLogo=50}.GetEnumerator()) {
        $size = [int]$pair.Value
        $image = [Drawing.Bitmap]::new($bitmap, $size, $size)
        try { $image.Save("$stage\Assets\$($pair.Key).png", [Drawing.Imaging.ImageFormat]::Png) }
        finally { $image.Dispose() }
    }
} finally { $bitmap.Dispose(); $icon.Dispose() }
$file = 'OpenPlayer-Beta-2-x64.msix'
if (Test-Path "$out\$file") { throw 'Use clean output for MSIX.' }
& $make pack /d $stage /p "$work\$file" /o
if ($LASTEXITCODE) { throw 'MakeAppx pack failed.' }
& "$PSScriptRoot\sign.ps1" "$work\$file"
Move-Item -LiteralPath "$work\$file" -Destination $out
$hash = (Get-FileHash "$out\$file").Hash.ToLowerInvariant()
Add-Content -LiteralPath "$out\SHA256SUMS.txt" -Value "$hash  $file" -Encoding ascii
