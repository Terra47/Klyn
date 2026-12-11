//! Categorias de limpeza documentadas. Só o que está nesta lista pode virar candidato
//! à limpeza; qualquer outra pasta fica de fora. Cada categoria diz onde procurar, se é só um
//! tipo de arquivo e se exige elevação. O núcleo não toca o disco: só descreve e resolve caminhos.

/// Restringe uma categoria a arquivos cujo nome começa e termina com os trechos dados
/// (sem diferenciar maiúsculas de minúsculas). Subpastas não entram.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NameFilter {
    pub prefix: &'static str,
    pub suffix: &'static str,
    /// Trecho que o nome precisa conter (vazio = qualquer).
    pub contains: &'static str,
}

impl NameFilter {
    pub fn matches(&self, file_name: &str) -> bool {
        let n = file_name.to_lowercase();
        n.starts_with(self.prefix) && n.ends_with(self.suffix) && n.contains(self.contains)
    }
}

/// Sistema em que a categoria existe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Os {
    /// Existe nos dois sistemas (a raiz muda: `root` no Windows, `alt_root` no Linux).
    Any,
    Windows,
    Linux,
}

impl Os {
    pub const fn current() -> Self {
        if cfg!(windows) {
            Os::Windows
        } else {
            Os::Linux
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CleanupCategory {
    /// Código estável (a interface traduz nome e descrição a partir dele).
    pub id: &'static str,
    pub os: Os,
    /// Raiz alternativa (Linux) para a categoria `Os::Any`; vazia nas demais.
    pub alt_root: &'static str,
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
        os: Os::Windows,
        alt_root: "",
        id: "user_temp",
        root: "%TEMP%",
        only_files: None,
        needs_elevation: false,
    },
    CleanupCategory {
        os: Os::Windows,
        alt_root: "",
        id: "crash_dumps",
        root: "%LOCALAPPDATA%\\CrashDumps",
        only_files: None,
        needs_elevation: false,
    },
    CleanupCategory {
        os: Os::Windows,
        alt_root: "",
        id: "error_reports",
        root: "%LOCALAPPDATA%\\Microsoft\\Windows\\WER",
        only_files: None,
        needs_elevation: false,
    },
    CleanupCategory {
        os: Os::Windows,
        alt_root: "",
        id: "shader_cache",
        root: "%LOCALAPPDATA%\\D3DSCache",
        only_files: None,
        needs_elevation: false,
    },
    CleanupCategory {
        os: Os::Windows,
        alt_root: "",
        id: "thumbnail_cache",
        root: "%LOCALAPPDATA%\\Microsoft\\Windows\\Explorer",
        only_files: Some(NameFilter {
            prefix: "thumbcache_",
            suffix: ".db",
            contains: "",
        }),
        needs_elevation: false,
    },
    // Pasta pessoal: só a limpeza automática a usa (opt-in, idade mínima longa, sempre quarentena).
    CleanupCategory {
        os: Os::Any,
        alt_root: "%HOME%/Downloads",
        id: DOWNLOADS,
        root: "%USERPROFILE%\\Downloads",
        only_files: None,
        needs_elevation: false,
    },
    CleanupCategory {
        os: Os::Windows,
        alt_root: "",
        id: "windows_temp",
        root: "%SystemRoot%\\Temp",
        only_files: None,
        needs_elevation: true,
    },
    // Linux. A raiz usa `%HOME%` (o adaptador resolve a variável); só o conteúdo é candidato.
    CleanupCategory {
        os: Os::Linux,
        alt_root: "",
        id: "user_cache",
        root: "%HOME%/.cache",
        only_files: None,
        needs_elevation: false,
    },
    CleanupCategory {
        os: Os::Linux,
        alt_root: "",
        id: "trash",
        root: "%HOME%/.local/share/Trash/files",
        only_files: None,
        needs_elevation: false,
    },
    // Linux, pastas do sistema (exigem o auxiliar elevado). Só pacotes já baixados, registros
    // arquivados e despejos: tudo é recriado ou não é mais usado. As variáveis `KLYN_*` são
    // resolvidas pelo adaptador (a pasta do journal depende da máquina, a do dnf da versão).
    CleanupCategory {
        os: Os::Linux,
        alt_root: "",
        id: "apt_cache",
        root: "/var/cache/apt/archives",
        only_files: Some(NameFilter {
            prefix: "",
            suffix: ".deb",
            contains: "",
        }),
        needs_elevation: true,
    },
    CleanupCategory {
        os: Os::Linux,
        alt_root: "",
        id: "dnf_cache",
        root: "%KLYN_DNF_CACHE%",
        only_files: None,
        needs_elevation: true,
    },
    CleanupCategory {
        os: Os::Linux,
        alt_root: "",
        id: "pacman_cache",
        root: "/var/cache/pacman/pkg",
        only_files: Some(NameFilter {
            prefix: "",
            suffix: "",
            contains: ".pkg.tar",
        }),
        needs_elevation: true,
    },
    CleanupCategory {
        os: Os::Linux,
        alt_root: "",
        id: "zypper_cache",
        root: "/var/cache/zypp/packages",
        only_files: None,
        needs_elevation: true,
    },
    CleanupCategory {
        os: Os::Linux,
        alt_root: "",
        id: "journal_archived",
        root: "%KLYN_JOURNAL_DIR%",
        only_files: Some(NameFilter {
            prefix: "",
            suffix: ".journal",
            contains: "@",
        }),
        needs_elevation: true,
    },
    CleanupCategory {
        os: Os::Linux,
        alt_root: "",
        id: "coredumps",
        root: "/var/lib/systemd/coredump",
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

/// Categoria pelo código. Uma categoria de outro sistema existe na lista, mas a sua variável
/// de ambiente não existe aqui, então ela se declara indisponível.
pub fn category(id: &str) -> Option<&'static CleanupCategory> {
    CATEGORIES.iter().find(|c| c.id == id)
}

/// Categorias do sistema atual.
pub fn categories() -> impl Iterator<Item = &'static CleanupCategory> {
    categories_of(Os::current())
}

/// Categorias de um sistema (as `Any` entram em todos).
pub fn categories_of(os: Os) -> impl Iterator<Item = &'static CleanupCategory> {
    CATEGORIES
        .iter()
        .filter(move |c| c.os == os || c.os == Os::Any)
}

impl CleanupCategory {
    /// Troca a variável de ambiente do começo de `root` pelo valor dado por `env`.
    /// Sem a variável (ou com valor vazio) a categoria não se aplica: devolve `None`.
    pub fn resolve(&self, env: &dyn Fn(&str) -> Option<String>) -> Option<String> {
        let one = |root: &str| {
            if root.starts_with('/') {
                return Some(root.to_owned());
            }
            let rest = root.strip_prefix('%')?;
            let (var, tail) = rest.split_once('%')?;
            let base = env(var).filter(|v| !v.trim().is_empty())?;
            Some(format!("{}{tail}", base.trim_end_matches(['\\', '/'])))
        };
        one(self.root).or_else(|| one(self.alt_root))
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
        for c in categories_of(Os::Windows) {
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
        assert!(CATEGORIES
            .iter()
            .filter(|c| !c.root.starts_with('/'))
            .all(|c| c.resolve(&none).is_none()));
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
        let elevated: Vec<_> = categories_of(Os::Windows)
            .filter(|c| c.needs_elevation)
            .collect();
        assert_eq!(elevated.len(), 1);
        assert_eq!(elevated[0].id, "windows_temp");
        let mut ids: Vec<_> = CATEGORIES.iter().map(|c| (c.os as u8, c.id)).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), CATEGORIES.len());
    }

    #[cfg(unix)]
    #[test]
    fn linux_categories_resolve_and_are_allowed_by_the_policy() {
        let env = |n: &str| (n == "HOME").then(|| "/home/ana".to_owned());
        let user_only = |c: &&CleanupCategory| !c.needs_elevation;
        let policy = Policy::new(PolicyContext {
            current_user: "ana".into(),
            own_pid: 1,
        });
        let mut n = 0;
        for c in categories_of(Os::Linux).filter(user_only) {
            n += 1;
            let root = c.resolve(&env).expect(c.id);
            assert!(root.starts_with("/home/ana/"), "{root}");
            let item = format!("{root}/item");
            if c.id == DOWNLOADS {
                assert!(matches!(
                    policy.check_path(&item),
                    Verdict::RequireStrongConfirmation(_)
                ));
            } else {
                assert_eq!(policy.check_path(&item), Verdict::Allow, "{}", c.id);
            }
            assert_eq!(c.check_item(&item, &env), Ok(()));
            assert_eq!(c.check_item(&root, &env), Err(NotInCategory::Outside));
            assert_eq!(
                c.check_item(&format!("{root}/a/b"), &env),
                Err(NotInCategory::Outside)
            );
        }
        assert!(n >= 3);
    }

    #[cfg(unix)]
    #[test]
    fn linux_system_categories_are_elevated_and_allowed_by_the_policy() {
        let env = |n: &str| match n {
            "KLYN_JOURNAL_DIR" => Some("/var/log/journal/0123".to_owned()),
            "KLYN_DNF_CACHE" => Some("/var/cache/libdnf5".to_owned()),
            _ => None,
        };
        let policy = Policy::new(PolicyContext {
            current_user: "ana".into(),
            own_pid: 1,
        });
        let mut ids = Vec::new();
        for c in categories_of(Os::Linux).filter(|c| c.needs_elevation) {
            ids.push(c.id);
            let root = c.resolve(&env).expect(c.id);
            let name = match c.only_files {
                Some(f) => format!("{}x@{}{}", f.prefix, f.contains, f.suffix),
                None => "item".into(),
            };
            let item = format!("{root}/{name}");
            assert_eq!(policy.check_path(&item), Verdict::Allow, "{item}");
            assert_eq!(c.check_item(&item, &env), Ok(()), "{item}");
        }
        ids.sort_unstable();
        assert_eq!(
            ids,
            [
                "apt_cache",
                "coredumps",
                "dnf_cache",
                "journal_archived",
                "pacman_cache",
                "zypper_cache"
            ]
        );
        // O journal ativo e arquivos de outro tipo ficam de fora.
        let j = category("journal_archived").unwrap();
        assert_eq!(
            j.check_item("/var/log/journal/0123/system.journal", &env),
            Err(NotInCategory::FilterMismatch)
        );
    }

    #[test]
    fn name_filter_contains() {
        let f = NameFilter {
            prefix: "",
            suffix: ".journal",
            contains: "@",
        };
        assert!(f.matches("system@abc.journal"));
        assert!(!f.matches("system.journal"));
    }
}
