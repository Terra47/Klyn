# Revisão de `unsafe` (Fase 3)

Estado: **autorrevisão feita; revisão independente pendente** (recomendado antes do Portão 1 público).

Regras do workspace: `unsafe_op_in_unsafe_fn = deny`, `unwrap`/`expect` = deny. Verificado em
2026-11-02: todo bloco `unsafe` tem comentário `SAFETY` nas linhas imediatamente acima (script
simples sobre o código-fonte; ver abaixo como repetir).

| Módulo | Para que usa `unsafe` | Invariantes que sustentam |
| --- | --- | --- |
| `klyn-platform-windows/pdh.rs` | Contadores PDH (abrir/coletar/fechar) | Handle aberto em `new`, fechado só no `Drop`; buffers locais com tamanhos corretos |
| `.../sysinfo.rs` | `GlobalMemoryStatusEx`, `GetTickCount64`, volumes | Estruturas locais com `dwLength`; strings terminadas em zero que vivem durante a chamada |
| `.../processes.rs` | Snapshot de processos, `OpenProcess`, nome/memória | Handles em `Owned` (fecha no `Drop`); `dwSize` preenchido; erros viram `Access::Denied`/`Unavailable` |
| `.../registry.rs` | Leitura de chaves e valores | `Key` fecha a chave no `Drop`; duas chamadas (tamanho, depois dados) com buffer do tamanho informado |
| `.../services.rs` | SCM: enumerar e consultar configuração | Buffers `u64` (alinhamento); `count` entradas preenchidas pelo SCM; strings válidas durante a enumeração |
| `.../identity.rs` | Tokens, SIDs, caminho do executável | Buffer `u64` para `TOKEN_USER`; memória do `ConvertSidToStringSidW` liberada uma vez com `LocalFree` |
| `.../safe_delete.rs` | Abrir sem seguir reparse points, caminho real pelo handle, apagar pelo handle | `Handle` fecha no `Drop`; `FILE_DISPOSITION_INFO_EX` do tamanho exato; **nenhuma ação por nome após a abertura** |
| `.../elevation.rs` | Pipe com ACL, `ShellExecuteExW`, `ConnectNamedPipe` | Descritor de segurança liberado após criar o pipe; handle do pipe pertence ao `File` e vive mais que a thread de conexão |
| `klyn-helper/windows_main.rs` | `GetNamedPipeServerProcessId` | Handle emprestado do `File` aberto, vivo durante a chamada |

## Pontos que merecem olho humano

1. `elevation.rs`: a thread de `ConnectNamedPipe` usa o handle como inteiro. O `File` do pipe só é
   solto depois que a thread responde (ou é destravada conectando ao próprio pipe).
2. `safe_delete.rs`: a recursão enumera com `std::fs::read_dir` no caminho **real** do pai e
   revalida cada filho; ainda há uma janela entre listar e abrir o filho, mas cada filho passa
   pela checagem de caminho real pelo handle, então uma troca vira `TargetChanged`.
3. `services.rs`: conversão `*const ENUM_SERVICE_STATUS_PROCESSW` sobre buffer `Vec<u64>`.

## Como repetir a checagem de comentários

```
python3 - <<'PY'
import re, glob
for f in glob.glob('crates/**/*.rs', recursive=True) + glob.glob('apps/**/*.rs', recursive=True):
    L = open(f).read().split('\n')
    for i, l in enumerate(L):
        if re.search(r'\bunsafe\b', l) and not l.strip().startswith('//') and 'unsafe_op' not in l:
            if 'SAFETY' not in '\n'.join(L[max(0, i-4):i+1]):
                print(f, i+1, l.strip())
PY
```
