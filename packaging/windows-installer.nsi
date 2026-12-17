; The Akhsia installer. It works like the one-click installer that electron-builder makes: no wizard pages, only a
; progress window; it installs for the current user without asking for administrator rights, replaces an earlier
; version in place, and starts Akhsia when it is done.
;
; It installs the same validated runtime tree that the portable distribution is made of.
;
; This is a template for cargo-packager, which fills in its double-brace placeholders and runs makensis on the result. The
; files to install and to remove are listed by cargo-packager from the staged folder named in Packager.windows.toml,
; so this script does not keep its own list. See Packager.windows.toml and scripts\build-windows-nsis-x64.bat.
Unicode True
!include "MUI2.nsh"
!include "LogicLib.nsh"
!include "nsDialogs.nsh"

!define AKHSIA_VERSION "{{version}}"

Name "Akhsia"
OutFile "{{out_file}}"
InstallDir "$LOCALAPPDATA\Programs\Akhsia"
; An earlier version is replaced where it is, wherever that was installed.
InstallDirRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Akhsia" "InstallLocation"
RequestExecutionLevel user

; Properties of the setup file itself, as Explorer shows them.
; A four-number version, which Windows requires. A prerelease version such as 0.2.0-beta.1 needs this line changed.
VIProductVersion "{{version}}.0"
VIAddVersionKey "ProductName" "Akhsia"
VIAddVersionKey "FileDescription" "Akhsia installer"
VIAddVersionKey "FileVersion" "${AKHSIA_VERSION}"
VIAddVersionKey "ProductVersion" "${AKHSIA_VERSION}"
VIAddVersionKey "CompanyName" "Phobotic"
VIAddVersionKey "LegalCopyright" "Licensed under the BSD 3-Clause License"

; Without this Windows treats the installer as written for small screens and stretches its window as a picture on a
; scaled display, which makes the icon in the header fuzzy. The installer's own windows scale themselves.
ManifestDPIAware true

; The icon of the installer and of the uninstaller; made by scripts\make-windows-icon.ps1 and set as installer-icon in
; Packager.windows.toml.
!define MUI_ICON "{{installer_icon}}"
!define MUI_UNICON "{{installer_icon}}"

; One click: the progress page is the only page, and it closes itself when the work is done.
AutoCloseWindow true
ShowInstDetails nevershow
ShowUninstDetails nevershow
!insertmacro MUI_PAGE_INSTFILES
; The uninstaller's own page: a checkbox for the application configuration, unchecked by default, and the Uninstall and
; Cancel buttons. The user has to check the box to remove the configuration. A silent uninstall skips the page and
; keeps the configuration.
Var DeleteAppConfig
Var DeleteAppConfigCheckbox

Function un.ConfirmPageCreate
  ${If} ${Silent}
    Abort
  ${EndIf}
  nsDialogs::Create 1018
  Pop $0
  ${If} $0 == error
    Abort
  ${EndIf}
  ${NSD_CreateLabel} 0 0 100% 24u "Akhsia will be removed from this computer. Your reports and exported files are not touched."
  Pop $0
  ${NSD_CreateCheckbox} 0 34u 100% 12u "Also delete application configuration"
  Pop $DeleteAppConfigCheckbox
  ${NSD_SetState} $DeleteAppConfigCheckbox ${BST_UNCHECKED}
  GetDlgItem $0 $HWNDPARENT 1
  SendMessage $0 0x000C 0 "STR:Uninstall"
  nsDialogs::Show
FunctionEnd

Function un.ConfirmPageLeave
  ${NSD_GetState} $DeleteAppConfigCheckbox $0
  ${If} $0 == ${BST_CHECKED}
    StrCpy $DeleteAppConfig "1"
  ${Else}
    StrCpy $DeleteAppConfig "0"
  ${EndIf}
FunctionEnd

UninstPage custom un.ConfirmPageCreate un.ConfirmPageLeave
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\Akhsia"

; Files cannot be replaced or removed while the program is running. A running program has its file open in a way that
; stops anyone else from writing to it, which is a better test than looking for a process: it finds this copy and not
; another one, such as a portable copy.
;
; Like the installer of electron-builder, this asks whether to close the program, and then closes it. It asks the
; running program to quit (`Akhsia.exe --quit`, which hands the request to the copy that is running), and does not
; close its window: a program that hides in the notification area has no window to close. The program quits the way it
; does for Exit in its tray menu, so it still asks about reports with unsaved changes and the user can say no there.
; It is never ended by force. If it does not quit, the user is asked to close it and to retry. A copy made before the
; program knew `--quit` only comes to the front, and so ends up there too.
; The functions are defined for the installer and, with the prefix `un.` that NSIS requires, for the uninstaller.
!macro AkhsiaClosing PREFIX
  ; $0 is "1" when this copy of the program is running, and "0" when it is not.
  Function ${PREFIX}AkhsiaIsRunning
    StrCpy $0 "0"
    ${If} ${FileExists} "$INSTDIR\Akhsia.exe"
      ClearErrors
      FileOpen $1 "$INSTDIR\Akhsia.exe" a
      ${If} ${Errors}
        StrCpy $0 "1"
      ${Else}
        FileClose $1
      ${EndIf}
    ${EndIf}
  FunctionEnd

  ; Returns when this copy of the program is not running. Aborts when the user would rather not close it.
  Function ${PREFIX}AkhsiaCloseRunning
    Call ${PREFIX}AkhsiaIsRunning
    ${If} $0 == "0"
      Return
    ${EndIf}
    ; A silent run (for example, the updater's quiet install) has no one to answer, so it closes the program without asking.
    ${IfNot} ${Silent}
      MessageBox MB_OKCANCEL|MB_ICONEXCLAMATION "Akhsia is running. Click OK to close it." /SD IDCANCEL IDOK ask_close
      Abort
    ${EndIf}
    ask_close:
    ; This copy of the program shares its data folder, and so its running instance, with no other copy, so only the one
    ; that is running from this folder is asked.
    ExecWait '"$INSTDIR\Akhsia.exe" --quit'
    ; Give it up to thirty seconds, which leaves time to answer a question about unsaved changes.
    StrCpy $2 0
    wait_for_close:
    Sleep 500
    Call ${PREFIX}AkhsiaIsRunning
    ${If} $0 == "0"
      Return
    ${EndIf}
    IntOp $2 $2 + 1
    ${If} $2 < 60
      Goto wait_for_close
    ${EndIf}
    MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "Akhsia could not be closed. Close it yourself, using Exit in its notification area menu if it is hidden there, and then click Retry." /SD IDCANCEL IDRETRY ask_close
    Abort
  FunctionEnd
!macroend
!insertmacro AkhsiaClosing ""
!insertmacro AkhsiaClosing "un."

Function .onInit
  Call AkhsiaCloseRunning
FunctionEnd

Function un.onInit
  Call un.AkhsiaCloseRunning
FunctionEnd

; Akhsia starts when the installation is done, unless it is a silent one.
Function .onInstSuccess
  ${IfNot} ${Silent}
    SetOutPath "$INSTDIR"
    Exec '"$INSTDIR\Akhsia.exe"'
  ${EndIf}
FunctionEnd

Section "Akhsia"
  SetOutPath "$INSTDIR"
  ; Explorer may have the thumbnail handler loaded, and a loaded file cannot be replaced, but it can be renamed. The
  ; old file is moved out of the way, and removed at the next restart if it cannot be removed now.
  ${If} ${FileExists} "$INSTDIR\akhsia_thumbnail.dll"
    ClearErrors
    Delete "$INSTDIR\akhsia_thumbnail.dll"
    ${If} ${Errors}
      Delete "$INSTDIR\akhsia_thumbnail.dll.old"
      Rename "$INSTDIR\akhsia_thumbnail.dll" "$INSTDIR\akhsia_thumbnail.dll.old"
      Delete /REBOOTOK "$INSTDIR\akhsia_thumbnail.dll.old"
    ${EndIf}
  ${EndIf}
  {{#each resources_dirs}}
  CreateDirectory "$INSTDIR\\{{this}}"
  {{/each}}
  {{#each resources}}
  File /a "/oname={{this}}" "{{@key}}"
  {{/each}}
  WriteUninstaller "$INSTDIR\Uninstall.exe"

  ; The entry in Settings > Apps.
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "Akhsia"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "${AKHSIA_VERSION}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "Publisher" "Phobotic"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" "$INSTDIR\Akhsia.exe,0"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" '$\"$INSTDIR\Uninstall.exe$\"'
  SectionGetSize 0 $0
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "EstimatedSize" $0
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoRepair" 1

  ; Shortcuts in the Start menu and on the desktop.
  CreateShortcut "$SMPROGRAMS\Akhsia.lnk" "$INSTDIR\Akhsia.exe" "" "$INSTDIR\Akhsia.exe" 0
  CreateShortcut "$DESKTOP\Akhsia.lnk" "$INSTDIR\Akhsia.exe" "" "$INSTDIR\Akhsia.exe" 0

  ; The .akh file type, and the thumbnail handler that makes Explorer show the preview saved in a report as its icon.
  ; The class id matches crates\akhsia-thumbnail-windows and src\windows_integration.rs.
  WriteRegStr HKCU "Software\Classes\Akhsia.Report" "" "Akhsia Report"
  WriteRegStr HKCU "Software\Classes\Akhsia.Report\shell\open\command" "" '$\"$INSTDIR\Akhsia.exe$\" $\"%1$\"'
  WriteRegStr HKCU "Software\Classes\.akh\OpenWithProgids" "Akhsia.Report" ""
  WriteRegStr HKCU "Software\Classes\CLSID\{B7E3C5A2-4D18-4F6B-9A3E-2C8F51D07E96}" "" "Akhsia thumbnail handler"
  WriteRegStr HKCU "Software\Classes\CLSID\{B7E3C5A2-4D18-4F6B-9A3E-2C8F51D07E96}\InprocServer32" "" "$INSTDIR\akhsia_thumbnail.dll"
  WriteRegStr HKCU "Software\Classes\CLSID\{B7E3C5A2-4D18-4F6B-9A3E-2C8F51D07E96}\InprocServer32" "ThreadingModel" "Apartment"
  WriteRegStr HKCU "Software\Classes\.akh\ShellEx\{E357FCCD-A995-4576-B01F-234630154E96}" "" "{B7E3C5A2-4D18-4F6B-9A3E-2C8F51D07E96}"
  ; Windows draws the drop shadow around the thumbnail (1); the handler does not. Written on the extension and on the
  ; program id, as src\windows_integration.rs does.
  WriteRegDWORD HKCU "Software\Classes\.akh" "Treatment" 1
  WriteRegDWORD HKCU "Software\Classes\Akhsia.Report" "Treatment" 1
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
SectionEnd

; The preferences and the data of the application, which are kept in the user's profile (`%APPDATA%\Akhsia` and
; `%LOCALAPPDATA%\Akhsia`), are removed only when the user checked the box on the uninstaller's page. Otherwise, and in a
; silent uninstall, they are kept. What the user made, the reports and exports, is never removed.
Section "Uninstall"
  ${If} $DeleteAppConfig == "1"
    RMDir /r "$APPDATA\Akhsia"
    RMDir /r "$LOCALAPPDATA\Akhsia"
  ${EndIf}
  Delete "$SMPROGRAMS\Akhsia.lnk"
  Delete "$DESKTOP\Akhsia.lnk"
  DeleteRegKey HKCU "Software\Classes\Akhsia.Report"
  DeleteRegValue HKCU "Software\Classes\.akh\OpenWithProgids" "Akhsia.Report"
  DeleteRegKey HKCU "Software\Classes\.akh\ShellEx\{E357FCCD-A995-4576-B01F-234630154E96}"
  DeleteRegKey /ifempty HKCU "Software\Classes\.akh\ShellEx"
  DeleteRegValue HKCU "Software\Classes\.akh" "Treatment"
  DeleteRegKey HKCU "Software\Classes\CLSID\{B7E3C5A2-4D18-4F6B-9A3E-2C8F51D07E96}"
  DeleteRegKey HKCU "${UNINSTALL_KEY}"
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
  ; Explorer's thumbnail host may still have the handler loaded; finish the removal at the next restart if so.
  Delete /REBOOTOK "$INSTDIR\akhsia_thumbnail.dll"
  Delete /REBOOTOK "$INSTDIR\akhsia_thumbnail.dll.old"
  {{#each resources}}
  Delete "$INSTDIR\\{{this}}"
  {{/each}}
  Delete "$INSTDIR\Uninstall.exe"
  ; The folders above the files are not in the list, so the install folder is removed with them. It holds only what
  ; the installer put there: preferences and reports are kept elsewhere, in the user's profile and their own folders.
  RMDir /r "$INSTDIR"
SectionEnd
