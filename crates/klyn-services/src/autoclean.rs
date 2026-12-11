//! Escolhe o que a limpeza automática pode mover: só entradas diretas das pastas permitidas e já
//! paradas há tempo suficiente. Somente leitura; mover é feito pelo mesmo caminho da limpeza
//! manual (política de caminhos + quarentena).

use crate::storage::{scan_usage, ScanProgress};
use klyn_core::autoclean::ALLOWED_CATEGORIES;
use klyn_core::cleanup::category;
use klyn_platform::model::DirEntry;
use klyn_platform::FileSystemScanner;
use std::sync::atomic::AtomicBool;

const DAY_MS: u64 = 86_400_000;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Selection {
    pub category: String,
    /// Caminho e tamanho de cada entrada escolhida.
    pub items: Vec<(String, u64)>,
    /// Entradas que ficaram de fora por terem mudado há pouco.
    pub skipped_recent: u32,
}

/// Data de modificação efetiva: para pasta, a mais nova entre ela e seus filhos diretos.
fn newest_ms(scanner: &dyn FileSystemScanner, path: &str, e: &DirEntry) -> Option<u64> {
    let own = e.modified_ms;
    if !e.is_dir {
        return own;
    }
    let child = scanner
        .list_dir(path)
        .ok()
        .and_then(|kids| kids.iter().filter_map(|k| k.modified_ms).max());
    match (own, child) {
        (Some(a), Some(b)) => Some(a.max(b)),
        (a, b) => a.or(b),
    }
}

impl Selection {
    pub fn bytes(&self) -> u64 {
        self.items.iter().map(|(_, b)| b).sum()
    }
    pub fn paths(&self) -> Vec<String> {
        self.items.iter().map(|(p, _)| p.clone()).collect()
    }
}

/// Itens de cada categoria pedida que a limpeza automática pode mover agora. Categorias fora da
/// lista permitida, que exigem administrador ou sem pasta neste sistema são ignoradas.
pub fn select(
    scanner: &dyn FileSystemScanner,
    categories: &[String],
    env: &dyn Fn(&str) -> Option<String>,
    now_ms: u64,
    min_age_days: &dyn Fn(&str) -> u32,
) -> Vec<Selection> {
    let cancel = AtomicBool::new(false);
    let mut out = Vec::new();
    for id in categories {
        if !ALLOWED_CATEGORIES.contains(&id.as_str()) {
            continue;
        }
        let Some(cat) = category(id).filter(|c| !c.needs_elevation) else {
            continue;
        };
        let Some(root) = cat.resolve(env) else {
            continue;
        };
        let Ok(entries) = scanner.list_dir(&root) else {
            continue;
        };
        let limit = now_ms.saturating_sub(u64::from(min_age_days(id)) * DAY_MS);
        let base = root.trim_end_matches(['\\', '/']).to_owned();
        let mut sel = Selection {
            category: id.clone(),
            ..Selection::default()
        };
        for e in entries {
            if e.is_link {
                continue;
            }
            if let Some(filter) = cat.only_files {
                if e.is_dir || !filter.matches(&e.name) {
                    continue;
                }
            }
            let path = klyn_core::path::join(&base, &e.name);
            // Sem data conhecida não dá para provar que está parado: fica.
            let old_enough = newest_ms(scanner, &path, &e).is_some_and(|m| m < limit);
            if !old_enough {
                sel.skipped_recent += 1;
                continue;
            }
            let bytes = if e.is_dir {
                scan_usage(scanner, &path, &cancel, &ScanProgress::default())
                    .root
                    .size_bytes
            } else {
                e.size_bytes.unwrap_or(0)
            };
            sel.items.push((path, bytes));
        }
        out.push(sel);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::walk::fake::{dir, file, Fake};
    use std::collections::HashMap;

    fn env(n: &str) -> Option<String> {
        (n == "TEMP").then(|| "C:\\T".to_owned())
    }

    fn fs() -> Fake {
        let mut m = HashMap::new();
        let day = DAY_MS;
        let mut old_dir = dir("velha");
        old_dir.modified_ms = Some(1000);
        let mut busy_dir = dir("ativa");
        busy_dir.modified_ms = Some(1000);
        m.insert(
            "C:\\T".to_owned(),
            vec![
                file("velho.tmp", 10, Some(1000)),
                file("novo.tmp", 20, Some(100 * day)),
                file("semdata.tmp", 30, None),
                old_dir,
                busy_dir,
            ],
        );
        m.insert("C:\\T\\velha".into(), vec![file("a", 5, Some(2000))]);
        // pasta com data antiga mas arquivo mexido ontem: está em uso
        m.insert("C:\\T\\ativa".into(), vec![file("b", 7, Some(100 * day))]);
        Fake(m)
    }

    #[test]
    fn takes_only_old_entries_and_keeps_recent_or_undated_ones() {
        let sel = select(&fs(), &["user_temp".to_owned()], &env, 101 * DAY_MS, &|_| 7);
        assert_eq!(sel.len(), 1);
        let s = &sel[0];
        assert_eq!(s.paths(), vec!["C:\\T\\velho.tmp", "C:\\T\\velha"]);
        assert_eq!(s.bytes(), 15);
        assert_eq!(s.skipped_recent, 3);
    }

    #[test]
    fn ignores_categories_that_are_not_allowed_or_need_admin() {
        let cats = vec!["windows_temp".to_owned(), "inventada".to_owned()];
        assert!(select(&fs(), &cats, &env, 101 * DAY_MS, &|_| 7).is_empty());
    }
}
