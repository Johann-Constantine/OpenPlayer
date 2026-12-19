# Invoked for OpenPlayer, the NSIS uninstaller and the final installer only.
param([Parameter(Mandatory, Position=0)][string]$File)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$path = (Resolve-Path -LiteralPath $File).Path
$tool = Get-ChildItem -Path "${env:ProgramFiles(x86)}\Windows Kits\10\bin\10.*\x64\signtool.exe" |
    Sort-Object { [version]$_.Directory.Parent.Name } -Descending |
    Select-Object -First 1 -ExpandProperty FullName
if (!$tool) { throw 'Install Windows SDK x64 signing tools.' }
$flags = @('sign', '/fd', 'SHA256')
switch ($env:OPENPLAYER_SIGN_MODE) {
    'store' {
        $thumb = $env:OPENPLAYER_CERT_SHA1
        if ($thumb -notmatch '^[A-Fa-f0-9]{40}$') { throw 'Expected the certificate thumbprint.' }
        $flags += @('/sha1', $thumb, '/tr', 'http://timestamp.digicert.com')
    }
    'artifact' {
        $client = (Resolve-Path -LiteralPath $env:OPENPLAYER_SIGN_DLIB).Path
        $metadata = (Resolve-Path -LiteralPath $env:OPENPLAYER_SIGN_METADATA).Path
        if ((Get-AuthenticodeSignature -LiteralPath $client).Status -ne 'Valid') {
            throw 'Invalid Microsoft signing client signature.'
        }
        $flags += @('/dlib', $client, '/dmdf', $metadata, '/tr', 'http://timestamp.acs.microsoft.com')
    }
    default { throw 'Missing or unsupported signing mode.' }
}
& $tool @flags /td SHA256 $path
if ($LASTEXITCODE) { throw 'Signature or timestamp failed.' }
& $tool verify /pa /all /tw $path
if ($LASTEXITCODE) { throw 'Authenticode verification failed.' }
$signature = Get-AuthenticodeSignature -LiteralPath $path
if (!$signature.TimeStamperCertificate -or $signature.Status -ne 'Valid' -or
    $signature.SignerCertificate.Subject -eq $signature.SignerCertificate.Issuer) {
    throw 'Expected a trusted, timestamped publisher signature.'
}
