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
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro BRIDGE_WAITS_FOR_HOST
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro BRIDGE_WAITS_FOR_HOST
!macroend
