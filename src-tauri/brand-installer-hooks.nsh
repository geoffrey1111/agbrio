; ProductName changes NSIS registration keys. Migrate only a proven same-directory
; legacy install; never remove user data or override a chosen new directory.
!ifndef STARLING_UNINSTALL_ROOT
!define STARLING_UNINSTALL_ROOT "Software\Microsoft\Windows\CurrentVersion\Uninstall"
!endif
Var StarlingLegacyDirectory
Var StarlingPreviousDirectory

; Repair only links whose exact executable target belongs to a registered
; installation. Keep filenames, arguments and unrelated application links.
!macro STARLING_REPAIR_LINKS directory previousDirectory installDirectory
  Push $0
  Push $1
  Push $2
  Push $3
  Push $R6
  Push $R7
  ${If} "${previousDirectory}" != ""
    FindFirst $R6 $R7 "${directory}\*.lnk"
    ${DoWhile} $R7 != ""
      !insertmacro IsShortcutTarget "${directory}\$R7" "${previousDirectory}\${MAINBINARYNAME}.exe"
      Pop $0
      ${If} $0 == 1
        !insertmacro SetShortcutTarget "${directory}\$R7" "${installDirectory}\${MAINBINARYNAME}.exe"
      ${EndIf}
      FindNext $R6 $R7
    ${Loop}
    FindClose $R6
  ${EndIf}
  Pop $R7
  Pop $R6
  Pop $3
  Pop $2
  Pop $1
  Pop $0
  ClearErrors
!macroend

!macro STARLING_REPAIR_REGISTERED_ENTRIES previousDirectory
  !insertmacro STARLING_REPAIR_LINKS "$DESKTOP" "${previousDirectory}" "$INSTDIR"
  !insertmacro STARLING_REPAIR_LINKS "$SMPROGRAMS" "${previousDirectory}" "$INSTDIR"
  !insertmacro STARLING_REPAIR_LINKS "$SMPROGRAMS\Starling" "${previousDirectory}" "$INSTDIR"
  !insertmacro STARLING_REPAIR_LINKS "$SMPROGRAMS\Agbrio" "${previousDirectory}" "$INSTDIR"
  !insertmacro STARLING_REPAIR_LINKS "$SMPROGRAMS\AI Work Router" "${previousDirectory}" "$INSTDIR"
  !insertmacro STARLING_REPAIR_LINKS "$SMSTARTUP" "${previousDirectory}" "$INSTDIR"
  !insertmacro STARLING_REPAIR_LINKS "$APPDATA\Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar" "${previousDirectory}" "$INSTDIR"
!macroend

; Earlier versions added these entries. Parameterized directory keeps the removal
; shared by the real hooks and isolated validation; it adds no installer test switch.
!macro STARLING_REMOVE_EXACT_ENTRY programsDirectory installDirectory entryName scriptName
  ; The PowerShell target is shared by many shortcuts. Verify the exact launcher
  ; arguments too, so removing an old installation preserves a replaced entry.
  Push $0
  Push $1
  Push $2
  Push $3
  !insertmacro ComHlpr_CreateInProcInstance ${CLSID_ShellLink} ${IID_IShellLink} r0 ""
  ${If} $0 P<> 0
    ${IUnknown::QueryInterface} $0 '("${IID_IPersistFile}", .r1)'
    ${If} $1 P<> 0
      ${IPersistFile::Load} $1 '("${programsDirectory}\${entryName}.lnk", ${STGM_READ})'
      StrCpy $2 ""
      StrCpy $3 ""
      ${IShellLink::GetArguments} $0 '(.r2, ${NSIS_MAX_STRLEN})'
      ${IShellLink::GetPath} $0 '(.r3, ${NSIS_MAX_STRLEN}, 0, ${SLGP_RAWPATH})'
      ${If} $2 == '-NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File "${installDirectory}\codex-shared\${scriptName}"'
      ${AndIf} $3 == "$SYSDIR\WindowsPowerShell\v1.0\powershell.exe"
        Delete "${programsDirectory}\${entryName}.lnk"
      ${EndIf}
      ${IUnknown::Release} $1 ""
    ${EndIf}
    ${IUnknown::Release} $0 ""
  ${EndIf}
  Pop $3
  Pop $2
  Pop $1
  Pop $0
!macroend

!macro STARLING_REMOVE_SHARED_ENTRY programsDirectory installDirectory
  !insertmacro STARLING_REMOVE_EXACT_ENTRY "${programsDirectory}" "${installDirectory}" "Codex (Agbrio shared)" "launch.ps1"
  !insertmacro STARLING_REMOVE_EXACT_ENTRY "${programsDirectory}" "${installDirectory}" "Codex (return to normal)" "return-normal.ps1"
!macroend

!macro STARLING_CREATE_CANONICAL_ENTRIES desktopDirectory programsDirectory installDirectory
  CreateDirectory "${desktopDirectory}"
  CreateDirectory "${programsDirectory}\Starling"
  ${IfNot} ${FileExists} "${desktopDirectory}\Starling.lnk"
    CreateShortCut "${desktopDirectory}\Starling.lnk" "${installDirectory}\${MAINBINARYNAME}.exe"
    !insertmacro SetLnkAppUserModelId "${desktopDirectory}\Starling.lnk"
  ${EndIf}
  ${IfNot} ${FileExists} "${programsDirectory}\Starling\Starling.lnk"
    CreateShortCut "${programsDirectory}\Starling\Starling.lnk" "${installDirectory}\${MAINBINARYNAME}.exe"
    !insertmacro SetLnkAppUserModelId "${programsDirectory}\Starling\Starling.lnk"
  ${EndIf}
!macroend

; An entry named after an earlier product goes away only when it starts this exact
; installation. Links to another copy, and links the owner renamed, stay.
!macro STARLING_RETIRE_ENTRIES desktopDirectory programsDirectory installDirectory oldName
  Push $0
  Push $1
  Push $2
  Push $3
  !insertmacro IsShortcutTarget "${desktopDirectory}\${oldName}.lnk" "${installDirectory}\${MAINBINARYNAME}.exe"
  Pop $0
  ${If} $0 == 1
    Delete "${desktopDirectory}\${oldName}.lnk"
  ${EndIf}
  !insertmacro IsShortcutTarget "${programsDirectory}\${oldName}\${oldName}.lnk" "${installDirectory}\${MAINBINARYNAME}.exe"
  Pop $0
  ${If} $0 == 1
    Delete "${programsDirectory}\${oldName}\${oldName}.lnk"
  ${EndIf}
  ; Without /r this only removes an empty folder.
  RMDir "${programsDirectory}\${oldName}"
  Pop $3
  Pop $2
  Pop $1
  Pop $0
  ClearErrors
!macroend

; One installation keeps one row under Installed apps.
!macro STARLING_RETIRE_REGISTRATION installDirectory oldName
  Push $0
  ReadRegStr $0 SHCTX "${MANUKEY}\${oldName}" ""
  ${If} $0 != ""
  ${AndIf} $0 == "${installDirectory}"
    DeleteRegKey SHCTX "${STARLING_UNINSTALL_ROOT}\${oldName}"
    DeleteRegKey SHCTX "${MANUKEY}\${oldName}"
  ${EndIf}
  Pop $0
  ClearErrors
!macroend

; Web file names change with every build. Clear the previous set before the new one is
; written, or each update adds another. Only an existing installation has one.
!macro STARLING_CLEAR_WEB_FILES installDirectory
  ${If} ${FileExists} "${installDirectory}\${MAINBINARYNAME}.exe"
    RMDir /r "${installDirectory}\dist\assets"
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREINSTALL
  ReadRegStr $StarlingLegacyDirectory SHCTX "${MANUKEY}\Agbrio" ""
  ${If} $StarlingLegacyDirectory == ""
    ReadRegStr $StarlingLegacyDirectory SHCTX "${MANUKEY}\AI Work Router" ""
  ${EndIf}
  ReadRegStr $R0 SHCTX "${MANUPRODUCTKEY}" ""
  StrCpy $StarlingPreviousDirectory $R0
  ; Fresh default installations keep application bytes off the system drive.
  ; Preserve every registered or explicitly selected installation directory.
  ${If} $R0 == ""
  ${AndIf} $StarlingLegacyDirectory == ""
  ${AndIf} $INSTDIR == "$LOCALAPPDATA\${PRODUCTNAME}"
    StrCpy $INSTDIR "D:\apps\Starling"
  ${EndIf}
  ${If} $R0 == ""
  ${AndIf} $StarlingLegacyDirectory != ""
    IfFileExists "$StarlingLegacyDirectory\${MAINBINARYNAME}.exe" 0 starling_pre_done
    ${If} $INSTDIR == "$LOCALAPPDATA\${PRODUCTNAME}"
      StrCpy $INSTDIR $StarlingLegacyDirectory
    ${EndIf}
  ${EndIf}
  starling_pre_done:
  !insertmacro STARLING_CLEAR_WEB_FILES "$INSTDIR"
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro STARLING_REMOVE_SHARED_ENTRY "$SMPROGRAMS\Agbrio" "$INSTDIR"
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ; Tauri deliberately skips these in /UPDATE mode. A branded upgrade must
  ; still leave a discoverable current entry after its one-time relaunch.
  ; Retire before repairing: a link that started another copy keeps its arguments.
  ${If} $NoShortcutMode != 1
    !insertmacro STARLING_RETIRE_ENTRIES "$DESKTOP" "$SMPROGRAMS" "$INSTDIR" "Agbrio"
    !insertmacro STARLING_RETIRE_ENTRIES "$DESKTOP" "$SMPROGRAMS" "$INSTDIR" "AI Work Router"
  ${EndIf}
  !insertmacro STARLING_REPAIR_REGISTERED_ENTRIES "$StarlingPreviousDirectory"
  !insertmacro STARLING_REPAIR_REGISTERED_ENTRIES "$StarlingLegacyDirectory"
  ${If} $NoShortcutMode != 1
    Push $UpdateMode
    StrCpy $UpdateMode 0
    Call CreateOrUpdateStartMenuShortcut
    Call CreateOrUpdateDesktopShortcut
    Pop $UpdateMode
    ; Silent installs may skip the Start Menu page or return early while
    ; migrating an old link. Always leave these two canonical entrypoints.
    !insertmacro STARLING_CREATE_CANONICAL_ENTRIES "$DESKTOP" "$SMPROGRAMS" "$INSTDIR"
  ${EndIf}
  ; Shared Codex is gone. An upgrade leaves no entry pointing at its removed scripts.
  ; Its data under LOCALAPPDATA stays; the application retires a live backend itself.
  !insertmacro STARLING_REMOVE_SHARED_ENTRY "$SMPROGRAMS\Agbrio" "$INSTDIR"
  ${If} $StarlingPreviousDirectory != ""
    !insertmacro STARLING_REMOVE_SHARED_ENTRY "$SMPROGRAMS\Agbrio" "$StarlingPreviousDirectory"
  ${EndIf}
  RMDir /r "$INSTDIR\codex-shared"
  RMDir /r "$INSTDIR\browser-executor"
  !insertmacro STARLING_RETIRE_REGISTRATION "$INSTDIR" "Agbrio"
  !insertmacro STARLING_RETIRE_REGISTRATION "$INSTDIR" "AI Work Router"
!macroend
