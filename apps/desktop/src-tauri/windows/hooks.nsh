; Ganchos do instalador NSIS do Klyn (Tauri 2: bundle.windows.nsis.installerHooks).
; 1) Pergunta se o Klyn deve abrir sempre como administrador (padrao: NAO) e explica o motivo.
; 2) Depois de instalar ou desinstalar, avisa o Explorer que associacoes e icones mudaram
;    (SHCNE_ASSOCCHANGED), para o atalho e a barra de tarefas pararem de mostrar o icone antigo.

Var KlynRunAsAdmin

!macro NSIS_HOOK_PREINSTALL
  StrCpy $KlynRunAsAdmin "0"
  MessageBox MB_YESNO|MB_ICONQUESTION|MB_DEFBUTTON2 "Abrir o Klyn sempre como administrador?$\r$\n$\r$\nSem isso o Klyn funciona, mas algumas leituras e ajustes que o Windows protege (como temperaturas, saude dos discos e servicos) ficam limitados.$\r$\n$\r$\nO risco: o Klyn passa a rodar com permissoes altas e o Windows pede confirmacao (UAC) toda vez que ele abre.$\r$\n$\r$\nRecomendado: Nao. O Klyn pede permissao so quando precisar. Voce pode mudar isso depois em Configuracoes." /SD IDNO IDNO klyn_admin_done
  StrCpy $KlynRunAsAdmin "1"
  klyn_admin_done:
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ${If} $KlynRunAsAdmin == "1"
    WriteRegStr HKCU "Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers" "$INSTDIR\${MAINBINARYNAME}.exe" "~ RUNASADMIN"
  ${Else}
    DeleteRegValue HKCU "Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers" "$INSTDIR\${MAINBINARYNAME}.exe"
  ${EndIf}
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ; Remove a tarefa da limpeza automática (se existir) para não deixar agendamento órfão.
  nsExec::Exec 'schtasks.exe /Delete /TN "Klyn\Limpeza automatica" /F'
  Pop $0
  DeleteRegValue HKCU "Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers" "$INSTDIR\${MAINBINARYNAME}.exe"
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
!macroend
