!macro NSIS_HOOK_PREUNINSTALL
  ${If} $DeleteAppDataCheckboxState = 1
  ${AndIf} $UpdateMode <> 1
    !insertmacro CheckIfAppIsRunning "$INSTDIR\${MAINBINARYNAME}.exe" "${PRODUCTNAME}"
    ${If} ${Silent}
      nsExec::Exec '"$INSTDIR\bridge-host.exe" erase --yes'
    ${Else}
      nsExec::Exec '"$INSTDIR\bridge-host.exe" erase --yes --box'
    ${EndIf}
    Pop $0
    ${If} $0 == "error"
      MessageBox MB_OK|MB_ICONINFORMATION "Não consegui apagar os dados da Bridge. Eles ficam em $APPDATA\KiwiBridge." /SD IDOK
    ${EndIf}
    ${If} $0 != "0"
    ${AndIf} $0 != "6"
      StrCpy $DeleteAppDataCheckboxState 0
    ${EndIf}
  ${EndIf}
!macroend
