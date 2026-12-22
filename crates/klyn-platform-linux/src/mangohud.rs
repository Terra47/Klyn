//! MangoHud no Linux: detecção (só leitura) e geração do `MangoHud.conf`. O Klyn não desenha
//! overlay próprio no Linux, não injeta nada em jogo e não baixa o MangoHud; ele apenas informa se
//! o programa já existe e, a pedido da pessoa, grava um arquivo de configuração.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Primeira linha do arquivo gerado. Serve para saber que o arquivo é do Klyn e pode ser
/// regravado sem perder configuração feita à mão.
pub const MARKER: &str =
    "# Gerado pelo Klyn. Edições feitas aqui serão substituídas ao salvar de novo.";

/// Posições aceitas pelo MangoHud.
pub const POSITIONS: [&str; 6] = [
    "top-left",
    "top-center",
    "top-right",
    "bottom-left",
    "bottom-center",
    "bottom-right",
];

/// Escolhas da pessoa para o overlay do MangoHud.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MangoOptions {
    pub fps: bool,
    pub frame_time: bool,
    pub cpu_usage: bool,
    pub cpu_temp: bool,
    pub gpu_usage: bool,
    pub gpu_temp: bool,
    pub vram: bool,
    pub ram: bool,
    pub position: String,
    pub font_size: u32,
    /// Começa escondido; o atalho do MangoHud (Shift_R+F12) liga e desliga.
    pub start_hidden: bool,
}

impl Default for MangoOptions {
    fn default() -> Self {
        Self {
            fps: true,
            frame_time: true,
            cpu_usage: true,
            cpu_temp: false,
            gpu_usage: true,
            gpu_temp: false,
            vram: true,
            ram: true,
            position: "top-left".into(),
            font_size: 20,
            start_hidden: false,
        }
    }
}

/// Texto do `MangoHud.conf`. Posição e tamanho fora do aceito caem no padrão, para o arquivo
/// nunca sair inválido. Cores só em branco, cinza e preto, como o resto do Klyn.
pub fn render_config(opts: &MangoOptions) -> String {
    let position = if POSITIONS.contains(&opts.position.as_str()) {
        opts.position.as_str()
    } else {
        "top-left"
    };
    let font = opts.font_size.clamp(10, 48);
    let mut out = String::new();
    out.push_str(MARKER);
    out.push('\n');
    let flags = [
        (opts.fps, "fps"),
        (opts.frame_time, "frametime"),
        (opts.cpu_usage, "cpu_stats"),
        (opts.cpu_temp, "cpu_temp"),
        (opts.gpu_usage, "gpu_stats"),
        (opts.gpu_temp, "gpu_temp"),
        (opts.vram, "vram"),
        (opts.ram, "ram"),
    ];
    for (on, key) in flags {
        if on {
            out.push_str(key);
            out.push('\n');
        }
    }
    out.push_str(&format!("position={position}\n"));
    out.push_str(&format!("font_size={font}\n"));
    out.push_str("background_alpha=0.5\nbackground_color=000000\n");
    for key in [
        "text_color",
        "gpu_color",
        "cpu_color",
        "vram_color",
        "ram_color",
        "engine_color",
        "frametime_color",
    ] {
        out.push_str(&format!("{key}=FFFFFF\n"));
    }
    if opts.start_hidden {
        out.push_str("no_display\n");
    }
    out
}

/// O conteúdo foi gerado pelo Klyn?
pub fn is_klyn_config(content: &str) -> bool {
    content.lines().next().is_some_and(|l| l.trim() == MARKER)
}

/// Resultado da detecção.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MangoStatus {
    /// Caminho do executável `mangohud`, se estiver no PATH ou em pasta padrão.
    pub binary: Option<PathBuf>,
    /// Há a camada `libMangoHud` instalada (jogos Steam podem usá-la mesmo sem o executável).
    pub layer_installed: bool,
    /// Extensão Flatpak do MangoHud encontrada.
    pub flatpak_extension: bool,
    pub config_path: Option<PathBuf>,
    pub config_exists: bool,
    /// O arquivo existente foi gerado pelo Klyn.
    pub config_is_klyn: bool,
}

fn config_path_from(xdg: Option<&str>, home: Option<&str>) -> Option<PathBuf> {
    let base = xdg
        .filter(|p| p.starts_with('/'))
        .map(PathBuf::from)
        .or_else(|| {
            home.filter(|h| h.starts_with('/'))
                .map(|h| Path::new(h).join(".config"))
        })?;
    Some(base.join("MangoHud").join("MangoHud.conf"))
}

/// Onde o MangoHud lê a configuração da pessoa.
pub fn config_path() -> Option<PathBuf> {
    config_path_from(
        std::env::var("XDG_CONFIG_HOME").ok().as_deref(),
        std::env::var("HOME").ok().as_deref(),
    )
}

fn find_binary(path_var: &str, extra: &[&str]) -> Option<PathBuf> {
    path_var
        .split(':')
        .chain(extra.iter().copied())
        .filter(|d| d.starts_with('/'))
        .map(|d| Path::new(d).join("mangohud"))
        .find(|p| p.is_file())
}

fn layer_present(dirs: &[&str]) -> bool {
    dirs.iter().any(|d| {
        [
            "libMangoHud.so",
            "mangohud/libMangoHud.so",
            "mangohud/x86_64-linux-gnu/libMangoHud.so",
        ]
        .iter()
        .any(|f| Path::new(d).join(f).is_file())
    })
}

/// Só leitura: procura o programa e a configuração. Nada é executado.
pub fn detect() -> MangoStatus {
    let path_var = std::env::var("PATH").unwrap_or_default();
    let binary = find_binary(&path_var, &["/usr/bin", "/usr/local/bin"]);
    let layer_installed = layer_present(&[
        "/usr/lib",
        "/usr/lib64",
        "/usr/lib/x86_64-linux-gnu",
        "/usr/local/lib",
    ]);
    let flatpak_extension =
        Path::new("/var/lib/flatpak/runtime/org.freedesktop.Platform.VulkanLayer.MangoHud")
            .is_dir()
            || std::env::var("HOME").is_ok_and(|h| {
                Path::new(&h)
                .join(".local/share/flatpak/runtime/org.freedesktop.Platform.VulkanLayer.MangoHud")
                .is_dir()
            });
    let config_path = config_path();
    let existing = config_path
        .as_deref()
        .and_then(|p| fs::read_to_string(p).ok());
    MangoStatus {
        binary,
        layer_installed,
        flatpak_extension,
        config_exists: config_path.as_deref().is_some_and(Path::exists),
        config_is_klyn: existing.as_deref().is_some_and(is_klyn_config),
        config_path,
    }
}

/// Grava a configuração. Se já existir um arquivo que não é do Klyn, ele é copiado para
/// `MangoHud.conf.klyn-backup` antes (nunca por cima de uma cópia anterior).
/// Devolve o caminho do backup quando foi feito.
pub fn write_config(path: &Path, content: &str) -> io::Result<Option<PathBuf>> {
    let mut backup = None;
    if let Ok(current) = fs::read_to_string(path) {
        if !is_klyn_config(&current) {
            let target = path.with_extension("conf.klyn-backup");
            if !target.exists() {
                fs::copy(path, &target)?;
            }
            backup = Some(target);
        }
    } else if path.exists() {
        return Err(io::Error::other(
            "o arquivo de configuração não pôde ser lido",
        ));
    }
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("conf.klyn-tmp");
    fs::write(&tmp, content)?;
    fs::rename(&tmp, path)?;
    Ok(backup)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_is_monochrome_and_marked() {
        let c = render_config(&MangoOptions::default());
        assert!(is_klyn_config(&c));
        assert!(c.contains("fps\n") && c.contains("gpu_stats\n") && c.contains("vram\n"));
        assert!(!c.contains("cpu_temp"));
        for line in c.lines().filter(|l| l.contains("_color=")) {
            let v = line.split('=').nth(1).unwrap_or_default();
            assert!(v == "FFFFFF" || v == "000000", "cor fora da paleta: {line}");
        }
    }

    #[test]
    fn invalid_position_and_font_are_corrected() {
        let o = MangoOptions {
            position: "meio".into(),
            font_size: 900,
            ..Default::default()
        };
        let c = render_config(&o);
        assert!(c.contains("position=top-left\n") && c.contains("font_size=48\n"));
    }

    #[test]
    fn hidden_start_adds_no_display() {
        let o = MangoOptions {
            start_hidden: true,
            ..Default::default()
        };
        assert!(render_config(&o).contains("no_display\n"));
        assert!(!render_config(&MangoOptions::default()).contains("no_display"));
    }

    #[test]
    fn config_path_prefers_absolute_xdg() {
        assert_eq!(
            config_path_from(Some("/x/cfg"), Some("/home/a")),
            Some(PathBuf::from("/x/cfg/MangoHud/MangoHud.conf"))
        );
        assert_eq!(
            config_path_from(Some("rel"), Some("/home/a")),
            Some(PathBuf::from("/home/a/.config/MangoHud/MangoHud.conf"))
        );
        assert_eq!(config_path_from(None, None), None);
    }

    #[test]
    fn finds_binary_in_path_only_if_file() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().to_str().unwrap().to_string();
        assert_eq!(find_binary(&p, &[]), None);
        fs::write(d.path().join("mangohud"), "#!/bin/sh").unwrap();
        assert_eq!(find_binary(&p, &[]), Some(d.path().join("mangohud")));
    }

    #[test]
    fn write_backs_up_foreign_file_once_and_rewrites_own() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("MangoHud").join("MangoHud.conf");
        assert_eq!(write_config(&f, "novo").unwrap(), None);
        fs::write(&f, "fps\nmeu_ajuste=1\n").unwrap();
        let b = write_config(&f, &render_config(&MangoOptions::default())).unwrap();
        let b = b.unwrap();
        assert_eq!(fs::read_to_string(&b).unwrap(), "fps\nmeu_ajuste=1\n");
        // Regravar o arquivo do Klyn não toca no backup nem cria outro.
        assert_eq!(
            write_config(&f, &render_config(&MangoOptions::default())).unwrap(),
            None
        );
        assert_eq!(fs::read_to_string(&b).unwrap(), "fps\nmeu_ajuste=1\n");
    }
}
