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
  ; Explorer shows the preview saved in a report as its thumbnail. The class id matches
  ; crates\akhsia-thumbnail-windows and scripts\register-windows-thumbnails.ps1.
  WriteRegStr HKCU "Software\Classes\CLSID\{B7E3C5A2-4D18-4F6B-9A3E-2C8F51D07E96}" "" "Akhsia thumbnail handler"
  WriteRegStr HKCU "Software\Classes\CLSID\{B7E3C5A2-4D18-4F6B-9A3E-2C8F51D07E96}\InprocServer32" "" "$INSTDIR\akhsia_thumbnail.dll"
  WriteRegStr HKCU "Software\Classes\CLSID\{B7E3C5A2-4D18-4F6B-9A3E-2C8F51D07E96}\InprocServer32" "ThreadingModel" "Apartment"
  WriteRegStr HKCU "Software\Classes\.akh\ShellEx\{E357FCCD-A995-4576-B01F-234630154E96}" "" "{B7E3C5A2-4D18-4F6B-9A3E-2C8F51D07E96}"
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
SectionEnd
Section "Uninstall"
  Delete "$SMPROGRAMS\Akhsia.lnk"
  DeleteRegKey HKCU "Software\Classes\Akhsia.Report"
  DeleteRegValue HKCU "Software\Classes\.akh\OpenWithProgids" "Akhsia.Report"
  DeleteRegKey HKCU "Software\Classes\.akh\ShellEx\{E357FCCD-A995-4576-B01F-234630154E96}"
  DeleteRegKey /ifempty HKCU "Software\Classes\.akh\ShellEx"
  DeleteRegKey HKCU "Software\Classes\CLSID\{B7E3C5A2-4D18-4F6B-9A3E-2C8F51D07E96}"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Akhsia"
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
  ; Explorer's thumbnail host may still have the handler loaded; finish the removal at the next restart if so.
  Delete /REBOOTOK "$INSTDIR\akhsia_thumbnail.dll"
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
