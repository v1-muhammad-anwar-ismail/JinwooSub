use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GlossaryEntry {
    pub title: String,
    pub filename: String,
    #[serde(default)]
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GlossaryDb {
    pub entries: Vec<GlossaryEntry>,
}

/// Mendapatkan folder penyimpanan glosarium (`./glossaries`)
pub fn get_glossaries_dir() -> PathBuf {
    PathBuf::from("glossaries")
}

/// Membersihkan nama anime agar aman digunakan sebagai nama file di Windows/Linux
pub fn sanitize_filename(name: &str) -> String {
    let safe: String = name
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            c if c.is_whitespace() => '_',
            c => c,
        })
        .collect();
    let trimmed = safe.trim_matches('_');
    if trimmed.is_empty() {
        "anime_glossary".to_string()
    } else {
        trimmed.to_lowercase()
    }
}

/// Memuat database glosarium dari folder penyimpanan.
/// Jika belum ada index, dan ada file glosarium.txt di root, lakukan auto-seed "Demon King Daimao".
pub fn load_glossary_db(dir: &Path) -> GlossaryDb {
    if !dir.exists() {
        let _ = fs::create_dir_all(dir);
    }

    let index_file = dir.join("index.json");
    if index_file.exists() {
        if let Ok(content) = fs::read_to_string(&index_file) {
            if let Ok(db) = serde_json::from_str::<GlossaryDb>(&content) {
                return db;
            } else if let Ok(entries) = serde_json::from_str::<Vec<GlossaryEntry>>(&content) {
                return GlossaryDb { entries };
            }
        }
    }

    let mut db = GlossaryDb::default();

    // Auto-seed: jika ada glosarium.txt di root, daftarkan "Demon King Daimao"
    let root_glos = Path::new("glosarium.txt");
    if root_glos.exists() {
        if let Ok(content) = fs::read_to_string(root_glos) {
            let _ = save_anime_glossary_internal(dir, &mut db, "Demon King Daimao", &content);
            let _ = save_glossary_db(dir, &db);
        }
    }

    db
}

/// Menyimpan database glosarium ke file `index.json`
pub fn save_glossary_db(dir: &Path, db: &GlossaryDb) -> Result<(), String> {
    if !dir.exists() {
        let _ = fs::create_dir_all(dir);
    }
    let index_file = dir.join("index.json");
    let json = serde_json::to_string_pretty(db)
        .map_err(|e| format!("Gagal serialisasi database glosarium: {}", e))?;
    fs::write(&index_file, json)
        .map_err(|e| format!("Gagal menyimpan database glosarium ke {}: {}", index_file.display(), e))
}

fn save_anime_glossary_internal(
    dir: &Path,
    db: &mut GlossaryDb,
    title: &str,
    content: &str,
) -> Result<String, String> {
    let clean_title = title.trim();
    if clean_title.is_empty() {
        return Err("Judul anime tidak boleh kosong!".to_string());
    }

    let safe_stem = sanitize_filename(clean_title);
    let filename = format!("{}.txt", safe_stem);
    let file_path = dir.join(&filename);

    fs::write(&file_path, content)
        .map_err(|e| format!("Gagal menulis file glosarium {}: {}", file_path.display(), e))?;

    // Update atau tambahkan entry di DB
    if let Some(entry) = db.entries.iter_mut().find(|e| e.title.eq_ignore_ascii_case(clean_title)) {
        entry.filename = filename.clone();
    } else {
        db.entries.push(GlossaryEntry {
            title: clean_title.to_string(),
            filename: filename.clone(),
            description: String::new(),
        });
    }

    Ok(filename)
}

/// Menyimpan atau memperbarui glosarium suatu anime ke disk dan database
pub fn save_anime_glossary(
    dir: &Path,
    title: &str,
    content: &str,
) -> Result<(), String> {
    let mut db = load_glossary_db(dir);
    save_anime_glossary_internal(dir, &mut db, title, content)?;
    save_glossary_db(dir, &db)
}

/// Mengambil konten teks glosarium berdasarkan judul anime
pub fn get_anime_glossary_content(dir: &Path, db: &GlossaryDb, title: &str) -> Option<String> {
    let entry = db.entries.iter().find(|e| e.title.eq_ignore_ascii_case(title.trim()))?;
    let file_path = dir.join(&entry.filename);
    fs::read_to_string(file_path).ok()
}

/// Menghapus glosarium anime dan filenya dari sistem
pub fn delete_anime_glossary(dir: &Path, title: &str) -> Result<(), String> {
    let mut db = load_glossary_db(dir);
    let clean_title = title.trim();

    if let Some(pos) = db.entries.iter().position(|e| e.title.eq_ignore_ascii_case(clean_title)) {
        let entry = db.entries.remove(pos);
        let file_path = dir.join(&entry.filename);
        if file_path.exists() {
            let _ = fs::remove_file(&file_path);
        }
        save_glossary_db(dir, &db)?;
        Ok(())
    } else {
        Err(format!("Judul anime '{}' tidak ditemukan di database glosarium.", clean_title))
    }
}

/// Mengekstrak isi teks glosarium dari berbagai format (.txt, .md, .csv, atau .pdf).
/// Tabel otomatis dikonversi menjadi format tabel Markdown (| ... | ... |).
pub fn extract_text_from_file(path: &Path) -> Result<String, String> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();

    match ext.as_str() {
        "csv" | "tsv" => {
            let delimiter = if ext == "tsv" { '\t' } else { ',' };
            let content = fs::read_to_string(path)
                .map_err(|e| format!("Gagal membaca file {}: {}", path.display(), e))?;

            // Format CSV/TSV menjadi tabel Markdown
            let mut md_lines = Vec::new();
            let mut lines = content.lines().filter(|l| !l.trim().is_empty());
            if let Some(header) = lines.next() {
                let cols: Vec<String> = header.split(delimiter).map(|c| c.trim().to_string()).collect();
                let num_cols = cols.len();
                md_lines.push(format!("| {} |", cols.join(" | ")));
                md_lines.push(format!("| {} |", vec![":---"; num_cols].join(" | ")));
                for line in lines {
                    let mut row_cols: Vec<String> = line.split(delimiter).map(|c| c.trim().to_string()).collect();
                    if row_cols.len() < num_cols {
                        row_cols.resize(num_cols, String::new());
                    }
                    md_lines.push(format!("| {} |", row_cols[..num_cols].join(" | ")));
                }
            }
            if md_lines.is_empty() {
                Ok(content)
            } else {
                Ok(md_lines.join("\n"))
            }
        }
        "pdf" => {
            // Gunakan python dengan pdfplumber / fitz untuk mengekstrak tabel ke format Markdown
            let script = r#"
import sys

def table_to_markdown(rows):
    clean_rows = []
    for row in rows:
        clean_row = [str(cell or '').replace('\n', ' ').strip() for cell in row]
        if any(clean_row):
            clean_rows.append(clean_row)
    if not clean_rows:
        return ''
    header = clean_rows[0]
    num_cols = len(header)
    md_lines = []
    md_lines.append('| ' + ' | '.join(header) + ' |')
    md_lines.append('| ' + ' | '.join([':---'] * num_cols) + ' |')
    for row in clean_rows[1:]:
        if len(row) < num_cols:
            row += [''] * (num_cols - len(row))
        md_lines.append('| ' + ' | '.join(row[:num_cols]) + ' |')
    return '\n'.join(md_lines)

path = sys.argv[1]

# 1. Coba pdfplumber untuk deteksi tabel presisi
try:
    import pdfplumber
    with pdfplumber.open(path) as pdf:
        all_tabs = []
        for page in pdf.pages:
            tables = page.extract_tables()
            for t in tables:
                md = table_to_markdown(t)
                if md:
                    all_tabs.append(md)
        if all_tabs:
            print('\n\n'.join(all_tabs))
            sys.exit(0)
except Exception:
    pass

# 2. Coba fitz (PyMuPDF) find_tables
try:
    import fitz
    doc = fitz.open(path)
    all_tabs = []
    for page in doc:
        tabs = page.find_tables()
        for tab in tabs:
            md = table_to_markdown(tab.extract())
            if md:
                all_tabs.append(md)
    if all_tabs:
        print('\n\n'.join(all_tabs))
        sys.exit(0)
except Exception:
    pass

# 3. Fallback: ekstraksi teks biasa
try:
    import pypdf
    reader = pypdf.PdfReader(path)
    text = '\n'.join(page.extract_text() or '' for page in reader.pages)
    if text.strip():
        print(text.strip())
        sys.exit(0)
except Exception:
    pass

try:
    import fitz
    doc = fitz.open(path)
    text = '\n'.join(page.get_text() or '' for page in doc)
    if text.strip():
        print(text.strip())
        sys.exit(0)
except Exception:
    pass

sys.exit(1)
"#;
            let mut extracted_from_py: Option<String> = None;
            for py_bin in ["python3", "python"] {
                if let Ok(out) = std::process::Command::new(py_bin)
                    .args(["-c", script, path.to_string_lossy().as_ref()])
                    .output()
                {
                    if out.status.success() {
                        let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
                        if !text.is_empty() {
                            extracted_from_py = Some(text);
                            break;
                        }
                    }
                }
            }
            if let Some(text) = extracted_from_py {
                return Ok(text);
            }

            // Fallback: pdftotext
            if let Ok(out) = std::process::Command::new("pdftotext")
                .args([path.to_string_lossy().as_ref(), "-"])
                .output()
            {
                if out.status.success() {
                    let text = String::from_utf8_lossy(&out.stdout).to_string();
                    if !text.trim().is_empty() {
                        return Ok(text.trim().to_string());
                    }
                }
            }

            Err(format!(
                "Gagal mengekstrak teks dari PDF '{}'. Pastikan file bukan gambar scan murni atau simpan glosarium dalam format .txt/.csv/.md",
                path.display()
            ))
        }
        _ => {
            fs::read_to_string(path)
                .map_err(|e| format!("Gagal membaca file {}: {}", path.display(), e))
        }
    }
}
