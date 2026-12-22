Target {{installer_target}}
Unicode true
RequestExecutionLevel user
ManifestDPIAware true
SetCompressor zlib
!define DISPLAY_VERSION "0.2.0 Beta 2"
Name "OpenPlayer ${DISPLAY_VERSION}"
; A raw tauri bundle without the pinned runtime must never look installable.
{{#each resources}}
!define "payload_{{this.[1]}}"
{{/each}}
!ifndef payload_libmpv-2.dll
  !error "Missing playback runtime. Follow docs/RELEASE_ENGINEERING.md."
!endif
!ifndef payload_ffmpeg.exe
  !error "Missing media tools"
!endif
!ifndef payload_vulkan-1.dll
  !error "Missing Vulkan loader"
!endif
OutFile "{{out_file}}"
InstallDir "$LOCALAPPDATA\Programs\OpenPlayer"
BrandingText "OpenPlayer"
VIProductVersion "{{version_with_build}}"
VIAddVersionKey "ProductName" "OpenPlayer"
VIAddVersionKey "CompanyName" "{{manufacturer}}"
VIAddVersionKey "LegalCopyright" "{{copyright}}"
VIAddVersionKey "ProductVersion" "{{version}}"
VIAddVersionKey "FileDescription" "OpenPlayer Setup"
VIAddVersionKey "FileVersion" "{{version_with_build}}"
!if /FileExists "$%OPENPLAYER_SIGN_SCRIPT%"
  !uninstfinalize 'powershell.exe -NoProfile -NonInteractive -File "$%OPENPLAYER_SIGN_SCRIPT%" "%1"' = 0
!endif

!include "MUI2.nsh"
!include "WordFunc.nsh"
!include "FileFunc.nsh"
!include "WinVer.nsh"
!define ARP "Software\Microsoft\Windows\CurrentVersion\Uninstall\org.openplayer.desktop"
!define MEDIA "Software\Classes\OpenPlayer.Media"
!define EDGE "Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"
!define MUI_ICON "{{installer_icon}}"
!define MUI_UNICON "{{uninstaller_icon}}"
!define MUI_WELCOMEFINISHPAGE_BITMAP "{{sidebar_image}}"
!define MUI_UNWELCOMEFINISHPAGE_BITMAP "{{sidebar_image}}"
!define MUI_HEADERIMAGE
!define MUI_HEADERIMAGE_RIGHT
!define MUI_HEADERIMAGE_BITMAP "{{header_image}}"
!define MUI_HEADERIMAGE_UNBITMAP "{{header_image}}"
!define MUI_ABORTWARNING
!define MUI_WELCOMEPAGE_TEXT "Watch videos locally or together.$\r$\n$\r$\nSetup installs OpenPlayer for your account. Close any running copies first. Internet is only needed for setup if Microsoft Edge WebView2 Runtime is missing."
!define MUI_COMPONENTSPAGE_NODESC
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\app\openplayer.exe"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
UninstPage custom un.options un.remember
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_UNPAGE_FINISH
!insertmacro MUI_LANGUAGE "English"
Var removePrefs
Var prefBox

Function un.options
  !insertmacro MUI_HEADER_TEXT "Personal settings" "Keep settings for a future installation or reset this profile."
  nsDialogs::Create 1018
  Pop $0
  ${NSD_CreateCheckbox} 0 0 100% 30u "Remove OpenPlayer settings, recent history and browser caches for this account"
  Pop $prefBox
  ${NSD_CreateLabel} 0 44u 100% 55u "This also affects portable copies using this profile. Media files and optional components will be kept."
  Pop $0
  nsDialogs::Show
FunctionEnd

Function un.remember
  ${NSD_GetState} $prefBox $removePrefs
FunctionEnd

Function CheckRuntime
  again:
  ReadRegStr $0 HKLM "SOFTWARE\WOW6432Node\${EDGE}" "pv"
  ${If} $0 == ""
  ${OrIf} $0 == "0.0.0.0"
    ReadRegStr $0 HKCU "Software\${EDGE}" "pv"
  ${EndIf}
  ${If} $0 == ""
  ${OrIf} $0 == "0.0.0.0"
    MessageBox MB_OKCANCEL|MB_ICONINFORMATION "OpenPlayer requires Microsoft Edge WebView2 Runtime. Choose OK to open Microsoft’s website (internet required). Install the Evergreen Runtime, then return here." /SD IDCANCEL IDCANCEL missing
    ExecShell "open" "https://developer.microsoft.com/microsoft-edge/webview2/#download-section"
    MessageBox MB_RETRYCANCEL "Choose Retry after installing WebView2." /SD IDCANCEL IDRETRY again
    missing:
    SetErrorLevel 2
    Quit
  ${EndIf}
FunctionEnd

; Only the files in this build's manifest are ours to delete.
!macro Clean dir
  Delete "${dir}\openplayer.exe"
  Delete "${dir}\uninstall.exe"
  {{#each resources}}
  Delete "${dir}\\{{this.[1]}}"
  {{/each}}
  RMDir "${dir}"
!macroend

!macro Extension op ext
  !if "${op}" == "add"
    WriteRegStr HKCU "Software\Classes\.${ext}\OpenWithProgids" "OpenPlayer.Media" ""
  !else
    DeleteRegValue HKCU "Software\Classes\.${ext}\OpenWithProgids" "OpenPlayer.Media"
    DeleteRegKey /ifempty HKCU "Software\Classes\.${ext}\OpenWithProgids"
    DeleteRegKey /ifempty HKCU "Software\Classes\.${ext}"
  !endif
!macroend
!macro Formats op
  !insertmacro Extension ${op} mkv
  !insertmacro Extension ${op} mp4
  !insertmacro Extension ${op} avi
  !insertmacro Extension ${op} mov
  !insertmacro Extension ${op} webm
  !insertmacro Extension ${op} m4v
  !insertmacro Extension ${op} wmv
  !insertmacro Extension ${op} flv
  !insertmacro Extension ${op} ts
  !insertmacro Extension ${op} m2ts
  !insertmacro Extension ${op} mpg
  !insertmacro Extension ${op} mpeg
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
!macroend

!macro Shortcut where name
  ${IfNot} ${FileExists} "${where}\OpenPlayer.lnk"
    ClearErrors
    CreateShortcut "${where}\OpenPlayer.lnk" "$INSTDIR\app\openplayer.exe"
    ${IfNot} ${Errors}
      WriteRegDWORD HKCU "${ARP}" "${name}" 1
    ${EndIf}
  ${EndIf}
!macroend

Section "OpenPlayer and Start menu shortcut" core
  SectionIn RO
  Call CheckRuntime
  CreateDirectory "$INSTDIR"
  ; Recover if a prior upgrade was interrupted between the two renames.
  ${IfNot} ${FileExists} "$INSTDIR\app\*.*"
  ${AndIf} ${FileExists} "$INSTDIR\previous\uninstall.exe"
    Rename "$INSTDIR\previous" "$INSTDIR\app"
  ${EndIf}
  ReadRegStr $0 HKCU "${ARP}" "InstallLocation"
  ${If} $0 != "$INSTDIR"
    IfFileExists "$INSTDIR\app\*.*" conflict
    IfFileExists "$INSTDIR\previous\*.*" conflict
    IfFileExists "$INSTDIR\incoming\*.*" conflict
  ${Else}
    !insertmacro Clean "$INSTDIR\previous"
    !insertmacro Clean "$INSTDIR\incoming"
    IfFileExists "$INSTDIR\previous\*.*" conflict
    IfFileExists "$INSTDIR\incoming\*.*" conflict
  ${EndIf}
  ClearErrors
  SetOutPath "$INSTDIR\incoming"
  IfErrors failed
  SetOverwrite on
  File "/oname=openplayer.exe" "{{main_binary_path}}"
  IfErrors failed
  {{#each resources}}
  File "/oname={{this.[1]}}" "{{no-escape @key}}"
  IfErrors failed
  {{/each}}
  WriteUninstaller "$OUTDIR\uninstall.exe"
  IfErrors failed
  SetOutPath "$INSTDIR"
  ${If} ${FileExists} "$INSTDIR\app\*.*"
    Rename "$INSTDIR\app" "$INSTDIR\previous"
    IfErrors failed
  ${EndIf}
  Rename "$INSTDIR\incoming" "$INSTDIR\app"
  IfErrors rollback
  !insertmacro Clean "$INSTDIR\previous"
  SetOutPath "$INSTDIR\app"
  WriteRegStr HKCU "${ARP}" "DisplayName" "OpenPlayer"
  WriteRegStr HKCU "${ARP}" "DisplayVersion" "${DISPLAY_VERSION}"
  WriteRegStr HKCU "${ARP}" "Publisher" "{{manufacturer}}"
  WriteRegStr HKCU "${ARP}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${ARP}" "DisplayIcon" "$OUTDIR\openplayer.exe,0"
  WriteRegStr HKCU "${ARP}" "UninstallString" '"$OUTDIR\uninstall.exe"'
  WriteRegStr HKCU "${ARP}" "QuietUninstallString" '"$OUTDIR\uninstall.exe" /S'
  WriteRegDWORD HKCU "${ARP}" "NoModify" 1
  WriteRegDWORD HKCU "${ARP}" "NoRepair" 1
  WriteRegDWORD HKCU "${ARP}" "EstimatedSize" {{estimated_size}}
  WriteRegStr HKCU "${ARP}" "Build" "{{version_with_build}}"
  !insertmacro Shortcut "$SMPROGRAMS" Start
  Goto done
  rollback:
    Rename "$INSTDIR\previous" "$INSTDIR\app"
  failed:
    SetOutPath "$TEMP"
    !insertmacro Clean "$INSTDIR\incoming"
  conflict:
    MessageBox MB_ICONSTOP "Setup could not replace OpenPlayer. Close it, check free space and check the installation folder for other files." /SD IDOK
    SetErrorLevel 1
    Abort
  done:
SectionEnd

Section /o "Create a desktop shortcut" desktop
  !insertmacro Shortcut "$DESKTOP" Desktop
SectionEnd

Section /o "Add OpenPlayer to Open with for video files" association
  WriteRegStr HKCU "${MEDIA}" "" "OpenPlayer video"
  WriteRegStr HKCU "${MEDIA}\DefaultIcon" "" '"$INSTDIR\app\openplayer.exe",0'
  WriteRegStr HKCU "${MEDIA}\shell\open\command" "" '"$INSTDIR\app\openplayer.exe" "%1"'
  !insertmacro Formats add
SectionEnd

Function .onInit
  SetRegView 64
  StrCpy $INSTDIR "$LOCALAPPDATA\Programs\OpenPlayer"
  System::Call 'kernel32::CreateMutexW(p 0, i 0, w "Local\org.openplayer.desktop.setup") p.r0 ?e'
  Pop $1
  ${If} $1 == 183
    MessageBox MB_ICONSTOP "OpenPlayer Setup is already running." /SD IDOK
    Abort
  ${EndIf}
  ${IfNot} ${AtLeastBuild} 19041
    MessageBox MB_ICONSTOP "OpenPlayer requires Windows 10 version 2004 or newer." /SD IDOK
    Abort
  ${EndIf}
  ReadRegStr $0 HKCU "${ARP}" "Build"
  ${VersionCompare} "$0" "{{version_with_build}}" $1
  ${If} $1 == 1
    MessageBox MB_ICONSTOP "A newer version of OpenPlayer is already installed." /SD IDOK
    Abort
  ${EndIf}
  ${GetParameters} $0
  ${GetOptions} $0 "/DESKTOP" $1
  ${IfNot} ${Errors}
    !insertmacro SelectSection ${desktop}
  ${EndIf}
  ${GetOptions} $0 "/OPENWITH" $1
  ${IfNot} ${Errors}
    !insertmacro SelectSection ${association}
  ${EndIf}
FunctionEnd

Function un.onInit
  SetRegView 64
  StrCpy $INSTDIR "$LOCALAPPDATA\Programs\OpenPlayer"
  ReadRegStr $0 HKCU "${ARP}" "InstallLocation"
  ${If} $0 != "$INSTDIR"
    Abort
  ${EndIf}
FunctionEnd

Section "Uninstall"
  SetOutPath "$TEMP"
  ClearErrors
  Delete "$INSTDIR\app\openplayer.exe"
  ${If} ${Errors}
    MessageBox MB_ICONSTOP "Close OpenPlayer and try again." /SD IDOK
    Abort
  ${EndIf}
  ReadRegDWORD $0 HKCU "${ARP}" "Desktop"
  ${If} $0 == 1
    Delete "$DESKTOP\OpenPlayer.lnk"
  ${EndIf}
  ReadRegDWORD $0 HKCU "${ARP}" "Start"
  ${If} $0 == 1
    Delete "$SMPROGRAMS\OpenPlayer.lnk"
  ${EndIf}
  ReadRegStr $0 HKCU "${MEDIA}\shell\open\command" ""
  ${If} $0 == '"$INSTDIR\app\openplayer.exe" "%1"'
    !insertmacro Formats remove
    DeleteRegKey HKCU "${MEDIA}"
  ${EndIf}
  DeleteRegKey HKCU "${ARP}"
  !insertmacro Clean "$INSTDIR\app"
  RMDir "$INSTDIR"
  ${If} $removePrefs == 1
    Delete "$APPDATA\org.openplayer.desktop\gpu-preference.txt"
    StrCpy $0 "$LOCALAPPDATA\org.openplayer.desktop\EBWebView\Default"
    Delete "$0\Local Storage\leveldb\*.ldb"
    Delete "$0\Local Storage\leveldb\*.log"
    Delete "$0\Local Storage\leveldb\MANIFEST-??????"
    Delete "$0\Local Storage\leveldb\CURRENT"
    Delete "$0\Cache\Cache_Data\data_?"
    ; Do not glob f_* here. Leave files of unknown types alone.
    Delete "$0\Cache\Cache_Data\index"
    Delete "$0\Code Cache\js\*_0"
    Delete "$0\Code Cache\js\*_1"
  ${EndIf}
SectionEnd
