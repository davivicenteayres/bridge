!macro BRIDGE_WAITS_FOR_HOST
  !insertmacro CheckIfAppIsRunning "$INSTDIR\${MAINBINARYNAME}.exe" "${PRODUCTNAME}"
  ${If} ${FileExists} "$INSTDIR\bridge-host.exe"
    StrCpy $R8 0
    ${DoUntil} $R8 >= 40
      ClearErrors
      FileOpen $R9 "$INSTDIR\bridge-host.exe" a
      ${IfNot} ${Errors}
        FileClose $R9
        ${ExitDo}
      ${EndIf}
      Sleep 500
      IntOp $R8 $R8 + 1
    ${Loop}
    ClearErrors
    !insertmacro CheckIfAppIsRunning "$INSTDIR\bridge-host.exe" "${PRODUCTNAME}"
    ClearErrors
    FileOpen $R9 "$INSTDIR\bridge-host.exe" a
    ${If} ${Errors}
      SetErrorLevel 2
      MessageBox MB_OK|MB_ICONSTOP "A Bridge ainda está em uso por outro programa. Nada foi trocado. Reinicie o computador e tente de novo." /SD IDOK
      Abort
    ${EndIf}
    FileClose $R9
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro BRIDGE_WAITS_FOR_HOST
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro BRIDGE_WAITS_FOR_HOST
!macroend
