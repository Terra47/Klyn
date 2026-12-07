; Ganchos do instalador NSIS do Klyn (Tauri 2: bundle.windows.nsis.installerHooks).
; Depois de instalar ou desinstalar, avisa o Explorer que associações e ícones mudaram
; (SHCNE_ASSOCCHANGED), para o atalho e a barra de tarefas pararem de mostrar o ícone antigo em cache.

!macro NSIS_HOOK_POSTINSTALL
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
!macroend
