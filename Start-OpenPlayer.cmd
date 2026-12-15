@echo off
setlocal
"%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -NonInteractive -ExecutionPolicy RemoteSigned -File "%~dp0scripts\Start-OpenPlayer.ps1"
if errorlevel 1 (
    echo OpenPlayer could not start. See the error above.
    pause
    exit /b 1
)
