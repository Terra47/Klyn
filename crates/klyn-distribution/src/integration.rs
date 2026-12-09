//! Integração com o sistema do usuário, sempre sem privilégios elevados: atalhos `.lnk` no
//! Windows e `klyn.desktop` no Linux.

use std::fs;
use std::path::{Path, PathBuf};

use crate::paths::xdg_data_home;
use crate::DistError;

/// Texto do `klyn.desktop`. O caminho do executável vai entre aspas, com os caracteres
/// especiais da especificação Desktop Entry escapados.
pub fn desktop_entry(exec: &Path, icon: Option<&Path>) -> String {
    let mut out = String::from("[Desktop Entry]\nType=Application\nName=Klyn\n");
    out.push_str("Comment=Manutenção e monitoramento do computador\n");
    out.push_str(&format!("Exec={}\n", quote_exec(&exec.to_string_lossy())));
    if let Some(icon) = icon {
        out.push_str(&format!("Icon={}\n", icon.to_string_lossy()));
    }
    out.push_str("Terminal=false\nCategories=System;Monitor;\n");
    out
}

fn quote_exec(path: &str) -> String {
    let mut q = String::from("\"");
    for c in path.chars() {
        match c {
            '"' | '`' | '$' | '\\' => {
                q.push('\\');
                q.push(c);
            }
            '%' => q.push_str("%%"),
            _ => q.push(c),
        }
    }
    q.push('"');
    q
}

/// Grava `<applications>/klyn.desktop`. Devolve o caminho do arquivo.
pub fn write_desktop_entry(
    applications_dir: &Path,
    exec: &Path,
    icon: Option<&Path>,
) -> Result<PathBuf, DistError> {
    fs::create_dir_all(applications_dir).map_err(|e| DistError::io(applications_dir, e))?;
    let file = applications_dir.join("klyn.desktop");
    fs::write(&file, desktop_entry(exec, icon)).map_err(|e| DistError::io(&file, e))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&file, fs::Permissions::from_mode(0o755))
            .map_err(|e| DistError::io(&file, e))?;
    }
    Ok(file)
}

/// Cria os atalhos do usuário para `exe`: Área de Trabalho e Menu Iniciar no Windows,
/// `~/.local/share/applications/klyn.desktop` no Linux.
pub fn create_shortcuts(exe: &Path) -> Result<(), DistError> {
    #[cfg(windows)]
    {
        windows_shortcuts(exe)
    }
    #[cfg(not(windows))]
    {
        let dir = xdg_data_home()?.join("applications");
        write_desktop_entry(&dir, exe, None).map(|_| ())
    }
}

/// Remove os atalhos criados por `create_shortcuts`.
pub fn remove_shortcuts() -> Result<(), DistError> {
    #[cfg(windows)]
    {
        run_powershell(
            "foreach($d in @([Environment]::GetFolderPath('Desktop'),[Environment]::GetFolderPath('Programs'))){ Remove-Item -LiteralPath (Join-Path $d 'Klyn.lnk') -ErrorAction SilentlyContinue }",
            None,
        )
    }
    #[cfg(not(windows))]
    {
        let file = xdg_data_home()?.join("applications/klyn.desktop");
        match fs::remove_file(&file) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(DistError::io(&file, e)),
        }
    }
}

#[cfg(windows)]
fn windows_shortcuts(exe: &Path) -> Result<(), DistError> {
    // O caminho segue por variável de ambiente, nunca dentro do texto do script.
    run_powershell(
        "$s=New-Object -ComObject WScript.Shell; \
         foreach($d in @([Environment]::GetFolderPath('Desktop'),[Environment]::GetFolderPath('Programs'))){ \
           $l=$s.CreateShortcut((Join-Path $d 'Klyn.lnk')); \
           $l.TargetPath=$env:KLYN_EXE; \
           $l.WorkingDirectory=(Split-Path -Parent $env:KLYN_EXE); \
           $l.Description='Klyn'; \
           $l.Save() }",
        Some(exe),
    )
}

#[cfg(windows)]
fn run_powershell(script: &str, exe: Option<&Path>) -> Result<(), DistError> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut cmd = Command::new("powershell.exe");
    cmd.args(["-NoProfile", "-NonInteractive", "-Command", script])
        .creation_flags(CREATE_NO_WINDOW);
    if let Some(exe) = exe {
        cmd.env("KLYN_EXE", exe);
    }
    let out = cmd
        .output()
        .map_err(|e| DistError::io("powershell.exe", e))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(DistError::Feed(format!(
            "falha ao criar os atalhos: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_entry_has_the_required_keys() {
        let text = desktop_entry(Path::new("/home/ana/.local/share/klyn/app/klyn"), None);
        assert!(text.starts_with("[Desktop Entry]\n"));
        assert!(text.contains("Type=Application\n"));
        assert!(text.contains("Name=Klyn\n"));
        assert!(text.contains("Exec=\"/home/ana/.local/share/klyn/app/klyn\"\n"));
        assert!(text.contains("Terminal=false\n"));
        assert!(!text.contains("Icon="));
    }

    #[test]
    fn exec_path_with_special_characters_is_escaped() {
        let text = desktop_entry(Path::new("/tmp/a b/\"x\"$y%z"), Some(Path::new("/i.png")));
        assert!(text.contains("Exec=\"/tmp/a b/\\\"x\\\"\\$y%%z\"\n"));
        assert!(text.contains("Icon=/i.png\n"));
    }

    #[test]
    fn writes_the_file_into_the_applications_folder() {
        let dir = tempfile::tempdir().unwrap();
        let apps = dir.path().join("applications");
        let file = write_desktop_entry(&apps, Path::new("/opt/klyn/klyn"), None).unwrap();
        assert_eq!(file, apps.join("klyn.desktop"));
        assert!(fs::read_to_string(file).unwrap().contains("Exec="));
    }
}
