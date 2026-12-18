Unicode true
RequestExecutionLevel user
AllowSkipFiles off
Name "Ciacco ${VERSION}"
OutFile "${OUTPUT}"
InstallDir "$LOCALAPPDATA\Programs\Ciacco-v5"
!define REGKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\Ciacco-v5"
Page instfiles
UninstPage uninstConfirm
UninstPage instfiles

Function .onInit
    # NSIS can skip deep payload paths in silent mode without failing the process.
    # The packager supplies the longest relative file/directory budget.
    StrLen $0 "$INSTDIR"
    IntOp $0 $0 + ${PAYLOAD_PATH_BUDGET}
    IntCmp $0 259 path_ok path_ok
    IfSilent path_error
    MessageBox MB_ICONSTOP|MB_OK "Usa una carpeta con una ruta corta para instalar Ciacco."
path_error:
    SetErrorLevel 2
    Abort
path_ok:
FunctionEnd

Section
    ClearErrors
    SetOutPath "$INSTDIR"
    IfErrors install_error
    File /r "${PAYLOAD}\*"
    IfErrors install_error
    WriteUninstaller "$INSTDIR\Uninstall.exe"
    IfErrors install_error
    CreateShortcut "$SMPROGRAMS\Ciacco v5.lnk" "$INSTDIR\ciacco_desktop.exe"
    WriteRegStr HKCU "${REGKEY}" "DisplayName" "Ciacco v5"
    WriteRegStr HKCU "${REGKEY}" "DisplayVersion" "${VERSION}"
    WriteRegStr HKCU "${REGKEY}" "DisplayIcon" "$INSTDIR\ciacco_desktop.exe"
    WriteRegStr HKCU "${REGKEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
    Goto install_done
install_error:
    SetErrorLevel 2
    Abort "No se pudo escribir el paquete completo. Cierra Ciacco y vuelve a intentarlo."
install_done:
SectionEnd

Section "Uninstall"
    Delete "$SMPROGRAMS\Ciacco v5.lnk"
    !include "${REMOVE_LIST}"
    Delete "$INSTDIR\Uninstall.exe"
    RMDir "$INSTDIR"
    DeleteRegKey HKCU "${REGKEY}"
SectionEnd
