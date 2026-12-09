//! Categorias de limpeza documentadas. Só o que está nesta lista pode virar candidato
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

/// Código da pasta Downloads. Fica fora da lista manual "Candidatos à limpeza".
pub const DOWNLOADS: &str = "downloads";

/// Lista documentada. Para incluir outra categoria é preciso alterar este arquivo e o KLYN_GUIDE.md.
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
    // Pasta pessoal: só a limpeza automática a usa (opt-in, idade mínima longa, sempre quarentena).
    CleanupCategory {
        id: DOWNLOADS,
        root: "%USERPROFILE%\\Downloads",
        only_files: None,
        needs_elevation: false,
    },
    CleanupCategory {
        id: "windows_temp",
        root: "%SystemRoot%\\Temp",
        only_files: None,
        needs_elevation: true,
    },
];

/// Código da limpeza de arquivos escolhidos pela pessoa (pesquisa e varredura). Não é uma pasta
/// fixa: cada item é validado pela política de caminhos (sistema e pastas pessoais ficam de fora).
pub const USER_FILES: &str = "user_files";

/// Para onde vai o que a limpeza remove. O padrão é sempre a quarentena (restaurável).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CleanupDestination {
    #[default]
    Quarantine,
    /// Lixeira do Windows: o usuário restaura pelo Explorer, não pelo Klyn.
    Recycle,
    /// Exclusão permanente: sem volta. Só vale se o usuário habilitar nas Configurações.
    Permanent,
}

impl CleanupDestination {
    pub const ALL: [Self; 3] = [Self::Quarantine, Self::Recycle, Self::Permanent];

    pub fn code(self) -> &'static str {
        match self {
            Self::Quarantine => "quarantine",
            Self::Recycle => "recycle",
            Self::Permanent => "permanent",
        }
    }

    /// Código desconhecido ou ausente volta ao padrão seguro (quarentena).
    pub fn from_code(code: Option<&str>) -> Self {
        Self::ALL
            .into_iter()
            .find(|d| Some(d.code()) == code)
            .unwrap_or_default()
    }
}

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

/// Por que um item pedido não pertence à categoria.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotInCategory {
    /// A categoria não se aplica neste sistema (variável de ambiente ausente).
    CategoryUnavailable,
    /// Caminho inválido ou ambíguo (relativo, UNC, `..` que escapa, nome 8.3...).
    InvalidPath,
    /// O caminho não está dentro da pasta da categoria, ou é a própria pasta.
    Outside,
    /// Categoria só de certos arquivos e o item não é um deles.
    FilterMismatch,
}

impl CleanupCategory {
    /// Confere se `item` é uma entrada **direta** da pasta da categoria (arquivo ou pasta inteira)
    /// e, quando há filtro, se o nome casa. É a barreira de "nada fora das categorias é tocado":
    /// qualquer pedido de limpeza passa por aqui antes de virar plano.
    pub fn check_item(
        &self,
        item: &str,
        env: &dyn Fn(&str) -> Option<String>,
    ) -> Result<(), NotInCategory> {
        use crate::path::NormalizedPath;
        let root = self
            .resolve(env)
            .ok_or(NotInCategory::CategoryUnavailable)?;
        let root = NormalizedPath::parse(&root).map_err(|_| NotInCategory::InvalidPath)?;
        let item_n = NormalizedPath::parse(item).map_err(|_| NotInCategory::InvalidPath)?;
        let (rc, ic) = (root.components(), item_n.components());
        if root.drive() != item_n.drive() || ic.len() != rc.len() + 1 || ic[..rc.len()] != *rc {
            return Err(NotInCategory::Outside);
        }
        if let Some(filter) = self.only_files {
            let name = ic.last().map_or("", String::as_str);
            if !filter.matches(name) {
                return Err(NotInCategory::FilterMismatch);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn destination_defaults_to_quarantine_and_round_trips() {
        use super::CleanupDestination as D;
        assert_eq!(D::from_code(None), D::Quarantine);
        assert_eq!(D::from_code(Some("lixo")), D::Quarantine);
        for d in D::ALL {
            assert_eq!(D::from_code(Some(d.code())), d);
        }
    }

    use super::*;
    use crate::policy::{Policy, PolicyContext, Verdict};

    fn env(name: &str) -> Option<String> {
        match name {
            "TEMP" => Some("C:\\Users\\Ana\\AppData\\Local\\Temp".into()),
            "LOCALAPPDATA" => Some("C:\\Users\\Ana\\AppData\\Local\\".into()),
            "SystemRoot" => Some("C:\\Windows".into()),
            "USERPROFILE" => Some("C:\\Users\\Ana".into()),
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
            if c.id == DOWNLOADS {
                // Pasta pessoal: a política pede confirmação reforçada, nunca libera sozinha.
                assert!(matches!(
                    policy.check_path(&item),
                    Verdict::RequireStrongConfirmation(_)
                ));
                continue;
            }
            assert_eq!(
                policy.check_path(&item),
                Verdict::Allow,
                "{} -> {item}",
                c.id
            );
        }
    }

    #[test]
    fn check_item_accepts_only_direct_children_of_the_category_folder() {
        let c = category("user_temp").unwrap();
        let t = "C:\\Users\\Ana\\AppData\\Local\\Temp";
        assert_eq!(c.check_item(&format!("{t}\\a.tmp"), &env), Ok(()));
        assert_eq!(c.check_item(&format!("{t}\\SUB"), &env), Ok(()));
        // a própria pasta, o pai, um irmão e um neto ficam de fora
        assert_eq!(c.check_item(t, &env), Err(NotInCategory::Outside));
        assert_eq!(
            c.check_item("C:\\Users\\Ana\\AppData\\Local", &env),
            Err(NotInCategory::Outside)
        );
        assert_eq!(
            c.check_item("C:\\Users\\Ana\\Documents\\x", &env),
            Err(NotInCategory::Outside)
        );
        assert_eq!(
            c.check_item(&format!("{t}\\sub\\deep.tmp"), &env),
            Err(NotInCategory::Outside)
        );
    }

    #[test]
    fn check_item_rejects_traversal_and_other_drives_and_bad_paths() {
        let c = category("user_temp").unwrap();
        let t = "C:\\Users\\Ana\\AppData\\Local\\Temp";
        // `..` que sai da pasta resolve para fora
        assert_eq!(
            c.check_item(&format!("{t}\\..\\..\\Documents\\x"), &env),
            Err(NotInCategory::Outside)
        );
        assert_eq!(
            c.check_item("D:\\Users\\Ana\\AppData\\Local\\Temp\\a", &env),
            Err(NotInCategory::Outside)
        );
        assert_eq!(c.check_item("a.tmp", &env), Err(NotInCategory::InvalidPath));
        assert_eq!(
            c.check_item("\\\\server\\share\\a", &env),
            Err(NotInCategory::InvalidPath)
        );
        let none = |_: &str| None;
        assert_eq!(
            c.check_item(&format!("{t}\\a"), &none),
            Err(NotInCategory::CategoryUnavailable)
        );
    }

    #[test]
    fn check_item_applies_the_name_filter() {
        let c = category("thumbnail_cache").unwrap();
        let d = "C:\\Users\\Ana\\AppData\\Local\\Microsoft\\Windows\\Explorer";
        assert_eq!(
            c.check_item(&format!("{d}\\thumbcache_96.db"), &env),
            Ok(())
        );
        assert_eq!(
            c.check_item(&format!("{d}\\iconcache_96.db"), &env),
            Err(NotInCategory::FilterMismatch)
        );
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
