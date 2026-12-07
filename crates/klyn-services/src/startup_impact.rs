//! Impacto medido dos itens de inicialização: soma o que os processos em execução deste
//! mesmo programa consomem agora (memória e CPU acumulada desde que iniciaram). É uma
//! medição do que está rodando, não uma previsão do custo na inicialização do Windows;
//! item que não está rodando não tem medição (nunca é preenchido com zero).

use klyn_platform::model::{Access, ProcessInfo, StartupItem};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartupImpact {
    pub item_id: String,
    pub processes: u32,
    /// Soma da memória em uso (working set) dos processos, em bytes.
    pub working_set_bytes: u64,
    /// CPU acumulada pelos processos desde que iniciaram, em milissegundos.
    pub cpu_time_ms: u64,
}

fn normalize(path: &str) -> String {
    path.trim()
        .trim_matches('"')
        .replace('/', "\\")
        .to_lowercase()
}

/// Mede cada item que tem pelo menos um processo em execução com o mesmo caminho de
/// executável. Processos sem caminho legível (acesso negado) não entram.
pub fn measure(items: &[StartupItem], processes: &[ProcessInfo]) -> Vec<StartupImpact> {
    let mut out = Vec::new();
    for item in items {
        let Some(exe) = klyn_platform::exe_of_command(&item.command) else {
            continue;
        };
        let exe = normalize(&exe);
        let mut impact = StartupImpact {
            item_id: item.id.clone(),
            processes: 0,
            working_set_bytes: 0,
            cpu_time_ms: 0,
        };
        for p in processes {
            let Access::Available(path) = &p.path else {
                continue;
            };
            if normalize(path) != exe {
                continue;
            }
            impact.processes += 1;
            if let Access::Available(ws) = p.working_set_bytes {
                impact.working_set_bytes += ws;
            }
            if let Access::Available(cpu) = p.cpu_time_100ns {
                impact.cpu_time_ms += cpu / 10_000;
            }
        }
        if impact.processes > 0 {
            out.push(impact);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use klyn_platform::model::{SignatureStatus, StartupSource};

    fn item(id: &str, command: &str) -> StartupItem {
        StartupItem {
            id: id.into(),
            name: id.into(),
            command: command.into(),
            source: StartupSource::RunKeyUser,
            enabled: true,
            publisher: None,
            signature: SignatureStatus::Unknown,
        }
    }
    fn proc(path: Access<String>, ws: u64, cpu_100ns: u64) -> ProcessInfo {
        ProcessInfo {
            pid: 10,
            parent_pid: Access::Denied,
            image_name: "x.exe".into(),
            path,
            working_set_bytes: Access::Available(ws),
            private_bytes: Access::Denied,
            threads: Access::Denied,
            cpu_time_100ns: Access::Available(cpu_100ns),
        }
    }

    #[test]
    fn sums_matching_processes_case_insensitively() {
        let items = [item("a", r#""C:\Apps\Foo.exe" --tray"#)];
        let procs = [
            proc(
                Access::Available(r"c:\apps\foo.EXE".into()),
                100,
                20_000_000,
            ),
            proc(Access::Available(r"C:\Apps\Foo.exe".into()), 50, 10_000_000),
            proc(Access::Available(r"C:\Outro\Bar.exe".into()), 999, 1),
        ];
        let r = measure(&items, &procs);
        assert_eq!(
            r,
            vec![StartupImpact {
                item_id: "a".into(),
                processes: 2,
                working_set_bytes: 150,
                cpu_time_ms: 3000,
            }]
        );
    }

    #[test]
    fn not_running_or_unreadable_path_has_no_measurement() {
        let items = [item("a", r"C:\Apps\Foo.exe")];
        let procs = [
            proc(Access::Denied, 100, 1),
            proc(Access::Available(r"C:\x.exe".into()), 5, 5),
        ];
        assert!(measure(&items, &procs).is_empty());
        assert!(measure(&items, &[]).is_empty());
    }

    #[test]
    fn command_without_program_is_skipped() {
        let items = [item("a", "")];
        assert!(measure(&items, &[proc(Access::Available(String::new()), 1, 1)]).is_empty());
    }
}
