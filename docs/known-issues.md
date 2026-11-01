# Problemas conhecidos

| Data | Área | Descrição | Estado |
| --- | --- | --- | --- |
| 2026-11-01 | store | `rusqlite_migration` 2.6 exige `rusqlite` 0.40; fixado em 0.40 em vez do 0.41 | Aberto: reavaliar quando houver versão compatível |
| 2026-11-01 | CPU Windows | Leitura via PDH validada só pelo CI (runner Windows) e por compilação cruzada; ainda não conferida contra o Gerenciador de Tarefas na máquina do Terra | Aberto até teste manual no Windows 10 |
