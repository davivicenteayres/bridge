!macro BRIDGE_ERASES_ITS_DATA
  ${If} $DeleteAppDataCheckboxState = 1
  ${AndIf} $UpdateMode <> 1
    !insertmacro CheckIfAppIsRunning "$INSTDIR\${MAINBINARYNAME}.exe" "${PRODUCTNAME}"
    ${If} $LANGUAGE = ${LANG_PORTUGUESEBR}
      System::Call 'kernel32::SetEnvironmentVariable(t "BRIDGE_LANGUAGE", t "pt")'
    ${Else}
      System::Call 'kernel32::SetEnvironmentVariable(t "BRIDGE_LANGUAGE", t "en")'
    ${EndIf}
    ${If} ${Silent}
      nsExec::Exec '"$INSTDIR\bridge-host.exe" erase --yes'
    ${Else}
      nsExec::Exec '"$INSTDIR\bridge-host.exe" erase --yes --box'
    ${EndIf}
    Pop $0
    ${If} $0 == "error"
      ${If} $LANGUAGE = ${LANG_PORTUGUESEBR}
        MessageBox MB_OK|MB_ICONINFORMATION "Não consegui apagar os dados da Bridge. Eles ficam em $APPDATA\KiwiBridge." /SD IDOK
      ${Else}
        MessageBox MB_OK|MB_ICONINFORMATION "Bridge couldn't erase its data. It's still in $APPDATA\KiwiBridge." /SD IDOK
      ${EndIf}
    ${EndIf}
    ${If} $0 != "0"
    ${AndIf} $0 != "6"
      StrCpy $DeleteAppDataCheckboxState 0
    ${EndIf}
  ${EndIf}
!macroend

!macro BRIDGE_WAITS_FOR_HOST
  !insertmacro CheckIfAppIsRunning "$INSTDIR\${MAINBINARYNAME}.exe" "${PRODUCTNAME}"
  StrCpy $R7 0
  ${If} ${FileExists} "$INSTDIR\bridge-host.exe"
    SetFileAttributes "$INSTDIR\bridge-host.exe" NORMAL
    StrCpy $R7 1
    StrCpy $R8 0
    ${DoUntil} $R8 >= 41
      ${If} $R8 = 40
        !insertmacro RestartManager_StartSession $RestartManagerSession
        ${If} $RestartManagerSession != ""
          !insertmacro RestartManager_RegisterFile $RestartManagerSession "$INSTDIR\bridge-host.exe"
          ${If} $0 = 0
            System::Call 'RSTRTMGR::RmShutdown(p $RestartManagerSession, i ${RmForceShutdown}, p 0) i .r0'
          ${EndIf}
          !insertmacro RestartManager_EndSession $RestartManagerSession
        ${EndIf}
      ${EndIf}
      ClearErrors
      FileOpen $R9 "$INSTDIR\bridge-host.exe" a
      ${IfNot} ${Errors}
        FileClose $R9
        StrCpy $R7 0
        ${ExitDo}
      ${EndIf}
      Sleep 500
      IntOp $R8 $R8 + 1
    ${Loop}
    ClearErrors
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTINSTALL
  WriteRegStr HKCU "${MANUPRODUCTKEY}" "Installer Language" $LANGUAGE
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro BRIDGE_WAITS_FOR_HOST
  ${If} $R7 = 1
    SetErrorLevel 2
    ${If} $LANGUAGE = ${LANG_PORTUGUESEBR}
      MessageBox MB_OK|MB_ICONSTOP "A Bridge ainda está em uso por outro programa. Nada foi trocado. Reinicie o computador e tente de novo." /SD IDOK
    ${Else}
      MessageBox MB_OK|MB_ICONSTOP "Bridge is still in use by another program. Nothing was changed. Restart the computer and try again." /SD IDOK
    ${EndIf}
    Abort
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro BRIDGE_ERASES_ITS_DATA
  !insertmacro BRIDGE_WAITS_FOR_HOST
  ${If} $R7 = 1
    ${If} $LANGUAGE = ${LANG_PORTUGUESEBR}
      MessageBox MB_OK|MB_ICONINFORMATION "Um arquivo da Bridge está preso por outro programa e pode ficar neste computador: $INSTDIR\bridge-host.exe. O resto sai agora, e pode apagar esse à mão depois de reiniciar." /SD IDOK
    ${Else}
      MessageBox MB_OK|MB_ICONINFORMATION "Another program is holding a Bridge file, and it may stay on this computer: $INSTDIR\bridge-host.exe. Everything else is removed now, and you can delete that file yourself after restarting." /SD IDOK
    ${EndIf}
  ${EndIf}
!macroend
