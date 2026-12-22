//! Leitura de pastas, exclusão segura e Lixeira (freedesktop.org) no Linux. Nunca segue links
//! simbólicos: um link é tratado como uma entrada própria.

use klyn_core::path::NormalizedPath;
use klyn_core::plan::{FailureKind, ItemStatus};
use klyn_core::policy::{Policy, Verdict};
use klyn_platform::model::DirEntry;
use klyn_platform::{FileSystemScanner, PlatformError};
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

#[derive(Debug, Default)]
pub struct LinuxScanner;

impl FileSystemScanner for LinuxScanner {
    fn list_dir(&self, path: &str) -> klyn_platform::Result<Vec<DirEntry>> {
        NormalizedPath::parse_posix(path)
            .map_err(|e| PlatformError::Os(format!("caminho inválido: {e}")))?;
        let read = fs::read_dir(path).map_err(|e| match e.kind() {
            std::io::ErrorKind::PermissionDenied => PlatformError::AccessDenied,
            _ => PlatformError::Os(format!("não foi possível listar o diretório: {e}")),
        })?;
        let mut out = Vec::new();
        for entry in read.flatten() {
            let Ok(meta) = fs::symlink_metadata(entry.path()) else {
                continue;
            };
            let is_link = meta.file_type().is_symlink();
            let is_file = meta.is_file();
            out.push(DirEntry {
                name: entry.file_name().to_string_lossy().into_owned(),
                is_dir: meta.is_dir(),
                is_link,
                size_bytes: is_file.then_some(meta.len()),
                modified_ms: u64::try_from(meta.mtime())
                    .ok()
                    .and_then(|s| s.checked_mul(1000))
                    .map(|ms| ms + (meta.mtime_nsec() as u64) / 1_000_000),
                // Arquivo com mais de um nome: dispositivo + inode identificam o mesmo conteúdo.
                hardlink_id: (is_file && meta.nlink() > 1)
                    .then(|| (u128::from(meta.dev()) << 64) | u128::from(meta.ino())),
            });
        }
        Ok(out)
    }
}

const MAX_DEPTH: u32 = 64;

fn failed(kind: FailureKind, detail: impl Into<String>) -> ItemStatus {
    ItemStatus::Failed {
        kind,
        detail: Some(detail.into()),
    }
}

fn classify(e: &std::io::Error) -> FailureKind {
    match e.kind() {
        std::io::ErrorKind::PermissionDenied => FailureKind::AccessDenied,
        std::io::ErrorKind::NotFound => FailureKind::NotFound,
        _ => FailureKind::Other,
    }
}

/// O caminho real do pai, mais o nome, precisa ser o aprovado: nenhum link no meio do caminho.
fn verify_real(
    requested: &str,
    wanted: &NormalizedPath,
    policy: &Policy,
) -> Result<(), ItemStatus> {
    let path = Path::new(requested);
    let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
        return Err(failed(FailureKind::PolicyDenied, "caminho sem pai"));
    };
    let real_parent =
        fs::canonicalize(parent).map_err(|e| failed(classify(&e), format!("pai: {e}")))?;
    let real: PathBuf = real_parent.join(name);
    let real_s = real.to_string_lossy().into_owned();
    match NormalizedPath::parse_posix(&real_s) {
        Ok(n) if n == *wanted => {}
        _ => {
            return Err(failed(
                FailureKind::TargetChanged,
                "o caminho real difere do aprovado (link no caminho)",
            ))
        }
    }
    if let Verdict::Deny(reason) = policy.check_path(&real_s) {
        return Err(failed(FailureKind::PolicyDenied, format!("{reason:?}")));
    }
    Ok(())
}

/// Apaga `requested` (arquivo, link ou pasta) sem seguir links nem cruzar pontos de montagem.
pub fn delete_path_safely(requested: &str, policy: &Policy) -> ItemStatus {
    let wanted = match NormalizedPath::parse_posix(requested) {
        Ok(p) => p,
        Err(e) => return failed(FailureKind::PolicyDenied, format!("caminho inválido: {e}")),
    };
    if let Verdict::Deny(reason) = policy.check_path(requested) {
        return failed(FailureKind::PolicyDenied, format!("{reason:?}"));
    }
    if let Err(status) = verify_real(requested, &wanted, policy) {
        return status;
    }
    let dev = match fs::symlink_metadata(requested) {
        Ok(m) => m.dev(),
        Err(e) => return failed(classify(&e), format!("abrir: {e}")),
    };
    delete_inner(Path::new(requested), policy, dev, 0)
}

fn delete_inner(path: &Path, policy: &Policy, dev: u64, depth: u32) -> ItemStatus {
    if depth > MAX_DEPTH {
        return failed(FailureKind::Other, "estrutura de pastas profunda demais");
    }
    let s = path.to_string_lossy();
    if let Verdict::Deny(reason) = policy.check_path(&s) {
        return failed(FailureKind::PolicyDenied, format!("{reason:?}"));
    }
    let meta = match fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return ItemStatus::Skipped,
        Err(e) => return failed(classify(&e), format!("atributos: {e}")),
    };
    if meta.dev() != dev {
        return failed(
            FailureKind::PolicyDenied,
            "há um ponto de montagem dentro do alvo; nada foi apagado dele",
        );
    }
    if meta.is_dir() {
        let children = match fs::read_dir(path) {
            Ok(rd) => rd,
            Err(e) => return failed(classify(&e), format!("listar: {e}")),
        };
        for child in children.flatten() {
            match delete_inner(&child.path(), policy, dev, depth + 1) {
                ItemStatus::Succeeded | ItemStatus::Skipped => {}
                other => return other,
            }
        }
        return match fs::remove_dir(path) {
            Ok(()) => ItemStatus::Succeeded,
            Err(e) => failed(classify(&e), format!("apagar: {e}")),
        };
    }
    // Arquivo comum ou link simbólico: remove o próprio nome, nunca o alvo do link.
    match fs::remove_file(path) {
        Ok(()) => ItemStatus::Succeeded,
        Err(e) => failed(classify(&e), format!("apagar: {e}")),
    }
}

/// Codifica um caminho como a especificação da Lixeira pede (percent-encoding, `/` preservada).
pub fn trash_encode(path: &str) -> String {
    let mut out = String::new();
    for b in path.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'/' | b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn trash_dir() -> Option<PathBuf> {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .map(|d| d.join("Trash"))
}

fn local_timestamp() -> String {
    crate::cmd::run("date", &["+%Y-%m-%dT%H:%M:%S"], crate::cmd::SHORT)
        .map(|s| s.trim().to_owned())
        .filter(|s| s.len() == 19)
        .unwrap_or_else(|| "1970-01-01T00:00:00".into())
}

/// Envia para a Lixeira do usuário (freedesktop.org Trash 1.0) sem seguir links. Só vale quando
/// a Lixeira fica no mesmo volume do item; em outro volume falha sem mexer em nada.
/// Raiz do volume que contém `path`: o ancestral mais alto no mesmo dispositivo.
pub fn volume_top(path: &Path) -> Option<PathBuf> {
    let dev = fs::symlink_metadata(path).ok()?.dev();
    let mut top = path.parent()?.to_path_buf();
    while let Some(up) = top.parent() {
        match fs::symlink_metadata(up) {
            Ok(m) if m.dev() == dev => top = up.to_path_buf(),
            _ => break,
        }
    }
    Some(top)
}

/// Lixeira do volume (`<raiz>/.Trash-<uid>`), com `info` e `files` privados do usuário.
fn recycle_on_volume(requested: &str) -> Result<(), String> {
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
    let path = Path::new(requested);
    let top = volume_top(path).ok_or("raiz do volume não encontrada")?;
    let uid = fs::metadata("/proc/self").map_err(|e| e.to_string())?.uid();
    let trash = top.join(format!(".Trash-{uid}"));
    let (files, info) = (trash.join("files"), trash.join("info"));
    let mut b = fs::DirBuilder::new();
    b.recursive(true).mode(0o700);
    b.create(&files).map_err(|e| e.to_string())?;
    b.create(&info).map_err(|e| e.to_string())?;
    let _ = fs::set_permissions(&trash, fs::Permissions::from_mode(0o700));
    let base = path
        .file_name()
        .map_or_else(|| "item".into(), |n| n.to_string_lossy().into_owned());
    let mut name = base.clone();
    let mut n = 1u32;
    while files.join(&name).exists() || info.join(format!("{name}.trashinfo")).exists() {
        n += 1;
        name = format!("{base}.{n}");
        if n > 10_000 {
            return Err("nomes demais repetidos na Lixeira".into());
        }
    }
    // Na Lixeira de volume o caminho é relativo à raiz do volume.
    let rel = path.strip_prefix(&top).map_err(|e| e.to_string())?;
    let info_path = info.join(format!("{name}.trashinfo"));
    let body = format!(
        "[Trash Info]\nPath={}\nDeletionDate={}\n",
        trash_encode(&rel.to_string_lossy()),
        local_timestamp()
    );
    fs::write(&info_path, body).map_err(|e| e.to_string())?;
    fs::rename(path, files.join(&name)).map_err(|e| {
        let _ = fs::remove_file(&info_path);
        e.to_string()
    })
}

/// Remove de `Trash/info` os `.trashinfo` cujo arquivo já não está em `Trash/files` (e o índice
/// de tamanhos), que sobram depois de esvaziar a Lixeira por fora do gerenciador de arquivos.
pub fn prune_orphan_trashinfo() -> usize {
    let Some(trash) = trash_dir() else { return 0 };
    prune_orphans_in(&trash)
}

pub fn prune_orphans_in(trash: &Path) -> usize {
    let (files, info) = (trash.join("files"), trash.join("info"));
    let Ok(rd) = fs::read_dir(&info) else {
        return 0;
    };
    let mut removed = 0;
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let Some(stem) = name.strip_suffix(".trashinfo") else {
            continue;
        };
        if fs::symlink_metadata(files.join(stem)).is_err() && fs::remove_file(e.path()).is_ok() {
            removed += 1;
        }
    }
    if fs::read_dir(&files).is_ok_and(|mut d| d.next().is_none()) {
        let _ = fs::remove_file(trash.join("directorysizes"));
    }
    removed
}

pub fn recycle_path_safely(requested: &str, policy: &Policy) -> ItemStatus {
    recycle_into(requested, policy, trash_dir())
}

pub fn recycle_into(requested: &str, policy: &Policy, trash: Option<PathBuf>) -> ItemStatus {
    let wanted = match NormalizedPath::parse_posix(requested) {
        Ok(p) => p,
        Err(e) => return failed(FailureKind::PolicyDenied, format!("caminho inválido: {e}")),
    };
    if policy.check_path(requested) != Verdict::Allow {
        return failed(FailureKind::PolicyDenied, "recusado pela política");
    }
    if let Err(status) = verify_real(requested, &wanted, policy) {
        return status;
    }
    let Some(trash) = trash else {
        return failed(FailureKind::NotFound, "Lixeira do usuário não encontrada");
    };
    let (files, info) = (trash.join("files"), trash.join("info"));
    if let Err(e) = fs::create_dir_all(&files).and_then(|()| fs::create_dir_all(&info)) {
        return failed(classify(&e), format!("Lixeira: {e}"));
    }
    let base = Path::new(requested)
        .file_name()
        .map_or_else(|| "item".into(), |n| n.to_string_lossy().into_owned());
    let mut name = base.clone();
    let mut n = 1u32;
    while files.join(&name).exists() || info.join(format!("{name}.trashinfo")).exists() {
        n += 1;
        name = format!("{base}.{n}");
        if n > 10_000 {
            return failed(FailureKind::Other, "nomes demais repetidos na Lixeira");
        }
    }
    let info_path = info.join(format!("{name}.trashinfo"));
    let body = format!(
        "[Trash Info]\nPath={}\nDeletionDate={}\n",
        trash_encode(requested),
        local_timestamp()
    );
    // A informação vem primeiro: um item sem `.trashinfo` não apareceria para restaurar.
    if let Err(e) = fs::write(&info_path, body) {
        return failed(classify(&e), format!("Lixeira: {e}"));
    }
    match fs::rename(requested, files.join(&name)) {
        Ok(()) => ItemStatus::Succeeded,
        Err(e) => {
            let _ = fs::remove_file(&info_path);
            if e.kind() == std::io::ErrorKind::CrossesDevices {
                // Outro volume (por exemplo /tmp em tmpfs ou um segundo disco): vale a Lixeira
                // do próprio volume, `<raiz do volume>/.Trash-<uid>`, como manda a especificação.
                match recycle_on_volume(requested) {
                    Ok(()) => ItemStatus::Succeeded,
                    Err(why) => failed(
                        FailureKind::Other,
                        format!("a Lixeira está em outro volume e a do volume falhou: {why}"),
                    ),
                }
            } else {
                failed(classify(&e), format!("mover para a Lixeira: {e}"))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use klyn_core::policy::PolicyContext;
    use std::os::unix::fs::symlink;

    fn policy() -> Policy {
        Policy::new(PolicyContext {
            current_user: "ana".into(),
            own_pid: 1,
        })
    }

    fn tmp() -> tempfile::TempDir {
        // Dentro de /tmp a política só libera o conteúdo.
        tempfile::Builder::new()
            .prefix("klyn-t-")
            .tempdir_in("/tmp")
            .expect("tmp")
    }

    #[test]
    fn lists_without_following_links_and_marks_hardlinks() {
        let d = tmp();
        fs::write(d.path().join("a.txt"), "12345").unwrap();
        fs::create_dir(d.path().join("sub")).unwrap();
        symlink("/etc", d.path().join("ln")).unwrap();
        fs::hard_link(d.path().join("a.txt"), d.path().join("b.txt")).unwrap();
        let mut e = LinuxScanner.list_dir(d.path().to_str().unwrap()).unwrap();
        e.sort_by(|a, b| a.name.cmp(&b.name));
        let by = |n: &str| e.iter().find(|x| x.name == n).unwrap();
        assert_eq!(by("a.txt").size_bytes, Some(5));
        assert!(by("a.txt").hardlink_id.is_some());
        assert_eq!(by("a.txt").hardlink_id, by("b.txt").hardlink_id);
        assert!(by("sub").is_dir && !by("sub").is_link);
        assert!(by("ln").is_link && !by("ln").is_dir && by("ln").size_bytes.is_none());
        assert!(LinuxScanner.list_dir("relativo").is_err());
    }

    #[test]
    fn deletes_a_tree_but_never_follows_a_link_inside_it() {
        let outside = tmp();
        fs::write(outside.path().join("precioso"), "x").unwrap();
        let d = tmp();
        let target = d.path().join("alvo");
        fs::create_dir_all(target.join("a/b")).unwrap();
        fs::write(target.join("a/b/c.bin"), "x").unwrap();
        symlink(outside.path(), target.join("a/link")).unwrap();
        let st = delete_path_safely(target.to_str().unwrap(), &policy());
        assert_eq!(st, ItemStatus::Succeeded);
        assert!(!target.exists());
        assert!(
            outside.path().join("precioso").exists(),
            "o alvo do link ficou intacto"
        );
    }

    #[test]
    fn refuses_policy_denied_and_link_in_the_path() {
        let d = tmp();
        assert!(matches!(
            delete_path_safely("/etc/passwd", &policy()),
            ItemStatus::Failed {
                kind: FailureKind::PolicyDenied,
                ..
            }
        ));
        assert!(matches!(
            delete_path_safely("/tmp", &policy()),
            ItemStatus::Failed {
                kind: FailureKind::PolicyDenied,
                ..
            }
        ));
        let real = d.path().join("real");
        fs::create_dir(&real).unwrap();
        fs::write(real.join("f"), "x").unwrap();
        symlink(&real, d.path().join("atalho")).unwrap();
        let via_link = d.path().join("atalho/f");
        let st = delete_path_safely(via_link.to_str().unwrap(), &policy());
        assert!(
            matches!(
                st,
                ItemStatus::Failed {
                    kind: FailureKind::TargetChanged,
                    ..
                }
            ),
            "{st:?}"
        );
        assert!(real.join("f").exists());
    }

    #[test]
    fn deleting_a_symlink_removes_only_the_link() {
        let d = tmp();
        let real = d.path().join("real");
        fs::write(&real, "x").unwrap();
        let ln = d.path().join("ln");
        symlink(&real, &ln).unwrap();
        assert_eq!(
            delete_path_safely(ln.to_str().unwrap(), &policy()),
            ItemStatus::Succeeded
        );
        assert!(!ln.exists() && real.exists());
    }

    #[test]
    fn trash_encodes_and_moves_with_info_file() {
        assert_eq!(
            trash_encode("/home/ana/Meu arquivo é.txt"),
            "/home/ana/Meu%20arquivo%20%C3%A9.txt"
        );
        let d = tmp();
        let trash = d.path().join("Trash");
        let f = d.path().join("lixo.txt");
        fs::write(&f, "x").unwrap();
        let st = recycle_into(f.to_str().unwrap(), &policy(), Some(trash.clone()));
        assert_eq!(st, ItemStatus::Succeeded);
        assert!(!f.exists());
        assert!(trash.join("files/lixo.txt").exists());
        let info = fs::read_to_string(trash.join("info/lixo.txt.trashinfo")).unwrap();
        assert!(info.starts_with("[Trash Info]\nPath=/tmp/klyn-t-"));
        assert!(info.contains("DeletionDate="));
        // Mesmo nome de novo: não sobrescreve.
        fs::write(&f, "y").unwrap();
        assert_eq!(
            recycle_into(f.to_str().unwrap(), &policy(), Some(trash.clone())),
            ItemStatus::Succeeded
        );
        assert!(trash.join("files/lixo.txt.2").exists());
    }

    #[test]
    fn orphan_trashinfo_is_pruned_and_live_ones_stay() {
        let d = tmp();
        let t = d.path().join("Trash");
        fs::create_dir_all(t.join("files")).expect("files");
        fs::create_dir_all(t.join("info")).expect("info");
        fs::write(t.join("files/vivo"), "x").expect("w");
        fs::write(t.join("info/vivo.trashinfo"), "i").expect("w");
        fs::write(t.join("info/orfao.trashinfo"), "i").expect("w");
        assert_eq!(prune_orphans_in(&t), 1);
        assert!(t.join("info/vivo.trashinfo").exists());
        assert!(!t.join("info/orfao.trashinfo").exists());
    }

    #[test]
    fn volume_top_stays_on_the_same_device() {
        let d = tmp();
        let f = d.path().join("a/b");
        fs::create_dir_all(&f).expect("dirs");
        let top = volume_top(&f).expect("top");
        assert!(f.starts_with(&top));
    }
}
