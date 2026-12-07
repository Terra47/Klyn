//! Leitura do XML que o `wevtutil qe ... /f:xml` devolve. Código puro (sem API do Windows),
//! testado em qualquer plataforma. Só extrai origem, número, nível e horário do evento;
//! a descrição e os dados do evento (que podem ter nomes de pessoas ou caminhos) são ignorados.

use klyn_platform::model::EventRecord;

/// Valor do atributo `name` dentro de uma tag (`<Provider Name='x' .../>`), aceita aspas simples ou duplas.
fn attr(tag: &str, name: &str) -> Option<String> {
    let mut rest = tag;
    while let Some(i) = rest.find(name) {
        let before_ok = i == 0 || rest.as_bytes()[i - 1].is_ascii_whitespace();
        let after = &rest[i + name.len()..];
        let after_trim = after.trim_start();
        if before_ok && after_trim.starts_with('=') {
            let v = after_trim[1..].trim_start();
            let q = v.chars().next()?;
            if q == '\'' || q == '"' {
                let body = &v[1..];
                let end = body.find(q)?;
                return Some(unescape(&body[..end]));
            }
        }
        rest = after;
    }
    None
}

fn unescape(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

/// Texto dentro de `<tag ...>texto</tag>`.
fn element_text<'a>(xml: &'a str, tag: &str) -> Option<&'a str> {
    let open = format!("<{tag}");
    let start = xml.find(&open)?;
    let after_open = &xml[start + open.len()..];
    // Evita confundir `<EventID` com `<EventIDX`.
    if !after_open.starts_with(['>', ' ']) {
        return None;
    }
    let gt = after_open.find('>')?;
    let body = &after_open[gt + 1..];
    let end = body.find("</")?;
    Some(body[..end].trim())
}

/// Tag de abertura inteira (`<TimeCreated SystemTime='...'/>`).
fn open_tag<'a>(xml: &'a str, tag: &str) -> Option<&'a str> {
    let open = format!("<{tag}");
    let start = xml.find(&open)?;
    let rest = &xml[start..];
    let end = rest.find('>')?;
    Some(&rest[..=end])
}

/// Extrai os eventos de um bloco com vários `<Event>...</Event>`. Eventos malformados são ignorados.
pub fn parse_events(log: &str, xml: &str) -> Vec<EventRecord> {
    let mut out = Vec::new();
    for chunk in xml.split("<Event ").skip(1) {
        let chunk = match chunk.find("</System>") {
            Some(e) => &chunk[..e],
            None => continue,
        };
        let provider = open_tag(chunk, "Provider").and_then(|t| attr(t, "Name"));
        let event_id = element_text(chunk, "EventID").and_then(|t| t.parse::<u32>().ok());
        let level = element_text(chunk, "Level").and_then(|t| t.parse::<u8>().ok());
        let time = open_tag(chunk, "TimeCreated").and_then(|t| attr(t, "SystemTime"));
        if let (Some(provider), Some(event_id), Some(level), Some(time)) =
            (provider, event_id, level, time)
        {
            if level == 1 || level == 2 {
                out.push(EventRecord {
                    log: log.to_string(),
                    provider,
                    event_id,
                    critical: level == 1,
                    time,
                });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "<Event xmlns='http://schemas.microsoft.com/win/2004/08/events/event'><System><Provider Name='Microsoft-Windows-Kernel-Power' Guid='{x}'/><EventID Qualifiers='0'>41</EventID><Level>1</Level><TimeCreated SystemTime='2026-12-06T10:15:30.123456700Z'/></System><EventData><Data>segredo</Data></EventData></Event><Event xmlns='http://schemas.microsoft.com/win/2004/08/events/event'><System><Provider Name=\"Disk\"/><EventID>7</EventID><Level>2</Level><TimeCreated SystemTime=\"2026-12-05T01:00:00.000Z\"/></System></Event>";

    #[test]
    fn parses_two_events() {
        let v = parse_events("System", SAMPLE);
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].provider, "Microsoft-Windows-Kernel-Power");
        assert_eq!(v[0].event_id, 41);
        assert!(v[0].critical);
        assert_eq!(v[0].time, "2026-12-06T10:15:30.123456700Z");
        assert_eq!(v[1].provider, "Disk");
        assert!(!v[1].critical);
    }

    #[test]
    fn ignores_malformed_and_other_levels() {
        let bad = "<Event x><System><Provider Name='A'/><EventID>abc</EventID><Level>2</Level><TimeCreated SystemTime='t'/></System></Event><Event x><System><Provider Name='B'/><EventID>1</EventID><Level>4</Level><TimeCreated SystemTime='t'/></System></Event>";
        assert!(parse_events("System", bad).is_empty());
        assert!(parse_events("System", "").is_empty());
    }

    #[test]
    fn unescapes_provider() {
        let x = "<Event x><System><Provider Name='A &amp; B'/><EventID>1</EventID><Level>2</Level><TimeCreated SystemTime='t'/></System></Event>";
        assert_eq!(parse_events("Application", x)[0].provider, "A & B");
    }

    /// Entradas aleatórias (determinísticas) nunca podem causar pânico.
    #[test]
    fn random_input_never_panics() {
        let mut seed: u64 = 0x9E37_79B9_7F4A_7C15;
        let alphabet: Vec<char> = "<>/='\" ()0123456789abcZ&;-\n\t\u{e9}\u{1F600}"
            .chars()
            .collect();
        for _ in 0..2000 {
            let mut s = String::new();
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let len = (seed >> 40) as usize % 200;
            for _ in 0..len {
                seed = seed
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                s.push(alphabet[(seed >> 33) as usize % alphabet.len()]);
            }
            let _ = parse_events("System", &s);
            let _ = parse_events("System", &format!("<Event {s}</System>"));
        }
    }
}
