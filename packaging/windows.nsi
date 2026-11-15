; Install the same validated runtime tree used for the portable distribution.
Unicode True
!include "nsDialogs.nsh"
!include "..\dist\windows-portable\uninstall-files.nsh"
Name "Akhsia"
OutFile "..\dist\Akhsia-setup.exe"
InstallDir "$LOCALAPPDATA\Programs\Akhsia"
RequestExecutionLevel user
InstallDirRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Akhsia" "InstallLocation"
Page directory
Page instfiles
UninstPage uninstConfirm
UninstPage custom un.ExtraFilesPage un.ExtraFilesPageLeave
UninstPage instfiles
Var RemoveRemainingFiles
Section "Akhsia"
  SetOutPath "$INSTDIR"
  File /r "..\dist\windows-portable\Akhsia\*"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Akhsia" "DisplayName" "Akhsia"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Akhsia" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Akhsia" "UninstallString" '$\"$INSTDIR\Uninstall.exe$\"'
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Akhsia" "NoModify" 1
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Akhsia" "NoRepair" 1
  CreateShortcut "$SMPROGRAMS\Akhsia.lnk" "$INSTDIR\Akhsia.exe"
  WriteRegStr HKCU "Software\Classes\Akhsia.Report" "" "Akhsia Report"
  WriteRegStr HKCU "Software\Classes\Akhsia.Report\shell\open\command" "" '$\"$INSTDIR\Akhsia.exe$\" $\"%1$\"'
  WriteRegStr HKCU "Software\Classes\.akh\OpenWithProgids" "Akhsia.Report" ""
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
SectionEnd
Section "Uninstall"
  Delete "$SMPROGRAMS\Akhsia.lnk"
  DeleteRegKey HKCU "Software\Classes\Akhsia.Report"
  DeleteRegValue HKCU "Software\Classes\.akh\OpenWithProgids" "Akhsia.Report"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Akhsia"
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
  !insertmacro AkhsiaDeleteInstalledFiles
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  StrCmp $RemoveRemainingFiles "1" 0 +2
    RMDir /r "$INSTDIR"
SectionEnd

Function un.ExtraFilesPage
  nsDialogs::Create 1018
  Pop $0
  ${NSD_CreateCheckbox} 0 0 100% 14u "Also remove remaining files in the installation folder, including reports and exports"
  Pop $RemoveRemainingFiles
  nsDialogs::Show
FunctionEnd

Function un.ExtraFilesPageLeave
  ${NSD_GetState} $RemoveRemainingFiles $0
  StrCmp $0 ${BST_CHECKED} 0 +2
    StrCpy $RemoveRemainingFiles "1"
FunctionEnd
