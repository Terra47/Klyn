//! Desinstalação: remove só o que o launcher gerencia dentro da pasta de dados do usuário.

use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use crate::integration::remove_shortcuts;
use crate::paths::{app_dir, downloads_dir, state_path};
use crate::settings::settings_path;
use crate::DistError;

/// Pastas gerenciadas, relativas à pasta de dados.
fn managed_dirs(install: &Path) -> Vec<std::path::PathBuf> {
    vec![
        app_dir(install),
        downloads_dir(install),
        install.join(".app.staging"),
        install.join(".app.old"),
    ]
}

/// Arquivos gerenciados na pasta de dados.
fn managed_files(install: &Path) -> Vec<std::path::PathBuf> {
    vec![
        state_path(install),
        install.join("state.json.tmp"),
        install.join("feed-cache.json"),
        settings_path(install),
        install.join("launcher-settings.json.tmp"),
    ]
}

/// Remove o Klyn instalado, os atalhos e os arquivos do launcher.
///
/// Só toca em nomes fixos dentro de `install`. Se sobrar qualquer outro arquivo na pasta
/// (por exemplo, dados criados por outra coisa), ela é mantida. Devolve quantos itens
/// foram removidos.
pub fn uninstall(install: &Path) -> Result<usize, DistError> {
    uninstall_with(install, remove_shortcuts)
}

/// Igual a [`uninstall`], com a remoção dos atalhos injetada (os testes não tocam nos atalhos reais).
fn uninstall_with(
    install: &Path,
    remove_links: impl FnOnce() -> Result<(), DistError>,
) -> Result<usize, DistError> {
    // Trava de sanidade: a pasta de dados do Klyn sempre se chama Klyn ou klyn.
    let name = install.file_name().and_then(|n| n.to_str()).unwrap_or("");
    if name != "Klyn" && name != "klyn" {
        return Err(DistError::Feed(format!(
            "pasta de dados inesperada: {}",
            install.display()
        )));
    }
    // Primeiro tira a pasta do app do caminho por renomeação: se o Klyn estiver aberto o Windows
    // recusa aqui, antes de qualquer arquivo ser apagado, e a instalação não fica pela metade.
    let app = app_dir(install);
    let parked = install.join(".app.old");
    if app.exists() {
        if parked.exists() {
            fs::remove_dir_all(&parked).map_err(|e| DistError::app_dir(&parked, e))?;
        }
        fs::rename(&app, &parked).map_err(|e| DistError::app_dir(&app, e))?;
    }
    let mut removed = 0;
    for dir in managed_dirs(install) {
        match fs::remove_dir_all(&dir) {
            Ok(()) => removed += 1,
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(e) => return Err(DistError::io(&dir, e)),
        }
    }
    for file in managed_files(install) {
        match fs::remove_file(&file) {
            Ok(()) => removed += 1,
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(e) => return Err(DistError::io(&file, e)),
        }
    }
    // Atalhos são conforto: se não der para remover, a desinstalação segue.
    let _ = remove_links();
    // Só apaga a pasta se ficou vazia; `remove_dir` recusa pasta com conteúdo.
    let _ = fs::remove_dir(install);
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn populated(base: &Path) -> std::path::PathBuf {
        let install = base.join("Klyn");
        fs::create_dir_all(app_dir(&install)).unwrap();
        fs::write(app_dir(&install).join("klyn.exe"), b"x").unwrap();
        fs::create_dir_all(downloads_dir(&install)).unwrap();
        fs::write(state_path(&install), b"{}").unwrap();
        fs::write(install.join("feed-cache.json"), b"{}").unwrap();
        fs::write(settings_path(&install), b"{}").unwrap();
        install
    }

    #[test]
    fn remove_tudo_o_que_e_gerenciado_e_a_pasta_vazia() {
        let d = tempfile::tempdir().unwrap();
        let install = populated(d.path());
        let n = uninstall_with(&install, || Ok(())).unwrap();
        assert_eq!(n, 5);
        assert!(!install.exists());
    }

    #[test]
    fn mantem_arquivos_de_fora_e_a_pasta() {
        let d = tempfile::tempdir().unwrap();
        let install = populated(d.path());
        fs::write(install.join("meus-dados.db"), b"nao mexa").unwrap();
        uninstall_with(&install, || Ok(())).unwrap();
        assert!(install.join("meus-dados.db").is_file());
        assert!(!app_dir(&install).exists());
    }

    #[test]
    fn recusa_pasta_com_outro_nome() {
        let d = tempfile::tempdir().unwrap();
        let other = d.path().join("Documentos");
        fs::create_dir_all(&other).unwrap();
        fs::write(other.join("a.txt"), b"x").unwrap();
        assert!(uninstall_with(&other, || Ok(())).is_err());
        assert!(other.join("a.txt").is_file());
    }

    #[test]
    fn instalacao_inexistente_nao_da_erro() {
        let d = tempfile::tempdir().unwrap();
        assert_eq!(
            uninstall_with(&d.path().join("Klyn"), || Ok(())).unwrap(),
            0
        );
    }
}
