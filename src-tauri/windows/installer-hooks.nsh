; Onyx is a rename of Typr: preserve app data and remove the old installation
; through its own updater-aware uninstaller, never by deleting arbitrary folders.
!macro NSIS_HOOK_PREINSTALL
  ReadRegStr $0 SHCTX "Software\Microsoft\Windows\CurrentVersion\Uninstall\Typr" "DisplayName"
  ReadRegStr $1 SHCTX "Software\Microsoft\Windows\CurrentVersion\Uninstall\Typr" "Publisher"
  ReadRegStr $2 SHCTX "Software\Microsoft\Windows\CurrentVersion\Uninstall\Typr" "MainBinaryName"
  ${If} $0 == "Typr"
  ${AndIf} $1 == "typr"
  ${AndIf} $2 == "typr.exe"
    !insertmacro CheckIfAppIsRunning "typr.exe" "Typr"
    ReadRegStr $0 SHCTX "Software\Microsoft\Windows\CurrentVersion\Uninstall\Typr" "UninstallString"
    ${If} $0 != ""
      ClearErrors
      ExecWait '$0 /S /UPDATE' $1
      ${If} ${Errors}
        Abort "Close Typr and run the Onyx installer again. The previous installation could not be updated."
      ${EndIf}
      ${If} $1 != 0
        Abort "The previous Typr installation could not be updated. Run its uninstaller, keeping application data, then retry."
      ${EndIf}
      ; /UPDATE intentionally preserves the old startup entry; Onyx recreates it.
      DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Typr"
    ${EndIf}
  ${EndIf}
  ClearErrors
!macroend

; Older all-in-one builds installed these files directly under binaries.
; Delete only Typr's known legacy runtime files after the new CPU runtime is
; installed. The optional GPU runtime lives in app data and survives upgrades.
!macro NSIS_HOOK_POSTINSTALL
  Delete "$INSTDIR\whisper-cpp-cuda.exe"
  Delete "$INSTDIR\whisper-server-cuda.exe"
  Delete "$INSTDIR\binaries\cublas64_12.dll"
  Delete "$INSTDIR\binaries\cublasLt64_12.dll"
  Delete "$INSTDIR\binaries\cudart64_12.dll"
  Delete "$INSTDIR\binaries\ggml-cuda.dll"
  Delete "$INSTDIR\binaries\ggml-base.dll"
  Delete "$INSTDIR\binaries\ggml.dll"
  Delete "$INSTDIR\binaries\whisper.dll"
  Delete "$INSTDIR\binaries\llama.dll"
  Delete "$INSTDIR\binaries\parakeet.dll"
  Delete "$INSTDIR\binaries\SDL2.dll"
  Delete "$INSTDIR\binaries\nvblas64_12.dll"
  Delete "$INSTDIR\binaries\nvrtc64_120_0.dll"
  Delete "$INSTDIR\binaries\nvrtc-builtins64_124.dll"
  Delete "$INSTDIR\binaries\ggml-cpu-alderlake.dll"
  Delete "$INSTDIR\binaries\ggml-cpu-cannonlake.dll"
  Delete "$INSTDIR\binaries\ggml-cpu-cascadelake.dll"
  Delete "$INSTDIR\binaries\ggml-cpu-haswell.dll"
  Delete "$INSTDIR\binaries\ggml-cpu-icelake.dll"
  Delete "$INSTDIR\binaries\ggml-cpu-sandybridge.dll"
  Delete "$INSTDIR\binaries\ggml-cpu-skylakex.dll"
  Delete "$INSTDIR\binaries\ggml-cpu-sse42.dll"
  Delete "$INSTDIR\binaries\ggml-cpu-x64.dll"
!macroend
