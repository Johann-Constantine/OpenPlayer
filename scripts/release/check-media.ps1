# Packaged x64 runtime tests. Only generated media, no user files or external clients.
param([Parameter(Mandatory)][string]$Target)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$tools = (Resolve-Path 'target\beta\app').Path
$env:OPENPLAYER_MPV_DLL = "$tools\libmpv-2.dll"
$env:OPENPLAYER_TEST_FFMPEG = "$tools\ffmpeg.exe"
$env:OPENPLAYER_TEST_MEDIA = "$tools\..\test-$([Guid]::NewGuid()).mp4"
$env:OPENPLAYER_ROOM_FIXTURE = $env:OPENPLAYER_TEST_MEDIA
& $env:OPENPLAYER_TEST_FFMPEG -v error -nostdin -n -f lavfi -i testsrc2=size=320x180:rate=24 -f lavfi -i sine=frequency=440:sample_rate=48000 -t 8 -c:v libx264 -pix_fmt yuv420p -c:a aac $env:OPENPLAYER_TEST_MEDIA
foreach ($test in 'local_playback_lifecycle','native_audio_studio','ffmpeg_transcript_export_meter') {
    cargo test --locked --target $Target -p openplayer-playback $test -- --ignored --test-threads=1
}
cargo test --locked --target $Target -p openplayer --features distribution watch_local_players
$env:OPENPLAYER_ROOM_STREAM = '1'
cargo test --locked --target $Target -p openplayer --features distribution watch_local_players
python scripts/release/check-stdio.py "$tools\openplayer.exe"
