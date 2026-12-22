//! Aplicativos instalados no Linux (somente leitura). Um aplicativo é o que tem entrada de menu
//! (`.desktop` visível); bibliotecas e ferramentas de sistema não entram, para a lista ser a que
//! a pessoa reconhece. O pacote dono de cada entrada vem do gerenciador da distribuição
//! (dpkg, rpm ou pacman); Flatpak e Snap são lidos pelos próprios comandos.

use crate::autostart::desktop_value;
use crate::cmd;
use klyn_platform::model::{AppKind, InstalledApp};
use klyn_platform::{AppInventory, PlatformError};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// Entrada de menu de um aplicativo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuEntry {
    pub path: String,
    pub name: String,
}

pub fn parse_menu_entry(path: &str, content: &str) -> Option<MenuEntry> {
    let v = |k| desktop_value(content, k);
    if v("Type")? != "Application" {
        return None;
    }
    let truthy = |k| v(k).is_some_and(|x| x.eq_ignore_ascii_case("true"));
    if truthy("NoDisplay") || truthy("Hidden") {
        return None;
    }
    Some(MenuEntry {
        path: path.to_owned(),
        name: v("Name")?.to_owned(),
    })
}

fn menu_entries(dirs: &[PathBuf]) -> Vec<MenuEntry> {
    let mut out = Vec::new();
    for d in dirs {
        let Ok(rd) = fs::read_dir(d) else { continue };
        let mut files: Vec<_> = rd.flatten().map(|e| e.path()).collect();
        files.sort();
        for p in files {
            if p.extension().is_none_or(|e| e != "desktop") {
                continue;
            }
            let Ok(c) = fs::read_to_string(&p) else {
                continue;
            };
            if let Some(e) = parse_menu_entry(&p.to_string_lossy(), &c) {
                out.push(e);
            }
        }
    }
    out
}

/// Saída de `dpkg-query -S caminho...`: `pacote[:arq][, outro]: /caminho`.
pub fn parse_dpkg_search(out: &str) -> BTreeMap<String, String> {
    out.lines()
        .filter_map(|l| {
            let (pkgs, path) = l.rsplit_once(": ")?;
            let first = pkgs.split(',').next()?.trim();
            let pkg = first.split(':').next()?.trim();
            (!pkg.is_empty() && path.starts_with('/'))
                .then(|| (path.trim().to_owned(), pkg.to_owned()))
        })
        .collect()
}

/// Saída de `dpkg-query -W -f '${Package}\t${Version}\t${Installed-Size}\t${Maintainer}\n'`.
pub fn parse_dpkg_info(out: &str) -> BTreeMap<String, (String, Option<u64>, Option<String>)> {
    out.lines()
        .filter_map(|l| {
            let mut it = l.split('\t');
            let pkg = it.next()?.to_owned();
            let ver = it.next()?.to_owned();
            let kib = it.next().and_then(|s| s.trim().parse::<u64>().ok());
            let publisher = it
                .next()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned);
            Some((pkg, (ver, kib.map(|k| k * 1024), publisher)))
        })
        .collect()
}

/// Saída de `pacman -Qi`: blocos separados por linha em branco.
pub fn parse_pacman_qi(out: &str) -> BTreeMap<String, (String, Option<u64>, Option<String>)> {
    let mut map = BTreeMap::new();
    for block in out.split("\n\n") {
        let f = |k: &str| {
            block.lines().find_map(|l| {
                let (key, v) = l.split_once(':')?;
                (key.trim() == k).then(|| v.trim().to_owned())
            })
        };
        let (Some(name), Some(ver)) = (f("Name"), f("Version")) else {
            continue;
        };
        let size = f("Installed Size").and_then(|s| parse_size(&s));
        map.insert(
            name,
            (ver, size, f("Packager").filter(|p| p != "Unknown Packager")),
        );
    }
    map
}

/// `12.34 MiB`, `500.00 KiB`, `1.5 GiB`, `10 B`.
pub fn parse_size(s: &str) -> Option<u64> {
    let mut it = s.split_whitespace();
    let n: f64 = it.next()?.replace(',', ".").parse().ok()?;
    let mult = match it.next()? {
        "B" => 1.0,
        "KiB" | "kB" | "KB" => 1024.0,
        "MiB" | "MB" => 1024.0 * 1024.0,
        "GiB" | "GB" => 1024.0 * 1024.0 * 1024.0,
        _ => return None,
    };
    (n.is_finite() && n >= 0.0).then_some((n * mult) as u64)
}

/// `flatpak list --app --columns=application,name,version,origin`, separado por tabulação.
pub fn parse_flatpak(out: &str) -> Vec<InstalledApp> {
    out.lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split('\t').map(str::trim).collect();
            let id = *f.first()?;
            (!id.is_empty() && id.contains('.')).then(|| InstalledApp {
                id: format!("flatpak:{id}"),
                kind: AppKind::Flatpak,
                name: f
                    .get(1)
                    .filter(|s| !s.is_empty())
                    .map_or(id, |s| *s)
                    .to_owned(),
                version: f.get(2).filter(|s| !s.is_empty()).map(|s| (*s).to_owned()),
                publisher: f.get(3).filter(|s| !s.is_empty()).map(|s| (*s).to_owned()),
                install_location: None,
                size_bytes: None,
                installed_ms: None,
            })
        })
        .collect()
}

/// `snap list`: `Name Version Rev Tracking Publisher Notes`.
pub fn parse_snap(out: &str) -> Vec<InstalledApp> {
    out.lines()
        .skip(1)
        .filter_map(|l| {
            let f: Vec<&str> = l.split_whitespace().collect();
            let name = *f.first()?;
            let platform = snap_is_platform(name);
            if f.len() < 6 || platform {
                return None;
            }
            Some(InstalledApp {
                id: format!("snap:{name}"),
                kind: AppKind::Snap,
                name: name.to_owned(),
                version: Some(f[1].to_owned()),
                publisher: Some(f[4].trim_end_matches('*').to_owned()),
                install_location: None,
                size_bytes: None,
                installed_ms: None,
            })
        })
        .collect()
}

/// Campo `%NOME%` de um arquivo `desc` do banco local do pacman (valor na linha seguinte).
pub fn pacman_desc_field<'a>(desc: &'a str, key: &str) -> Option<&'a str> {
    let mut lines = desc.lines();
    let head = format!("%{key}%");
    lines.find(|l| l.trim() == head)?;
    lines.next().map(str::trim).filter(|v| !v.is_empty())
}

/// Lê o banco local do pacman (`/var/lib/pacman/local/<pacote>/{desc,files}`) direto dos
/// arquivos, sem rodar o `pacman`. Devolve só os pacotes que têm entrada de menu, com o nome
/// da entrada como nome mostrado.
pub fn pacman_local_apps(db: &Path, entries: &[MenuEntry]) -> Vec<InstalledApp> {
    let by_rel: BTreeMap<String, &MenuEntry> = entries
        .iter()
        .filter_map(|e| Some((e.path.strip_prefix('/')?.to_owned(), e)))
        .collect();
    let Ok(rd) = fs::read_dir(db) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for dir in rd.flatten() {
        let p = dir.path();
        let Ok(files) = fs::read_to_string(p.join("files")) else {
            continue;
        };
        let Some(entry) = files.lines().find_map(|l| by_rel.get(l.trim()).copied()) else {
            continue;
        };
        let Ok(desc) = fs::read_to_string(p.join("desc")) else {
            continue;
        };
        let Some(name) = pacman_desc_field(&desc, "NAME") else {
            continue;
        };
        out.push(InstalledApp {
            id: format!("pacman:{name}"),
            kind: AppKind::Package,
            name: entry.name.clone(),
            version: pacman_desc_field(&desc, "VERSION").map(str::to_owned),
            publisher: pacman_desc_field(&desc, "PACKAGER")
                .filter(|v| *v != "Unknown Packager")
                .map(str::to_owned),
            install_location: None,
            size_bytes: pacman_desc_field(&desc, "ISIZE").and_then(|v| v.parse().ok()),
            installed_ms: pacman_desc_field(&desc, "INSTALLDATE")
                .and_then(|v| v.parse::<u64>().ok())
                .and_then(|s| s.checked_mul(1000)),
        });
    }
    // Um pacote com várias entradas de menu aparece uma vez.
    out.sort_by(|a, b| a.id.cmp(&b.id));
    out.dedup_by(|a, b| a.id == b.id);
    out
}

/// Valor de um campo `Chave: valor` de um parágrafo do `/var/lib/dpkg/status`.
fn status_field<'a>(par: &'a str, key: &str) -> Option<&'a str> {
    let prefix = format!("{key}:");
    par.lines()
        .find_map(|l| l.strip_prefix(&prefix))
        .map(str::trim)
        .filter(|v| !v.is_empty())
}

/// Lê o banco do dpkg direto dos arquivos (`info/*.list` e `status`), sem rodar o `dpkg-query`.
pub fn dpkg_local_apps(info_dir: &Path, status: &str, entries: &[MenuEntry]) -> Vec<InstalledApp> {
    let by_path: BTreeMap<&str, &MenuEntry> =
        entries.iter().map(|e| (e.path.as_str(), e)).collect();
    let Ok(rd) = fs::read_dir(info_dir) else {
        return Vec::new();
    };
    let mut owner: BTreeMap<String, String> = BTreeMap::new();
    for f in rd.flatten() {
        let name = f.file_name().to_string_lossy().into_owned();
        let Some(stem) = name.strip_suffix(".list") else {
            continue;
        };
        let Ok(list) = fs::read_to_string(f.path()) else {
            continue;
        };
        if let Some(entry) = list.lines().find_map(|l| by_path.get(l.trim()).copied()) {
            let pkg = stem.split(':').next().unwrap_or(stem);
            owner
                .entry(pkg.to_owned())
                .or_insert_with(|| entry.name.clone());
        }
    }
    let mut info: BTreeMap<&str, &str> = BTreeMap::new();
    for par in status.split("\n\n") {
        if let Some(n) = status_field(par, "Package") {
            if status_field(par, "Status").is_some_and(|st| {
                st.ends_with(" installed") && !st.contains("not-installed") && !st.contains("half-")
            }) {
                info.insert(n, par);
            }
        }
    }
    owner
        .into_iter()
        .filter_map(|(pkg, name)| {
            let par = info.get(pkg.as_str())?;
            Some(InstalledApp {
                id: format!("dpkg:{pkg}"),
                kind: AppKind::Package,
                name,
                version: status_field(par, "Version").map(str::to_owned),
                publisher: status_field(par, "Maintainer").map(str::to_owned),
                install_location: None,
                size_bytes: status_field(par, "Installed-Size")
                    .and_then(|k| k.parse::<u64>().ok())
                    .and_then(|k| k.checked_mul(1024)),
                installed_ms: None,
            })
        })
        .collect()
}

/// Aplicativos Flatpak lidos das pastas de instalação (`<raiz>/app/<id>/current/active`).
pub fn flatpak_dirs_apps(roots: &[PathBuf]) -> Vec<InstalledApp> {
    let mut out = Vec::new();
    for root in roots {
        let Ok(rd) = fs::read_dir(root.join("app")) else {
            continue;
        };
        for e in rd.flatten() {
            let id = e.file_name().to_string_lossy().into_owned();
            let active = e.path().join("current/active");
            if !active.is_dir() || !id.contains('.') {
                continue;
            }
            let name =
                fs::read_to_string(active.join(format!("export/share/applications/{id}.desktop")))
                    .ok()
                    .and_then(|c| desktop_value(&c, "Name").map(str::to_owned))
                    .unwrap_or_else(|| id.clone());
            out.push(InstalledApp {
                id: format!("flatpak:{id}"),
                kind: AppKind::Flatpak,
                name,
                version: None,
                publisher: None,
                install_location: None,
                size_bytes: None,
                installed_ms: None,
            });
        }
    }
    out.sort_by(|a, b| a.id.cmp(&b.id));
    out.dedup_by(|a, b| a.id == b.id);
    out
}

/// Aplicativos Snap lidos de `<raiz>/<nome>/current/meta/snap.yaml`.
pub fn snap_dirs_apps(roots: &[PathBuf]) -> Vec<InstalledApp> {
    let mut out = Vec::new();
    for root in roots {
        let Ok(rd) = fs::read_dir(root) else { continue };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let Ok(yaml) = fs::read_to_string(e.path().join("current/meta/snap.yaml")) else {
                continue;
            };
            let field = |k: &str| {
                yaml.lines()
                    .find_map(|l| l.strip_prefix(&format!("{k}:")))
                    .map(|v| v.trim().trim_matches(['"', '\'']).to_owned())
                    .filter(|v| !v.is_empty())
            };
            if field("type").is_some_and(|t| t != "app") || snap_is_platform(&name) {
                continue;
            }
            out.push(InstalledApp {
                id: format!("snap:{name}"),
                kind: AppKind::Snap,
                name: name.clone(),
                version: field("version"),
                publisher: None,
                install_location: None,
                size_bytes: None,
                installed_ms: None,
            });
        }
    }
    out.sort_by(|a, b| a.id.cmp(&b.id));
    out.dedup_by(|a, b| a.id == b.id);
    out
}

/// `core`, `core18`, `core20`...: bases do snapd. Nomes que só começam com "core" (como
/// `corectrl`) são aplicativos.
fn is_snap_core_base(name: &str) -> bool {
    name.strip_prefix("core")
        .is_some_and(|r| r.bytes().all(|b| b.is_ascii_digit()))
}

fn snap_is_platform(name: &str) -> bool {
    // Bases e o próprio snapd não são aplicativos do usuário.
    name == "snapd"
        || name == "bare"
        || is_snap_core_base(name)
        || name.starts_with("gtk-common")
        || name.starts_with("mesa-")
        || (name.starts_with("gnome-") && name.contains("-2"))
}

fn native_packages(entries: &[MenuEntry]) -> Vec<InstalledApp> {
    let system: Vec<&MenuEntry> = entries
        .iter()
        .filter(|e| e.path.starts_with("/usr/"))
        .collect();
    if system.is_empty() {
        return Vec::new();
    }
    if let Ok(status) = fs::read_to_string("/var/lib/dpkg/status") {
        let apps = dpkg_local_apps(Path::new("/var/lib/dpkg/info"), &status, entries);
        if !apps.is_empty() {
            return apps;
        }
    }
    let local_db = Path::new("/var/lib/pacman/local");
    if local_db.is_dir() {
        let apps = pacman_local_apps(local_db, entries);
        if !apps.is_empty() {
            return apps;
        }
    }
    // (id do pacote -> (nome mostrado))
    let mut owner: BTreeMap<String, String> = BTreeMap::new();
    let info;
    let prefix;
    if cmd::find("dpkg-query").is_some() {
        prefix = "dpkg";
        let mut by_path = BTreeMap::new();
        for chunk in system.chunks(100) {
            let mut args = vec!["-S"];
            args.extend(chunk.iter().map(|e| e.path.as_str()));
            if let Some(o) = cmd::run_lenient("dpkg-query", &args, cmd::LONG) {
                by_path.extend(parse_dpkg_search(&o));
            }
        }
        for e in &system {
            if let Some(pkg) = by_path.get(&e.path) {
                owner.entry(pkg.clone()).or_insert_with(|| e.name.clone());
            }
        }
        let mut args = vec![
            "-W",
            "-f",
            "${Package}\t${Version}\t${Installed-Size}\t${Maintainer}\n",
        ];
        let names: Vec<&str> = owner.keys().map(String::as_str).collect();
        args.extend(&names);
        info = cmd::run_lenient("dpkg-query", &args, cmd::LONG)
            .map(|o| parse_dpkg_info(&o))
            .unwrap_or_default();
    } else if cmd::find("pacman").is_some() {
        prefix = "pacman";
        for e in &system {
            if let Some(o) = cmd::run("pacman", &["-Qoq", &e.path], cmd::SHORT) {
                if let Some(pkg) = o.lines().next().map(str::trim).filter(|p| !p.is_empty()) {
                    owner
                        .entry(pkg.to_owned())
                        .or_insert_with(|| e.name.clone());
                }
            }
        }
        let names: Vec<&str> = owner.keys().map(String::as_str).collect();
        let mut args = vec!["-Qi"];
        args.extend(&names);
        info = cmd::run("pacman", &args, cmd::LONG)
            .map(|o| parse_pacman_qi(&o))
            .unwrap_or_default();
    } else if cmd::find("rpm").is_some() {
        prefix = "rpm";
        let mut rpm_info = BTreeMap::new();
        for e in &system {
            let q = "%{NAME}\t%{VERSION}-%{RELEASE}\t%{SIZE}\t%{VENDOR}\n";
            if let Some(o) = cmd::run("rpm", &["-qf", "--qf", q, &e.path], cmd::SHORT) {
                if let Some(l) = o.lines().next() {
                    let f: Vec<&str> = l.split('\t').collect();
                    if f.len() >= 4 && !f[0].is_empty() {
                        owner
                            .entry(f[0].to_owned())
                            .or_insert_with(|| e.name.clone());
                        rpm_info.insert(
                            f[0].to_owned(),
                            (
                                f[1].to_owned(),
                                f[2].parse::<u64>().ok(),
                                Some(f[3].to_owned()).filter(|v| v != "(none)" && !v.is_empty()),
                            ),
                        );
                    }
                }
            }
        }
        info = rpm_info;
    } else {
        return Vec::new();
    }
    owner
        .into_iter()
        .map(|(pkg, name)| {
            let (version, size, publisher) = info
                .get(&pkg)
                .cloned()
                .map_or((None, None, None), |(v, s, p)| (Some(v), s, p));
            InstalledApp {
                id: format!("{prefix}:{pkg}"),
                kind: AppKind::Package,
                name,
                version,
                publisher,
                install_location: None,
                size_bytes: size,
                installed_ms: None,
            }
        })
        .collect()
}

#[derive(Debug, Default)]
pub struct LinuxApps;

impl AppInventory for LinuxApps {
    fn installed_apps(&self) -> Result<Vec<InstalledApp>, PlatformError> {
        let entries = menu_entries(&[PathBuf::from("/usr/share/applications")]);
        let mut apps = native_packages(&entries);
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let mut flatpak_roots = vec![PathBuf::from("/var/lib/flatpak")];
        flatpak_roots.extend(home.map(|h| h.join(".local/share/flatpak")));
        let flat = flatpak_dirs_apps(&flatpak_roots);
        if !flat.is_empty() {
            apps.extend(flat);
        } else if let Some(o) = cmd::run(
            "flatpak",
            &["list", "--app", "--columns=application,name,version,origin"],
            cmd::LONG,
        ) {
            apps.extend(parse_flatpak(&o));
        }
        let snaps = snap_dirs_apps(&[PathBuf::from("/snap"), PathBuf::from("/var/lib/snapd/snap")]);
        if !snaps.is_empty() {
            apps.extend(snaps);
        } else if let Some(o) = cmd::run("snap", &["list"], cmd::LONG) {
            apps.extend(parse_snap(&o));
        }
        apps.sort_by_key(|a| a.name.to_lowercase());
        Ok(apps)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snap_core_bases_only() {
        assert!(is_snap_core_base("core"));
        assert!(is_snap_core_base("core22"));
        assert!(!is_snap_core_base("corectrl"));
        assert!(snap_is_platform("core24"));
        assert!(!snap_is_platform("corectrl"));
    }

    #[test]
    fn menu_entry_filters_hidden() {
        let ok = "[Desktop Entry]\nType=Application\nName=Firefox\n";
        assert_eq!(
            parse_menu_entry("/usr/share/applications/f.desktop", ok).map(|e| e.name),
            Some("Firefox".into())
        );
        assert!(parse_menu_entry(
            "x",
            "[Desktop Entry]\nType=Application\nName=X\nNoDisplay=true\n"
        )
        .is_none());
        assert!(parse_menu_entry("x", "[Desktop Entry]\nType=Link\nName=X\n").is_none());
    }

    #[test]
    fn dpkg_parsers() {
        let s = parse_dpkg_search("firefox: /usr/share/applications/firefox.desktop\nlibfoo:amd64, libbar: /usr/share/applications/x.desktop\ndpkg-query: no path found matching pattern /usr/x\n");
        assert_eq!(s["/usr/share/applications/firefox.desktop"], "firefox");
        assert_eq!(s["/usr/share/applications/x.desktop"], "libfoo");
        let i = parse_dpkg_info("firefox\t120.0\t250000\tUbuntu Mozilla Team <a@b>\n");
        assert_eq!(i["firefox"].1, Some(250_000 * 1024));
    }

    #[test]
    fn pacman_and_sizes() {
        let qi = "Name            : vlc\nVersion         : 3.0.20-1\nPackager        : Arch Dev\nInstalled Size  : 35.50 MiB\n\nName : nano\nVersion : 7-1\nPackager : Unknown Packager\nInstalled Size : 2.00 KiB\n";
        let m = parse_pacman_qi(qi);
        assert_eq!(m["vlc"].1, Some((35.5 * 1048576.0) as u64));
        assert_eq!(m["nano"].2, None);
        assert_eq!(parse_size("1.5 GiB"), Some(1_610_612_736));
        assert_eq!(parse_size("lixo"), None);
    }

    #[test]
    fn reads_pacman_local_db_without_pacman() {
        let dir = tempfile::tempdir().unwrap();
        let pkg = dir.path().join("vlc-3.0.20-1");
        std::fs::create_dir(&pkg).unwrap();
        std::fs::write(
            pkg.join("desc"),
            "%NAME%\nvlc\n\n%VERSION%\n3.0.20-1\n\n%PACKAGER%\nArch Dev\n\n%ISIZE%\n1234\n",
        )
        .unwrap();
        std::fs::write(
            pkg.join("files"),
            "%FILES%\nusr/\nusr/share/applications/vlc.desktop\n",
        )
        .unwrap();
        let other = dir.path().join("lib-1-1");
        std::fs::create_dir(&other).unwrap();
        std::fs::write(other.join("desc"), "%NAME%\nlib\n").unwrap();
        std::fs::write(other.join("files"), "%FILES%\nusr/lib/x.so\n").unwrap();
        let entries = vec![MenuEntry {
            path: "/usr/share/applications/vlc.desktop".into(),
            name: "VLC media player".into(),
        }];
        let apps = pacman_local_apps(dir.path(), &entries);
        assert_eq!(apps.len(), 1);
        assert_eq!(apps[0].id, "pacman:vlc");
        assert_eq!(apps[0].name, "VLC media player");
        assert_eq!(apps[0].size_bytes, Some(1234));
        assert_eq!(apps[0].publisher.as_deref(), Some("Arch Dev"));
    }

    #[test]
    fn reads_dpkg_db_without_dpkg() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("firefox.list"),
            "/.\n/usr/share/applications/firefox.desktop\n",
        )
        .unwrap();
        std::fs::write(dir.path().join("libc6:amd64.list"), "/usr/lib/libc.so\n").unwrap();
        let status = "Package: firefox\nStatus: install ok installed\nInstalled-Size: 250\nMaintainer: Mozilla <a@b>\nVersion: 120.0\n\nPackage: libc6\nStatus: install ok installed\nVersion: 2\n";
        let entries = vec![MenuEntry {
            path: "/usr/share/applications/firefox.desktop".into(),
            name: "Firefox".into(),
        }];
        let apps = dpkg_local_apps(dir.path(), status, &entries);
        assert_eq!(apps.len(), 1);
        assert_eq!(apps[0].id, "dpkg:firefox");
        assert_eq!(apps[0].version.as_deref(), Some("120.0"));
        assert_eq!(apps[0].size_bytes, Some(250 * 1024));
        // Pacote removido (não mais "installed") não aparece.
        let gone = status.replace(
            "install ok installed\nInstalled-Size",
            "deinstall ok config-files\nInstalled-Size",
        );
        assert!(dpkg_local_apps(dir.path(), &gone, &entries).is_empty());
    }

    #[test]
    fn reads_flatpak_and_snap_dirs() {
        let dir = tempfile::tempdir().unwrap();
        let fp = dir.path().join("flatpak");
        let exp = fp.join("app/org.gimp.GIMP/current/active/export/share/applications");
        std::fs::create_dir_all(&exp).unwrap();
        std::fs::write(
            exp.join("org.gimp.GIMP.desktop"),
            "[Desktop Entry]\nType=Application\nName=GIMP\n",
        )
        .unwrap();
        let f = flatpak_dirs_apps(&[fp]);
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].name, "GIMP");
        let sn = dir.path().join("snap");
        for (n, t) in [("vlc", "app"), ("core22", "base")] {
            let m = sn.join(n).join("current/meta");
            std::fs::create_dir_all(&m).unwrap();
            std::fs::write(
                m.join("snap.yaml"),
                format!("name: {n}\nversion: '3.0'\ntype: {t}\n"),
            )
            .unwrap();
        }
        let s = snap_dirs_apps(&[sn]);
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].id, "snap:vlc");
        assert_eq!(s[0].version.as_deref(), Some("3.0"));
    }

    #[test]
    fn flatpak_and_snap() {
        let f = parse_flatpak("org.mozilla.firefox\tFirefox\t120\tflathub\nsemponto\tx\t1\ty\n");
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].id, "flatpak:org.mozilla.firefox");
        let s = parse_snap("Name Version Rev Tracking Publisher Notes\ncore22 20231 1 latest/stable canonical** base\nvlc 3.0 99 latest/stable videolan** -\nsnapd 2.6 1 latest/stable canonical** snapd\n");
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].name, "vlc");
        assert_eq!(s[0].publisher.as_deref(), Some("videolan"));
    }
}
