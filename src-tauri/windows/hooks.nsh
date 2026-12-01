!include "LogicLib.nsh"
!include "FileFunc.nsh"
!include "x64.nsh"

!macro NSIS_HOOK_PREINSTALL
  ${IfNot} ${RunningX64}
    MessageBox MB_OK|MB_ICONSTOP "VoiceMorph requires Windows 10/11 x64."
    Abort
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ; Interactive consent is explicit. /S installs only VoiceMorph unless /VBCABLE is supplied.
  IfSilent vm_cable_silent vm_cable_prompt
  vm_cable_silent:
    ${GetParameters} $R0
    ClearErrors
    ${GetOptions} $R0 "/VBCABLE" $R1
    IfErrors vm_cable_done
    StrCpy $R2 "-Silent"
    Goto vm_cable_install
  vm_cable_prompt:
    MessageBox MB_YESNO|MB_ICONQUESTION "Install VB-CABLE Virtual Audio Device by VB-Audio? It connects processed VoiceMorph audio to the CABLE Output microphone used in Discord/OBS. VB-CABLE is donationware; all participations are welcome: https://www.vb-cable.com. Read THIRD_PARTY_NOTICES.md and the original readme in the installed vbcable folder. Administrator access and a Windows restart are required. The vendor may change Windows default audio devices during setup; check Sound Settings afterwards. Existing shared drivers will be retained." /SD IDNO IDNO vm_cable_done
    StrCpy $R2 ""
  vm_cable_install:
    DetailPrint "Verifying bundled VB-CABLE; logs: ProgramData\VoiceMorph\installer-logs"
    ClearErrors
    ExecWait '"$SYSDIR\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -ExecutionPolicy Bypass -File "$INSTDIR\installer\install-vbcable.ps1" -Root "$INSTDIR\vbcable" $R2' $R0
    ${If} ${Errors}
      StrCpy $R0 1
      DetailPrint "Could not start the VB-CABLE verification script."
    ${EndIf}
    ${If} $R0 == 3010
      SetRebootFlag true
    ${ElseIf} $R0 != 0
      DetailPrint "VB-CABLE installation failed. See ProgramData\VoiceMorph\installer-logs."
      IfSilent +2
      MessageBox MB_OK|MB_ICONEXCLAMATION "VB-CABLE installation failed or needs repair. VoiceMorph is installed. See ProgramData\VoiceMorph\installer-logs; restart Windows and rescan."
      SetErrorLevel 1
    ${EndIf}
  vm_cable_done:
!macroend

; Intentionally no uninstall hook: VB-CABLE is a shared third-party driver.
