#![allow(dead_code)]

use crate::types::{MkvIdentifyOutput, MkvTrack, MkvTrackProperties, SubtitleFormat};
use crate::ui;
use inquire::{Select, Text};
use regex::Regex;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

/// Mencari lokasi binary tool (mkvmerge atau mkvextract)
pub fn find_tool(tool_name: &str) -> Result<PathBuf, String> {
    let exe_name = if cfg!(windows) && !tool_name.ends_with(".exe") {
        format!("{}.exe", tool_name)
    } else {
        tool_name.to_string()
    };

    // 1. Cek di sebelah executable yang sedang berjalan atau di workspace root (jika dijalankan via target/)
    if let Ok(current_exe) = std::env::current_exe() {
        if let Some(parent) = current_exe.parent() {
            let candidate = parent.join(&exe_name);
            if candidate.exists() {
                return Ok(candidate);
            }
            if let Some(grandparent) = parent.parent() {
                if let Some(workspace_root) = grandparent.parent() {
                    let root_candidate = workspace_root.join(&exe_name);
                    if root_candidate.exists() {
                        return Ok(root_candidate);
                    }
                }
            }
        }
    }

    // 2. Cek di direktori kerja saat ini (CWD)
    if let Ok(cwd) = std::env::current_dir() {
        let candidate = cwd.join(&exe_name);
        if candidate.exists() {
            return Ok(candidate);
        }
    }

    // 3. Cek di direktori instalasi standar MKVToolNix sesuai OS
    if cfg!(windows) {
        let standard_paths = [
            r"C:\Program Files\MKVToolNix",
            r"C:\Program Files (x86)\MKVToolNix",
            r"D:\Program Files\MKVToolNix",
        ];
        for base in standard_paths {
            let candidate = PathBuf::from(base).join(&exe_name);
            if candidate.exists() {
                return Ok(candidate);
            }
        }
    } else {
        for base in ["/usr/bin", "/usr/local/bin", "/app/bin"] {
            let candidate = PathBuf::from(base).join(&exe_name);
            if candidate.exists() {
                return Ok(candidate);
            }
        }
    }

    // 4. Cek di PATH
    if let Ok(output) = Command::new(&exe_name).arg("--version").output() {
        if output.status.success() {
            return Ok(PathBuf::from(exe_name));
        }
    }

    if cfg!(windows) {
        Err(format!(
            "Tool '{}' tidak ditemukan! Pastikan file {} berada di folder yang sama dengan aplikasi atau ada di PATH.",
            tool_name, exe_name
        ))
    } else {
        Err(format!(
            "Tool '{}' tidak ditemukan! Pada Linux pastikan paket 'mkvtoolnix' (atau ffmpeg bila dibutuhkan) sudah terinstal di PATH (mis. sudo apt install mkvtoolnix / sudo pacman -S mkvtoolnix).",
            tool_name
        ))
    }
}

/// Menganalisis file MKV menggunakan `mkvmerge -J`
pub fn inspect_mkv(mkvmerge_path: &Path, mkv_file: &Path) -> Result<Vec<MkvTrack>, String> {
    let output = Command::new(mkvmerge_path)
        .arg("-J")
        .arg(mkv_file)
        .output()
        .map_err(|e| format!("Gagal mengeksekusi mkvmerge: {}", e))?;

    if !output.status.success() {
        let err_msg = String::from_utf8_lossy(&output.stderr);
        return Err(format!("mkvmerge menghasilkan error: {}", err_msg));
    }

    let parsed: MkvIdentifyOutput = serde_json::from_slice(&output.stdout)
        .map_err(|e| format!("Gagal mem-parsing output JSON dari mkvmerge: {}", e))?;

    let subtitle_tracks: Vec<MkvTrack> = parsed
        .tracks
        .into_iter()
        .filter(|t| t.track_type.to_lowercase() == "subtitles")
        .collect();

    Ok(subtitle_tracks)
}

/// Menganalisis SELURUH trek di dalam file MKV (video, audio, subtitles) menggunakan `mkvmerge -J`
#[allow(dead_code)]
pub fn inspect_all_tracks(mkvmerge_path: &Path, mkv_file: &Path) -> Result<Vec<MkvTrack>, String> {
    let output = Command::new(mkvmerge_path)
        .arg("-J")
        .arg(mkv_file)
        .output()
        .map_err(|e| format!("Gagal mengeksekusi mkvmerge: {}", e))?;

    if !output.status.success() {
        let err_msg = String::from_utf8_lossy(&output.stderr);
        return Err(format!("mkvmerge menghasilkan error: {}", err_msg));
    }

    let parsed: MkvIdentifyOutput = serde_json::from_slice(&output.stdout)
        .map_err(|e| format!("Gagal mem-parsing output JSON dari mkvmerge: {}", e))?;

    Ok(parsed.tracks)
}

/// Lookup nama bahasa standar (ISO 639-1 / 639-2 / 639-3)
#[allow(dead_code)]
fn lookup_static_language(code: &str) -> Option<&'static str> {
    match code {
        "id" | "ind" | "in" => Some("Bahasa Indonesia"),
        "ja" | "jpn" => Some("Japanese"),
        "en" | "eng" => Some("English"),
        "ko" | "kor" => Some("Korean"),
        "zh" | "chi" | "zho" => Some("Chinese"),
        "yue" => Some("Cantonese"),
        "zh-hans" | "zh-cn" | "zh-sg" => Some("Chinese (Simplified)"),
        "zh-hant" | "zh-tw" | "zh-hk" => Some("Chinese (Traditional)"),
        "de" | "ger" | "deu" => Some("German"),
        "fr" | "fre" | "fra" => Some("French"),
        "es" | "spa" => Some("Spanish"),
        "es-419" | "es-la" => Some("Spanish (Latin America)"),
        "es-es" => Some("Spanish (Spain)"),
        "it" | "ita" => Some("Italian"),
        "pt" | "por" => Some("Portuguese"),
        "pt-br" => Some("Portuguese (Brazil)"),
        "pt-pt" => Some("Portuguese (Portugal)"),
        "ru" | "rus" => Some("Russian"),
        "ar" | "ara" => Some("Arabic"),
        "hi" | "hin" => Some("Hindi"),
        "th" | "tha" => Some("Thai"),
        "vi" | "vie" => Some("Vietnamese"),
        "ms" | "may" | "msa" => Some("Malay"),
        "tl" | "fil" => Some("Tagalog"),
        "tr" | "tur" => Some("Turkish"),
        "nl" | "dut" | "nld" => Some("Dutch"),
        "pl" | "pol" => Some("Polish"),
        "sv" | "swe" => Some("Swedish"),
        "da" | "dan" => Some("Danish"),
        "no" | "nor" | "nb" | "nob" => Some("Norwegian"),
        "nn" | "nno" => Some("Norwegian (Nynorsk)"),
        "fi" | "fin" => Some("Finnish"),
        "el" | "gre" | "ell" => Some("Greek"),
        "cs" | "cze" | "ces" => Some("Czech"),
        "hu" | "hun" => Some("Hungarian"),
        "ro" | "rum" | "ron" => Some("Romanian"),
        "uk" | "ukr" => Some("Ukrainian"),
        "bg" | "bul" => Some("Bulgarian"),
        "hr" | "hrv" => Some("Croatian"),
        "sr" | "srp" => Some("Serbian"),
        "sk" | "slk" => Some("Slovak"),
        "sl" | "slv" => Some("Slovenian"),
        "et" | "est" => Some("Estonian"),
        "lv" | "lav" => Some("Latvian"),
        "lt" | "lit" => Some("Lithuanian"),
        "he" | "heb" => Some("Hebrew"),
        "fa" | "per" | "fas" => Some("Persian"),
        "ur" | "urd" => Some("Urdu"),
        "bn" | "ben" => Some("Bengali"),
        "ta" | "tam" => Some("Tamil"),
        "te" | "tel" => Some("Telugu"),
        "mr" | "mar" => Some("Marathi"),
        "gu" | "guj" => Some("Gujarati"),
        "kn" | "kan" => Some("Kannada"),
        "ml" | "mal" => Some("Malayalam"),
        "my" | "mya" | "bur" => Some("Burmese"),
        "km" | "khm" => Some("Khmer"),
        "lo" | "lao" => Some("Lao"),
        "mn" | "mon" => Some("Mongolian"),
        "ne" | "nep" => Some("Nepali"),
        "si" | "sin" => Some("Sinhala"),
        "sw" | "swa" => Some("Swahili"),
        "af" | "afr" => Some("Afrikaans"),
        "is" | "isl" | "ice" => Some("Icelandic"),
        "ga" | "gle" => Some("Irish"),
        "cy" | "cym" | "wel" => Some("Welsh"),
        "eu" | "eus" | "baq" => Some("Basque"),
        "ca" | "cat" => Some("Catalan"),
        "gl" | "glg" => Some("Galician"),
        "la" | "lat" => Some("Latin"),
        "eo" | "epo" => Some("Esperanto"),
        "und" => Some("Undetermined"),
        "mis" => Some("Uncoded languages"),
        "mul" => Some("Multiple languages"),
        "zxx" => Some("No linguistic content"),
        _ => None,
    }
}

/// Mendapatkan nama bahasa yang ramah dibaca (Display Name) berdasarkan ISO code atau query MKVToolNix
#[allow(dead_code)]
pub fn get_language_display_name(mkvmerge_path: Option<&Path>, lang_code: &str) -> String {
    let clean = lang_code.trim().to_lowercase();
    if clean.is_empty() {
        return "Undetermined".to_string();
    }

    // 1. Cek prioritas/spesial
    if clean == "id" || clean == "ind" || clean == "in" || clean == "indonesian" {
        return "Bahasa Indonesia".to_string();
    }
    if clean == "ja" || clean == "jpn" || clean == "japanese" {
        return "Japanese".to_string();
    }
    if clean == "en" || clean == "eng" || clean == "english" {
        return "English".to_string();
    }

    // 2. Cek tabel statis cepat
    if let Some(name) = lookup_static_language(&clean) {
        return name.to_string();
    }

    // Cek jika mengandung subtag seperti "en-US" -> cek bagian utama
    if let Some((main_subtag, _)) = clean.split_once('-') {
        if let Some(name) = lookup_static_language(main_subtag) {
            return name.to_string();
        }
    }

    // 3. Dynamic lookup ke mkvmerge --list-languages jika binary tersedia
    if let Some(mkvmerge) = mkvmerge_path {
        if let Ok(output) = Command::new(mkvmerge).arg("--list-languages").output() {
            if output.status.success() {
                let stdout = String::from_utf8_lossy(&output.stdout);
                for line in stdout.lines().skip(2) {
                    let parts: Vec<&str> = line.split('|').map(|s| s.trim()).collect();
                    if parts.len() >= 4 {
                        let eng_name = parts[0];
                        let iso3 = parts[1].to_lowercase();
                        let iso2 = parts[2].to_lowercase();
                        let iso1 = parts[3].to_lowercase();

                        if (!iso1.is_empty() && iso1 == clean)
                            || (!iso2.is_empty() && iso2 == clean)
                            || (!iso3.is_empty() && iso3 == clean)
                        {
                            return eng_name.to_string();
                        }
                    }
                }
            }
        }
    }

    // 4. Fallback jika tidak terdaftar: kapitalisasi kode
    if clean.len() <= 3 {
        clean.to_uppercase()
    } else {
        let mut chars = clean.chars();
        match chars.next() {
            None => String::new(),
            Some(f) => f.to_uppercase().collect::<String>() + chars.as_str(),
        }
    }
}

/// Mengumpulkan seluruh pasangan `(kode_id, nama_bahasa)` utama & regional yang didukung MKVToolNix
/// untuk ditampilkan saat pengguna memilih 'Bahasa Lain' pada audio Undetermined.
pub fn get_major_language_catalog(mkvmerge_path: Option<&Path>) -> Vec<(String, String)> {
    let mut map: BTreeMap<String, String> = BTreeMap::new();

    if let Some(mkvmerge) = mkvmerge_path {
        if let Ok(output) = Command::new(mkvmerge).arg("--list-languages").output() {
            if output.status.success() {
                let stdout = String::from_utf8_lossy(&output.stdout);
                for line in stdout.lines().skip(2) {
                    let parts: Vec<&str> = line.split('|').map(|s| s.trim()).collect();
                    if parts.len() >= 4 {
                        let eng_name = parts[0].trim();
                        let iso2 = parts[2].trim().to_lowercase();
                        let iso1 = parts[3].trim().to_lowercase();
                        let primary_code = if !iso1.is_empty() { iso1 } else { iso2 };
                        if !primary_code.is_empty()
                            && primary_code != "und"
                            && primary_code != "mis"
                            && primary_code != "mul"
                            && primary_code != "zxx"
                        {
                            map.entry(primary_code)
                                .or_insert_with(|| eng_name.to_string());
                        }
                    }
                }
            }
        }
    }

    let curated_codes = [
        "af", "ar", "bg", "bn", "ca", "cs", "cy", "da", "de", "el", "en", "eo", "es", "es-419",
        "es-ES", "et", "eu", "fa", "fi", "fil", "fr", "ga", "gl", "gu", "he", "hi", "hr", "hu",
        "id", "is", "it", "ja", "km", "kn", "ko", "la", "lo", "lt", "lv", "ml", "mn", "mr", "ms",
        "my", "nb", "ne", "nl", "nn", "no", "pa", "pl", "pt", "pt-BR", "pt-PT", "ro", "ru", "si",
        "sk", "sl", "sr", "sv", "sw", "ta", "te", "th", "tr", "uk", "ur", "vi", "yue", "zh",
        "zh-Hans", "zh-Hant",
    ];
    for code in curated_codes {
        let name = get_language_display_name(None, code);
        if name != "Undetermined" {
            map.insert(code.to_string(), name);
        }
    }

    map.into_iter().collect()
}

/// Memvalidasi dan menyelesaikan kode bahasa yang diketik user menjadi `(kode_resmi, nama_bahasa)`
pub fn resolve_user_language_code_input(
    mkvmerge_path: Option<&Path>,
    raw_input: &str,
) -> Result<(String, String), String> {
    let clean = raw_input.trim();
    if clean.is_empty() {
        return Err("Kode bahasa tidak boleh kosong.".to_string());
    }
    let lower = clean.to_lowercase();
    if lower == "und" || lower == "unknown" || lower == "undetermined" {
        return Err("Masukkan kode bahasa nyata (bukan 'und').".to_string());
    }

    if let Some(name) = lookup_static_language(&lower) {
        let norm_code = match lower.as_str() {
            "ind" | "in" => "id".to_string(),
            "jpn" => "ja".to_string(),
            "eng" => "en".to_string(),
            "chi" | "zho" => "zh".to_string(),
            "tha" => "th".to_string(),
            "kor" => "ko".to_string(),
            "may" | "msa" => "ms".to_string(),
            "vie" => "vi".to_string(),
            "zh-hans" => "zh-Hans".to_string(),
            "zh-hant" => "zh-Hant".to_string(),
            "pt-br" => "pt-BR".to_string(),
            "pt-pt" => "pt-PT".to_string(),
            "es-es" => "es-ES".to_string(),
            "es-419" => "es-419".to_string(),
            _ => lower,
        };
        return Ok((norm_code, name.to_string()));
    }

    if let Some(mkvmerge) = mkvmerge_path {
        if let Ok(output) = Command::new(mkvmerge).arg("--list-languages").output() {
            if output.status.success() {
                let stdout = String::from_utf8_lossy(&output.stdout);
                for line in stdout.lines().skip(2) {
                    let parts: Vec<&str> = line.split('|').map(|s| s.trim()).collect();
                    if parts.len() >= 4 {
                        let eng_name = parts[0].trim();
                        let iso3 = parts[1].trim().to_lowercase();
                        let iso2 = parts[2].trim().to_lowercase();
                        let iso1 = parts[3].trim().to_lowercase();
                        if (!iso1.is_empty() && iso1 == lower)
                            || (!iso2.is_empty() && iso2 == lower)
                            || (!iso3.is_empty() && iso3 == lower)
                        {
                            let chosen_code = if !iso1.is_empty() {
                                iso1
                            } else if !iso2.is_empty() {
                                iso2
                            } else {
                                iso3
                            };
                            return Ok((chosen_code, eng_name.to_string()));
                        }
                    }
                }
            }
        }
    }

    Err(format!(
        "Kode bahasa '{}' tidak ditemukan di daftar ISO/MKVToolNix. Contoh valid: th, ja, en, zh, id, ko, ms, vi, fr, de.",
        clean
    ))
}

/// Memeriksa apakah trek audio MKV memiliki bahasa `Undetermined` (`und`) / kosong
pub fn is_undetermined_audio_track(track: &MkvTrack) -> bool {
    if !track.track_type.eq_ignore_ascii_case("audio") {
        return false;
    }
    let lang = track.properties.language.trim().to_lowercase();
    let ietf = track.properties.language_ietf.trim().to_lowercase();
    let empty_or_und = |s: &str| s.is_empty() || s == "und" || s == "unknown";
    empty_or_und(&lang) && empty_or_und(&ietf)
}

/// Menerapkan override kode bahasa audio hasil pilihan pengguna ke struktur `MkvTrack`
pub fn apply_audio_language_overrides(tracks: &mut [MkvTrack], overrides: &HashMap<u64, String>) {
    for t in tracks.iter_mut() {
        if let Some(code) = overrides.get(&t.id) {
            let clean = code.trim();
            if !clean.is_empty() {
                t.properties.language = clean.to_string();
                t.properties.language_ietf = clean.to_string();
            }
        }
    }
}

fn prompt_other_audio_language_code(mkvmerge_path: Option<&Path>, track_id: u64) -> String {
    let catalog = get_major_language_catalog(mkvmerge_path);
    println!();
    ui::print_info("Daftar Kode ID Language & Nama Bahasa (contoh: th -> Thai):");
    let formatted: Vec<String> = catalog
        .iter()
        .map(|(code, name)| format!("{:<7} -> {}", code, name))
        .collect();
    for chunk in formatted.chunks(3) {
        let mut row = String::new();
        for cell in chunk {
            row.push_str(&format!("  {:<28}", cell));
        }
        println!("{}", row.trim_end());
    }
    println!();

    const MANUAL_OPT: &str = "[Ketik kode ID language secara manual (mis. th, tha, ko, zh-Hans)]";
    let mut select_items = Vec::with_capacity(catalog.len() + 1);
    select_items.push(MANUAL_OPT.to_string());
    for (code, name) in &catalog {
        select_items.push(format!("{} -> {}", code, name));
    }

    let picked = Select::new(
        &format!(
            "Cari/pilih bahasa untuk Audio Track ID {} (ketik untuk memfilter):",
            track_id
        ),
        select_items,
    )
    .with_page_size(15)
    .with_help_message("Ketik nama/kode (mis. 'thai' / 'th') lalu Enter, atau pilih input manual di atas")
    .prompt();

    if let Ok(sel) = picked {
        if sel != MANUAL_OPT {
            if let Some((code_part, name_part)) = sel.split_once("->") {
                let code = code_part.trim().to_string();
                ui::print_success(&format!(
                    "Bahasa Audio ID {} diatur ke: '{}' ({})",
                    track_id,
                    code,
                    name_part.trim()
                ));
                return code;
            }
        }
    }

    loop {
        let ans = Text::new(&format!(
            "Masukkan kode ID language untuk Audio Track ID {} (mis. th, ja, zh, ko):",
            track_id
        ))
        .with_default("ja")
        .prompt()
        .unwrap_or_else(|_| "ja".to_string());

        match resolve_user_language_code_input(mkvmerge_path, &ans) {
            Ok((code, name)) => {
                ui::print_success(&format!(
                    "Kode '{}' terdeteksi sebagai: {} -> diterapkan ke Audio ID {}",
                    code, name, track_id
                ));
                return code;
            }
            Err(err) => {
                ui::print_error(&err);
            }
        }
    }
}

/// Memeriksa seluruh trek audio bertipe `Undetermined` (`und`) pada daftar trek MKV,
/// meminta input pilihan bahasa dari pengguna (default: Japanese `[ja]`), lalu menerapkan hasilnya.
pub fn prompt_and_apply_undetermined_audio_languages(
    mkvmerge_path: &Path,
    tracks: &mut [MkvTrack],
) -> HashMap<u64, String> {
    let mut overrides = HashMap::new();

    for t in tracks.iter() {
        if !is_undetermined_audio_track(t) {
            continue;
        }
        println!();
        ui::print_warning(&format!(
            "Terdeteksi Audio Track ID {} berstatus bahasa 'Undetermined' [und] (codec: {}).",
            t.id, t.codec
        ));
        let choices = vec![
            "1. Japanese [ja] (Default)".to_string(),
            "2. English [en]".to_string(),
            "3. Chinese [zh]".to_string(),
            "4. Indonesian [id]".to_string(),
            "5. Bahasa Lain (Tampilkan semua ID language & pilih/masukkan kode)".to_string(),
        ];
        let picked = Select::new(
            &format!("Pilih bahasa untuk Audio Track ID {}:", t.id),
            choices,
        )
        .prompt()
        .unwrap_or_else(|_| "1. Japanese [ja] (Default)".to_string());

        let chosen_code = if picked.starts_with('1') {
            "ja".to_string()
        } else if picked.starts_with('2') {
            "en".to_string()
        } else if picked.starts_with('3') {
            "zh".to_string()
        } else if picked.starts_with('4') {
            "id".to_string()
        } else {
            prompt_other_audio_language_code(Some(mkvmerge_path), t.id)
        };

        let disp = get_language_display_name(Some(mkvmerge_path), &chosen_code);
        ui::print_info(&format!(
            "- Audio ID {} diatur ke bahasa '{}' [{}]",
            t.id, disp, chosen_code
        ));
        overrides.insert(t.id, chosen_code);
    }

    apply_audio_language_overrides(tracks, &overrides);
    overrides
}

/// Memeriksa file MKV target secara langsung untuk trek audio `Undetermined` (`und`) dan meminta pilihan bahasa
pub fn prompt_undetermined_audio_overrides_for_mkv(
    mkvmerge_bin: &Path,
    mkv_file: &Path,
) -> HashMap<u64, String> {
    let Ok(mut all_tracks) = inspect_all_tracks(mkvmerge_bin, mkv_file) else {
        return HashMap::new();
    };
    if !all_tracks.iter().any(is_undetermined_audio_track) {
        return HashMap::new();
    }
    prompt_and_apply_undetermined_audio_languages(mkvmerge_bin, &mut all_tracks)
}

/// Mengambil nama bahasa yang ramah dibaca dari `MkvTrackProperties`,
/// memprioritaskan subtag IETF spesifik (mis. pt-BR, zh-Hans) bila tersedia di tabel statis.
pub fn get_track_language_display_name(
    mkvmerge_path: Option<&Path>,
    props: &MkvTrackProperties,
) -> String {
    let ietf = props.language_ietf.trim().to_lowercase();
    if !ietf.is_empty() && ietf != "und" && lookup_static_language(&ietf).is_some() {
        return get_language_display_name(mkvmerge_path, &props.language_ietf);
    }
    if !props.language.trim().is_empty() {
        return get_language_display_name(mkvmerge_path, &props.language);
    }
    get_language_display_name(mkvmerge_path, &props.language_ietf)
}

/// Memeriksa apakah trek subtitle/audio belum memiliki nama yang sesuai atau masih generik/kosong
#[allow(dead_code)]
pub fn is_track_name_missing_or_generic(track_name: &str, lang: &str, lang_ietf: &str) -> bool {
    let name = track_name.trim();
    if name.is_empty() {
        return true;
    }

    let lower_name = name.to_lowercase();
    let lower_lang = lang.trim().to_lowercase();
    let lower_ietf = lang_ietf.trim().to_lowercase();

    // Jika namanya persis sama dengan kode bahasa singkat (contoh "en", "eng", "ja", "jpn", "id", "ind", "und")
    if lower_name == lower_lang || lower_name == lower_ietf {
        return true;
    }

    // Kata-kata placeholder generik
    let generic_patterns = [
        "und",
        "unknown",
        "audio",
        "sound",
        "stereo",
        "subtitles",
        "subtitle",
        "track",
        "default",
    ];
    for p in &generic_patterns {
        if lower_name == *p || lower_name.starts_with(&format!("{} ", p)) {
            return true;
        }
    }

    false
}

fn language_matches_codes(track: &MkvTrack, codes: &[&str], name_keyword: &str) -> bool {
    let lang = track.properties.language.trim().to_lowercase();
    let lang_ietf = track.properties.language_ietf.trim().to_lowercase();

    codes.iter().any(|&c| {
        lang == c
            || lang_ietf == c
            || lang_ietf.starts_with(&format!("{}-", c))
    }) || lang.contains(name_keyword)
}

/// Memeriksa apakah bahasa trek adalah Bahasa Inggris
pub fn is_english_language(track: &MkvTrack) -> bool {
    language_matches_codes(track, &["en", "eng"], "english")
}

/// Memeriksa apakah bahasa trek adalah Bahasa Indonesia
pub fn is_indonesian_language(track: &MkvTrack) -> bool {
    language_matches_codes(track, &["id", "ind", "in"], "indonesia")
        || track.properties.track_name.to_lowercase().contains("indonesia")
}

/// Memeriksa apakah bahasa trek adalah Bahasa Jepang
pub fn is_japanese_language(track: &MkvTrack) -> bool {
    language_matches_codes(track, &["ja", "jpn"], "japanese")
}

/// Memeriksa apakah trek merupakan rilis Kuramanime berdasarkan nama trek
pub fn is_kuramanime_track(track: &MkvTrack) -> bool {
    let name = track.properties.track_name.trim().to_lowercase();
    name.contains("kuramanime") || name == "kurama"
}

/// Memeriksa apakah nama trek menandakan subtitle non-dialog penuh (S&S, Signs, Songs, SDH, Dubtitle, Forced, Karaoke, dll.)
pub fn is_non_dialogue_keyword(track_name: &str) -> bool {
    let name = track_name.trim().to_lowercase();
    if name.is_empty() {
        return false;
    }

    // Pola singkatan simbolik (seperti "S&S", "S/S", "OP/ED")
    let symbolic_phrases = [
        "s&s",
        "s & s",
        "s/s",
        "s / s",
        "s+s",
        "s + s",
        "sign&song",
        "signs&songs",
        "sign & song",
        "signs & songs",
        "sign and song",
        "signs and songs",
        "sign/song",
        "signs/songs",
        "op/ed",
        "op & ed",
        "op/ending",
        "ed/op",
    ];
    if symbolic_phrases.iter().any(|p| name.contains(p)) {
        return true;
    }

    static NON_DIALOGUE_RE: OnceLock<Regex> = OnceLock::new();
    let re = NON_DIALOGUE_RE.get_or_init(|| {
        Regex::new(
            r"(?i)\b(?:forced|cc|sdh|dub|dubtitle|dubtitles|commentary|sign|signs|song|songs|sns|insert|typeset|typesetting|karaoke|lyric|lyrics|oped|kara)\b",
        )
        .unwrap()
    });
    re.is_match(&name)
}

/// Memeriksa apakah trek subtitle bertipe gambar biner (HDMV PGS, VobSub, DVBSub) yang bukan teks
pub fn is_image_subtitle(track: &MkvTrack) -> bool {
    let codec_id = track.properties.codec_id.to_uppercase();
    let codec_name = track.codec.to_uppercase();
    codec_id.contains("PGS")
        || codec_id.contains("VOBSUB")
        || codec_id.contains("DVBSUB")
        || codec_id.starts_with("S_IMAGE/")
        || codec_name.contains("PGS")
        || codec_name.contains("VOBSUB")
        || codec_name.contains("DVBSUB")
}

/// Memeriksa apakah trek subtitle bertipe HDMV PGS (.sup) yang dapat di-OCR dengan pgs2srt
pub fn is_pgs_track(track: &MkvTrack) -> bool {
    let codec_id = track.properties.codec_id.to_uppercase();
    let codec_name = track.codec.to_uppercase();
    codec_id.contains("PGS") || codec_name.contains("PGS")
}

/// Mengambil seluruh trek subtitle HDMV PGS (.sup) dari daftar trek MKV
pub fn find_pgs_tracks(tracks: &[MkvTrack]) -> Vec<MkvTrack> {
    tracks.iter().filter(|t| is_pgs_track(t)).cloned().collect()
}

/// Menghitung skor kelayakan trek PGS (.sup) sebagai dialog utama untuk ekstraksi/OCR
pub fn score_pgs_dialogue_candidate(track: &MkvTrack) -> i32 {
    if !is_pgs_track(track) {
        return -2000;
    }
    let name = track.properties.track_name.to_lowercase();
    let mut score = if is_english_language(track) {
        200
    } else if is_indonesian_language(track) {
        150
    } else {
        50
    };
    if !track.properties.forced_track {
        score += 60;
    }
    if is_non_dialogue_keyword(&name) {
        score -= 500;
    } else if name.contains("dialog")
        || name.contains("dialogue")
        || name.contains("full")
        || name.contains("honorific")
    {
        score += 40;
    }
    if let Ok(frames) = track.properties.tag_number_of_frames.trim().parse::<i32>() {
        score += (frames / 100).min(25);
    }
    score
}

/// Menentukan indeks trek PGS rekomendasi terbaik untuk di-OCR menjadi dialog
pub fn recommend_pgs_track_index(pgs_tracks: &[MkvTrack]) -> Option<usize> {
    pgs_tracks
        .iter()
        .enumerate()
        .map(|(idx, t)| (idx, score_pgs_dialogue_candidate(t)))
        .max_by_key(|&(idx, score)| (score, std::cmp::Reverse(idx)))
        .map(|(idx, _)| idx)
}

/// Memilih trek PGS terbaik secara otomatis jika hanya ada 1 dialog utama, atau menu interaktif bila ganda
pub fn select_pgs_track(
    pgs_tracks: &[MkvTrack],
    auto_if_clear: bool,
) -> Result<MkvTrack, String> {
    if pgs_tracks.is_empty() {
        return Err("Tidak ditemukan trek subtitle HDMV PGS (.sup) di dalam file MKV!".to_string());
    }

    let clean_en_dialogue: Vec<(usize, &MkvTrack)> = pgs_tracks
        .iter()
        .enumerate()
        .filter(|(_, t)| {
            is_english_language(t)
                && !t.properties.forced_track
                && !is_non_dialogue_keyword(&t.properties.track_name)
        })
        .collect();

    if auto_if_clear && clean_en_dialogue.len() == 1 {
        return Ok(clean_en_dialogue[0].1.clone());
    }
    if auto_if_clear && pgs_tracks.len() == 1 {
        return Ok(pgs_tracks[0].clone());
    }

    let rec_idx = recommend_pgs_track_index(pgs_tracks);
    if auto_if_clear {
        if let Some(idx) = rec_idx {
            if score_pgs_dialogue_candidate(&pgs_tracks[idx]) > 100 {
                return Ok(pgs_tracks[idx].clone());
            }
        }
    }

    prompt_select_track(
        "Pilih trek HDMV PGS (.sup) yang akan diekstrak/di-OCR:",
        pgs_tracks,
        rec_idx,
    )
}

/// Membentuk nama file .sup standar hasil ekstrak (mis. `<stem>_track4_[eng].sup`)
pub fn build_sup_extract_path(mkv_path: &Path, track: &MkvTrack, dest_dir: &Path) -> PathBuf {
    let stem = mkv_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("subtitle");
    let raw_lang = track.properties.language.trim();
    let eff = resolve_effective_subtitle_language(track);
    let lang_tag = if !raw_lang.is_empty() && !raw_lang.eq_ignore_ascii_case("und") {
        raw_lang.to_lowercase()
    } else if !eff.is_empty() && !eff.eq_ignore_ascii_case("und") {
        eff
    } else {
        "und".to_string()
    };
    dest_dir.join(format!("{}_track{}_[{}].sup", stem, track.id, lang_tag))
}

/// Memeriksa apakah trek subtitle bertipe teks yang didukung untuk ekstraksi/konversi (.ass, .ssa, .srt)
pub fn is_supported_text_subtitle(track: &MkvTrack) -> bool {
    if is_image_subtitle(track) {
        return false;
    }
    let codec = track.properties.codec_id.to_uppercase();
    let codec_name = track.codec.to_uppercase();
    codec.contains("ASS")
        || codec.contains("SSA")
        || codec.starts_with("S_TEXT/")
        || codec_name.contains("SUBRIP")
        || codec_name.contains("SUBSTATIONALPHA")
}

/// Memeriksa apakah trek subtitle adalah bahasa Inggris murni berbasis TEKS (bukan PGS/VobSub, forced, SDH, dubtitle, signs/S&S, dll.)
pub fn is_pure_english(track: &MkvTrack) -> bool {
    is_supported_text_subtitle(track)
        && is_english_language(track)
        && !track.properties.forced_track
        && !is_non_dialogue_keyword(&track.properties.track_name)
}

/// Mengembalikan semua kandidat trek subtitle Bahasa Inggris murni (non-forced & bukan S&S/SDH/Dubtitle)
pub fn find_pure_english_candidates(tracks: &[MkvTrack]) -> Vec<&MkvTrack> {
    tracks.iter().filter(|t| is_pure_english(t)).collect()
}

/// Menghitung skor kelayakan trek Bahasa Inggris sebagai dialog utama (untuk rekomendasi)
pub fn score_english_subtitle_candidate(track: &MkvTrack) -> i32 {
    if !is_supported_text_subtitle(track) {
        return -2000;
    }
    if !is_english_language(track) {
        return -1000;
    }
    let name = track.properties.track_name.to_lowercase();
    if is_non_dialogue_keyword(&name) {
        return -500;
    }

    let mut score = 100;
    if !track.properties.forced_track {
        score += 50;
    }
    if name.contains("dialog")
        || name.contains("dialogue")
        || name.contains("full")
        || name.contains("honorific")
    {
        score += 30;
    }
    if let Ok(frames) = track.properties.tag_number_of_frames.trim().parse::<i32>() {
        score += (frames / 100).min(20);
    }
    score
}

/// Menentukan indeks trek rekomendasi dialog Bahasa Inggris terbaik (jika ada)
pub fn recommend_english_track_index(tracks: &[MkvTrack]) -> Option<usize> {
    tracks
        .iter()
        .enumerate()
        .map(|(idx, t)| (idx, score_english_subtitle_candidate(t)))
        .filter(|&(_, score)| score > 0)
        .max_by_key(|&(idx, score)| (score, std::cmp::Reverse(idx)))
        .map(|(idx, _)| idx)
}

fn format_track_menu_option(t: &MkvTrack, is_recommended: bool) -> String {
    let name = if t.properties.track_name.trim().is_empty() {
        "Tanpa Judul"
    } else {
        t.properties.track_name.trim()
    };
    let default_tag = if t.properties.default_track {
        " [Default]"
    } else {
        ""
    };
    let forced_tag = if t.properties.forced_track {
        " [Forced]"
    } else {
        ""
    };
    let frames_tag = if !t.properties.tag_number_of_frames.trim().is_empty() {
        format!(" [{} baris]", t.properties.tag_number_of_frames.trim())
    } else {
        String::new()
    };
    let rec_tag = if is_recommended {
        " [★ Rekomendasi]"
    } else {
        ""
    };
    format!(
        "Track ID {:>2}: [{}] {}{}{}{}{} ({})",
        t.id,
        t.properties.language,
        name,
        default_tag,
        forced_tag,
        frames_tag,
        rec_tag,
        t.codec
    )
}

fn format_image_only_subtitle_error(tracks: &[MkvTrack]) -> String {
    let summary: Vec<String> = tracks
        .iter()
        .take(5)
        .map(|t| {
            let name = if t.properties.track_name.trim().is_empty() {
                "Tanpa Judul"
            } else {
                t.properties.track_name.trim()
            };
            format!("Track ID {} [{}] ({}) [{}]", t.id, t.properties.language, name, t.codec)
        })
        .collect();
    format!(
        "Tidak ditemukan trek subtitle berbasis TEKS (.srt/.ass)! Semua subtitle di MKV ini berformat gambar biner ({}). \
         Subtitle PGS/VobSub tidak berisi teks sehingga tidak dapat diekstrak menjadi .srt/.ass tanpa OCR. \
         Solusi: gunakan subtitle .srt/.ass dari situs subtitle (atau OCR lokal) lalu gabungkan menggunakan JinwooCombine.",
        summary.join(", ")
    )
}

fn prompt_select_track(
    prompt: &str,
    tracks: &[MkvTrack],
    recommended_idx: Option<usize>,
) -> Result<MkvTrack, String> {
    let options: Vec<String> = tracks
        .iter()
        .enumerate()
        .map(|(idx, t)| format_track_menu_option(t, recommended_idx == Some(idx)))
        .collect();

    let start_cursor = recommended_idx.unwrap_or(0);
    let ans = Select::new(prompt, options.clone())
        .with_starting_cursor(start_cursor)
        .prompt()
        .map_err(|e| format!("Gagal membaca pilihan user: {}", e))?;

    let selected_index = options
        .iter()
        .position(|opt| *opt == ans)
        .ok_or_else(|| "Trek yang dipilih tidak valid".to_string())?;

    Ok(tracks[selected_index].clone())
}

/// Memilih trek subtitle (Opsi 1):
/// - Mengabaikan trek gambar biner (HDMV PGS / VobSub / DVBSub) karena bukan teks
/// - Otomatis HANYA jika ditemukan tepat 1 trek Bahasa Inggris murni berbasis teks
/// - Jika ditemukan >1 kandidat English atau 0 kandidat non-forced, tampilkan menu pilihan interaktif dengan penanda rekomendasi.
pub fn select_subtitle_track(tracks: &[MkvTrack]) -> Result<MkvTrack, String> {
    if tracks.is_empty() {
        return Err("Tidak ditemukan trek subtitle apa pun di dalam file MKV!".to_string());
    }

    let text_tracks: Vec<MkvTrack> = tracks
        .iter()
        .filter(|t| is_supported_text_subtitle(t))
        .cloned()
        .collect();

    if text_tracks.is_empty() {
        return Err(format_image_only_subtitle_error(tracks));
    }

    let pure_candidates = find_pure_english_candidates(&text_tracks);

    if pure_candidates.len() == 1 {
        let pure_en = pure_candidates[0];
        let track_name = if pure_en.properties.track_name.is_empty() {
            "Tanpa Nama"
        } else {
            &pure_en.properties.track_name
        };
        ui::print_success(&format!(
            "Subtitle Bahasa Inggris MURNI terdeteksi otomatis: Track ID {} [{}] ({})",
            pure_en.id, pure_en.properties.language, track_name
        ));
        return Ok(pure_en.clone());
    }

    let rec_idx = recommend_english_track_index(&text_tracks);

    if pure_candidates.len() > 1 {
        ui::print_warning(&format!(
            "Ditemukan {} trek subtitle Bahasa Inggris potensial. Untuk menghindari salah pilih (mis. Dialog vs Dubtitle), silakan verifikasi:",
            pure_candidates.len()
        ));
    } else if let Some(idx) = rec_idx {
        let rec = &text_tracks[idx];
        ui::print_warning(&format!(
            "Tidak ada trek Bahasa Inggris murni non-Forced, namun ditemukan kandidat Dialog berflag [Forced]: Track ID {} [{}] ({}). Silakan konfirmasi:",
            rec.id,
            rec.properties.language,
            if rec.properties.track_name.is_empty() { "Tanpa Judul" } else { &rec.properties.track_name }
        ));
    } else {
        ui::print_warning("Subtitle Bahasa Inggris Murni tidak ditemukan secara otomatis.");
        ui::print_info("Silakan pilih salah satu trek subtitle berbasis teks yang tersedia di bawah ini:");
    }

    prompt_select_track(
        "Pilih trek subtitle yang ingin diterjemahkan:",
        &text_tracks,
        rec_idx,
    )
}

/// Menentukan format subtitle berdasarkan codec_id mkv
pub fn detect_subtitle_format(track: &MkvTrack) -> SubtitleFormat {
    let codec = track.properties.codec_id.to_uppercase();
    if codec.contains("ASS") || codec.contains("SSA") {
        SubtitleFormat::Ass
    } else {
        SubtitleFormat::Srt
    }
}

/// Mengekstrak trek subtitle menggunakan `mkvextract`
pub fn extract_track(
    mkvextract_path: &Path,
    mkv_file: &Path,
    track_id: u64,
    output_path: &Path,
) -> Result<(), String> {
    let track_spec = format!("{}:{}", track_id, output_path.to_string_lossy());

    let output = Command::new(mkvextract_path)
        .arg("tracks")
        .arg(mkv_file)
        .arg(&track_spec)
        .output()
        .map_err(|e| format!("Gagal mengeksekusi mkvextract: {}", e))?;

    if !output.status.success() {
        let err_msg = String::from_utf8_lossy(&output.stderr);
        return Err(format!("mkvextract gagal mengekstrak track: {}", err_msg));
    }

    if !output_path.exists() {
        return Err(format!(
            "File subtitle hasil ekstraksi tidak ditemukan di {}",
            output_path.display()
        ));
    }

    Ok(())
}

/// Memeriksa apakah sumber MKV berasal dari Kuramanime (berdasarkan nama trek atau nama file)
pub fn is_kuramanime_mkv(
    source_path: &Path,
    sub_tracks: &[MkvTrack],
    selected_track: &MkvTrack,
) -> bool {
    if is_kuramanime_track(selected_track) || sub_tracks.iter().any(is_kuramanime_track) {
        return true;
    }
    source_path
        .file_name()
        .and_then(|n| n.to_str())
        .map(|n| n.to_lowercase().contains("kuramanime"))
        .unwrap_or(false)
}

/// Mengambil seluruh trek subtitle selain Bahasa Indonesia (dan non-Kuramanime) dari MKV sumber
pub fn get_non_indonesian_subtitle_tracks(
    sub_tracks: &[MkvTrack],
    selected_track_id: u64,
) -> Vec<MkvTrack> {
    sub_tracks
        .iter()
        .filter(|t| {
            t.id != selected_track_id && !is_indonesian_language(t) && !is_kuramanime_track(t)
        })
        .cloned()
        .collect()
}

/// Memilih trek subtitle Bahasa Indonesia dari file MKV:
/// 1. Deteksi otomatis kode bahasa 'id' atau 'ind' (non-forced & bukan signs)
/// 2. Deteksi otomatis nama trek mengandung 'Kuramanime' (walau kodenya 'und' / undetermined)
/// 3. Jika ambigu (banyak trek 'id') atau tidak terdeteksi otomatis, prompt pilihan interaktif kepada user
#[allow(dead_code)]
pub fn select_indonesian_subtitle_track(tracks: &[MkvTrack]) -> Result<MkvTrack, String> {
    if tracks.is_empty() {
        return Err("Tidak ditemukan trek subtitle apa pun di dalam file MKV sumber!".to_string());
    }

    let text_tracks: Vec<MkvTrack> = tracks
        .iter()
        .filter(|t| is_supported_text_subtitle(t))
        .cloned()
        .collect();

    if text_tracks.is_empty() {
        return Err(format_image_only_subtitle_error(tracks));
    }

    let clean_id: Vec<(usize, &MkvTrack)> = text_tracks
        .iter()
        .enumerate()
        .filter(|(_, t)| {
            is_indonesian_language(t)
                && !t.properties.forced_track
                && !is_non_dialogue_keyword(&t.properties.track_name)
        })
        .collect();

    if clean_id.len() == 1 {
        let t = clean_id[0].1;
        let name = if t.properties.track_name.is_empty() {
            "Tanpa Nama"
        } else {
            &t.properties.track_name
        };
        ui::print_success(&format!(
            "Subtitle Bahasa Indonesia terdeteksi otomatis: Track ID {} [{}] ({})",
            t.id, t.properties.language, name
        ));
        return Ok(t.clone());
    }

    let all_id: Vec<(usize, &MkvTrack)> = text_tracks
        .iter()
        .enumerate()
        .filter(|(_, t)| is_indonesian_language(t))
        .collect();

    if clean_id.is_empty() && all_id.len() == 1 {
        let t = all_id[0].1;
        let name = if t.properties.track_name.is_empty() {
            "Tanpa Nama"
        } else {
            &t.properties.track_name
        };
        ui::print_success(&format!(
            "Subtitle Bahasa Indonesia terdeteksi otomatis: Track ID {} [{}] ({})",
            t.id, t.properties.language, name
        ));
        return Ok(t.clone());
    }

    let kurama: Vec<(usize, &MkvTrack)> = text_tracks
        .iter()
        .enumerate()
        .filter(|(_, t)| is_kuramanime_track(t))
        .collect();

    if all_id.is_empty() && kurama.len() == 1 {
        let t = kurama[0].1;
        ui::print_success(&format!(
            "Subtitle Kuramanime terdeteksi otomatis: Track ID {} [{}] ({}) -> Ditetapkan sebagai Bahasa Indonesia",
            t.id, t.properties.language, t.properties.track_name
        ));
        return Ok(t.clone());
    }

    let rec_idx = clean_id
        .first()
        .or_else(|| all_id.first())
        .or_else(|| kurama.first())
        .map(|&(idx, _)| idx);

    ui::print_warning("Trek subtitle Bahasa Indonesia perlu konfirmasi (ditemukan beberapa kandidat atau tidak terdeteksi otomatis).");
    ui::print_info("Silakan pilih trek subtitle Bahasa Indonesia berbasis teks yang ingin digunakan:");

    prompt_select_track(
        "Pilih trek subtitle yang ingin diekstrak (Bahasa Indonesia):",
        &text_tracks,
        rec_idx,
    )
}

/// Memilih trek subtitle dari video sumber MKV untuk JinwooCombine (mendukung Indonesia otomatis maupun bahasa lain seperti English)
pub fn select_combine_source_subtitle_track(tracks: &[MkvTrack]) -> Result<MkvTrack, String> {
    if tracks.is_empty() {
        return Err("Tidak ditemukan trek subtitle apa pun di dalam file MKV sumber!".to_string());
    }

    let text_tracks: Vec<MkvTrack> = tracks
        .iter()
        .filter(|t| is_supported_text_subtitle(t))
        .cloned()
        .collect();

    if text_tracks.is_empty() {
        return Err(format_image_only_subtitle_error(tracks));
    }

    let clean_id: Vec<(usize, &MkvTrack)> = text_tracks
        .iter()
        .enumerate()
        .filter(|(_, t)| {
            is_indonesian_language(t)
                && !t.properties.forced_track
                && !is_non_dialogue_keyword(&t.properties.track_name)
        })
        .collect();

    if clean_id.len() == 1 {
        let t = clean_id[0].1;
        let name = if t.properties.track_name.is_empty() {
            "Tanpa Nama"
        } else {
            &t.properties.track_name
        };
        ui::print_success(&format!(
            "Subtitle Bahasa Indonesia terdeteksi otomatis: Track ID {} [{}] ({})",
            t.id, t.properties.language, name
        ));
        return Ok(t.clone());
    }

    let all_id: Vec<(usize, &MkvTrack)> = text_tracks
        .iter()
        .enumerate()
        .filter(|(_, t)| is_indonesian_language(t))
        .collect();

    if clean_id.is_empty() && all_id.len() == 1 {
        let t = all_id[0].1;
        let name = if t.properties.track_name.is_empty() {
            "Tanpa Nama"
        } else {
            &t.properties.track_name
        };
        ui::print_success(&format!(
            "Subtitle Bahasa Indonesia terdeteksi otomatis: Track ID {} [{}] ({})",
            t.id, t.properties.language, name
        ));
        return Ok(t.clone());
    }

    let kurama: Vec<(usize, &MkvTrack)> = text_tracks
        .iter()
        .enumerate()
        .filter(|(_, t)| is_kuramanime_track(t))
        .collect();

    if all_id.is_empty() && kurama.len() == 1 {
        let t = kurama[0].1;
        ui::print_success(&format!(
            "Subtitle Kuramanime terdeteksi otomatis: Track ID {} [{}] ({}) -> Ditetapkan sebagai Bahasa Indonesia",
            t.id, t.properties.language, t.properties.track_name
        ));
        return Ok(t.clone());
    }

    let rec_idx = clean_id
        .first()
        .or_else(|| all_id.first())
        .or_else(|| kurama.first())
        .map(|&(idx, _)| idx)
        .or_else(|| recommend_english_track_index(&text_tracks));

    ui::print_warning("Trek Bahasa Indonesia otomatis tidak tunggal/tidak ditemukan di video sumber.");
    ui::print_info("Pilih trek subtitle apa saja yang ingin digabungkan ke video target:");

    prompt_select_track(
        "Pilih trek subtitle dari video sumber:",
        &text_tracks,
        rec_idx,
    )
}

/// Memeriksa apakah kode bahasa merupakan Bahasa Indonesia
pub fn is_indonesian_code(code: &str) -> bool {
    let clean = code.trim().to_lowercase();
    clean == "id"
        || clean == "ind"
        || clean == "in"
        || clean == "indonesian"
        || clean.starts_with("id-")
}

fn canonical_lang_family(code: &str) -> &str {
    let lower = code.trim().to_lowercase();
    let main = lower.split('-').next().unwrap_or("");
    match main {
        "id" | "ind" | "in" => "id",
        "en" | "eng" => "en",
        "ja" | "jpn" => "ja",
        "ms" | "may" | "msa" => "ms",
        "ko" | "kor" => "ko",
        "zh" | "chi" | "zho" => "zh",
        "ar" | "ara" => "ar",
        "de" | "ger" | "deu" => "de",
        "fr" | "fre" | "fra" => "fr",
        "es" | "spa" => "es",
        "pt" | "por" => "pt",
        "it" | "ita" => "it",
        "ru" | "rus" => "ru",
        "th" | "tha" => "th",
        "vi" | "vie" => "vi",
        "nl" | "dut" | "nld" => "nl",
        "pl" | "pol" => "pl",
        "sv" | "swe" => "sv",
        "da" | "dan" => "da",
        "fi" | "fin" => "fi",
        "no" | "nor" | "nb" | "nob" | "nn" | "nno" => "no",
        "el" | "gre" | "ell" => "el",
        "cs" | "cze" | "ces" => "cs",
        "ro" | "rum" | "ron" => "ro",
        "tr" | "tur" => "tr",
        "he" | "heb" => "he",
        "hi" | "hin" => "hi",
        "hu" | "hun" => "hu",
        "uk" | "ukr" => "uk",
        other => {
            if other == "und" || other.is_empty() {
                "und"
            } else {
                // Kembalikan subtag asli via fallback terpisah di pemanggil
                ""
            }
        }
    }
}

/// Memeriksa apakah sebuah MkvTrack termasuk keluarga bahasa yang sama dengan kode target
pub fn track_matches_language_code(track: &MkvTrack, target_lang_code: &str) -> bool {
    if is_indonesian_code(target_lang_code) {
        return is_indonesian_language(track) || is_kuramanime_track(track);
    }

    let target_fam = canonical_lang_family(target_lang_code);
    let t_lang = track.properties.language.trim().to_lowercase();
    let t_ietf = track.properties.language_ietf.trim().to_lowercase();
    let t_code_lower = target_lang_code.trim().to_lowercase();

    if !target_fam.is_empty() && target_fam != "und" {
        return canonical_lang_family(&t_lang) == target_fam
            || canonical_lang_family(&t_ietf) == target_fam;
    }

    (!t_lang.is_empty() && t_lang == t_code_lower)
        || (!t_ietf.is_empty() && t_ietf == t_code_lower)
}

#[derive(Debug, Clone)]
pub struct DetectedSubtitleLang {
    pub lang_code: String,
    pub display_name: String,
    pub is_forced: bool,
    pub is_confident: bool,
    pub summary: String,
}

fn strip_ass_tags_for_lang_detect(s: &str) -> String {
    static ASS_TAG_RE: OnceLock<Regex> = OnceLock::new();
    let re = ASS_TAG_RE.get_or_init(|| Regex::new(r"\{[^}]*\}").unwrap());
    re.replace_all(s, " ")
        .replace("\\N", " ")
        .replace("\\n", " ")
        .replace("\\h", " ")
}

fn detect_explicit_metadata_lang_hint(file_path: &Path, ass_title_opt: Option<&str>) -> Option<&'static str> {
    let mut candidates = Vec::new();
    if let Some(stem) = file_path.file_stem().and_then(|s| s.to_str()) {
        candidates.push(stem.to_lowercase());
    }
    if let Some(title) = ass_title_opt {
        candidates.push(title.to_lowercase());
    }

    static ID_HINT_RE: OnceLock<Regex> = OnceLock::new();
    static EN_HINT_RE: OnceLock<Regex> = OnceLock::new();
    static MS_HINT_RE: OnceLock<Regex> = OnceLock::new();
    static JA_HINT_RE: OnceLock<Regex> = OnceLock::new();

    let id_re = ID_HINT_RE.get_or_init(|| {
        Regex::new(r"(?i)(?:kuramanime|indonesian|bahasa\s+indonesia|(?:^|[._\-\[\(])(?:id|ind|indo)(?:$|[._\-\]\)]))").unwrap()
    });
    let en_re = EN_HINT_RE.get_or_init(|| {
        Regex::new(r"(?i)(?:\benglish\b|(?:^|[._\-\[\(])(?:en|eng)(?:$|[._\-\]\)]))").unwrap()
    });
    let ms_re = MS_HINT_RE.get_or_init(|| {
        Regex::new(r"(?i)(?:\bmalay\b|\bbahasa\s+melayu\b|(?:^|[._\-\[\(])(?:ms|may|msa)(?:$|[._\-\]\)]))").unwrap()
    });
    let ja_re = JA_HINT_RE.get_or_init(|| {
        Regex::new(r"(?i)(?:\bjapanese\b|(?:^|[._\-\[\(])(?:ja|jpn)(?:$|[._\-\]\)]))").unwrap()
    });

    for text in candidates {
        if id_re.is_match(&text) {
            return Some("id");
        }
        if en_re.is_match(&text) {
            return Some("en");
        }
        if ms_re.is_match(&text) {
            return Some("ms");
        }
        if ja_re.is_match(&text) {
            return Some("ja");
        }
    }
    None
}

/// Mendeteksi bahasa subtitle secara otomatis dari isi dialog (.ass/.srt), skrip Unicode, & petunjuk nama file/Title
pub fn detect_subtitle_language_from_content(
    file_path: &Path,
    ass_title_opt: Option<&str>,
    text_lines: &[&str],
) -> DetectedSubtitleLang {
    let mut kana_count = 0usize;
    let mut cjk_count = 0usize;
    let mut hangul_count = 0usize;
    let mut arabic_count = 0usize;
    let mut thai_count = 0usize;
    let mut cyrillic_count = 0usize;

    let mut en_hits = 0usize;
    let mut id_hits = 0usize;
    let mut ms_hits = 0usize;
    let mut has_kuramanime_watermark = false;

    const EN_WORDS: &[&str] = &[
        "the", "you", "and", "that", "this", "what", "are", "was", "were", "have", "has", "had",
        "with", "for", "not", "but", "they", "their", "them", "your", "can", "will", "would",
        "could", "should", "here", "there", "our", "she", "him", "her", "his", "its", "from",
        "because", "when", "where", "why", "how", "who", "which", "about", "just", "know",
        "think", "right", "really", "actually", "please", "sorry", "thank", "thanks", "don't",
        "didn't", "doesn't", "isn't", "aren't", "wasn't", "can't", "won't", "i'm", "you're",
        "it's", "that's", "what's", "we're", "they're",
    ];

    const ID_WORDS: &[&str] = &[
        "yang", "dan", "aku", "kamu", "kau", "engkau", "saya", "anda", "tidak", "tak", "nggak",
        "gak", "enggak", "bukan", "jangan", "apa", "siapa", "kapan", "kenapa", "mengapa",
        "bagaimana", "gimana", "dimana", "ini", "itu", "sini", "situ", "sana", "bisa", "dapat",
        "harus", "mesti", "mau", "ingin", "akan", "sudah", "udah", "telah", "belum", "sedang",
        "lagi", "ada", "punya", "dengan", "sama", "untuk", "buat", "dari", "ke", "pada", "dalam",
        "atau", "tapi", "tetapi", "namun", "karena", "sebab", "kalau", "jika", "bila", "ketika",
        "saat", "waktu", "supaya", "agar", "mereka", "kita", "kami", "dia", "saja", "aja",
        "juga", "pun", "memang", "banget", "sekali", "lebih", "paling", "masih", "sudahlah",
        "baiklah", "terima", "kasih", "maaf", "tolong",
    ];

    const MS_UNIQUE_WORDS: &[&str] = &[
        "awak", "awaklah", "encik", "macam", "hendak", "taknak", "kerana", "sahaja", "boleh",
        "tiada", "budak", "jom", "sangatlah",
    ];

    for raw in text_lines.iter().take(120) {
        let stripped = strip_ass_tags_for_lang_detect(raw);
        let lower = stripped.to_lowercase();
        if lower.contains("kuramanime") || lower.contains("v1.jinwoostream.lol") {
            has_kuramanime_watermark = true;
        }

        for ch in stripped.chars() {
            match ch {
                '\u{3040}'..='\u{309F}' | '\u{30A0}'..='\u{30FF}' => kana_count += 1,
                '\u{4E00}'..='\u{9FFF}' => cjk_count += 1,
                '\u{AC00}'..='\u{D7AF}' => hangul_count += 1,
                '\u{0600}'..='\u{06FF}' => arabic_count += 1,
                '\u{0E00}'..='\u{0E7F}' => thai_count += 1,
                '\u{0400}'..='\u{04FF}' => cyrillic_count += 1,
                _ => {}
            }
        }

        for tok in lower.split(|c: char| !c.is_alphabetic() && c != '\'') {
            let t = tok.trim_matches('\'');
            if t.is_empty() {
                continue;
            }
            if EN_WORDS.contains(&t) {
                en_hits += 1;
            }
            if ID_WORDS.contains(&t) {
                id_hits += 1;
            }
            if MS_UNIQUE_WORDS.contains(&t) {
                ms_hits += 1;
            }
        }
    }

    let forced_hint = {
        let stem_low = file_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_lowercase();
        let title_low = ass_title_opt.unwrap_or("").to_lowercase();
        stem_low.contains("forced") || title_low.contains("forced")
    };

    // 1. Cek skrip Non-Latin dominan
    let scripts = [
        ("ja", kana_count),
        ("ko", hangul_count),
        ("ar", arabic_count),
        ("th", thai_count),
        ("ru", cyrillic_count),
    ];
    if let Some(&(code, count)) = scripts.iter().max_by_key(|&&(_, c)| c) {
        if count >= 8 {
            let display = get_language_display_name(None, code);
            return DetectedSubtitleLang {
                lang_code: code.to_string(),
                display_name: display.clone(),
                is_forced: forced_hint,
                is_confident: true,
                summary: format!("Karakter skrip {} ({} huruf)", display, count),
            };
        }
    }
    if cjk_count >= 10 && kana_count < 3 {
        return DetectedSubtitleLang {
            lang_code: "zh".to_string(),
            display_name: "Chinese".to_string(),
            is_forced: forced_hint,
            is_confident: true,
            summary: format!("Karakter skrip Chinese ({} huruf)", cjk_count),
        };
    }

    let meta_hint = detect_explicit_metadata_lang_hint(file_path, ass_title_opt);
    let mut id_score = (id_hits as i32) * 3 + if has_kuramanime_watermark { 6 } else { 0 };
    let mut en_score = (en_hits as i32) * 3;
    let mut ms_score = (ms_hits as i32) * 5;

    match meta_hint {
        Some("id") => id_score += 2,
        Some("en") => en_score += 2,
        Some("ms") => ms_score += 2,
        _ => {}
    }

    let summary = format!("Skor kata ID: {} | EN: {} | MS: {}", id_hits, en_hits, ms_hits);

    if ms_hits >= 3 && ms_score >= id_score && ms_score > en_score {
        return DetectedSubtitleLang {
            lang_code: "ms".to_string(),
            display_name: "Malay".to_string(),
            is_forced: forced_hint,
            is_confident: true,
            summary,
        };
    }

    if id_score > en_score && id_score > 0 {
        let confident = id_hits >= 2 && (id_score - en_score >= 3);
        return DetectedSubtitleLang {
            lang_code: "id".to_string(),
            display_name: "Bahasa Indonesia".to_string(),
            is_forced: forced_hint,
            is_confident: confident,
            summary,
        };
    }

    if en_score > id_score && en_score > 0 {
        let confident = en_hits >= 2 && (en_score - id_score >= 3);
        return DetectedSubtitleLang {
            lang_code: "en".to_string(),
            display_name: "English".to_string(),
            is_forced: forced_hint,
            is_confident: confident,
            summary,
        };
    }

    if let Some(hint) = meta_hint {
        let display = get_language_display_name(None, hint);
        return DetectedSubtitleLang {
            lang_code: hint.to_string(),
            display_name: display,
            is_forced: forced_hint,
            is_confident: false,
            summary: format!("Petunjuk nama/judul file ({})", summary),
        };
    }

    DetectedSubtitleLang {
        lang_code: "en".to_string(),
        display_name: "English".to_string(),
        is_forced: forced_hint,
        is_confident: false,
        summary: format!("Teks terlalu pendek / ambigu ({})", summary),
    }
}

/// Menentukan Track ID audio default berdasarkan prioritas: id > ja > en > audio pertama
pub fn select_default_audio_id(audio_tracks: &[&MkvTrack]) -> Option<u64> {
    if let Some(t) = audio_tracks.iter().find(|t| is_indonesian_language(t)) {
        return Some(t.id);
    }
    if let Some(t) = audio_tracks.iter().find(|t| is_japanese_language(t)) {
        return Some(t.id);
    }
    if let Some(t) = audio_tracks.iter().find(|t| is_english_language(t)) {
        return Some(t.id);
    }
    audio_tracks.first().map(|t| t.id)
}

fn append_video_and_audio_order(
    order: &mut Vec<String>,
    video_tracks: &[&MkvTrack],
    audio_tracks: &[&MkvTrack],
    default_audio_id: Option<u64>,
) {
    // 1. Seluruh trek video di posisi paling atas
    for v in video_tracks {
        order.push(format!("0:{}", v.id));
    }

    // 2. Trek audio Bahasa Jepang [ja] selalu ditempatkan tepat di bawah trek Video (untuk kemudahan HandBrake & konsistensi encoder),
    //    termasuk ketika trek audio Default bernilai bahasa lain (mis. Bahasa Indonesia [id]).
    let mut pushed_audio_ids: Vec<u64> = Vec::with_capacity(audio_tracks.len());
    if let Some(def_id) = default_audio_id {
        if audio_tracks
            .iter()
            .any(|a| a.id == def_id && is_japanese_language(a))
        {
            order.push(format!("0:{}", def_id));
            pushed_audio_ids.push(def_id);
        }
    }
    for a in audio_tracks {
        if is_japanese_language(a) && !pushed_audio_ids.contains(&a.id) {
            order.push(format!("0:{}", a.id));
            pushed_audio_ids.push(a.id);
        }
    }

    // 3. Jika trek audio Default bukan [ja] (mis. Bahasa Indonesia [id]), letakkan tepat setelah trek audio Japanese
    if let Some(def_id) = default_audio_id {
        if !pushed_audio_ids.contains(&def_id) && audio_tracks.iter().any(|a| a.id == def_id) {
            order.push(format!("0:{}", def_id));
            pushed_audio_ids.push(def_id);
        }
    }

    // 4. Seluruh trek audio lainnya mempertahankan urutan asli
    for a in audio_tracks {
        if !pushed_audio_ids.contains(&a.id) {
            order.push(format!("0:{}", a.id));
            pushed_audio_ids.push(a.id);
        }
    }
}

/// Menyusun urutan trek `--track-order` agar audio utama/Jepang [ja] diletakkan tepat setelah trek video
pub fn build_mux_track_order(
    video_tracks: &[&MkvTrack],
    audio_tracks: &[&MkvTrack],
    default_audio_id: Option<u64>,
    target_sub_tracks: &[&MkvTrack],
    extra_source_subs: &[MkvTrack],
    ass_file_index: usize,
) -> String {
    let mut order: Vec<String> = Vec::new();
    append_video_and_audio_order(&mut order, video_tracks, audio_tracks, default_audio_id);

    // 3. Trek subtitle bawaan video target
    for s in target_sub_tracks {
        order.push(format!("0:{}", s.id));
    }

    // 4. Trek subtitle non-Indonesia yang disalin dari video sumber (file index 1)
    for cs in extra_source_subs {
        order.push(format!("1:{}", cs.id));
    }

    // 5. Trek subtitle Bahasa Indonesia baru standar JinwooStream
    order.push(format!("{}:0", ass_file_index));

    order.join(",")
}

/// Memeriksa apakah trek subtitle memiliki flag atau label SDH / Hearing Impaired
pub fn is_sdh_track(track: &MkvTrack) -> bool {
    if track.properties.flag_hearing_impaired {
        return true;
    }
    static SDH_RE: OnceLock<Regex> = OnceLock::new();
    let re = SDH_RE.get_or_init(|| {
        Regex::new(r"(?i)(?:\bsdh\b|hearing\s+impaired)").unwrap()
    });
    re.is_match(&track.properties.track_name)
}

/// Memeriksa apakah trek subtitle memiliki label/penanda Dubtitle (subtitle mengikuti dialog audio dubbing)
pub fn is_dubtitle_track(track: &MkvTrack) -> bool {
    static DUBTITLE_RE: OnceLock<Regex> = OnceLock::new();
    let re = DUBTITLE_RE.get_or_init(|| {
        Regex::new(r"(?i)\b(?:dubtitles?|dub[\s_-]?sub(?:s|title|titles)?|dub)\b").unwrap()
    });
    re.is_match(&track.properties.track_name)
}

fn is_signs_songs_track(track_name: &str) -> bool {
    let name = track_name.trim().to_lowercase();
    if name.is_empty() {
        return false;
    }
    static SIGNS_RE: OnceLock<Regex> = OnceLock::new();
    let re = SIGNS_RE.get_or_init(|| {
        Regex::new(r"(?i)(?:s\s*[&/+]\s*s|signs?\s*(?:[&/+]|and)\s*songs?|\b(?:signs?|songs?)\b)").unwrap()
    });
    re.is_match(&name)
}

/// Menentukan nama trek MKV standar JinwooStream secara seragam berdasarkan ID bahasa MKV:
/// - Track Audio & Subtitle selalu dinamai sesuai kode bahasanya (menghapus label grup fansub/source seperti `Himejoshi · NF`, `SweetSub`, `Kaleido-subs`, `[Judas]`, dll.)
/// - Untuk track subtitle khusus yang berflag/bertipe teknis (`Forced`, `SDH`, `Dubtitle`, `Signs/Songs`), penanda peran dipertahankan bersih tanpa nama grup.
pub fn resolve_labeled_track_name(mkvmerge_path: Option<&Path>, track: &MkvTrack) -> String {
    if track.track_type.eq_ignore_ascii_case("audio") {
        return get_track_language_display_name(mkvmerge_path, &track.properties);
    }

    if track.track_type.eq_ignore_ascii_case("subtitles") {
        if track.properties.forced_track {
            return "Forced".to_string();
        }
        if is_sdh_track(track) {
            return "SDH".to_string();
        }
        if is_dubtitle_track(track) {
            return "Dubtitle".to_string();
        }
        if is_signs_songs_track(&track.properties.track_name) {
            return "Signs/Songs".to_string();
        }
        if is_indonesian_language(track) || is_kuramanime_track(track) {
            return "Bahasa Indonesia".to_string();
        }
        return get_track_language_display_name(mkvmerge_path, &track.properties);
    }

    get_track_language_display_name(mkvmerge_path, &track.properties)
}

/// Menentukan label untuk `[Script Info] Title: <Label> - JinwooStream` tanpa duplikasi nama bahasa
pub fn resolve_ass_track_title_label(
    mkvmerge_path: Option<&Path>,
    track: &MkvTrack,
    mkv_track_name: &str,
) -> String {
    if is_indonesian_language(track) || is_kuramanime_track(track) {
        if track.properties.forced_track && mkv_track_name.trim().eq_ignore_ascii_case("forced") {
            return "Bahasa Indonesia (Forced)".to_string();
        }
        if is_dubtitle_track(track) {
            return "Bahasa Indonesia (Dubtitle)".to_string();
        }
        if is_sdh_track(track) {
            return "Bahasa Indonesia (SDH)".to_string();
        }
        if is_signs_songs_track(&track.properties.track_name) {
            return "Bahasa Indonesia (Signs/Songs)".to_string();
        }
        return "Bahasa Indonesia".to_string();
    }

    let lang_display = get_track_language_display_name(mkvmerge_path, &track.properties);
    let clean_name = mkv_track_name.trim();
    if clean_name.is_empty()
        || clean_name.eq_ignore_ascii_case(&lang_display)
        || lang_display.to_lowercase().contains(&clean_name.to_lowercase())
    {
        lang_display
    } else if clean_name.to_lowercase().contains(&lang_display.to_lowercase()) {
        clean_name.to_string()
    } else {
        format!("{} ({})", lang_display, clean_name)
    }
}

/// Menentukan kode bahasa efektif untuk argumen `mkvmerge --language`
pub fn resolve_effective_subtitle_language(track: &MkvTrack) -> String {
    let lang = track.properties.language.trim();
    let ietf = track.properties.language_ietf.trim();

    if is_kuramanime_track(track)
        && (lang.is_empty() || lang.eq_ignore_ascii_case("und"))
        && (ietf.is_empty() || ietf.eq_ignore_ascii_case("und"))
    {
        return "id".to_string();
    }

    if !ietf.is_empty() && !ietf.eq_ignore_ascii_case("und") {
        return ietf.to_string();
    }
    if !lang.is_empty() {
        return lang.to_string();
    }
    "und".to_string()
}

fn select_indonesian_default_candidate(
    sub_tracks: &[&MkvTrack],
    prefer_dubtitle: bool,
    allow_forced: bool,
) -> Option<u64> {
    let is_id = |t: &&MkvTrack| is_indonesian_language(t) || is_kuramanime_track(t);

    if prefer_dubtitle {
        if let Some(t) = sub_tracks
            .iter()
            .find(|t| is_id(t) && !t.properties.forced_track && is_dubtitle_track(t))
        {
            return Some(t.id);
        }
    }

    if let Some(t) = sub_tracks.iter().find(|t| {
        is_id(t)
            && !t.properties.forced_track
            && !is_dubtitle_track(t)
            && !is_non_dialogue_keyword(&t.properties.track_name)
    }) {
        return Some(t.id);
    }

    if let Some(t) = sub_tracks
        .iter()
        .find(|t| is_id(t) && !t.properties.forced_track && is_dubtitle_track(t))
    {
        return Some(t.id);
    }

    if let Some(t) = sub_tracks
        .iter()
        .find(|t| is_id(t) && !t.properties.forced_track)
    {
        return Some(t.id);
    }

    if allow_forced {
        return sub_tracks.iter().find(|t| is_id(t)).map(|t| t.id);
    }

    None
}

/// Memilih satu Track ID subtitle yang berhak mendapatkan `default=yes` pada JinwooLabel
/// (Saat Audio Default adalah Bahasa Indonesia, prioritas #1 adalah sub Indonesia bertipe Dubtitle non-forced)
pub fn select_default_subtitle_id_for_label_with_audio(
    sub_tracks: &[&MkvTrack],
    default_audio_is_indonesian: bool,
) -> Option<u64> {
    if let Some(id) =
        select_indonesian_default_candidate(sub_tracks, default_audio_is_indonesian, true)
    {
        return Some(id);
    }
    if let Some(t) = sub_tracks
        .iter()
        .find(|t| t.properties.default_track && !t.properties.forced_track)
    {
        return Some(t.id);
    }
    if let Some(t) = sub_tracks.iter().find(|t| is_pure_english(t)) {
        return Some(t.id);
    }
    if let Some(t) = sub_tracks.iter().find(|t| !t.properties.forced_track) {
        return Some(t.id);
    }
    sub_tracks.first().map(|t| t.id)
}

/// Memilih satu Track ID subtitle yang berhak mendapatkan `default=yes` pada JinwooLabel
/// (Prioritas: Bahasa Indonesia non-forced -> Indonesia lain -> Default asli / English murni -> Pertama)
pub fn select_default_subtitle_id_for_label(sub_tracks: &[&MkvTrack]) -> Option<u64> {
    select_default_subtitle_id_for_label_with_audio(sub_tracks, false)
}

/// Mengekstrak banyak trek subtitle sekaligus dalam satu eksekusi `mkvextract tracks`
pub fn extract_tracks_batch(
    mkvextract_path: &Path,
    mkv_file: &Path,
    specs: &[(u64, PathBuf)],
) -> Result<(), String> {
    if specs.is_empty() {
        return Ok(());
    }

    let mut cmd = Command::new(mkvextract_path);
    cmd.arg("tracks").arg(mkv_file);
    for (track_id, out_path) in specs {
        cmd.arg(format!("{}:{}", track_id, out_path.to_string_lossy()));
    }

    let output = cmd
        .output()
        .map_err(|e| format!("Gagal mengeksekusi mkvextract batch: {}", e))?;

    if !output.status.success() {
        let err_msg = String::from_utf8_lossy(&output.stderr);
        return Err(format!("mkvextract batch gagal: {}", err_msg));
    }

    for (_, out_path) in specs {
        if !out_path.exists() {
            return Err(format!(
                "File subtitle hasil ekstraksi tidak ditemukan di {}",
                out_path.display()
            ));
        }
    }

    Ok(())
}

/// Menjaga direktori sementara dibersihkan otomatis saat keluar scope
pub struct TempDirGuard {
    dir: PathBuf,
}

impl TempDirGuard {
    pub fn create_unique(prefix: &str) -> Result<Self, String> {
        static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let seq = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("{}_{}_{}", prefix, std::process::id(), seq));
        std::fs::create_dir_all(&dir).map_err(|e| {
            format!(
                "Gagal membuat direktori sementara '{}': {}",
                dir.display(),
                e
            )
        })?;
        Ok(Self { dir })
    }

    pub fn path(&self) -> &Path {
        &self.dir
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// Mencari tool pendamping (mis. `mkvextract`) di direktori yang sama dengan `mkvmerge`, lalu fallback ke `find_tool`
pub fn find_sibling_tool(primary_bin: &Path, tool_name: &str) -> Result<PathBuf, String> {
    let exe_name = if cfg!(windows) && !tool_name.ends_with(".exe") {
        format!("{}.exe", tool_name)
    } else {
        tool_name.to_string()
    };
    let candidate = primary_bin.with_file_name(&exe_name);
    if candidate.exists() {
        return Ok(candidate);
    }
    find_tool(tool_name)
}

/// Menentukan opsi Title, ASS Styling, dan Branding JinwooStream untuk satu trek subtitle
/// (Indonesian / International Global / StyleOnly untuk Forced)
pub fn build_ass_options_for_track(
    mkvmerge_bin: &Path,
    track: &MkvTrack,
    resolved_track_name: &str,
) -> crate::ass::JinwooAssOptions {
    let title_label =
        resolve_ass_track_title_label(Some(mkvmerge_bin), track, resolved_track_name);
    if track.properties.forced_track {
        crate::ass::JinwooAssOptions::style_only(&title_label)
    } else if is_indonesian_language(track) || is_kuramanime_track(track) {
        crate::ass::JinwooAssOptions::indonesian_with_label(&title_label)
    } else {
        crate::ass::JinwooAssOptions::international(&title_label)
    }
}

/// Memproses satu file subtitle hasil ekstraksi (.srt/.ass) menjadi file .ass siap mux sesuai `options`
pub fn process_extracted_subtitle_to_ass(
    track: &MkvTrack,
    raw_sub_path: &Path,
    ready_ass_path: &Path,
    options: &crate::ass::JinwooAssOptions,
) -> Result<(), String> {
    let raw_content = crate::srt::read_subtitle_file_lossy(raw_sub_path)?;
    let ass_output = match detect_subtitle_format(track) {
        SubtitleFormat::Srt => {
            let entries = crate::srt::parse_srt(&raw_content);
            if entries.is_empty() {
                crate::ass::srt_to_jinwoostream_ass_with_options(
                    &[],
                    &[],
                    &crate::ass::JinwooAssOptions::style_only(&options.title),
                )?
            } else {
                crate::ass::srt_to_jinwoostream_ass_with_options(&entries, &[], options)?
            }
        }
        SubtitleFormat::Ass => {
            if !raw_content.contains("[Events]") {
                return Err(format!(
                    "Track ID {} (.ass) tidak memiliki seksi [Events] yang valid.",
                    track.id
                ));
            }
            crate::ass::process_existing_ass_with_options(&raw_content, options)?
        }
    };

    std::fs::write(ready_ass_path, ass_output).map_err(|e| {
        format!(
            "Gagal menulis file ASS sementara '{}': {}",
            ready_ass_path.display(),
            e
        )
    })
}

/// Mengekstrak, mengonversi (.srt -> .ass), dan memasang Title + Branding JinwooStream
/// untuk sekumpulan trek subtitle berbasis teks dari sebuah MKV ke direktori kerja `work_dir`
pub fn prepare_branded_ass_tracks_for_subset<F>(
    mkvmerge_bin: &Path,
    mkvextract_bin: &Path,
    mkv_path: &Path,
    tracks: &[&MkvTrack],
    default_sub_id: Option<u64>,
    work_dir: &Path,
    file_prefix: &str,
    best_effort: bool,
    mut on_track_processed: F,
) -> Result<Vec<LabelReplacedSubtitle>, String>
where
    F: FnMut(usize, usize),
{
    let text_subs: Vec<&MkvTrack> = tracks
        .iter()
        .copied()
        .filter(|s| is_supported_text_subtitle(s))
        .collect();

    if text_subs.is_empty() {
        return Ok(Vec::new());
    }

    let extract_specs: Vec<(u64, PathBuf)> = text_subs
        .iter()
        .map(|s| {
            let ext = match detect_subtitle_format(s) {
                SubtitleFormat::Ass => "ass",
                SubtitleFormat::Srt => "srt",
            };
            (
                s.id,
                work_dir.join(format!("{}_raw_t{}.{}", file_prefix, s.id, ext)),
            )
        })
        .collect();

    if let Err(e) = extract_tracks_batch(mkvextract_bin, mkv_path, &extract_specs) {
        if best_effort {
            ui::print_warning(&format!(
                "Sebagian subtitle non-Indonesia gagal diekstrak untuk branding otomatis ({}), menyalin trek asli: {}",
                mkv_path.file_name().unwrap_or_default().to_string_lossy(),
                e
            ));
            return Ok(Vec::new());
        }
        return Err(e);
    }

    let total = text_subs.len();
    let mut replaced = Vec::with_capacity(total);

    for (idx, (track, (_, raw_path))) in text_subs.iter().zip(extract_specs.iter()).enumerate() {
        let track_name = resolve_labeled_track_name(Some(mkvmerge_bin), track);
        let lang_code = resolve_effective_subtitle_language(track);
        let options = build_ass_options_for_track(mkvmerge_bin, track, &track_name);
        let ready_ass = work_dir.join(format!("{}_ready_t{}.ass", file_prefix, track.id));

        if let Err(e) = process_extracted_subtitle_to_ass(track, raw_path, &ready_ass, &options) {
            if best_effort {
                ui::print_warning(&format!(
                    "Track ID {} dilewati dari styling/branding otomatis (menyalin asli): {}",
                    track.id, e
                ));
                on_track_processed(idx + 1, total);
                continue;
            }
            return Err(e);
        }

        replaced.push(LabelReplacedSubtitle {
            original_track_id: track.id,
            ass_path: ready_ass,
            language_code: lang_code,
            track_name,
            is_default: Some(track.id) == default_sub_id,
            is_forced: track.properties.forced_track,
            is_hearing_impaired: is_sdh_track(track),
        });
        on_track_processed(idx + 1, total);
    }

    Ok(replaced)
}

/// Deskripsi satu trek subtitle yang telah diproses ke ASS untuk digabungkan ke MKV
#[derive(Debug, Clone)]
pub struct LabelReplacedSubtitle {
    pub original_track_id: u64,
    pub ass_path: PathBuf,
    pub language_code: String,
    pub track_name: String,
    pub is_default: bool,
    pub is_forced: bool,
    pub is_hearing_impaired: bool,
}

/// Menyusun `--track-order` untuk `mux_label_video` dengan mempertahankan urutan asli subtitle MKV
pub fn build_label_track_order(
    video_tracks: &[&MkvTrack],
    audio_tracks: &[&MkvTrack],
    default_audio_id: Option<u64>,
    all_sub_tracks: &[&MkvTrack],
    replaced_file_map: &std::collections::HashMap<u64, usize>,
) -> String {
    let mut order: Vec<String> = Vec::new();
    append_video_and_audio_order(&mut order, video_tracks, audio_tracks, default_audio_id);

    for s in all_sub_tracks {
        if let Some(file_idx) = replaced_file_map.get(&s.id) {
            order.push(format!("{}:0", file_idx));
        } else {
            order.push(format!("0:{}", s.id));
        }
    }

    order.join(",")
}

/// Menyusun `--track-order` untuk `mux_combine_video_with_exclusions`
/// termasuk memetakan subtitle target & ekstra sumber yang sudah dikonversi ke file ASS ter-branding
pub fn build_combine_track_order_with_maps(
    video_tracks: &[&MkvTrack],
    audio_tracks: &[&MkvTrack],
    default_audio_id: Option<u64>,
    target_sub_tracks: &[&MkvTrack],
    replaced_target_map: &std::collections::HashMap<u64, usize>,
    extra_source_subs: &[MkvTrack],
    replaced_extra_map: &std::collections::HashMap<u64, usize>,
    new_ass_file_index: usize,
) -> String {
    let mut order: Vec<String> = Vec::new();
    append_video_and_audio_order(&mut order, video_tracks, audio_tracks, default_audio_id);

    for s in target_sub_tracks {
        if let Some(file_idx) = replaced_target_map.get(&s.id) {
            order.push(format!("{}:0", file_idx));
        } else {
            order.push(format!("0:{}", s.id));
        }
    }

    for cs in extra_source_subs {
        if let Some(file_idx) = replaced_extra_map.get(&cs.id) {
            order.push(format!("{}:0", file_idx));
        } else {
            order.push(format!("1:{}", cs.id));
        }
    }

    order.push(format!("{}:0", new_ass_file_index));
    order.join(",")
}

/// Menambahkan argumen `mkvmerge` untuk satu file subtitle `.ass` hasil konversi/branding
fn append_replaced_ass_file_args(cmd: &mut Command, rep: &LabelReplacedSubtitle) {
    cmd.arg("--language").arg(format!("0:{}", rep.language_code));
    cmd.arg("--track-name").arg(format!("0:{}", rep.track_name));
    cmd.arg("--default-track-flag")
        .arg(format!("0:{}", if rep.is_default { "yes" } else { "no" }));
    cmd.arg("--forced-display-flag")
        .arg(format!("0:{}", if rep.is_forced { "yes" } else { "no" }));
    if rep.is_hearing_impaired {
        cmd.arg("--hearing-impaired-flag").arg("0:yes");
    }
    cmd.arg(&rep.ass_path);
}

/// Menambahkan argumen `mkvmerge` untuk mengatur flag default subtitle & menormalisasi nama trek sesuai ID bahasanya
fn append_subtitle_config_args_with_default(
    cmd: &mut Command,
    mkvmerge_bin: &Path,
    sub: &MkvTrack,
    is_default: bool,
) -> Option<String> {
    cmd.arg("--default-track-flag")
        .arg(format!("{}:{}", sub.id, if is_default { "yes" } else { "no" }));

    let resolved_name = resolve_labeled_track_name(Some(mkvmerge_bin), sub);
    if resolved_name != sub.properties.track_name.trim() {
        cmd.arg("--track-name")
            .arg(format!("{}:{}", sub.id, resolved_name));
        Some(resolved_name)
    } else {
        None
    }
}

/// Konfigurasi trek subtitle baru yang digabungkan ke MKV via `mux_combine_video_with_config`
#[derive(Debug, Clone)]
pub struct CombinedSubtitleConfig {
    pub language_code: String,
    pub track_name: String,
    pub is_forced: bool,
    pub exclude_target_sub_ids: Vec<u64>,
    pub audio_language_overrides: HashMap<u64, String>,
}

impl Default for CombinedSubtitleConfig {
    fn default() -> Self {
        Self {
            language_code: "id".to_string(),
            track_name: "Bahasa Indonesia".to_string(),
            is_forced: false,
            exclude_target_sub_ids: Vec::new(),
            audio_language_overrides: HashMap::new(),
        }
    }
}

/// Menggabungkan (multiplexing) video asli dengan file subtitle baru (.ass) ke MKV baru
#[allow(dead_code)]
pub fn mux_video_with_subtitle(
    mkvmerge_bin: &Path,
    original_mkv: &Path,
    new_sub_ass: &Path,
    output_mkv: &Path,
) -> Result<(), String> {
    mux_combine_video(mkvmerge_bin, original_mkv, None, &[], new_sub_ass, output_mkv)
}

/// Menggabungkan (multiplexing) video target dengan file subtitle baru (.ass),
/// memindahkan audio utama/[ja] tepat setelah trek video, serta mengimpor font & subtitle tambahan dari MKV sumber
#[allow(dead_code)]
pub fn mux_combine_video(
    mkvmerge_bin: &Path,
    target_mkv: &Path,
    source_mkv_opt: Option<&Path>,
    extra_source_subs: &[MkvTrack],
    new_sub_ass: &Path,
    output_mkv: &Path,
) -> Result<(), String> {
    mux_combine_video_with_exclusions(
        mkvmerge_bin,
        target_mkv,
        source_mkv_opt,
        extra_source_subs,
        &[],
        new_sub_ass,
        output_mkv,
    )
}

fn paths_refer_to_same_file(a: &Path, b: &Path) -> bool {
    if let (Ok(ca), Ok(cb)) = (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        return ca == cb;
    }
    a.to_string_lossy()
        .eq_ignore_ascii_case(&b.to_string_lossy())
}

fn prepare_output_target(
    output_mkv: &Path,
    protected_inputs: &[&Path],
) -> (bool, PathBuf) {
    let is_in_place = protected_inputs
        .iter()
        .any(|p| paths_refer_to_same_file(p, output_mkv));

    let actual_mux_out = if is_in_place {
        let orig_name = output_mkv
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("output.mkv");
        let staging = output_mkv
            .with_file_name(format!(".jinwoo_staging_{}_{}", std::process::id(), orig_name));
        let _ = std::fs::remove_file(&staging);
        staging
    } else {
        output_mkv.to_path_buf()
    };

    (is_in_place, actual_mux_out)
}

fn execute_mkvmerge_with_progress(
    cmd: &mut Command,
    actual_mux_out: &Path,
    output_mkv: &Path,
    is_in_place: bool,
) -> Result<(), String> {
    ui::print_step("Menjalankan proses multiplexing mkvmerge...");

    let mut child = cmd
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("Gagal menjalankan mkvmerge: {}", e))?;

    let pb = ui::create_progress_bar(100, "Multiplexing video MKV...");

    if let Some(stdout) = child.stdout.take() {
        use std::io::Read;
        let mut reader = std::io::BufReader::new(stdout);
        let mut buf = Vec::new();
        let mut byte = [0u8; 1];

        while let Ok(n) = reader.read(&mut byte) {
            if n == 0 {
                break;
            }
            if byte[0] == b'\r' || byte[0] == b'\n' {
                let text = String::from_utf8_lossy(&buf);
                if let Some(pos) = text.find("Progress: ") {
                    let after = &text[pos + 10..];
                    if let Some(pct_end) = after.find('%') {
                        if let Ok(pct) = after[..pct_end].trim().parse::<u64>() {
                            pb.set_position(pct.min(100));
                        }
                    }
                }
                buf.clear();
            } else {
                buf.push(byte[0]);
            }
        }
    }

    let status = child
        .wait()
        .map_err(|e| format!("Gagal menunggu proses mkvmerge: {}", e))?;

    pb.set_position(100);
    pb.finish_with_message("Multiplexing 100% Selesai!");

    if !status.success() {
        let mut stderr_msg = String::new();
        if let Some(mut stderr) = child.stderr.take() {
            use std::io::Read;
            let _ = stderr.read_to_string(&mut stderr_msg);
        }
        if is_in_place {
            let _ = std::fs::remove_file(actual_mux_out);
        }
        return Err(format!(
            "mkvmerge gagal dengan status: {}\n{}",
            status, stderr_msg
        ));
    }

    if !actual_mux_out.exists() {
        return Err(format!(
            "File hasil muxing tidak ditemukan di: {}",
            actual_mux_out.display()
        ));
    }

    if is_in_place {
        let orig_name = output_mkv
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("output.mkv");
        let backup_path = output_mkv
            .with_file_name(format!(".jinwoo_bak_{}_{}", std::process::id(), orig_name));
        let _ = std::fs::remove_file(&backup_path);

        if let Err(e) = std::fs::rename(output_mkv, &backup_path) {
            let _ = std::fs::remove_file(actual_mux_out);
            return Err(format!(
                "Gagal menimpa file asli '{}' (pastikan file video tidak sedang dibuka di VLC/Media Player): {}",
                output_mkv.display(),
                e
            ));
        }

        if let Err(e) = std::fs::rename(actual_mux_out, output_mkv) {
            let _ = std::fs::rename(&backup_path, output_mkv);
            let _ = std::fs::remove_file(actual_mux_out);
            return Err(format!(
                "Gagal memindahkan hasil muxing ke '{}': {}",
                output_mkv.display(),
                e
            ));
        }

        let _ = std::fs::remove_file(&backup_path);
    }

    Ok(())
}

/// Mengonfigurasi trek Video (`JinwooStream` default) dan trek Audio (override bahasa jika ada + Track Name sesuai kode bahasa + flag default)
fn append_video_and_audio_config_args(
    cmd: &mut Command,
    mkvmerge_bin: &Path,
    video_tracks: &[&MkvTrack],
    audio_tracks: &[&MkvTrack],
    default_audio_id: Option<u64>,
    audio_language_overrides: &HashMap<u64, String>,
) {
    // 1. Konfigurasi Video Tracks
    for (i, v) in video_tracks.iter().enumerate() {
        if i == 0 {
            cmd.arg("--track-name")
                .arg(format!("{}:JinwooStream", v.id));
            cmd.arg("--default-track-flag").arg(format!("{}:yes", v.id));
        } else {
            cmd.arg("--default-track-flag").arg(format!("{}:no", v.id));
        }
    }

    // 2. Konfigurasi Audio Tracks (selalu dinormalisasi sesuai ID bahasa + set --language jika override dari 'und')
    for a in audio_tracks {
        if let Some(override_code) = audio_language_overrides.get(&a.id) {
            let clean = override_code.trim();
            if !clean.is_empty() {
                cmd.arg("--language").arg(format!("{}:{}", a.id, clean));
            }
        }
        let is_default = Some(a.id) == default_audio_id;
        cmd.arg("--default-track-flag").arg(format!(
            "{}:{}",
            a.id,
            if is_default { "yes" } else { "no" }
        ));
        let resolved_name = resolve_labeled_track_name(Some(mkvmerge_bin), a);
        cmd.arg("--track-name")
            .arg(format!("{}:{}", a.id, resolved_name));
    }
}

/// Melakukan labeling trek video/audio/subtitle + mengganti subtitle teks dengan versi .ass ber-styling & branding JinwooStream
pub fn mux_label_video(
    mkvmerge_bin: &Path,
    source_mkv: &Path,
    replaced_subs: &[LabelReplacedSubtitle],
    default_binary_sub_id: Option<u64>,
    output_mkv: &Path,
) -> Result<(), String> {
    mux_label_video_with_audio_overrides(
        mkvmerge_bin,
        source_mkv,
        replaced_subs,
        default_binary_sub_id,
        &HashMap::new(),
        output_mkv,
    )
}

/// Sama seperti `mux_label_video`, dengan dukungan override kode bahasa audio (untuk audio `und`)
pub fn mux_label_video_with_audio_overrides(
    mkvmerge_bin: &Path,
    source_mkv: &Path,
    replaced_subs: &[LabelReplacedSubtitle],
    default_binary_sub_id: Option<u64>,
    audio_language_overrides: &HashMap<u64, String>,
    output_mkv: &Path,
) -> Result<(), String> {
    let mut protected = vec![source_mkv];
    for r in replaced_subs {
        protected.push(r.ass_path.as_path());
    }
    let (is_in_place, actual_mux_out) = prepare_output_target(output_mkv, &protected);

    ui::print_step("Menyusun konfigurasi track labeling & multiplexing MKV...");

    let mut all_tracks = inspect_all_tracks(mkvmerge_bin, source_mkv)?;
    apply_audio_language_overrides(&mut all_tracks, audio_language_overrides);

    let video_tracks: Vec<&MkvTrack> = all_tracks
        .iter()
        .filter(|t| t.track_type.eq_ignore_ascii_case("video"))
        .collect();

    let audio_tracks: Vec<&MkvTrack> = all_tracks
        .iter()
        .filter(|t| t.track_type.eq_ignore_ascii_case("audio"))
        .collect();

    let all_sub_tracks: Vec<&MkvTrack> = all_tracks
        .iter()
        .filter(|t| t.track_type.eq_ignore_ascii_case("subtitles"))
        .collect();

    let default_audio_id = select_default_audio_id(&audio_tracks);

    let mut replaced_file_map: std::collections::HashMap<u64, usize> =
        std::collections::HashMap::new();
    for (idx, rep) in replaced_subs.iter().enumerate() {
        replaced_file_map.insert(rep.original_track_id, idx + 1);
    }

    let kept_binary_subs: Vec<&&MkvTrack> = all_sub_tracks
        .iter()
        .filter(|s| !replaced_file_map.contains_key(&s.id))
        .collect();

    let track_order = build_label_track_order(
        &video_tracks,
        &audio_tracks,
        default_audio_id,
        &all_sub_tracks,
        &replaced_file_map,
    );

    let mut cmd = Command::new(mkvmerge_bin);
    cmd.arg("-o").arg(&actual_mux_out);
    if !track_order.is_empty() {
        cmd.arg("--track-order").arg(&track_order);
    }

    append_video_and_audio_config_args(
        &mut cmd,
        mkvmerge_bin,
        &video_tracks,
        &audio_tracks,
        default_audio_id,
        audio_language_overrides,
    );

    // 3. Konfigurasi Binary Subtitle yang Dipertahankan vs Eksklusi Teks Subtitle yang Diganti
    if kept_binary_subs.is_empty() {
        if !all_sub_tracks.is_empty() {
            cmd.arg("--no-subtitles");
        }
    } else {
        let kept_ids = kept_binary_subs
            .iter()
            .map(|s| s.id.to_string())
            .collect::<Vec<_>>()
            .join(",");
        cmd.arg("--subtitle-tracks").arg(kept_ids);

        for ks in &kept_binary_subs {
            let is_def = Some(ks.id) == default_binary_sub_id;
            cmd.arg("--default-track-flag")
                .arg(format!("{}:{}", ks.id, if is_def { "yes" } else { "no" }));
            let resolved_name = resolve_labeled_track_name(Some(mkvmerge_bin), ks);
            if resolved_name != ks.properties.track_name.trim() {
                cmd.arg("--track-name")
                    .arg(format!("{}:{}", ks.id, resolved_name));
            }
        }
    }

    // File 0: MKV Asli (menyalin video, audio, chapter, tags, dan font attachments jika ada)
    cmd.arg(source_mkv);

    // File 1..N: Seluruh subtitle .ass hasil konversi/branding JinwooStream
    for rep in replaced_subs {
        append_replaced_ass_file_args(&mut cmd, rep);
    }

    execute_mkvmerge_with_progress(&mut cmd, &actual_mux_out, output_mkv, is_in_place)
}

fn select_default_indonesian_only(tracks: &[&MkvTrack], prefer_dubtitle: bool) -> Option<u64> {
    select_indonesian_default_candidate(tracks, prefer_dubtitle, false)
}

/// Sama seperti `mux_combine_video`, dengan opsi mengecualikan ID trek subtitle tertentu pada `target_mkv`
/// (wrapper standar Bahasa Indonesia untuk `JinwooExtractSub` & kompatibilitas API lama).
#[allow(dead_code)]
pub fn mux_combine_video_with_exclusions(
    mkvmerge_bin: &Path,
    target_mkv: &Path,
    source_mkv_opt: Option<&Path>,
    extra_source_subs: &[MkvTrack],
    exclude_target_sub_ids: &[u64],
    new_sub_ass: &Path,
    output_mkv: &Path,
) -> Result<(), String> {
    let config = CombinedSubtitleConfig {
        exclude_target_sub_ids: exclude_target_sub_ids.to_vec(),
        ..Default::default()
    };
    mux_combine_video_with_config(
        mkvmerge_bin,
        target_mkv,
        source_mkv_opt,
        extra_source_subs,
        &config,
        new_sub_ass,
        output_mkv,
    )
}

/// Menggabungkan video target dengan file subtitle `.ass` baru menggunakan konfigurasi bahasa & label fleksibel,
/// menerapkan ASS Styling + Branding Global ke seluruh trek subtitle teks lain yang ikut disalin,
/// serta menjaga aturan `Default = Yes` bila video target belum memiliki subtitle Bahasa Indonesia.
pub fn mux_combine_video_with_config(
    mkvmerge_bin: &Path,
    target_mkv: &Path,
    source_mkv_opt: Option<&Path>,
    extra_source_subs: &[MkvTrack],
    config: &CombinedSubtitleConfig,
    new_sub_ass: &Path,
    output_mkv: &Path,
) -> Result<(), String> {
    let mut protected = vec![target_mkv];
    if let Some(s) = source_mkv_opt {
        protected.push(s);
    }
    let (is_in_place, actual_mux_out) = prepare_output_target(output_mkv, &protected);

    ui::print_step("Menganalisis seluruh trek untuk konfigurasi multiplexing MKV...");

    let mut all_tracks = inspect_all_tracks(mkvmerge_bin, target_mkv)?;
    apply_audio_language_overrides(&mut all_tracks, &config.audio_language_overrides);

    let video_tracks: Vec<&MkvTrack> = all_tracks
        .iter()
        .filter(|t| t.track_type.to_lowercase() == "video")
        .collect();

    let audio_tracks: Vec<&MkvTrack> = all_tracks
        .iter()
        .filter(|t| t.track_type.to_lowercase() == "audio")
        .collect();

    let subtitle_tracks: Vec<&MkvTrack> = all_tracks
        .iter()
        .filter(|t| {
            t.track_type.to_lowercase() == "subtitles"
                && !config.exclude_target_sub_ids.contains(&t.id)
        })
        .collect();

    let default_audio_id = select_default_audio_id(&audio_tracks);
    let default_audio_is_indonesian = default_audio_id
        .and_then(|id| audio_tracks.iter().find(|a| a.id == id).copied())
        .map(is_indonesian_language)
        .unwrap_or(false);
    let extra_refs: Vec<&MkvTrack> = extra_source_subs.iter().collect();

    // Tentukan status Default:
    // - Jika sub baru Bahasa Indonesia (non-forced) -> selalu Default=Yes
    // - Jika target/ekstra masih mempertahankan Bahasa Indonesia non-forced -> Indonesia tetap Default=Yes, sub baru Default=No
    //   (Jika Audio Default Bahasa Indonesia, prioritas #1 tetap sub Indonesia bertipe Dubtitle!)
    // - Jika target BELUM memiliki Bahasa Indonesia (mis. target hanya PGS .sup, menambah English .ass) -> sub baru Default=Yes!
    let new_is_indonesian = is_indonesian_code(&config.language_code);
    let (new_sub_is_default, kept_default_target_id, kept_default_extra_id) =
        if new_is_indonesian && !config.is_forced {
            (true, None, None)
        } else if let Some(tid) =
            select_default_indonesian_only(&subtitle_tracks, default_audio_is_indonesian)
        {
            (false, Some(tid), None)
        } else if let Some(eid) =
            select_default_indonesian_only(&extra_refs, default_audio_is_indonesian)
        {
            (false, None, Some(eid))
        } else if !config.is_forced {
            (true, None, None)
        } else {
            let fallback_tid = subtitle_tracks
                .iter()
                .find(|t| t.properties.default_track && !t.properties.forced_track)
                .or_else(|| subtitle_tracks.iter().find(|t| !t.properties.forced_track))
                .map(|t| t.id);
            (false, fallback_tid, None)
        };

    // Persiapkan ASS Styling + Branding Global untuk seluruh subtitle teks yang ikut disalin
    let _temp_guard = TempDirGuard::create_unique("jinwoo_combine_subs")?;
    let need_target_text = subtitle_tracks.iter().any(|s| is_supported_text_subtitle(s));
    let need_extra_text =
        source_mkv_opt.is_some() && extra_source_subs.iter().any(is_supported_text_subtitle);

    let (replaced_target, replaced_extra) = if need_target_text || need_extra_text {
        match find_sibling_tool(mkvmerge_bin, "mkvextract") {
            Ok(mkvextract_bin) => {
                let rep_tgt = if need_target_text {
                    prepare_branded_ass_tracks_for_subset(
                        mkvmerge_bin,
                        &mkvextract_bin,
                        target_mkv,
                        &subtitle_tracks,
                        kept_default_target_id,
                        _temp_guard.path(),
                        "tgt",
                        true,
                        |_, _| {},
                    )?
                } else {
                    Vec::new()
                };

                let rep_ext = if let Some(source_mkv) = source_mkv_opt {
                    if need_extra_text {
                        prepare_branded_ass_tracks_for_subset(
                            mkvmerge_bin,
                            &mkvextract_bin,
                            source_mkv,
                            &extra_refs,
                            kept_default_extra_id,
                            _temp_guard.path(),
                            "src",
                            true,
                            |_, _| {},
                        )?
                    } else {
                        Vec::new()
                    }
                } else {
                    Vec::new()
                };

                (rep_tgt, rep_ext)
            }
            Err(e) => {
                ui::print_warning(&format!(
                    "mkvextract tidak ditemukan untuk styling subtitle non-Indonesia ({}), menyalin trek asli.",
                    e
                ));
                (Vec::new(), Vec::new())
            }
        }
    } else {
        (Vec::new(), Vec::new())
    };

    let mut replaced_target_map: std::collections::HashMap<u64, usize> =
        std::collections::HashMap::new();
    let mut replaced_extra_map: std::collections::HashMap<u64, usize> =
        std::collections::HashMap::new();
    let mut next_file_idx = if source_mkv_opt.is_some() { 2 } else { 1 };

    for rep in &replaced_target {
        replaced_target_map.insert(rep.original_track_id, next_file_idx);
        next_file_idx += 1;
    }
    for rep in &replaced_extra {
        replaced_extra_map.insert(rep.original_track_id, next_file_idx);
        next_file_idx += 1;
    }
    let ass_file_index = next_file_idx;

    let kept_binary_target: Vec<&&MkvTrack> = subtitle_tracks
        .iter()
        .filter(|s| !replaced_target_map.contains_key(&s.id))
        .collect();
    let kept_binary_extra: Vec<&MkvTrack> = extra_source_subs
        .iter()
        .filter(|cs| !replaced_extra_map.contains_key(&cs.id))
        .collect();

    ui::print_info("- Trek Video -> Track Name: 'JinwooStream' [Default: Ya]");
    if let Some(aud_id) = default_audio_id {
        let aud = audio_tracks.iter().find(|t| t.id == aud_id);
        let aud_name = aud
            .map(|a| resolve_labeled_track_name(Some(mkvmerge_bin), a))
            .unwrap_or_default();
        let has_ja_audio = audio_tracks.iter().any(|t| is_japanese_language(t));
        let aud_is_ja = aud.map(|a| is_japanese_language(a)).unwrap_or(false);
        let pos_note = if aud_is_ja || !has_ja_audio {
            "dipindah tepat di bawah Video"
        } else {
            "dipindah setelah Audio Japanese"
        };
        ui::print_info(&format!(
            "- Trek Audio Default terpilih: Track ID {} ({}) [Default: Ya, {}]",
            aud_id, aud_name, pos_note
        ));
    }
    for a in &audio_tracks {
        let aud_name = resolve_labeled_track_name(Some(mkvmerge_bin), a);
        ui::print_info(&format!(
            "- Trek Audio ID {} [{}] -> Name: '{}' [Default: {}]",
            a.id,
            resolve_effective_subtitle_language(a),
            aud_name,
            if Some(a.id) == default_audio_id { "Ya" } else { "Tidak" }
        ));
    }
    if !config.exclude_target_sub_ids.is_empty() {
        ui::print_info(&format!(
            "- Trek Subtitle Target Dihapus/Diganti: Track ID {:?}",
            config.exclude_target_sub_ids
        ));
    }
    let total_branded_other = replaced_target.len() + replaced_extra.len();
    if total_branded_other > 0 {
        ui::print_info(&format!(
            "- Trek Subtitle Bawaan/Ekstra ({} trek teks) -> ASS Styling & Branding JinwooStream [Default: {}]",
            total_branded_other,
            if kept_default_target_id.is_some() || kept_default_extra_id.is_some() {
                "Pertahankan Indonesia"
            } else {
                "Tidak"
            }
        ));
    } else if !subtitle_tracks.is_empty() {
        ui::print_info(&format!(
            "- Trek Subtitle Bawaan MKV -> [Default: {}]",
            if kept_default_target_id.is_some() {
                "Pertahankan Indonesia"
            } else {
                "Tidak"
            }
        ));
    }
    ui::print_info(&format!(
        "- Trek Subtitle Baru -> Bahasa: '{}', Name: '{}'{} [Default: {}]",
        config.language_code,
        config.track_name,
        if config.is_forced { " [Forced]" } else { "" },
        if new_sub_is_default { "Ya" } else { "Tidak" }
    ));

    let track_order = build_combine_track_order_with_maps(
        &video_tracks,
        &audio_tracks,
        default_audio_id,
        &subtitle_tracks,
        &replaced_target_map,
        extra_source_subs,
        &replaced_extra_map,
        ass_file_index,
    );

    let mut cmd = Command::new(mkvmerge_bin);
    cmd.arg("-o").arg(&actual_mux_out);
    if !track_order.is_empty() {
        cmd.arg("--track-order").arg(&track_order);
    }

    append_video_and_audio_config_args(
        &mut cmd,
        mkvmerge_bin,
        &video_tracks,
        &audio_tracks,
        default_audio_id,
        &config.audio_language_overrides,
    );

    // Konfigurasi Subtitle Tracks Asli pada target_mkv (eksklusi ID yang dihapus & subtitle teks yang diganti versi ter-branding)
    let filtering_target_subs =
        !config.exclude_target_sub_ids.is_empty() || !replaced_target.is_empty();
    if filtering_target_subs {
        if kept_binary_target.is_empty() {
            if all_tracks
                .iter()
                .any(|t| t.track_type.eq_ignore_ascii_case("subtitles"))
            {
                cmd.arg("--no-subtitles");
            }
        } else {
            let kept_ids = kept_binary_target
                .iter()
                .map(|s| s.id.to_string())
                .collect::<Vec<_>>()
                .join(",");
            cmd.arg("--subtitle-tracks").arg(kept_ids);
        }
    }
    for s in &kept_binary_target {
        let is_def = Some(s.id) == kept_default_target_id;
        append_subtitle_config_args_with_default(&mut cmd, mkvmerge_bin, s, is_def);
    }

    // File input video target (File 0)
    cmd.arg(target_mkv);

    // Jika sumber subtitle berasal dari MKV lain (File 1), salin font attachments (& subtitle non-teks jika ada)
    if let Some(source_mkv) = source_mkv_opt {
        ui::print_info(&format!(
            "- Mengimpor font attachments dari sumber MKV: {}",
            source_mkv.file_name().unwrap_or_default().to_string_lossy()
        ));
        cmd.arg("--no-video")
            .arg("--no-audio")
            .arg("--no-chapters")
            .arg("--no-global-tags")
            .arg("--no-track-tags");

        if kept_binary_extra.is_empty() {
            cmd.arg("--no-subtitles");
        } else {
            let sub_ids = kept_binary_extra
                .iter()
                .map(|s| s.id.to_string())
                .collect::<Vec<_>>()
                .join(",");
            cmd.arg("--subtitle-tracks").arg(sub_ids);

            for cs in &kept_binary_extra {
                let is_def = Some(cs.id) == kept_default_extra_id;
                let assigned_name =
                    append_subtitle_config_args_with_default(&mut cmd, mkvmerge_bin, cs, is_def);
                let shown_name = assigned_name
                    .as_deref()
                    .unwrap_or_else(|| cs.properties.track_name.trim());
                ui::print_info(&format!(
                    "- Menyalin subtitle tambahan (Non-Kuramanime): Track ID {} [{}] -> Name: '{}' [Default: {}]",
                    cs.id,
                    cs.properties.language,
                    shown_name,
                    if is_def { "Ya" } else { "Tidak" }
                ));
            }
        }
        cmd.arg(source_mkv);
    }

    for cs in extra_source_subs {
        if let Some(rep) = replaced_extra
            .iter()
            .find(|r| r.original_track_id == cs.id)
        {
            ui::print_info(&format!(
                "- Menyalin + Branding subtitle ekstra (Non-Kuramanime): Track ID {} [{}] -> Name: '{}' [Default: {}]",
                cs.id,
                rep.language_code,
                rep.track_name,
                if rep.is_default { "Ya" } else { "Tidak" }
            ));
        }
    }

    // File input subtitle bawaan/ekstra hasil ASS styling & branding
    for rep in &replaced_target {
        append_replaced_ass_file_args(&mut cmd, rep);
    }
    for rep in &replaced_extra {
        append_replaced_ass_file_args(&mut cmd, rep);
    }

    // File input subtitle baru
    cmd.arg("--language")
        .arg(format!("0:{}", config.language_code));
    cmd.arg("--track-name")
        .arg(format!("0:{}", config.track_name));
    cmd.arg("--default-track-flag")
        .arg(format!("0:{}", if new_sub_is_default { "yes" } else { "no" }));
    cmd.arg("--forced-display-flag")
        .arg(format!("0:{}", if config.is_forced { "yes" } else { "no" }));
    cmd.arg(new_sub_ass);

    execute_mkvmerge_with_progress(&mut cmd, &actual_mux_out, output_mkv, is_in_place)
}

/// Jenis binary CLI OCR lokal yang didukung untuk mengonversi `.sup` -> `.srt` secara offline
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OcrToolKind {
    MbolaricPgs2Srt,
    TentaculePgsToSrt,
}

impl OcrToolKind {
    pub fn display_name(self) -> &'static str {
        match self {
            OcrToolKind::MbolaricPgs2Srt => "pgs2srt (Offline Tesseract CLI)",
            OcrToolKind::TentaculePgsToSrt => "PgsToSrt (Offline Tesseract CLI)",
        }
    }
}

/// Informasi lokasi executable CLI OCR lokal yang terdeteksi
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OcrToolInfo {
    pub kind: OcrToolKind,
    pub executable: PathBuf,
}

/// Memetakan kode bahasa ISO 639-1 / ISO 639-2 / IETF ke kode bahasa Tesseract
pub fn map_lang_code_to_tesseract(lang_code: &str) -> &'static str {
    let clean = lang_code.trim().to_lowercase();
    let main = clean.split('-').next().unwrap_or("");
    if clean.contains("chi-hant")
        || clean.contains("zh-hant")
        || clean.contains("zh-tw")
        || clean.contains("zh-hk")
        || main == "cht"
    {
        return "chi_tra";
    }
    if clean.contains("chi-hans")
        || clean.contains("zh-hans")
        || clean.contains("zh-cn")
        || main == "chs"
    {
        return "chi_sim";
    }
    match main {
        "auto" => "auto",
        "en" | "eng" => "eng",
        "id" | "ind" | "in" => "ind",
        "ja" | "jpn" => "jpn",
        "ms" | "may" | "msa" => "msa",
        "zh" | "chi" | "zho" => "chi_sim",
        "ko" | "kor" => "kor",
        "fr" | "fre" | "fra" => "fra",
        "de" | "ger" | "deu" => "deu",
        "es" | "spa" => "spa",
        "pt" | "por" => "por",
        "it" | "ita" => "ita",
        "ru" | "rus" => "rus",
        "ar" | "ara" => "ara",
        "th" | "tha" => "tha",
        "vi" | "vie" => "vie",
        "nl" | "dut" | "nld" => "nld",
        "pl" | "pol" => "pol",
        "tr" | "tur" => "tur",
        _ => "eng",
    }
}

/// Menentukan tipe CLI OCR dari isi `--help` dan nama executable
pub fn detect_ocr_kind_from_help_and_name(exe_path: &Path, help_text: &str) -> Option<OcrToolKind> {
    let low_help = help_text.to_lowercase();
    if low_help.contains("--pgs-file-name") || (low_help.contains("-p,") && low_help.contains("-s,")) {
        return Some(OcrToolKind::MbolaricPgs2Srt);
    }
    if low_help.contains("--tesseractlanguage")
        || (low_help.contains("--input") && low_help.contains("--output"))
    {
        return Some(OcrToolKind::TentaculePgsToSrt);
    }
    let stem = exe_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase();
    if stem.contains("pgs2srt") {
        Some(OcrToolKind::MbolaricPgs2Srt)
    } else if stem.contains("pgstosrt") {
        Some(OcrToolKind::TentaculePgsToSrt)
    } else {
        None
    }
}

/// Menyusun argumen CLI untuk backend OCR `.sup` -> `.srt`
pub fn build_ocr_command_args(
    kind: OcrToolKind,
    sup_path: &Path,
    srt_out_path: &Path,
    tess_lang: &str,
) -> Vec<String> {
    let sup_s = sup_path.to_string_lossy().to_string();
    let srt_s = srt_out_path.to_string_lossy().to_string();
    match kind {
        OcrToolKind::MbolaricPgs2Srt => vec![
            "-p".to_string(),
            sup_s,
            "-s".to_string(),
            srt_s,
            "-l".to_string(),
            tess_lang.to_string(),
            "-f".to_string(),
        ],
        OcrToolKind::TentaculePgsToSrt => vec![
            "--input".to_string(),
            sup_s,
            "--output".to_string(),
            srt_s,
            "--tesseractlanguage".to_string(),
            tess_lang.to_string(),
        ],
    }
}

fn probe_ocr_executable(candidate: &Path) -> Option<OcrToolInfo> {
    let output = Command::new(candidate).arg("--help").output().ok()?;
    let mut combined = String::from_utf8_lossy(&output.stdout).to_string();
    combined.push('\n');
    combined.push_str(&String::from_utf8_lossy(&output.stderr));

    // Hindari menangkap executable yang gagal start atau memunculkan error GUI
    if !output.status.success() && combined.trim().is_empty() {
        return None;
    }

    detect_ocr_kind_from_help_and_name(candidate, &combined).map(|kind| OcrToolInfo {
        kind,
        executable: candidate.to_path_buf(),
    })
}

/// Mencari CLI OCR lokal (`pgs2srt-cli.exe` / `pgs2srt.exe` / `PgsToSrt.exe`) di folder kerja atau sistem
pub fn find_local_ocr_tool() -> Option<OcrToolInfo> {
    let bin_names: &[&str] = if cfg!(windows) {
        &["pgs2srt-cli.exe", "pgs2srt.exe", "PgsToSrt.exe"]
    } else {
        &["pgs2srt-cli", "pgs2srt", "PgsToSrt", "pgstosrt"]
    };

    let mut search_dirs: Vec<PathBuf> = Vec::new();
    let subdirs = ["", "pgs2srt", "PgsToSrt", "tools", "ocr"];

    if let Ok(current_exe) = std::env::current_exe() {
        if let Some(parent) = current_exe.parent() {
            for sub in subdirs {
                search_dirs.push(if sub.is_empty() {
                    parent.to_path_buf()
                } else {
                    parent.join(sub)
                });
            }
            if let Some(grandparent) = parent.parent() {
                if let Some(workspace_root) = grandparent.parent() {
                    for sub in subdirs {
                        search_dirs.push(if sub.is_empty() {
                            workspace_root.to_path_buf()
                        } else {
                            workspace_root.join(sub)
                        });
                    }
                }
            }
        }
    }

    if let Ok(cwd) = std::env::current_dir() {
        for sub in subdirs {
            search_dirs.push(if sub.is_empty() {
                cwd.clone()
            } else {
                cwd.join(sub)
            });
        }
    }

    if cfg!(windows) {
        if let Ok(local_app) = std::env::var("LOCALAPPDATA") {
            let base = PathBuf::from(local_app);
            search_dirs.push(base.join("Programs").join("pgs2srt"));
            search_dirs.push(base.join("pgs2srt"));
        }
        for pf in [
            r"C:\Program Files\pgs2srt",
            r"C:\Program Files (x86)\pgs2srt",
            r"C:\Program Files\PgsToSrt",
        ] {
            search_dirs.push(PathBuf::from(pf));
        }
    } else {
        if let Ok(home) = std::env::var("HOME") {
            let h = PathBuf::from(home);
            search_dirs.push(h.join(".local").join("bin"));
            search_dirs.push(h.join(".local").join("share").join("pgs2srt"));
        }
        for unix_dir in ["/usr/local/bin", "/usr/bin"] {
            search_dirs.push(PathBuf::from(unix_dir));
        }
    }

    for dir in &search_dirs {
        for bin in bin_names {
            let candidate = dir.join(bin);
            if candidate.is_file() {
                if let Some(info) = probe_ocr_executable(&candidate) {
                    return Some(info);
                }
            }
        }
    }

    // Terakhir cek di PATH sistem
    for bin in bin_names {
        let candidate = Path::new(bin);
        if let Some(info) = probe_ocr_executable(candidate) {
            return Some(info);
        }
    }

    None
}

fn resolve_abs_clean_path(p: &Path) -> PathBuf {
    let joined = if p.is_absolute() {
        p.to_path_buf()
    } else if let Ok(cwd) = std::env::current_dir() {
        cwd.join(p)
    } else {
        p.to_path_buf()
    };
    if let Some(s) = joined.to_str() {
        if let Some(stripped) = s.strip_prefix(r"\\?\") {
            return PathBuf::from(stripped);
        }
    }
    joined
}

/// Laporan hasil perbaikan aliran byte `.sup` (HDMV PGS) untuk mengatasi limitasi parser `pgs2srt`
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SupSanitizeReport {
    pub total_segments_in: usize,
    pub total_segments_out: usize,
    pub merged_fragmented_ods: usize,
    pub fixed_ods_lengths: usize,
    pub fixed_header_counts: usize,
    pub resynced_bytes: usize,
    pub truncated_tail_bytes: usize,
    pub added_end_segments: usize,
    pub dropped_oversized_or_broken_sets: usize,
}

impl SupSanitizeReport {
    pub fn has_changes(&self) -> bool {
        self.merged_fragmented_ods > 0
            || self.fixed_ods_lengths > 0
            || self.fixed_header_counts > 0
            || self.resynced_bytes > 0
            || self.truncated_tail_bytes > 0
            || self.added_end_segments > 0
            || self.dropped_oversized_or_broken_sets > 0
    }

    pub fn summary(&self) -> String {
        let mut parts = Vec::new();
        if self.merged_fragmented_ods > 0 {
            parts.push(format!("{} ODS terfragmentasi digabung", self.merged_fragmented_ods));
        }
        if self.fixed_ods_lengths > 0 {
            parts.push(format!("{} panjang ODS diperbaiki", self.fixed_ods_lengths));
        }
        if self.fixed_header_counts > 0 {
            parts.push(format!("{} WDS/PDS dirapikan", self.fixed_header_counts));
        }
        if self.dropped_oversized_or_broken_sets > 0 {
            parts.push(format!(
                "{} frame >64KB/rusak dilewati",
                self.dropped_oversized_or_broken_sets
            ));
        }
        if self.resynced_bytes > 0 || self.truncated_tail_bytes > 0 {
            parts.push(format!(
                "{} byte ekor/sampah dibersihkan",
                self.resynced_bytes + self.truncated_tail_bytes
            ));
        }
        if self.added_end_segments > 0 {
            parts.push(format!("{} segmen END dilengkapi", self.added_end_segments));
        }
        if parts.is_empty() {
            "Tidak ada perubahan struktural".to_string()
        } else {
            parts.join(", ")
        }
    }
}

#[derive(Clone)]
struct RawPgsSegment {
    pts: u32,
    dts: u32,
    seg_type: u8,
    payload: Vec<u8>,
}

fn encode_pgs_segment(out: &mut Vec<u8>, pts: u32, dts: u32, seg_type: u8, payload: &[u8]) {
    out.extend_from_slice(b"PG");
    out.extend_from_slice(&pts.to_be_bytes());
    out.extend_from_slice(&dts.to_be_bytes());
    out.push(seg_type);
    let len = payload.len().min(u16::MAX as usize) as u16;
    out.extend_from_slice(&len.to_be_bytes());
    out.extend_from_slice(&payload[..len as usize]);
}

fn is_valid_pgs_segment_type(t: u8) -> bool {
    matches!(t, 0x14 | 0x15 | 0x16 | 0x17 | 0x80)
}

/// Menormalisasi file biner `.sup` (HDMV PGS) agar kompatibel dengan parser `pgs2srt` / `pgs-parse`:
/// - Menggabungkan segmen ODS (`0x15`) yang terpecah (`0x80`/`0x00`/`0x40`) menjadi paket tunggal (`0xC0`)
/// - Memperbaiki field panjang 3-byte `object_data_len` ODS yang tidak cocok dengan panjang payload
/// - Merapikan `WDS`/`PDS` cacat, membuang ekor file yang terpotong, & melewati frame >64KB/rusak sebagai clear PCS
pub fn sanitize_sup_bytes_for_pgs2srt(raw: &[u8]) -> Result<(Vec<u8>, SupSanitizeReport), String> {
    let mut report = SupSanitizeReport::default();
    let mut parsed_segments: Vec<RawPgsSegment> = Vec::new();
    let mut pos = 0usize;

    while pos < raw.len() {
        if pos + 13 > raw.len() {
            report.truncated_tail_bytes += raw.len() - pos;
            break;
        }
        if raw[pos] != b'P' || raw[pos + 1] != b'G' || !is_valid_pgs_segment_type(raw[pos + 10]) {
            if let Some(rel) = (pos + 1..raw.len().saturating_sub(12))
                .find(|&i| raw[i] == b'P' && raw[i + 1] == b'G' && is_valid_pgs_segment_type(raw[i + 10]))
            {
                report.resynced_bytes += rel - pos;
                pos = rel;
            } else {
                report.truncated_tail_bytes += raw.len() - pos;
                break;
            }
        }

        let pts = u32::from_be_bytes([raw[pos + 2], raw[pos + 3], raw[pos + 4], raw[pos + 5]]);
        let dts = u32::from_be_bytes([raw[pos + 6], raw[pos + 7], raw[pos + 8], raw[pos + 9]]);
        let seg_type = raw[pos + 10];
        let seg_len = u16::from_be_bytes([raw[pos + 11], raw[pos + 12]]) as usize;

        if pos + 13 + seg_len > raw.len() {
            report.truncated_tail_bytes += raw.len() - pos;
            break;
        }

        parsed_segments.push(RawPgsSegment {
            pts,
            dts,
            seg_type,
            payload: raw[pos + 13..pos + 13 + seg_len].to_vec(),
        });
        pos += 13 + seg_len;
    }

    report.total_segments_in = parsed_segments.len();
    if parsed_segments.is_empty() {
        return Err("File .sup tidak mengandung segmen PGS ('PG') yang valid.".to_string());
    }

    // Kelompokkan menjadi DisplaySets (ditutup oleh 0x80 END atau dimulai lagi oleh 0x16 PCS)
    let mut display_sets: Vec<Vec<RawPgsSegment>> = Vec::new();
    let mut current_ds: Vec<RawPgsSegment> = Vec::new();
    for seg in parsed_segments {
        if seg.seg_type == 0x16 && !current_ds.is_empty() {
            display_sets.push(std::mem::take(&mut current_ds));
        }
        let is_end = seg.seg_type == 0x80;
        current_ds.push(seg);
        if is_end {
            display_sets.push(std::mem::take(&mut current_ds));
        }
    }
    if !current_ds.is_empty() {
        display_sets.push(current_ds);
    }

    let mut out = Vec::with_capacity(raw.len());
    let mut segments_out = 0usize;

    for ds in display_sets {
        let mut normalized_ds: Vec<RawPgsSegment> = Vec::new();
        let mut first_pcs_info: Option<(u32, u32, [u8; 10])> = None;
        let mut has_end = false;
        let mut ds_broken = false;

        // Kumpulkan fragmen ODS per object_id: (first_pts, first_dts, version, merged_data)
        let mut pending_ods: std::collections::HashMap<u16, (u32, u32, u8, Vec<u8>)> =
            std::collections::HashMap::new();
        let mut pending_order: Vec<u16> = Vec::new();

        for mut seg in ds {
            match seg.seg_type {
                0x16 => {
                    if seg.payload.len() < 11 {
                        ds_broken = true;
                    } else if first_pcs_info.is_none() {
                        let mut hdr = [0u8; 10];
                        hdr.copy_from_slice(&seg.payload[..10]);
                        first_pcs_info = Some((seg.pts, seg.dts, hdr));
                    }
                    normalized_ds.push(seg);
                }
                0x17 => {
                    if seg.payload.is_empty() {
                        ds_broken = true;
                    } else {
                        let declared_n = seg.payload[0] as usize;
                        let max_n = (seg.payload.len() - 1) / 9;
                        if 1 + declared_n * 9 != seg.payload.len() {
                            seg.payload[0] = max_n as u8;
                            seg.payload.truncate(1 + max_n * 9);
                            report.fixed_header_counts += 1;
                        }
                        normalized_ds.push(seg);
                    }
                }
                0x14 => {
                    if seg.payload.len() < 2 {
                        ds_broken = true;
                    } else {
                        let valid_len = 2 + ((seg.payload.len() - 2) / 5) * 5;
                        if valid_len != seg.payload.len() {
                            seg.payload.truncate(valid_len);
                            report.fixed_header_counts += 1;
                        }
                        normalized_ds.push(seg);
                    }
                }
                0x15 => {
                    if seg.payload.len() < 4 {
                        ds_broken = true;
                        continue;
                    }
                    let obj_id = u16::from_be_bytes([seg.payload[0], seg.payload[1]]);
                    let version = seg.payload[2];
                    let seq_flag = seg.payload[3];

                    if seq_flag == 0xC0 {
                        if seg.payload.len() < 11 {
                            ds_broken = true;
                            continue;
                        }
                        let declared = ((seg.payload[4] as usize) << 16)
                            | ((seg.payload[5] as usize) << 8)
                            | (seg.payload[6] as usize);
                        let actual = seg.payload.len() - 7;
                        if declared > actual {
                            let len_bytes = (actual as u32).to_be_bytes();
                            seg.payload[4] = len_bytes[1];
                            seg.payload[5] = len_bytes[2];
                            seg.payload[6] = len_bytes[3];
                            report.fixed_ods_lengths += 1;
                        }
                        normalized_ds.push(seg);
                    } else if (seq_flag & 0x80) != 0 {
                        if seg.payload.len() < 11 {
                            ds_broken = true;
                            continue;
                        }
                        if !pending_ods.contains_key(&obj_id) {
                            pending_order.push(obj_id);
                        }
                        pending_ods.insert(
                            obj_id,
                            (seg.pts, seg.dts, version, seg.payload[7..].to_vec()),
                        );
                    } else {
                        if let Some(entry) = pending_ods.get_mut(&obj_id) {
                            entry.3.extend_from_slice(&seg.payload[4..]);
                            if (seq_flag & 0x40) != 0 {
                                let (f_pts, f_dts, ver, merged) = pending_ods.remove(&obj_id).unwrap();
                                pending_order.retain(|&id| id != obj_id);
                                if 7 + merged.len() > u16::MAX as usize || merged.len() < 4 {
                                    ds_broken = true;
                                } else {
                                    let len_bytes = (merged.len() as u32).to_be_bytes();
                                    let mut payload = Vec::with_capacity(7 + merged.len());
                                    payload.extend_from_slice(&obj_id.to_be_bytes());
                                    payload.push(ver);
                                    payload.push(0xC0);
                                    payload.push(len_bytes[1]);
                                    payload.push(len_bytes[2]);
                                    payload.push(len_bytes[3]);
                                    payload.extend_from_slice(&merged);
                                    normalized_ds.push(RawPgsSegment {
                                        pts: f_pts,
                                        dts: f_dts,
                                        seg_type: 0x15,
                                        payload,
                                    });
                                    report.merged_fragmented_ods += 1;
                                }
                            }
                        } else {
                            ds_broken = true;
                        }
                    }
                }
                0x80 => {
                    has_end = true;
                }
                _ => {
                    normalized_ds.push(seg);
                }
            }
        }

        // Flush fragmen ODS yang tidak sempat ditutup flag 0x40 sebelum END
        for obj_id in pending_order {
            if let Some((f_pts, f_dts, ver, merged)) = pending_ods.remove(&obj_id) {
                if 7 + merged.len() > u16::MAX as usize || merged.len() < 4 {
                    ds_broken = true;
                } else {
                    let len_bytes = (merged.len() as u32).to_be_bytes();
                    let mut payload = Vec::with_capacity(7 + merged.len());
                    payload.extend_from_slice(&obj_id.to_be_bytes());
                    payload.push(ver);
                    payload.push(0xC0);
                    payload.push(len_bytes[1]);
                    payload.push(len_bytes[2]);
                    payload.push(len_bytes[3]);
                    payload.extend_from_slice(&merged);
                    normalized_ds.push(RawPgsSegment {
                        pts: f_pts,
                        dts: f_dts,
                        seg_type: 0x15,
                        payload,
                    });
                    report.merged_fragmented_ods += 1;
                }
            }
        }

        if ds_broken {
            report.dropped_oversized_or_broken_sets += 1;
            if let Some((pts, dts, mut hdr)) = first_pcs_info {
                // Pertahankan clear timestamp agar cue sebelumnya tetap hilang tepat waktu
                hdr[7] = 0x00;
                hdr[8] = 0x00;
                let mut clear_payload = hdr.to_vec();
                clear_payload.push(0x00);
                encode_pgs_segment(&mut out, pts, dts, 0x16, &clear_payload);
                encode_pgs_segment(&mut out, pts, dts, 0x80, &[]);
                segments_out += 2;
            }
            continue;
        }

        let end_ts = normalized_ds
            .last()
            .map(|s| (s.pts, s.dts))
            .or_else(|| first_pcs_info.map(|(p, d, _)| (p, d)))
            .unwrap_or((0, 0));

        for seg in normalized_ds {
            encode_pgs_segment(&mut out, seg.pts, seg.dts, seg.seg_type, &seg.payload);
            segments_out += 1;
        }
        encode_pgs_segment(&mut out, end_ts.0, end_ts.1, 0x80, &[]);
        segments_out += 1;
        if !has_end {
            report.added_end_segments += 1;
        }
    }

    report.total_segments_out = segments_out;
    Ok((out, report))
}

fn exec_ocr_once(
    tool: &OcrToolInfo,
    abs_exe: &Path,
    abs_sup: &Path,
    abs_srt: &Path,
    tess_lang: &str,
) -> Result<(), String> {
    let args = build_ocr_command_args(tool.kind, abs_sup, abs_srt, tess_lang);
    let mut cmd = Command::new(abs_exe);
    if let Some(exe_dir) = abs_exe.parent() {
        if !exe_dir.as_os_str().is_empty() && exe_dir.is_dir() {
            cmd.current_dir(exe_dir);
        }
    }
    cmd.args(&args);

    let output = cmd.output().map_err(|e| {
        format!(
            "Gagal menjalankan CLI OCR '{}' ({}): {}",
            tool.kind.display_name(),
            abs_exe.display(),
            e
        )
    })?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        let filtered_err: Vec<&str> = stderr
            .lines()
            .filter(|l| !l.contains("cannot open log file"))
            .collect();
        let detail = if !filtered_err.is_empty() {
            filtered_err.join(" | ").trim().to_string()
        } else if !stderr.trim().is_empty() {
            stderr.trim().to_string()
        } else {
            stdout.trim().to_string()
        };
        return Err(detail);
    }

    if !abs_srt.exists() {
        return Err(format!(
            "Proses OCR selesai namun file output .srt tidak terbuat di '{}'.",
            abs_srt.display()
        ));
    }

    Ok(())
}

fn is_sup_stream_parse_error(detail: &str) -> bool {
    let low = detail.to_lowercase();
    low.contains("parsing error")
        || low.contains("unexpectedeof")
        || low.contains("failed to fill whole buffer")
        || low.contains("end of file")
}

/// Menjalankan CLI OCR lokal offline untuk mengonversi `.sup` menjadi `.srt`
/// dengan pemulihan otomatis aliran PGS jika `pgs2srt` menemui ODS terfragmentasi/ekor cacat
pub fn run_local_ocr_sup_to_srt(
    tool: &OcrToolInfo,
    sup_path: &Path,
    srt_out_path: &Path,
    lang_code: &str,
) -> Result<(), String> {
    let abs_sup = resolve_abs_clean_path(sup_path);
    let abs_srt = resolve_abs_clean_path(srt_out_path);
    let abs_exe = resolve_abs_clean_path(&tool.executable);

    if !abs_sup.exists() {
        return Err(format!("File .sup tidak ditemukan: {}", abs_sup.display()));
    }
    if let Some(parent) = abs_srt.parent() {
        let _ = std::fs::create_dir_all(parent);
    }

    let tess_lang = map_lang_code_to_tesseract(lang_code);
    let first_res = exec_ocr_once(tool, &abs_exe, &abs_sup, &abs_srt, tess_lang);
    let first_err = match first_res {
        Ok(()) => return Ok(()),
        Err(e) => e,
    };

    let sup_file_label = sup_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("file.sup");

    if is_sup_stream_parse_error(&first_err) {
        if let Ok(raw_bytes) = std::fs::read(&abs_sup) {
            if let Ok((repaired_bytes, report)) = sanitize_sup_bytes_for_pgs2srt(&raw_bytes) {
                if report.has_changes() && !repaired_bytes.is_empty() {
                    ui::print_info(&format!(
                        "Struktur PGS tidak standar terdeteksi ({}) -> menerapkan normalisasi .sup ({}) & mengulang OCR...",
                        sup_file_label,
                        report.summary()
                    ));
                    if let Ok(guard) = TempDirGuard::create_unique("jinwoo_sup_fix") {
                        let repaired_sup = guard.path().join("repaired.sup");
                        if std::fs::write(&repaired_sup, &repaired_bytes).is_ok() {
                            match exec_ocr_once(tool, &abs_exe, &repaired_sup, &abs_srt, tess_lang)
                            {
                                Ok(()) => return Ok(()),
                                Err(retry_err) => {
                                    return Err(format!(
                                        "CLI OCR ({}) tetap gagal setelah perbaikan otomatis '{}': {}. (Tips: upload file .sup ke subtitleone.cc atau pilih trek dialog lain).",
                                        abs_exe.display(),
                                        sup_file_label,
                                        retry_err
                                    ));
                                }
                            }
                        }
                    }
                }
            }
        }

        return Err(format!(
            "CLI OCR ({}) gagal mem-parsing struktur biner PGS '{}': {}. (Tips: upload file .sup ke subtitleone.cc atau cek trek PGS lain).",
            abs_exe.display(),
            sup_file_label,
            first_err
        ));
    }

    let low_err = first_err.to_lowercase();
    if low_err.contains("no complete subtitle images") || low_err.contains("display sets") {
        return Err(format!(
            "Trek .sup '{}' tidak berisi gambar dialog lengkap yang terbaca (mungkin trek kosong/khusus efek). Detail: {}",
            sup_file_label, first_err
        ));
    }

    Err(format!(
        "CLI OCR ({}) gagal mengonversi '{}' (bahasa '{}'). Pastikan model/tessdata tersedia atau coba kode bahasa 'eng'. Detail: {}",
        abs_exe.display(),
        sup_file_label,
        tess_lang,
        first_err
    ))
}

/// Mendeteksi kode bahasa OCR awal dari tag nama file `.sup` (mis. `_[eng]`, `.jpn.sup`, `_id`)
pub fn infer_ocr_lang_from_filename(file_path: &Path) -> String {
    let low = file_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase();

    static RE_TAG: OnceLock<Regex> = OnceLock::new();
    let re = RE_TAG.get_or_init(|| {
        Regex::new(r"(?i)(?:[\[\._-])(eng|en|ind|id|jpn|ja|msa|ms|chi|zho|zh|kor|ko|fra|fr|deu|de|spa|es)(?:[\]\._-]|$)").unwrap()
    });

    if let Some(caps) = re.captures(&low) {
        if let Some(tok) = caps.get(1) {
            return match tok.as_str() {
                "eng" | "en" => "en".to_string(),
                "ind" | "id" => "id".to_string(),
                "jpn" | "ja" => "ja".to_string(),
                "msa" | "ms" => "ms".to_string(),
                "chi" | "zho" | "zh" => "zh".to_string(),
                "kor" | "ko" => "ko".to_string(),
                "fra" | "fr" => "fr".to_string(),
                "deu" | "de" => "de".to_string(),
                "spa" | "es" => "es".to_string(),
                other => other.to_string(),
            };
        }
    }

    "en".to_string()
}

/// Menebak file video MKV pasangan dari path subtitle hasil ekstrak/OCR (mis. `Anime_S01E10_track4_[eng].srt` -> `Anime_S01E10.mkv`)
pub fn infer_mkv_companion_from_subtitle_path(sub_path: &Path) -> Option<PathBuf> {
    let raw_stem = sub_path.file_stem()?.to_str()?;

    static RE_COPY_NUM: OnceLock<Regex> = OnceLock::new();
    static RE_TRACK_SUFFIX: OnceLock<Regex> = OnceLock::new();
    static RE_LANG_SUFFIX: OnceLock<Regex> = OnceLock::new();

    let re_copy = RE_COPY_NUM.get_or_init(|| Regex::new(r"(?i)\s*\(\d+\)$").unwrap());
    let re_track =
        RE_TRACK_SUFFIX.get_or_init(|| Regex::new(r"(?i)_track\d+(?:_\[[^\]]+\])?$").unwrap());
    let re_lang = RE_LANG_SUFFIX.get_or_init(|| {
        Regex::new(r"(?i)(?:[._](?:eng|en|ind|id|jpn|ja|msa|ms|chi|zh|kor|ko|und|forced|sdh|ocr)|_\[[^\]]+\])$")
            .unwrap()
    });

    let mut cleaned = raw_stem.trim().to_string();
    cleaned = re_copy.replace(&cleaned, "").trim().to_string();
    for _ in 0..3 {
        let next = re_lang.replace(&cleaned, "").trim().to_string();
        if next == cleaned {
            break;
        }
        cleaned = next;
    }
    cleaned = re_track.replace(&cleaned, "").trim().to_string();

    if cleaned.is_empty() {
        return None;
    }

    let mut candidate_dirs: Vec<PathBuf> = Vec::new();
    if let Some(parent) = sub_path.parent() {
        candidate_dirs.push(parent.to_path_buf());
        if let Some(grand) = parent.parent() {
            candidate_dirs.push(grand.to_path_buf());
        }
    }

    for dir in &candidate_dirs {
        let exact = dir.join(format!("{}.mkv", cleaned));
        if exact.is_file() {
            return Some(exact);
        }
        if let Ok(entries) = std::fs::read_dir(dir) {
            for ent in entries.flatten() {
                let p = ent.path();
                if p.extension()
                    .and_then(|e| e.to_str())
                    .map(|e| e.eq_ignore_ascii_case("mkv"))
                    .unwrap_or(false)
                {
                    if let Some(st) = p.file_stem().and_then(|s| s.to_str()) {
                        if st.eq_ignore_ascii_case(&cleaned) {
                            return Some(p);
                        }
                    }
                }
            }
        }
    }

    None
}

/// Memisahkan ID trek PGS dialog utama (mis. [Full] PGS) vs trek PGS non-dialog/forced (Signs/Songs)
pub fn split_pgs_main_and_other_ids(tracks: &[MkvTrack]) -> (Vec<u64>, Vec<u64>) {
    let mut main_ids = Vec::new();
    let mut all_pgs_ids = Vec::new();
    for t in tracks {
        if is_pgs_track(t) {
            all_pgs_ids.push(t.id);
            if !t.properties.forced_track && !is_non_dialogue_keyword(&t.properties.track_name) {
                main_ids.push(t.id);
            }
        }
    }
    (main_ids, all_pgs_ids)
}

/// Mencari file `.srt` / `.ass` terbaru hasil konversi (mis. dari `subtitleone.cc`) yang namanya cocok dengan `.sup` sumber
pub fn find_latest_matching_converted_sub(
    sup_path: &Path,
    extra_dirs: &[PathBuf],
) -> Option<PathBuf> {
    let sup_stem = sup_path.file_stem()?.to_str()?.trim().to_lowercase();
    if sup_stem.is_empty() {
        return None;
    }

    let mut search_dirs: Vec<PathBuf> = Vec::new();
    if let Some(parent) = sup_path.parent() {
        search_dirs.push(parent.to_path_buf());
    }
    for dir in extra_dirs {
        if !search_dirs.iter().any(|d| d == dir) {
            search_dirs.push(dir.clone());
        }
    }

    let mut best: Option<(std::time::SystemTime, PathBuf)> = None;
    for dir in &search_dirs {
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        for ent in entries.flatten() {
            let p = ent.path();
            if !p.is_file() {
                continue;
            }
            let ext_ok = p
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.eq_ignore_ascii_case("srt") || e.eq_ignore_ascii_case("ass"))
                .unwrap_or(false);
            if !ext_ok {
                continue;
            }
            let stem = p
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .trim()
                .to_lowercase();
            let matches_stem = stem == sup_stem
                || stem.starts_with(&format!("{} ", sup_stem))
                || stem.starts_with(&format!("{}.", sup_stem))
                || stem.starts_with(&format!("{}_", sup_stem));
            if !matches_stem {
                continue;
            }

            let mtime = std::fs::metadata(&p)
                .and_then(|m| m.modified())
                .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
            let is_newer = best.as_ref().map(|(bt, _)| mtime >= *bt).unwrap_or(true);
            if is_newer {
                best = Some((mtime, p));
            }
        }
    }

    best.map(|(_, p)| p)
}
