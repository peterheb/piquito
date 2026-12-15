; Hooks into the installer Tauri writes (tauri.windows.conf.json).
;
; Model files, .pkf, as a type of their own: Explorer calls them "Piquito
; model" and shows their icon (icons/model.ico, scripts/model-icon.py). The
; type's id keeps pktito.model, the format's name, not the app's.
; One double-clicked opens the app, which uses it as its model, or goes to
; the app already open (main.rs, hand_over). The uninstaller takes the type
; away, and .pkf with it unless another program has taken it.
;
; piquito-cli, beside the window's program, on the user's PATH: path.ps1 adds
; the install folder and the uninstaller takes it out, before the files go.
; PowerShell edits the PATH, given the folder as an argument: NSIS's own
; strings stop at 1024 characters, past which a long PATH would come back
; cut short. Programs started after it see the change, which the broadcast
; tells Explorer of.

!include WinMessages.nsh

!define PIQUITO_POWERSHELL '"$SYSDIR\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -NonInteractive -ExecutionPolicy Bypass'

; pktito, Piquito's name before 1.0, installed in a folder and under an
; uninstall key of its own, so that this install would stand beside it, with
; a second Start menu entry and PATH entry. Its own uninstaller takes it
; away first, silently: its folder, shortcut, PATH entry and .pkf type (which
; POSTINSTALL then writes again). Its data folder, $APPDATA\net.pktito.app,
; stays, as that uninstaller always leaves it, for Piquito to rename
; $APPDATA\Piquito when it starts (model.rs, data_dir). _?= runs
; the uninstaller in place, so that ExecWait waits for it, and leaves the
; uninstaller itself to delete after. That delete is tried for up to 5 s: on
; the X2 Elite (rc.2, 2026-12-13) the file was still held just after ExecWait
; returned, likely by the old x64 uninstaller still exiting under emulation
; or by Defender's scan of it. That left the old folder with that one file,
; which deleted a minute later with nothing holding it. The 9950X never held it.
!macro NSIS_HOOK_PREINSTALL
  ; the template's registers, as they were
  Push $R0
  Push $R1
  ReadRegStr $R0 SHCTX "Software\Microsoft\Windows\CurrentVersion\Uninstall\pktito" "InstallLocation"
  ; written in quotes
  StrCpy $R1 $R0 1
  ${If} $R1 == '"'
    StrCpy $R0 $R0 "" 1
    StrCpy $R0 $R0 -1
  ${EndIf}
  ${If} $R0 != ""
  ${AndIf} ${FileExists} "$R0\uninstall.exe"
    ExecWait '"$R0\uninstall.exe" /S _?=$R0'
    StrCpy $R1 0
    ${Do}
      ClearErrors
      Delete "$R0\uninstall.exe"
      ${IfNot} ${Errors}
        ${Break}
      ${EndIf}
      IntOp $R1 $R1 + 1
      ${If} $R1 >= 10
        ${Break}
      ${EndIf}
      Sleep 500
    ${Loop}
    RMDir "$R0"
  ${EndIf}
  Pop $R1
  Pop $R0
!macroend

!macro NSIS_HOOK_POSTINSTALL
  WriteRegStr SHCTX "Software\Classes\.pkf" "" "pktito.model"
  WriteRegStr SHCTX "Software\Classes\pktito.model" "" "Piquito model"
  WriteRegStr SHCTX "Software\Classes\pktito.model\DefaultIcon" "" "$INSTDIR\model.ico"
  WriteRegStr SHCTX "Software\Classes\pktito.model\shell\open\command" "" '"$INSTDIR\${MAINBINARYNAME}.exe" "%1"'
  ; SHCNE_ASSOCCHANGED, SHCNF_FLUSH: Explorer draws the new icon now
  System::Call "shell32::SHChangeNotify(i,i,i,i) (0x08000000, 0x1000, 0, 0)"
  nsExec::Exec '${PIQUITO_POWERSHELL} -File "$INSTDIR\path.ps1" -Action add -Dir "$INSTDIR"'
  Pop $0
  SendMessage ${HWND_BROADCAST} ${WM_SETTINGCHANGE} 0 "STR:Environment" /TIMEOUT=5000
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  nsExec::Exec '${PIQUITO_POWERSHELL} -File "$INSTDIR\path.ps1" -Action remove -Dir "$INSTDIR"'
  Pop $0
  SendMessage ${HWND_BROADCAST} ${WM_SETTINGCHANGE} 0 "STR:Environment" /TIMEOUT=5000
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ReadRegStr $R0 SHCTX "Software\Classes\.pkf" ""
  ${If} $R0 == "pktito.model"
    DeleteRegKey SHCTX "Software\Classes\.pkf"
  ${EndIf}
  DeleteRegKey SHCTX "Software\Classes\pktito.model"
  System::Call "shell32::SHChangeNotify(i,i,i,i) (0x08000000, 0x1000, 0, 0)"
!macroend
