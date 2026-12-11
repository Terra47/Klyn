//! Caminhos (do Windows e, no Linux, absolutos POSIX) normalizados de forma léxica, antes de qualquer política olhar para eles.
//!
//! A normalização é a primeira defesa contra caminhos disfarçados (`..`, barras trocadas, nomes
//! curtos 8.3, fluxos alternativos, prefixos de dispositivo). Ela **não** substitui a verificação
//! pelo handle feita pelo auxiliar elevado: links simbólicos e junções só aparecem ao abrir o
//! arquivo de verdade (ver KLYN_GUIDE.md, seção 10.2).

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Por que um caminho foi recusado antes mesmo de chegar às políticas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error, Serialize, Deserialize)]
pub enum PathError {
    #[error("caminho vazio ou com caracteres de controle")]
    Empty,
    #[error("o caminho precisa ser absoluto")]
    NotAbsolute,
    #[error("caminhos de rede (UNC) e de dispositivo não são aceitos")]
    NetworkOrDevice,
    #[error("o caminho sai da raiz da unidade")]
    EscapesRoot,
    #[error("componente com caractere inválido ou fluxo alternativo")]
    InvalidComponent,
    #[error("nome curto 8.3 não é aceito; use o nome completo")]
    ShortName,
}

/// Caminho absoluto sem `.`/`..`. No Windows: unidade local (`drive` = letra) e componentes em
/// minúsculas. No Linux: `drive` = `/` e componentes exatamente como estão (o sistema de
/// arquivos diferencia maiúsculas).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct NormalizedPath {
    drive: char,
    components: Vec<String>,
}

/// Separador do caminho, pelo formato da base: `/` para caminhos POSIX, `\\` para os do Windows.
pub fn separator_for(base: &str) -> char {
    if base.starts_with('/') {
        '/'
    } else {
        '\\'
    }
}

/// Junta uma entrada ao caminho da pasta usando o separador do próprio caminho.
pub fn join(base: &str, name: &str) -> String {
    let sep = separator_for(base);
    format!("{}{sep}{name}", base.trim_end_matches(['\\', '/']))
}

impl NormalizedPath {
    /// Analisa e normaliza um caminho. Qualquer ambiguidade vira erro: na dúvida, recusa.
    pub fn parse(raw: &str) -> Result<Self, PathError> {
        if raw.trim().is_empty() || raw.chars().any(char::is_control) {
            return Err(PathError::Empty);
        }
        // Em sistemas POSIX, o caminho que começa com `/` é POSIX. No Windows `/x` continua
        // recusado como relativo.
        if cfg!(unix) && raw.starts_with('/') {
            return Self::parse_posix(raw);
        }
        let s = raw.replace('/', "\\");

        // Único prefixo estendido aceito é `\\?\X:\`. Qualquer outro (`\\?\UNC`, `\\?\GLOBALROOT`,
        // `\\?\Volume{...}`, `\\.\`) e UNC comum (`\\servidor\`) é recusado.
        let (rest, extended) = if let Some(after) = s.strip_prefix("\\\\?\\") {
            (after, true)
        } else if s.starts_with("\\\\") {
            return Err(PathError::NetworkOrDevice);
        } else {
            (s.as_str(), false)
        };

        let mut chars = rest.chars();
        let (Some(letter), Some(':')) = (chars.next(), chars.next()) else {
            return Err(if extended {
                PathError::NetworkOrDevice
            } else {
                PathError::NotAbsolute
            });
        };
        if !letter.is_ascii_alphabetic() {
            return Err(PathError::NotAbsolute);
        }
        let after_drive = chars.as_str();
        // `C:pasta` é relativo ao diretório atual da unidade: não é absoluto.
        if !after_drive.is_empty() && !after_drive.starts_with('\\') {
            return Err(PathError::NotAbsolute);
        }

        let mut components: Vec<String> = Vec::new();
        for part in after_drive.split('\\') {
            if part.is_empty() || part == "." {
                continue;
            }
            if part == ".." {
                if components.pop().is_none() {
                    return Err(PathError::EscapesRoot);
                }
                continue;
            }
            // O Windows ignora pontos e espaços no fim de um componente.
            let trimmed = part.trim_end_matches(['.', ' ']);
            if trimmed.is_empty() {
                return Err(PathError::InvalidComponent);
            }
            if trimmed
                .chars()
                .any(|c| matches!(c, ':' | '<' | '>' | '"' | '|' | '?' | '*'))
            {
                return Err(PathError::InvalidComponent);
            }
            if is_short_name(trimmed) {
                return Err(PathError::ShortName);
            }
            components.push(trimmed.to_lowercase());
        }

        Ok(Self {
            drive: letter.to_ascii_lowercase(),
            components,
        })
    }

    /// Caminho absoluto POSIX. `//` no começo (rede/dispositivo em alguns sistemas) e barra
    /// invertida em componentes são recusados.
    pub fn parse_posix(raw: &str) -> Result<Self, PathError> {
        if raw.trim().is_empty() || raw.chars().any(char::is_control) {
            return Err(PathError::Empty);
        }
        if !raw.starts_with('/') {
            return Err(PathError::NotAbsolute);
        }
        if raw.starts_with("//") {
            return Err(PathError::NetworkOrDevice);
        }
        let mut components: Vec<String> = Vec::new();
        for part in raw.split('/') {
            if part.is_empty() || part == "." {
                continue;
            }
            if part == ".." {
                if components.pop().is_none() {
                    return Err(PathError::EscapesRoot);
                }
                continue;
            }
            if part.contains('\\') {
                return Err(PathError::InvalidComponent);
            }
            components.push(part.to_owned());
        }
        Ok(Self {
            drive: '/',
            components,
        })
    }

    pub fn is_posix(&self) -> bool {
        self.drive == '/'
    }

    pub fn drive(&self) -> char {
        self.drive
    }

    /// Componentes após a raiz da unidade (minúsculos no Windows, exatos no Linux).
    pub fn components(&self) -> &[String] {
        &self.components
    }

    pub fn is_volume_root(&self) -> bool {
        self.components.is_empty()
    }
}

/// Padrão 8.3 (`PROGRA~1`): até 8 caracteres, `~`, dígitos, com extensão opcional.
fn is_short_name(name: &str) -> bool {
    let base = name.split('.').next().unwrap_or(name);
    match base.rsplit_once('~') {
        Some((head, digits)) => {
            !head.is_empty()
                && head.chars().count() <= 6
                && !digits.is_empty()
                && digits.chars().all(|c| c.is_ascii_digit())
        }
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok(raw: &str) -> NormalizedPath {
        NormalizedPath::parse(raw).unwrap()
    }

    #[test]
    fn normalizes_case_slashes_and_dots() {
        let p = ok("C:/Users/Ana/./Docs\\..\\Docs/");
        assert_eq!(p.drive(), 'c');
        assert_eq!(p.components(), ["users", "ana", "docs"]);
    }

    #[test]
    fn traversal_is_resolved_lexically() {
        let p = ok(r"C:\Users\ana\..\..\Windows\System32");
        assert_eq!(p.components(), ["windows", "system32"]);
    }

    #[test]
    fn extended_prefix_with_drive_is_accepted() {
        assert_eq!(ok(r"\\?\C:\Windows").components(), ["windows"]);
    }

    #[test]
    fn trailing_dots_and_spaces_are_ignored_like_windows_does() {
        assert_eq!(
            ok("C:\\Windows. \\System32...").components(),
            ["windows", "system32"]
        );
    }

    #[test]
    fn root_is_detected() {
        assert!(ok(r"C:\").is_volume_root());
        assert!(ok("c:").is_volume_root());
        assert!(ok(r"C:\Windows\..").is_volume_root());
    }

    #[test]
    fn rejects_unsafe_forms() {
        let cases = [
            ("", PathError::Empty),
            ("   ", PathError::Empty),
            ("C:\\a\0b", PathError::Empty),
            (r"pasta\arquivo", PathError::NotAbsolute),
            (r"C:pasta", PathError::NotAbsolute),
            (r"\Windows", PathError::NotAbsolute),
            (r"\\servidor\share\x", PathError::NetworkOrDevice),
            (r"\\?\UNC\servidor\share", PathError::NetworkOrDevice),
            (r"\\?\GLOBALROOT\Device\X", PathError::NetworkOrDevice),
            (r"\\?\Volume{1234}\x", PathError::NetworkOrDevice),
            (r"\\.\PhysicalDrive0", PathError::NetworkOrDevice),
            (r"C:\..\Windows", PathError::EscapesRoot),
            (r"C:\a\..\..\b", PathError::EscapesRoot),
            (r"C:\a\b:secreto", PathError::InvalidComponent),
            (r"C:\a\b.txt:stream", PathError::InvalidComponent),
            (r"C:\a\b*", PathError::InvalidComponent),
            (r"C:\a\...\b", PathError::InvalidComponent),
            (r"C:\PROGRA~1\app", PathError::ShortName),
            (r"C:\Users\ANA~1\x", PathError::ShortName),
            (r"C:\DOCUME~2.TXT", PathError::ShortName),
        ];
        for (raw, expected) in cases {
            assert_eq!(
                NormalizedPath::parse(raw),
                Err(expected),
                "caminho: {raw:?}"
            );
        }
    }

    #[test]
    fn tilde_in_ordinary_names_is_not_a_short_name() {
        assert!(NormalizedPath::parse(r"C:\a\relatorio~final.docx").is_ok());
        assert!(NormalizedPath::parse(r"C:\a\~tmp").is_ok());
    }

    #[test]
    fn posix_paths_are_normalized_without_changing_case() {
        let p = NormalizedPath::parse_posix("/home/Ana/./Docs/../.cache/").unwrap();
        assert!(p.is_posix());
        assert_eq!(p.components(), ["home", "Ana", ".cache"]);
        assert!(NormalizedPath::parse_posix("/").unwrap().is_volume_root());
    }

    #[test]
    fn posix_rejects_relative_escape_and_double_slash() {
        assert_eq!(
            NormalizedPath::parse_posix("home/x"),
            Err(PathError::NotAbsolute)
        );
        assert_eq!(
            NormalizedPath::parse_posix("/.."),
            Err(PathError::EscapesRoot)
        );
        assert_eq!(
            NormalizedPath::parse_posix("/a/../../b"),
            Err(PathError::EscapesRoot)
        );
        assert_eq!(
            NormalizedPath::parse_posix("//srv/x"),
            Err(PathError::NetworkOrDevice)
        );
        assert_eq!(
            NormalizedPath::parse_posix("/a\\b"),
            Err(PathError::InvalidComponent)
        );
        assert_eq!(NormalizedPath::parse_posix("/a\0b"), Err(PathError::Empty));
    }

    #[test]
    fn join_uses_the_separator_of_the_base() {
        assert_eq!(join("/home/ana/.cache/", "x"), "/home/ana/.cache/x");
        assert_eq!(join("C:\\Users\\Ana\\", "x"), "C:\\Users\\Ana\\x");
    }

    #[cfg(unix)]
    #[test]
    fn parse_picks_posix_on_unix_and_windows_by_drive() {
        assert!(NormalizedPath::parse("/etc/passwd").unwrap().is_posix());
        assert_eq!(NormalizedPath::parse("C:\\Users").unwrap().drive(), 'c');
    }

    #[cfg(windows)]
    #[test]
    fn parse_rejects_posix_shape_on_windows() {
        assert!(NormalizedPath::parse("/etc/passwd").is_err());
    }
}
