; What Loudio changes in the installer Tauri makes: double-clicking it is the
; only click. It asks nothing, shows its progress, and opens Loudio when done.
; Someone who wants another folder starts it with /D=C:\their\folder.

Var OneClick

; In the place of the first page, where the variables it uses are known.
!macroundef MUI_PAGE_WELCOME
!macro MUI_PAGE_WELCOME
  !define MUI_UNICON "${INSTALLERICON}"
  !undef MUI_PAGE_CUSTOMFUNCTION_PRE
  Function SkipThePages
    ; An update started by Loudio itself says what it wants.
    ${If} $PassiveMode <> 1
      StrCpy $OneClick 1
      StrCpy $PassiveMode 1
      ; Until the page that would otherwise uninstall the same version first,
      ; its shortcuts and start at login included.
      StrCpy $UpdateMode 1
    ${EndIf}
  FunctionEnd
!macroend

; In the place of the page that asks for a folder, which comes after that one.
!macroundef MUI_PAGE_DIRECTORY
!macro MUI_PAGE_DIRECTORY
  !undef MUI_PAGE_CUSTOMFUNCTION_PRE
  Page custom EndOfThePages
  Function EndOfThePages
    ${If} $OneClick = 1
      StrCpy $UpdateMode 0
    ${EndIf}
    Abort
  FunctionEnd
!macroend
!define MUI_CUSTOMFUNCTION_GUIINIT SkipThePages

; Not asking must not mean closing a Loudio that is in use without a word.
!macro NSIS_HOOK_PREINSTALL
  ${If} $OneClick = 1
    ReadRegStr $R1 SHCTX "${UNINSTKEY}" "DisplayVersion"
    ${If} $R1 != ""
      nsis_tauri_utils::SemverCompare "${VERSION}" $R1
      Pop $R0
      ${If} $R0 = -1
        MessageBox MB_YESNO|MB_ICONEXCLAMATION|MB_DEFBUTTON2 "A newer Loudio ($R1) is installed. Put the older ${VERSION} in its place?" IDYES older_loudio
        Quit
        older_loudio:
      ${EndIf}
    ${EndIf}
    nsis_tauri_utils::FindProcessCurrentUser "${MAINBINARYNAME}.exe"
    Pop $R0
    ${If} $R0 = 0
      MessageBox MB_OKCANCEL|MB_ICONINFORMATION "Loudio is open. It closes now to be updated, and opens again by itself.$\n$\nIf it is taking notes, press Cancel and stop them first." IDOK close_loudio
      Quit
      close_loudio:
    ${EndIf}
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ${If} $OneClick = 1
    Call RunMainBinary
  ${EndIf}
!macroend

!macro DeleteSpeechModel name
  Delete "$APPDATA\${BUNDLEID}\runtime\models\ggml-${name}.bin"
!macroend

; What Loudio downloaded is of no use without it, and takes gigabytes. Notes,
; History and settings stay unless their box is ticked, and so does a speech
; model that the person put there. An installer that replaces a version runs
; this in passive mode, and Loudio then still needs it all.
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
  ${AndIf} $PassiveMode <> 1
    SetShellVarContext current
    RMDir /r "$APPDATA\${BUNDLEID}\runtime\ffmpeg"
    RMDir /r "$APPDATA\${BUNDLEID}\runtime\llama"
    !insertmacro DeleteSpeechModel "tiny"
    !insertmacro DeleteSpeechModel "base"
    !insertmacro DeleteSpeechModel "base.en"
    !insertmacro DeleteSpeechModel "small"
    !insertmacro DeleteSpeechModel "small.en"
    !insertmacro DeleteSpeechModel "medium"
    !insertmacro DeleteSpeechModel "medium.en"
    !insertmacro DeleteSpeechModel "large-v3"
    !insertmacro DeleteSpeechModel "large-v3-turbo"
    !insertmacro DeleteSpeechModel "large-v3-turbo-q5_0"
    Delete "$APPDATA\${BUNDLEID}\runtime\models\*.part*"
    RMDir /r "$APPDATA\${BUNDLEID}\runtime\models\rewrite"
    RMDir "$APPDATA\${BUNDLEID}\runtime\models"
    RMDir /r "$APPDATA\${BUNDLEID}\runtime\python"
    RMDir /r "$APPDATA\${BUNDLEID}\runtime\python-venv"
    RMDir /r "$APPDATA\${BUNDLEID}\runtime\speakers"
    RMDir /r "$APPDATA\${BUNDLEID}\runtime\whisper-cpp"
    ; What a download that was broken off left.
    Delete "$APPDATA\${BUNDLEID}\runtime\*.part*"
    RMDir /r "$APPDATA\${BUNDLEID}\runtime\ffmpeg.new"
    RMDir /r "$APPDATA\${BUNDLEID}\runtime\ffmpeg.old"
    RMDir /r "$APPDATA\${BUNDLEID}\runtime\whisper-cpp.new"
    RMDir /r "$APPDATA\${BUNDLEID}\runtime\whisper-cpp.old"
    RMDir /r "$APPDATA\${BUNDLEID}\runtime\python.new"
    RMDir /r "$APPDATA\${BUNDLEID}\runtime\python.old"
  ${EndIf}
!macroend
