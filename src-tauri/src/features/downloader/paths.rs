use std::path::{Path, PathBuf};

pub const FILE_MAX_BYTES: usize = 140;

pub fn trim_edges(s: &str) -> &str {
    s.trim_matches(|c: char| c.is_whitespace() || c == '.')
}

fn truncate(s: &str, max_bytes: usize) -> String {
    if s.len() <= max_bytes {
        return s.to_string();
    }
    let (stem, ext) = match s.rfind('.') {
        Some(i) if s.len() - i <= 10 => s.split_at(i),
        _ => (s, ""),
    };
    let mut cut = max_bytes.saturating_sub(ext.len()).min(stem.len());
    while !stem.is_char_boundary(cut) {
        cut -= 1;
    }
    trim_edges(&format!("{}{}", &stem[..cut], ext)).to_string()
}

/// Unicode format characters (category Cf): bidi overrides, zero-width marks and the like can fake extensions.
/// shortcut: hand-listed Cf ranges, extend if new ones matter.
fn is_invisible(c: char) -> bool {
    matches!(c, '\u{AD}' | '\u{600}'..='\u{605}' | '\u{61C}' | '\u{6DD}' | '\u{70F}' | '\u{180E}'
        | '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{2064}' | '\u{2066}'..='\u{206F}'
        | '\u{FEFF}' | '\u{FFF9}'..='\u{FFFB}' | '\u{E0001}' | '\u{E0020}'..='\u{E007F}')
}

pub fn sanitize(name: &str, max_bytes: usize) -> String {
    let replaced: String = name
        .chars()
        .map(|c| if "/\\:*?\"<>|".contains(c) || c.is_control() || is_invisible(c) { '_' } else { c })
        .collect();
    let trimmed = trim_edges(&replaced);
    let mut s = truncate(trimmed, max_bytes);
    // Windows ignores spaces before the extension: "CON .txt" is reserved too.
    let base = s.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
    let reserved = matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ((base.starts_with("COM") || base.starts_with("LPT"))
            && matches!(base.as_bytes().get(3), Some(b'1'..=b'9'))
            && base.len() == 4);
    if reserved {
        // The prefix counts towards `max_bytes`.
        s = format!("_{}", truncate(trimmed, max_bytes.saturating_sub(1)));
    }
    if s.is_empty() { "_".into() } else { s }
}

pub fn reserve_unique(dir: &Path, file_name: &str) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let (stem, ext) = match file_name.rfind('.') {
        Some(i) if i > 0 => file_name.split_at(i),
        _ => (file_name, ""),
    };
    for n in 0..=999 {
        let name = if n == 0 { file_name.to_string() } else { format!("{stem} ({n}){ext}") };
        let path = dir.join(name);
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(_) => return Ok(path),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
    Err(std::io::Error::new(std::io::ErrorKind::AlreadyExists, "no free file name"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test] fn sanitize_separators_and_reserved_chars() {
        assert_eq!(sanitize("Blatt 1/2: Lösung?.pdf", FILE_MAX_BYTES), "Blatt 1_2_ Lösung_.pdf");
        assert_eq!(sanitize("a\\b*c|d\"e<f>g", FILE_MAX_BYTES), "a_b_c_d_e_f_g");
        assert_eq!(sanitize("a\u{0}b\nc", FILE_MAX_BYTES), "a_b_c");
    }
    #[test] fn sanitize_invisible_format_chars() {
        assert_eq!(sanitize("a\u{202E}fdp.exe", FILE_MAX_BYTES), "a_fdp.exe");
        assert_eq!(sanitize("a\u{200B}b\u{FEFF}.pdf", FILE_MAX_BYTES), "a_b_.pdf");
    }
    #[test] fn sanitize_dots_and_empty() {
        assert_eq!(sanitize("..", FILE_MAX_BYTES), "_");
        assert_eq!(sanitize("../../etc/passwd", FILE_MAX_BYTES), "_.._etc_passwd");
        assert_eq!(sanitize(" Skript. ", FILE_MAX_BYTES), "Skript");
        assert_eq!(sanitize("", FILE_MAX_BYTES), "_");
    }
    #[test] fn sanitize_windows_reserved_names() {
        assert_eq!(sanitize("CON.txt", FILE_MAX_BYTES), "_CON.txt");
        assert_eq!(sanitize("com1", FILE_MAX_BYTES), "_com1");
        assert_eq!(sanitize("Console.txt", FILE_MAX_BYTES), "Console.txt");
        assert_eq!(sanitize("aux.tar.gz", FILE_MAX_BYTES), "_aux.tar.gz");
        assert_eq!(sanitize("CON .txt", FILE_MAX_BYTES), "_CON .txt");
    }
    #[test] fn sanitize_long_names_keep_extension() {
        let s = sanitize(&format!("{}.pdf", "ä".repeat(200)), FILE_MAX_BYTES);
        assert!(s.len() <= FILE_MAX_BYTES && s.ends_with(".pdf") && s.starts_with("ää"));
        // 3-byte chars at the cut: back off to a char boundary.
        let s = sanitize(&format!("{}.pdf", "€".repeat(100)), FILE_MAX_BYTES);
        assert!(s.len() <= FILE_MAX_BYTES && s.ends_with(".pdf") && s.starts_with('€'), "{s}");
    }
    #[test] fn sanitize_reserved_prefix_stays_within_limit() {
        let s = sanitize(&format!("aux.{}", "a".repeat(200)), FILE_MAX_BYTES);
        assert!(s.len() <= FILE_MAX_BYTES && s.starts_with("_aux.a"), "{} Bytes", s.len());
    }
    #[test] fn sanitize_dot_only_extension() {
        assert_eq!(sanitize(".pdf", FILE_MAX_BYTES), "pdf");
    }
    #[test] fn reserve_unique_never_overwrites() {
        let t = tempfile::tempdir().unwrap();
        let d = t.path().join("Kurs"); // does not exist yet
        assert_eq!(reserve_unique(&d, "Folien.pdf").unwrap(), d.join("Folien.pdf"));
        std::fs::write(d.join("Folien.pdf"), "alt").unwrap();
        assert_eq!(reserve_unique(&d, "Folien.pdf").unwrap(), d.join("Folien (1).pdf"));
        assert_eq!(reserve_unique(&d, "Folien.pdf").unwrap(), d.join("Folien (2).pdf"));
        assert_eq!(reserve_unique(&d, "README").unwrap(), d.join("README"));
        assert_eq!(reserve_unique(&d, "README").unwrap(), d.join("README (1)"));
        assert_eq!(std::fs::read_to_string(d.join("Folien.pdf")).unwrap(), "alt");
    }
    #[test] fn reserve_unique_gives_up_after_999() {
        let t = tempfile::tempdir().unwrap();
        std::fs::write(t.path().join("x.pdf"), "").unwrap();
        for n in 1..=999 {
            std::fs::write(t.path().join(format!("x ({n}).pdf")), "").unwrap();
        }
        assert!(reserve_unique(t.path(), "x.pdf").is_err());
        assert_eq!(std::fs::read_dir(t.path()).unwrap().count(), 1000);
    }
    #[test] fn reserve_unique_parallel_distinct() {
        let t = tempfile::tempdir().unwrap();
        let handles: Vec<_> = (0..8).map(|_| { let d = t.path().to_path_buf();
            std::thread::spawn(move || reserve_unique(&d, "x.pdf").unwrap()) }).collect();
        let paths: std::collections::HashSet<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();
        assert_eq!(paths.len(), 8);
    }
}
