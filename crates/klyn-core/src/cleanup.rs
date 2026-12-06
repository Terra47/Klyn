//! Categorias de limpeza documentadas (Fase 6). Só o que está nesta lista pode virar candidato
//! à limpeza; qualquer outra pasta fica de fora. Cada categoria diz onde procurar, se é só um
//! tipo de arquivo e se exige elevação. O núcleo não toca o disco: só descreve e resolve caminhos.

/// Restringe uma categoria a arquivos cujo nome começa e termina com os trechos dados
/// (sem diferenciar maiúsculas de minúsculas). Subpastas não entram.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NameFilter {
    pub prefix: &'static str,
    pub suffix: &'static str,
}

impl NameFilter {
    pub fn matches(&self, file_name: &str) -> bool {
        let n = file_name.to_lowercase();
        n.starts_with(self.prefix) && n.ends_with(self.suffix)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CleanupCategory {
    /// Código estável (a interface traduz nome e descrição a partir dele).
    pub id: &'static str,
    /// Pasta de origem, com variável de ambiente no começo (`%TEMP%`, `%LOCALAPPDATA%`, `%SystemRoot%`).
    pub root: &'static str,
    /// Se presente, só arquivos que casam entram (direto na pasta, sem descer).
    pub only_files: Option<NameFilter>,
    /// Precisa de execução elevada (pastas do sistema).
    pub needs_elevation: bool,
}

/// Lista documentada. Para incluir outra categoria é preciso alterar este arquivo e o guia.
pub const CATEGORIES: &[CleanupCategory] = &[
    CleanupCategory {
        id: "user_temp",
        root: "%TEMP%",
        only_files: None,
        needs_elevation: false,
    },
    CleanupCategory {
        id: "crash_dumps",
        root: "%LOCALAPPDATA%\\CrashDumps",
        only_files: None,
        needs_elevation: false,
    },
    CleanupCategory {
        id: "error_reports",
        root: "%LOCALAPPDATA%\\Microsoft\\Windows\\WER",
        only_files: None,
        needs_elevation: false,
    },
    CleanupCategory {
        id: "shader_cache",
        root: "%LOCALAPPDATA%\\D3DSCache",
        only_files: None,
        needs_elevation: false,
    },
    CleanupCategory {
        id: "thumbnail_cache",
        root: "%LOCALAPPDATA%\\Microsoft\\Windows\\Explorer",
        only_files: Some(NameFilter {
            prefix: "thumbcache_",
            suffix: ".db",
        }),
        needs_elevation: false,
    },
    CleanupCategory {
        id: "windows_temp",
        root: "%SystemRoot%\\Temp",
        only_files: None,
        needs_elevation: true,
    },
];

pub fn category(id: &str) -> Option<&'static CleanupCategory> {
    CATEGORIES.iter().find(|c| c.id == id)
}

impl CleanupCategory {
    /// Troca a variável de ambiente do começo de `root` pelo valor dado por `env`.
    /// Sem a variável (ou com valor vazio) a categoria não se aplica: devolve `None`.
    pub fn resolve(&self, env: &dyn Fn(&str) -> Option<String>) -> Option<String> {
        let rest = self.root.strip_prefix('%')?;
        let (var, tail) = rest.split_once('%')?;
        let base = env(var).filter(|v| !v.trim().is_empty())?;
        Some(format!("{}{tail}", base.trim_end_matches(['\\', '/'])))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::policy::{Policy, PolicyContext, Verdict};

    fn env(name: &str) -> Option<String> {
        match name {
            "TEMP" => Some("C:\\Users\\Ana\\AppData\\Local\\Temp".into()),
            "LOCALAPPDATA" => Some("C:\\Users\\Ana\\AppData\\Local\\".into()),
            "SystemRoot" => Some("C:\\Windows".into()),
            _ => None,
        }
    }

    #[test]
    fn every_category_resolves_to_a_path_the_policy_allows() {
        let policy = Policy::new(PolicyContext {
            current_user: "Ana".into(),
            own_pid: 1,
        });
        for c in CATEGORIES {
            let path = c.resolve(&env).expect(c.id);
            // O que seria apagado fica dentro da pasta: o policy avalia um item dentro dela.
            let item = format!("{path}\\item");
            assert_eq!(
                policy.check_path(&item),
                Verdict::Allow,
                "{} -> {item}",
                c.id
            );
        }
    }

    #[test]
    fn missing_variable_means_category_does_not_apply() {
        let none = |_: &str| None;
        assert!(CATEGORIES.iter().all(|c| c.resolve(&none).is_none()));
        let empty = |_: &str| Some("  ".to_owned());
        assert!(CATEGORIES[0].resolve(&empty).is_none());
    }

    #[test]
    fn trailing_slash_is_not_doubled() {
        let p = category("crash_dumps").unwrap().resolve(&env).unwrap();
        assert_eq!(p, "C:\\Users\\Ana\\AppData\\Local\\CrashDumps");
    }

    #[test]
    fn thumbnail_filter_only_matches_thumbcache_db() {
        let f = category("thumbnail_cache").unwrap().only_files.unwrap();
        assert!(f.matches("thumbcache_256.db"));
        assert!(f.matches("ThumbCache_idx.DB"));
        assert!(!f.matches("iconcache_256.db"));
        assert!(!f.matches("thumbcache_256.txt"));
    }

    #[test]
    fn only_system_folders_need_elevation_and_ids_are_unique() {
        let elevated: Vec<_> = CATEGORIES.iter().filter(|c| c.needs_elevation).collect();
        assert_eq!(elevated.len(), 1);
        assert_eq!(elevated[0].id, "windows_temp");
        let mut ids: Vec<_> = CATEGORIES.iter().map(|c| c.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), CATEGORIES.len());
    }
}
