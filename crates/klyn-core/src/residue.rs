//! Possíveis resíduos de aplicativos: pastas de dados de usuário (`AppData`) que não casam com
//! nenhum aplicativo instalado. É uma **suposição**, nunca uma prova: o resultado traz o grau de
//! confiança e o Klyn só mostra; não oferece apagar. Aplicativos portáteis, da Microsoft Store e
//! drivers podem ter pastas que não aparecem na lista de instalados.

/// Pastas conhecidas do sistema ou de componentes comuns: nunca são tratadas como resíduo.
const IGNORED: &[&str] = &[
    "microsoft",
    "windows",
    "packages",
    "temp",
    "programs",
    "d3dscache",
    "crashdumps",
    "connecteddevicesplatform",
    "publishers",
    "history",
    "comms",
    "nvidia",
    "intel",
    "amd",
    "virtualstore",
    "applicationdata",
    "elevateddiagnostics",
    "packagecache",
    "klyn",
];

/// Menor tamanho de nome (já normalizado) que vale para comparar: nomes curtos casam com tudo.
const MIN_MATCH_LEN: usize = 4;
/// Sem uso há este tempo, a confiança de ser resíduo sobe de baixa para média.
pub const STALE_DAYS: u64 = 365;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Confidence {
    Low,
    Medium,
}

/// Minúsculas, só letras e dígitos: `Visual Studio Code` e `visual-studio-code` ficam iguais.
pub fn normalize(s: &str) -> String {
    s.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

/// Chaves de comparação de um aplicativo: nome, fabricante e nome da pasta de instalação.
pub fn app_keys(
    name: &str,
    publisher: Option<&str>,
    install_location: Option<&str>,
) -> Vec<String> {
    let mut keys = vec![normalize(name)];
    if let Some(p) = publisher {
        keys.push(normalize(p));
    }
    if let Some(loc) = install_location {
        let last = loc.trim_end_matches(['\\', '/']).rsplit(['\\', '/']).next();
        if let Some(l) = last {
            keys.push(normalize(l));
        }
    }
    keys.retain(|k| k.len() >= MIN_MATCH_LEN);
    keys
}

/// Decide se a pasta `folder_name` parece resíduo. `None` = não é (casa com um instalado, é do
/// sistema, ou o nome é curto/ambíguo demais para opinar).
pub fn classify(folder_name: &str, age_days: Option<u64>, keys: &[String]) -> Option<Confidence> {
    if folder_name.starts_with('.') {
        return None;
    }
    let norm = normalize(folder_name);
    if norm.len() < MIN_MATCH_LEN || IGNORED.contains(&norm.as_str()) {
        return None;
    }
    if keys
        .iter()
        .any(|k| norm.contains(k.as_str()) || k.contains(norm.as_str()))
    {
        return None;
    }
    Some(match age_days {
        Some(d) if d >= STALE_DAYS => Confidence::Medium,
        _ => Confidence::Low,
    })
}

/// Chaves de um app já desinstalado para procurar o que sobrou dele: só o nome e a pasta de
/// instalação (o fabricante é amplo demais: outros apps dele podem continuar instalados).
pub fn removed_app_keys(name: &str, install_location: Option<&str>) -> Vec<String> {
    app_keys(name, None, install_location)
}

/// Confiança de que a pasta `folder_name` sobrou de um app que acabou de ser desinstalado.
/// `Medium`: o nome da pasta é igual a uma chave do app; `Low`: apenas contém ou está contido.
/// `None`: não tem relação, ou ainda casa com algum app instalado (`remaining`).
pub fn classify_removed(
    folder_name: &str,
    removed: &[String],
    remaining: &[String],
) -> Option<Confidence> {
    if folder_name.starts_with('.') {
        return None;
    }
    let norm = normalize(folder_name);
    if norm.len() < MIN_MATCH_LEN || IGNORED.contains(&norm.as_str()) {
        return None;
    }
    if remaining
        .iter()
        .any(|k| norm.contains(k.as_str()) || k.contains(norm.as_str()))
    {
        return None;
    }
    if removed.contains(&norm) {
        Some(Confidence::Medium)
    } else if removed
        .iter()
        .any(|k| norm.contains(k.as_str()) || k.contains(norm.as_str()))
    {
        Some(Confidence::Low)
    } else {
        None
    }
}

#[cfg(test)]
mod removed_tests {
    use super::*;

    #[test]
    fn exact_name_is_medium_and_partial_is_low() {
        let removed = removed_app_keys("Spotify", Some("C:\\Users\\a\\AppData\\Roaming\\Spotify"));
        assert_eq!(
            classify_removed("Spotify", &removed, &[]),
            Some(Confidence::Medium)
        );
        assert_eq!(
            classify_removed("SpotifyCache", &removed, &[]),
            Some(Confidence::Low)
        );
        assert_eq!(classify_removed("Outro", &removed, &[]), None);
    }

    #[test]
    fn folder_still_matching_an_installed_app_is_not_residue() {
        let removed = removed_app_keys("Spotify", None);
        let remaining = app_keys("Spotify Helper", None, None);
        assert_eq!(classify_removed("Spotify", &removed, &remaining), None);
    }

    #[test]
    fn short_or_hidden_names_are_ignored() {
        let removed = removed_app_keys("Spotify", None);
        assert_eq!(classify_removed(".spotify", &removed, &[]), None);
        assert_eq!(classify_removed("a", &removed, &[]), None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys() -> Vec<String> {
        let mut k = app_keys(
            "Visual Studio Code",
            Some("Microsoft Corporation"),
            Some("C:\\Program Files\\Microsoft VS Code\\"),
        );
        k.extend(app_keys("Spotify", Some("Spotify AB"), None));
        k
    }

    #[test]
    fn folders_matching_installed_apps_are_not_residue() {
        let k = keys();
        assert_eq!(classify("Spotify", Some(900), &k), None);
        assert_eq!(
            classify("Code", Some(900), &k),
            None,
            "nome curto não opina"
        );
        assert_eq!(classify("visual-studio-code", None, &k), None);
        // o fabricante também vale: pasta "Spotify AB" casa com o app
        assert_eq!(classify("SpotifyAB", None, &k), None);
    }

    #[test]
    fn unmatched_folders_get_a_confidence_from_their_age() {
        let k = keys();
        assert_eq!(
            classify("OldGameStudio", Some(400), &k),
            Some(Confidence::Medium)
        );
        assert_eq!(
            classify("OldGameStudio", Some(30), &k),
            Some(Confidence::Low)
        );
        assert_eq!(classify("OldGameStudio", None, &k), Some(Confidence::Low));
    }

    #[test]
    fn system_hidden_and_short_names_are_never_residue() {
        let k = keys();
        for n in [
            "Microsoft",
            "Packages",
            "Temp",
            ".cache",
            "ab",
            "NVIDIA",
            "Klyn",
        ] {
            assert_eq!(classify(n, Some(2000), &k), None, "{n}");
        }
    }

    #[test]
    fn app_keys_use_name_publisher_and_install_folder_and_drop_short_ones() {
        let k = app_keys(
            "7-Zip",
            Some("Igor Pavlov"),
            Some("C:\\Program Files\\7-Zip"),
        );
        assert!(k.contains(&"igorpavlov".to_owned()));
        assert!(k.contains(&"7zip".to_owned()));
        assert!(app_keys("Go", None, None).is_empty());
    }
}
