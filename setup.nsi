Unicode true
Target x86-unicode
RequestExecutionLevel user
ManifestDPIAware true
!include "MUI2.nsh"
!include "LogicLib.nsh"
!include "nsDialogs.nsh"
!define RUN "Software\Microsoft\Windows\CurrentVersion\Run"
!define ARP "Software\Microsoft\Windows\CurrentVersion\Uninstall\RustyFences"
Name "RustyFences"
OutFile "RustyFences-0.32-Setup.exe"
InstallDir "$LOCALAPPDATA\Programs\RustyFences"
SetCompressor /SOLID lzma
VIProductVersion "0.32.0.0"
VIAddVersionKey "ProductName" "RustyFences"
VIAddVersionKey "FileDescription" "RustyFences Setup"
VIAddVersionKey "FileVersion" "0.32.0"
VIAddVersionKey "LegalCopyright" "RustyFences"
Var preference
Var check
Var rfRestart
!include "FileFunc.nsh"
Page custom Options ReadOptions
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\RustyFences.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Open RustyFences"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

!macro CheckClosed
retry:
 FindWindow $0 "RustyFencesPanel"
 StrCmp $0 0 done
 MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "RustyFences is open. Right-click a fence, select Exit RustyFences, then click Retry." /SD IDCANCEL IDRETRY retry
 Abort
done:
!macroend
Function .onInit
 ${GetParameters} $R0
 ClearErrors
 ${GetOptions} $R0 "/RFUPDATE" $R1
 ${IfNot} ${Errors}
 StrCpy $R2 0
waitRF:
 FindWindow $R3 "RustyFencesPanel"
 StrCmp $R3 0 finishedRF
 Sleep 150
 IntOp $R2 $R2 + 1
 IntCmp $R2 100 timedOut waitRF timedOut
timedOut:
 Abort
finishedRF:
 Sleep 500
 ClearErrors
 ${GetOptions} $R0 "/RFRESTART" $R1
 ${IfNot} ${Errors}
 StrCpy $rfRestart 1
 ${EndIf}
 ${EndIf}
 ClearErrors
 SetRegView 64
 SetShellVarContext current
 StrCpy $INSTDIR "$LOCALAPPDATA\Programs\RustyFences"
 StrCpy $preference 0
 ReadRegStr $0 HKCU "${RUN}" "RustyFences"
 StrCmp $0 "" +2
 StrCpy $preference 1
FunctionEnd
Function un.onInit
 SetRegView 64
 SetShellVarContext current
FunctionEnd
Function Options
 !insertmacro MUI_HEADER_TEXT "Install RustyFences" "Version 0.32   /   Windows x64"
 nsDialogs::Create 1018
 Pop $0
 ${NSD_CreateLabel} 0 2u 100% 26u "Setup will install RustyFences for your Windows account and add it to the Start menu. Your existing fences and files will stay in place."
 Pop $0
 ${NSD_CreateLabel} 0 36u 100% 25u "$INSTDIR"
 Pop $0
 ${NSD_CreateCheckbox} 0 70u 100% 15u "Start RustyFences when I sign in to Windows"
 Pop $check
 ${NSD_SetState} $check $preference
 ${NSD_CreateLabel} 12u 90u 93% 32u "You can change this later. Right-click any fence and select Start with Windows."
 Pop $0
 nsDialogs::Show
FunctionEnd
Function ReadOptions
 ${NSD_GetState} $check $preference
FunctionEnd
Section "RustyFences"
 !insertmacro CheckClosed
 SetOutPath "$INSTDIR"
 File "RustyFences.exe"
 File "GameLaunchers.ico"
 File "README.txt"
 SetOutPath "$INSTDIR\badges"
 File "badges\*.ico"
 SetOutPath "$INSTDIR"
 DeleteRegKey HKCU "Software\Mozilla\NativeMessagingHosts\local.rustyfences.inbox"
 Delete "$INSTDIR\MailBridge.exe"
 Delete "$INSTDIR\host.json"
 Delete "$INSTDIR\RustyFences-Inbox.xpi"
 WriteRegStr HKCU "Software\Classes\DesktopBackground\Shell\RustyFences.Create" "" "Create RustyFence..."
 WriteRegStr HKCU "Software\Classes\DesktopBackground\Shell\RustyFences.Create" "Icon" "$INSTDIR\RustyFences.exe"
 WriteRegStr HKCU "Software\Classes\DesktopBackground\Shell\RustyFences.Create\command" "" '"$INSTDIR\RustyFences.exe" --create'
 WriteRegStr HKCU "Software\Classes\Directory\Background\shell\RustyFences.New" "" "Create RustyFence..."
 WriteRegStr HKCU "Software\Classes\Directory\Background\shell\RustyFences.New" "AppliesTo" 'System.ItemPathDisplay:="$DESKTOP"'
 WriteRegStr HKCU "Software\Classes\Directory\Background\shell\RustyFences.New\command" "" '"$INSTDIR\RustyFences.exe" --create'
 WriteRegStr HKCU "Software\Classes\*\shell\RustyFences.ChainLink" "" "Create RustyFence ChainLink"
 WriteRegStr HKCU "Software\Classes\*\shell\RustyFences.ChainLink" "Icon" "$INSTDIR\RustyFences.exe"
 WriteRegStr HKCU "Software\Classes\*\shell\RustyFences.ChainLink" "MultiSelectModel" "Single"
 WriteRegStr HKCU "Software\Classes\*\shell\RustyFences.ChainLink\command" "" '"$INSTDIR\RustyFences.exe" --chainlink "%1"'
 WriteRegStr HKCU "Software\Classes\Directory\shell\RustyFences.ChainLink" "" "Create RustyFence ChainLink"
 WriteRegStr HKCU "Software\Classes\Directory\shell\RustyFences.ChainLink" "Icon" "$INSTDIR\RustyFences.exe"
 WriteRegStr HKCU "Software\Classes\Directory\shell\RustyFences.ChainLink" "MultiSelectModel" "Single"
 WriteRegStr HKCU "Software\Classes\Directory\shell\RustyFences.ChainLink\command" "" '"$INSTDIR\RustyFences.exe" --chainlink "%1"'
 WriteUninstaller "$INSTDIR\Uninstall.exe"
 CreateShortcut "$SMPROGRAMS\RustyFences.lnk" "$INSTDIR\RustyFences.exe"
 WriteRegStr HKCU "${ARP}" "DisplayName" "RustyFences"
 WriteRegStr HKCU "${ARP}" "DisplayVersion" "0.32.0"
 WriteRegStr HKCU "${ARP}" "DisplayIcon" "$INSTDIR\RustyFences.exe"
 WriteRegStr HKCU "${ARP}" "InstallLocation" "$INSTDIR"
 WriteRegStr HKCU "${ARP}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
 WriteRegDWORD HKCU "${ARP}" "NoModify" 1
 WriteRegDWORD HKCU "${ARP}" "NoRepair" 1
 ${If} $preference == 1
  ClearErrors
  WriteRegStr HKCU "${RUN}" "RustyFences" '"$INSTDIR\RustyFences.exe" --startup'
  IfErrors 0 +2
  MessageBox MB_ICONEXCLAMATION "Could not enable startup. Use Start with Windows from a fence menu to retry."
 ${Else}
  DeleteRegValue HKCU "${RUN}" "RustyFences"
 ${EndIf}
 ${If} $rfRestart == 1
 Exec '"$INSTDIR\RustyFences.exe"'
 ${EndIf}
SectionEnd
Section "Uninstall"
 !insertmacro CheckClosed
 ExecWait '"$INSTDIR\RustyFences.exe" --restore-desktop' 
 DeleteRegKey HKCU "Software\Classes\DesktopBackground\Shell\RustyFences.Create"
 DeleteRegKey HKCU "Software\Classes\Directory\Background\shell\RustyFences.New"
 DeleteRegKey HKCU "Software\Classes\*\shell\RustyFences.ChainLink"
 DeleteRegKey HKCU "Software\Classes\Directory\shell\RustyFences.ChainLink"
 DeleteRegValue HKCU "${RUN}" "RustyFences"
 DeleteRegKey HKCU "${ARP}"
 Delete "$SMPROGRAMS\RustyFences.lnk"
 Delete "$INSTDIR\GameLaunchers.ico"
 Delete "$INSTDIR\RustyFences.exe"
 DeleteRegKey HKCU "Software\Mozilla\NativeMessagingHosts\local.rustyfences.inbox"
 Delete "$INSTDIR\MailBridge.exe"
 Delete "$INSTDIR\host.json"
 Delete "$INSTDIR\RustyFences-Inbox.xpi"
 Delete "$INSTDIR\README.txt"
 Delete "$INSTDIR\badges\*.ico"
 RMDir "$INSTDIR\badges"
 Delete "$INSTDIR\Uninstall.exe"
 RMDir "$INSTDIR"
SectionEnd
