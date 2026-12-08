; Circuitville installer (NSIS 3, Modern UI 2). Built by packaging/make-release.sh:
;   makensis -DVERSION=0.1.0 -DEXE=path\to\circuitville.exe -DICON=path\to\circuitville.ico -DOUT=Circuitville-Setup.exe circuitville.nsi
;
; A per-user install: no administrator rights, nothing outside the user's profile. Installs to
; %LOCALAPPDATA%\Programs\Circuitville, adds Start menu (and optionally desktop) shortcuts, registers .circuitville files for this
; user, and appears in Settings > Apps > Installed apps with an uninstaller. Uninstalling keeps the user's own data
; (profiles, saved circuits, settings in %USERPROFILE%\.circuitville).

Unicode true
; Circuitville is a 64-bit program: a 64-bit installer too (Windows 10 / 11 x64)
Target amd64-unicode
ManifestDPIAware true
SetCompressor /SOLID lzma

!ifndef VERSION
  !define VERSION "0.0.0"
!endif
!ifndef OUT
  !define OUT "Circuitville-Setup.exe"
!endif

!define APP "Circuitville"
!define UNINST_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\Circuitville"
!define PROGID "Circuitville.Circuit"

Name "${APP} ${VERSION}"
OutFile "${OUT}"
InstallDir "$LOCALAPPDATA\Programs\${APP}"
InstallDirRegKey HKCU "Software\${APP}" "InstallDir"
RequestExecutionLevel user
BrandingText "${APP} ${VERSION}"

VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "${APP}"
VIAddVersionKey "FileDescription" "${APP} installer"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "Apache-2.0 (code), CC-BY (docs and artwork)"

!include "MUI2.nsh"
!include "FileFunc.nsh"

!define MUI_ICON "${ICON}"
!define MUI_UNICON "${ICON}"
!define MUI_ABORTWARNING
!define MUI_WELCOMEPAGE_TITLE "Install ${APP} ${VERSION}"
!define MUI_WELCOMEPAGE_TEXT "Circuitville is a Raspberry Pi and electronics simulator for beginners: build circuits, watch real voltages and currents, and write Python that controls them.$\r$\n$\r$\nCircuitville installs just for you and does not need administrator rights.$\r$\n$\r$\nClick Next to continue."
!define MUI_FINISHPAGE_RUN "$INSTDIR\circuitville.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Start ${APP} now"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"

; If Circuitville is already installed for this user, offer to uninstall it first (user data in %USERPROFILE%\.circuitville is kept).
; the app was called PiSim before: that install is offered for removal too
!define OLD_UNINST_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\PiSim"

!macro OfferUninstall KEY NAME
  ReadRegStr $0 HKCU "${KEY}" "UninstallString"
  StrCmp $0 "" done
  ReadRegStr $1 HKCU "${KEY}" "InstallLocation"
  ReadRegStr $2 HKCU "${KEY}" "DisplayVersion"
  IfFileExists "$1\Uninstall.exe" 0 done
  MessageBox MB_YESNO|MB_ICONQUESTION "${NAME} $2 is already installed.$\r$\n$\r$\nUninstall it before installing ${APP} ${VERSION}? Your circuits and settings are kept.$\r$\n$\r$\nChoose No to keep it." IDNO done
  ; _?= runs the uninstaller in place so ExecWait really waits for it
  ExecWait '"$1\Uninstall.exe" /S _?=$1' $3
  IntCmp $3 0 removed 0 0
    MessageBox MB_OK|MB_ICONINFORMATION "The previous version could not be uninstalled completely (is ${NAME} still running?). Setup will continue."
    Goto done
  removed:
  ; an in-place uninstaller cannot delete itself
  Delete "$1\Uninstall.exe"
  RMDir "$1"
  done:
!macroend

Function OfferUninstallCurrent
  !insertmacro OfferUninstall "${UNINST_KEY}" "${APP}"
FunctionEnd

Function OfferUninstallOld
  !insertmacro OfferUninstall "${OLD_UNINST_KEY}" "PiSim"
FunctionEnd

Function .onInit
  Call OfferUninstallCurrent
  Call OfferUninstallOld
FunctionEnd

Section "Circuitville (required)" SecMain
  SectionIn RO
  ; if Circuitville is running, circuitville.exe is locked: NSIS then shows its "Retry" prompt so the user can close Circuitville
  ; (and save their work) first; nothing is force-closed
  SetOverwrite on
  SetOutPath "$INSTDIR"
  File "/oname=circuitville.exe" "${EXE}"
  File "/oname=README.txt" "${README}"
  File "/oname=CHANGELOG.txt" "${CHANGELOG}"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  WriteRegStr HKCU "Software\${APP}" "InstallDir" "$INSTDIR"

  CreateShortcut "$SMPROGRAMS\${APP}.lnk" "$INSTDIR\circuitville.exe" "" "$INSTDIR\circuitville.exe" 0 SW_SHOWNORMAL "" "Raspberry Pi circuit simulator"

  ; Installed apps entry
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayName" "${APP}"
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINST_KEY}" "Publisher" "Circuitville contributors"
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayIcon" "$INSTDIR\circuitville.exe,0"
  WriteRegStr HKCU "${UNINST_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINST_KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "${UNINST_KEY}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNINST_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINST_KEY}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  IntFmt $0 "0x%08X" $0
  WriteRegDWORD HKCU "${UNINST_KEY}" "EstimatedSize" "$0"
SectionEnd

Section "Open .circuitville files with Circuitville" SecAssoc
  WriteRegStr HKCU "Software\Classes\.circuitville" "" "${PROGID}"
  WriteRegStr HKCU "Software\Classes\${PROGID}" "" "Circuitville circuit"
  WriteRegStr HKCU "Software\Classes\${PROGID}\DefaultIcon" "" '"$INSTDIR\circuitville.exe",0'
  WriteRegStr HKCU "Software\Classes\${PROGID}\shell\open\command" "" '"$INSTDIR\circuitville.exe" "%1"'
  ; circuits saved before the rename keep opening on double-click
  WriteRegStr HKCU "Software\Classes\.pisim" "" "${PROGID}"
  ; tell Explorer the associations changed (SHCNE_ASSOCCHANGED)
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
SectionEnd

Section /o "Desktop shortcut" SecDesktop
  CreateShortcut "$DESKTOP\${APP}.lnk" "$INSTDIR\circuitville.exe" "" "$INSTDIR\circuitville.exe" 0
SectionEnd

!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${SecMain} "The Circuitville program and its Start menu shortcut."
  !insertmacro MUI_DESCRIPTION_TEXT ${SecAssoc} "Double-clicking a .circuitville circuit file opens it in Circuitville."
  !insertmacro MUI_DESCRIPTION_TEXT ${SecDesktop} "A Circuitville icon on your desktop."
!insertmacro MUI_FUNCTION_DESCRIPTION_END

Section "Uninstall"
  Delete "$INSTDIR\circuitville.exe"
  Delete "$INSTDIR\README.txt"
  Delete "$INSTDIR\CHANGELOG.txt"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\${APP}.lnk"
  Delete "$DESKTOP\${APP}.lnk"
  ; only remove the association if it is still ours
  ReadRegStr $0 HKCU "Software\Classes\.circuitville" ""
  StrCmp $0 "${PROGID}" 0 +2
    DeleteRegKey HKCU "Software\Classes\.circuitville"
  ReadRegStr $0 HKCU "Software\Classes\.pisim" ""
  StrCmp $0 "${PROGID}" 0 +2
    DeleteRegKey HKCU "Software\Classes\.pisim"
  DeleteRegKey HKCU "Software\Classes\${PROGID}"
  DeleteRegKey HKCU "${UNINST_KEY}"
  DeleteRegKey HKCU "Software\${APP}"
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
SectionEnd
