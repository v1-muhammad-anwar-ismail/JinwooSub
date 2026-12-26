use crate::types::SrtEntry;
use regex::Regex;
use std::path::Path;
use std::sync::OnceLock;

/// Membaca file subtitle (.srt / .ass) dengan dukungan UTF-8, UTF-8 BOM, UTF-16 LE/BE, dan fallback Latin-1
#[allow(dead_code)]
pub fn read_subtitle_file_lossy(path: &Path) -> Result<String, String> {
    let bytes = std::fs::read(path)
        .map_err(|e| format!("Gagal membaca file '{}': {}", path.display(), e))?;

    if bytes.starts_with(&[0xFF, 0xFE]) && bytes.len() >= 2 {
        let u16s: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        return Ok(String::from_utf16_lossy(&u16s));
    }

    if bytes.starts_with(&[0xFE, 0xFF]) && bytes.len() >= 2 {
        let u16s: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .collect();
        return Ok(String::from_utf16_lossy(&u16s));
    }

    match String::from_utf8(bytes) {
        Ok(s) => Ok(s.trim_start_matches('\u{feff}').to_string()),
        Err(e) => {
            let raw = e.into_bytes();
            Ok(raw.into_iter().map(|b| b as char).collect())
        }
    }
}

/// Mem-parsing isi file SRT menjadi kumpulan SrtEntry
pub fn parse_srt(content: &str) -> Vec<SrtEntry> {
    let clean_content = content.trim_start_matches('\u{feff}');
    let mut entries = Vec::new();
    let time_regex = Regex::new(r"(\d{1,2}:\d{2}:\d{2}[,\.]\d{3})\s*-->\s*(\d{1,2}:\d{2}:\d{2}[,\.]\d{3})").unwrap();

    let lines: Vec<&str> = clean_content.lines().collect();
    let mut i = 0;

    while i < lines.len() {
        let line = lines[i].trim();
        if line.is_empty() {
            i += 1;
            continue;
        }

        // Coba baca indeks
        let index: usize = line.parse().unwrap_or(entries.len() + 1);

        // Baris berikutnya adalah timecode
        i += 1;
        if i >= lines.len() {
            break;
        }

        let time_line = lines[i].trim();
        if let Some(caps) = time_regex.captures(time_line) {
            let start = caps.get(1).unwrap().as_str().replace('.', ",");
            let end = caps.get(2).unwrap().as_str().replace('.', ",");

            // Baris selanjutnya adalah teks hingga menemukan baris kosong
            i += 1;
            let mut text_lines = Vec::new();
            while i < lines.len() && !lines[i].trim().is_empty() {
                text_lines.push(lines[i].trim());
                i += 1;
            }

            let text = text_lines.join("\n");
            entries.push(SrtEntry {
                index,
                start,
                end,
                text,
            });
        } else {
            i += 1;
        }
    }

    entries
}

/// Menghasilkan format string SRT dari daftar SrtEntry
pub fn entries_to_srt(entries: &[SrtEntry]) -> String {
    let mut out = String::new();
    for (i, entry) in entries.iter().enumerate() {
        out.push_str(&format!("{}\n", i + 1));
        out.push_str(&format!("{} --> {}\n", entry.start, entry.end));
        out.push_str(&entry.text);
        out.push_str("\n\n");
    }
    out
}

/// Menambahkan credit JinwooStream pada file SRT
#[allow(dead_code)]
pub fn append_srt_credits(entries: &mut Vec<SrtEntry>) {
    let (last_start, last_end) = if let Some(last) = entries.last() {
        (last.start.clone(), last.end.clone())
    } else {
        ("00:23:10,000".to_string(), "00:23:15,000".to_string())
    };

    let credit_entry = SrtEntry {
        index: entries.len() + 1,
        start: last_start,
        end: last_end,
        text: "Terjemahan Bahasa Indonesia & Encode oleh\nJINWOOSTREAM".to_string(),
    };

    entries.push(credit_entry);
}

/// Membersihkan artefak umum hasil OCR pada teks SRT secara aman (tanpa merusak kata valid):
/// - Memperbaiki salah baca huruf '|' menjadi 'I' pada pronomina berdiri sendiri / kontraksi Inggris (mis. "| think", "|'m")
/// - Merapikan spasi berlebih per baris tanpa menghilangkan line-break dialog
pub fn sanitize_ocr_text(raw: &str) -> String {
    static RE_PIPE_CONTRACT: OnceLock<Regex> = OnceLock::new();
    static RE_PIPE_SOLO: OnceLock<Regex> = OnceLock::new();
    static RE_SPACES: OnceLock<Regex> = OnceLock::new();

    let re_contract = RE_PIPE_CONTRACT
        .get_or_init(|| Regex::new(r#"(?m)(^|[\s"'(])\|'(m|ll|ve|d|re)\b"#).unwrap());
    let re_solo =
        RE_PIPE_SOLO.get_or_init(|| Regex::new(r#"(?m)(^|[\s"'(])\|($|[\s"',.?!:;])"#).unwrap());
    let re_spaces = RE_SPACES.get_or_init(|| Regex::new(r"[ \t]{2,}").unwrap());

    raw.lines()
        .map(|line| {
            let clean = line
                .replace(['\u{feff}', '\u{200b}'], "")
                .trim()
                .to_string();
            let s1 = re_contract.replace_all(&clean, "${1}I'${2}");
            let s2 = re_solo.replace_all(&s1, "${1}I${2}");
            re_spaces.replace_all(&s2, " ").trim().to_string()
        })
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Membersihkan daftar entri SRT hasil OCR (hapus frame kosong/noise & rapikan indeks 1..N)
pub fn clean_ocr_srt_entries(entries: &mut Vec<SrtEntry>) -> usize {
    let original_len = entries.len();
    for entry in entries.iter_mut() {
        entry.text = sanitize_ocr_text(&entry.text);
    }
    entries.retain(|e| !e.text.trim().is_empty());
    for (idx, entry) in entries.iter_mut().enumerate() {
        entry.index = idx + 1;
    }
    original_len.saturating_sub(entries.len())
}
