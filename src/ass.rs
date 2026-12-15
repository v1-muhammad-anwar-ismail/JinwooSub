use regex::Regex;
use crate::types::{AssDialogue, AssFile, SrtEntry};

/// Mengonversi waktu format ASS (H:MM:SS.cc) ke milidetik
pub fn ass_time_to_ms(time_str: &str) -> u64 {
    let parts: Vec<&str> = time_str.trim().split(':').collect();
    if parts.len() != 3 {
        return 0;
    }

    let hours: u64 = parts[0].parse().unwrap_or(0);
    let minutes: u64 = parts[1].parse().unwrap_or(0);

    let sec_parts: Vec<&str> = parts[2].split('.').collect();
    let seconds: u64 = sec_parts.first().and_then(|s| s.parse().ok()).unwrap_or(0);
    let centis: u64 = sec_parts.get(1).and_then(|s| s.parse().ok()).unwrap_or(0);

    (hours * 3600 + minutes * 60 + seconds) * 1000 + centis * 10
}

/// Mengonversi milidetik ke waktu format SRT (HH:MM:SS,mmm)
pub fn ms_to_srt_time(ms: u64) -> String {
    let hours = ms / 3_600_000;
    let rem = ms % 3_600_000;
    let minutes = rem / 60_000;
    let rem = rem % 60_000;
    let seconds = rem / 1000;
    let millis = rem % 1000;

    format!("{:02}:{:02}:{:02},{:03}", hours, minutes, seconds, millis)
}

/// Mengonversi waktu format SRT (HH:MM:SS,mmm) ke format ASS (H:MM:SS.cc)
#[allow(dead_code)]
pub fn srt_time_to_ass_time(srt_time: &str) -> String {
    let clean = srt_time.trim().replace(',', ".");
    let parts: Vec<&str> = clean.split(':').collect();
    if parts.len() != 3 {
        return "0:00:00.00".to_string();
    }

    let hours: u64 = parts[0].parse().unwrap_or(0);
    let minutes: u64 = parts[1].parse().unwrap_or(0);

    let sec_parts: Vec<&str> = parts[2].split('.').collect();
    let seconds: u64 = sec_parts.first().and_then(|s| s.parse().ok()).unwrap_or(0);
    let millis: u64 = sec_parts.get(1).and_then(|s| s.parse().ok()).unwrap_or(0);
    let centis = millis / 10;

    format!("{}:{:02}:{:02}.{:02}", hours, minutes, seconds, centis)
}

/// Memastikan bahwa teks subtitle maksimal 2 baris (jika ada 3 baris atau lebih,
/// digabungkan menjadi maksimal 2 baris yang seimbang)
pub fn enforce_max_two_lines(text: &str) -> String {
    let normalized = text.replace("\\N", "\n").replace("\\n", "\n");
    let lines: Vec<&str> = normalized
        .lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
        .collect();

    if lines.len() <= 2 {
        return lines.join("\n");
    }

    // Kasus 3 baris:
    // Contoh:
    // Line 1: Dia tidak sadarkan diri.
    // Line 2: Kita harus menghentikan
    // Line 3: pendarahannya sekarang!
    if lines.len() == 3 {
        let l0 = lines[0];
        let l1 = lines[1];
        let l2 = lines[2];

        // Jika baris 0 berakhiran tanda baca kalimat (. ! ? :)
        if l0.ends_with('.') || l0.ends_with('!') || l0.ends_with('?') || l0.ends_with(':') {
            return format!("{}\n{} {}", l0, l1, l2);
        }
        // Jika baris 1 berakhiran tanda baca kalimat
        if l1.ends_with('.') || l1.ends_with('!') || l1.ends_with('?') || l1.ends_with(':') {
            return format!("{} {}\n{}", l0, l1, l2);
        }

        // Jika tidak ada tanda baca kalimat, gabungkan pasangan yang lebih pendek
        let len01 = l0.len() + l1.len();
        let len12 = l1.len() + l2.len();
        if len01 <= len12 {
            return format!("{} {}\n{}", l0, l1, l2);
        } else {
            return format!("{}\n{} {}", l0, l1, l2);
        }
    }

    // Kasus 4 baris atau lebih:
    let full_text = lines.join(" ");
    let words: Vec<&str> = full_text.split_whitespace().collect();
    if words.len() <= 2 {
        return full_text;
    }

    let mid = words.len() / 2;
    let mut split_idx = mid;
    for offset in 0..=(words.len() / 4) {
        if mid >= offset {
            let idx = mid - offset;
            if words[idx].ends_with('.') || words[idx].ends_with('!') || words[idx].ends_with('?') || words[idx].ends_with(',') {
                split_idx = idx + 1;
                break;
            }
        }
        if mid + offset < words.len() {
            let idx = mid + offset;
            if words[idx].ends_with('.') || words[idx].ends_with('!') || words[idx].ends_with('?') || words[idx].ends_with(',') {
                split_idx = idx + 1;
                break;
            }
        }
    }

    let line1 = words[..split_idx].join(" ");
    let line2 = words[split_idx..].join(" ");
    format!("{}\n{}", line1, line2)
}

/// Mem-parsing file .ass ke dalam struktur AssFile
pub fn parse_ass(content: &str) -> AssFile {
    let clean_content = content.trim_start_matches('\u{feff}');
    let mut script_info = Vec::new();
    let mut aegisub_garbage = Vec::new();
    let mut v4_styles = Vec::new();
    let mut events_header = Vec::new();
    let mut dialogues = Vec::new();
    let mut extra_sections: Vec<(String, Vec<String>)> = Vec::new();

    let mut current_section = String::new();
    let mut current_extra_lines = Vec::new();

    let tag_regex = Regex::new(r"^(\{[^}]*\})+").unwrap();
    let all_tags_regex = Regex::new(r"\{[^}]*\}").unwrap();

    for line in clean_content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            if !current_section.is_empty()
                && current_section != "[Script Info]"
                && current_section != "[Aegisub Project Garbage]"
                && current_section != "[V4+ Styles]"
                && current_section != "[V4 Styles]"
                && current_section != "[Events]"
            {
                extra_sections.push((current_section.clone(), current_extra_lines.clone()));
                current_extra_lines.clear();
            }
            current_section = trimmed.to_string();
            continue;
        }

        match current_section.as_str() {
            "[Script Info]" => {
                script_info.push(line.to_string());
            }
            "[Aegisub Project Garbage]" => {
                if !trimmed.is_empty() {
                    aegisub_garbage.push(line.to_string());
                }
            }
            "[V4+ Styles]" | "[V4 Styles]" => {
                v4_styles.push(line.to_string());
            }
            "[Events]" => {
                if trimmed.starts_with("Dialogue:") {
                    if is_brand_dialogue(line) {
                        // Jangan masukkan dialog brand JinwooStream ke antrian dialog translate
                        continue;
                    }
                    if let Some(dlg) = parse_dialogue_line(line, &tag_regex, &all_tags_regex) {
                        dialogues.push(dlg);
                    } else {
                        events_header.push(line.to_string());
                    }
                } else {
                    events_header.push(line.to_string());
                }
            }
            _ => {
                if !current_section.is_empty() {
                    current_extra_lines.push(line.to_string());
                }
            }
        }
    }

    if !current_section.is_empty()
        && current_section != "[Script Info]"
        && current_section != "[Aegisub Project Garbage]"
        && current_section != "[V4+ Styles]"
        && current_section != "[V4 Styles]"
        && current_section != "[Events]"
    {
        extra_sections.push((current_section, current_extra_lines));
    }

    AssFile {
        script_info,
        aegisub_garbage,
        v4_styles,
        events_header,
        dialogues,
        extra_sections,
    }
}

/// Mem-parsing satu baris "Dialogue: Layer,Start,End,Style,Name,MarginL,MarginR,MarginV,Effect,Text"
fn parse_dialogue_line(
    line: &str,
    leading_tag_regex: &Regex,
    all_tags_regex: &Regex,
) -> Option<AssDialogue> {
    let colon_idx = line.find(':')?;
    let remainder = &line[colon_idx + 1..].trim_start();

    // Dalam ASS Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text
    // Terdapat 9 koma yang memisahkan 10 bagian.
    let mut parts = Vec::new();
    let mut last_idx = 0;
    for (i, c) in remainder.char_indices() {
        if c == ',' && parts.len() < 9 {
            parts.push(&remainder[last_idx..i]);
            last_idx = i + 1;
        }
    }
    if parts.len() < 9 {
        return None;
    }
    let text = &remainder[last_idx..];

    let layer: u32 = parts[0].trim().parse().unwrap_or(0);
    let start = parts[1].trim().to_string();
    let end = parts[2].trim().to_string();
    let style = parts[3].trim().to_string();
    let name = parts[4].trim().to_string();
    let margin_l = parts[5].trim().to_string();
    let margin_r = parts[6].trim().to_string();
    let margin_v = parts[7].trim().to_string();
    let effect = parts[8].trim().to_string();

    // Ekstrak tag awalan (jika ada) dan teks bersih
    let tag_prefix = if let Some(m) = leading_tag_regex.find(text) {
        m.as_str().to_string()
    } else {
        String::new()
    };

    let text_without_prefix = &text[tag_prefix.len()..];
    let clean_text = if is_ass_vector_drawing_text(text) {
        String::new()
    } else {
        all_tags_regex
            .replace_all(text_without_prefix, "")
            .replace("\\N", "\n")
            .replace("\\n", "\n")
            .replace("\\h", " ")
            .trim()
            .to_string()
    };

    Some(AssDialogue {
        layer,
        start,
        end,
        style,
        name,
        margin_l,
        margin_r,
        margin_v,
        effect,
        raw_text: text.to_string(),
        tag_prefix,
        clean_text,
    })
}

/// Item ekspor siap terjemah yang selalu 1 baris per nomor (memakai `\N` untuk pemisah baris internal)
/// serta memetakan 1 baris terjemahan ke 1 atau beberapa indeks dialog ASS (mis. layer glow + teks utama)
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClaudeExportItem {
    pub index: usize,
    pub single_line_text: String,
    pub target_indices: Vec<usize>,
}

/// Memeriksa apakah raw teks ASS mengaktifkan mode gambar vektor (`\p1`, `\p2`, ...)
pub fn is_ass_vector_drawing_text(raw_text: &str) -> bool {
    let tag_blocks = Regex::new(r"\{[^}]*\}").unwrap();
    let p_tag = Regex::new(r"(?i)\\p([1-9]\d*)(?:$|[^a-zA-Z0-9_])").unwrap();
    for m in tag_blocks.find_iter(raw_text) {
        if p_tag.is_match(m.as_str()) {
            return true;
        }
    }
    false
}

/// Memeriksa apakah style ASS merupakan lirik Romaji / Kanji non-terjemahan (OP Romaji, ED Romaji, Kanji, Furigana)
pub fn is_romaji_or_kanji_karaoke_style(style: &str) -> bool {
    let re = Regex::new(r"(?i)(?:^|[^a-z])(?:romaji|kanji|furigana|kashi)(?:$|[^a-z])").unwrap();
    re.is_match(style.trim())
}

/// Menormalkan teks multi-baris menjadi satu baris dengan `\N` dan spasi rapi agar file .md untuk AI selalu bersih
pub fn format_single_line_for_claude_export(text: &str) -> String {
    text.replace("\\N", "\n")
        .replace("\\n", "\n")
        .lines()
        .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join("\\N")
}

/// Membangun daftar item terjemahan bersih dari dialog ASS:
/// 1. Melewati gambar vektor ASS (`\p1`, dll.) & baris kosong
/// 2. Melewati style lirik Romaji/Kanji (`OP Romaji`, `ED Romaji`)
/// 3. Menggabungkan klon efek layer ASS (mis. blur/glow Layer 0 + teks Layer 2) dengan waktu tumpang-tindih
/// 4. Memastikan setiap nomor tetap 1 baris di Markdown menggunakan `\N`
pub fn build_claude_export_plan_for_ass(dialogues: &[AssDialogue]) -> Vec<ClaudeExportItem> {
    struct EntryState {
        prompt_idx: usize,
        style: String,
        norm_text: String,
        end_ms: u64,
    }

    let mut plan: Vec<ClaudeExportItem> = Vec::new();
    let mut active_by_key: Vec<EntryState> = Vec::new();

    for (raw_idx, dlg) in dialogues.iter().enumerate() {
        if is_ass_vector_drawing_text(&dlg.raw_text)
            || is_romaji_or_kanji_karaoke_style(&dlg.style)
            || dlg.clean_text.trim().is_empty()
        {
            continue;
        }

        let single_line = format_single_line_for_claude_export(&dlg.clean_text);
        if single_line.is_empty() || single_line == "." {
            continue;
        }

        let start_ms = ass_time_to_ms(&dlg.start);
        let end_ms = ass_time_to_ms(&dlg.end);

        // Cek apakah ini klon layer/animasi berurutan dengan teks identik pada style yang sama dan waktu berhimpit/berdempetan
        if let Some(prev) = active_by_key.iter_mut().rev().find(|st| {
            st.norm_text == single_line
                && st.style.eq_ignore_ascii_case(&dlg.style)
                && start_ms <= st.end_ms.saturating_add(50)
        }) {
            prev.end_ms = prev.end_ms.max(end_ms);
            plan[prev.prompt_idx].target_indices.push(raw_idx);
            continue;
        }

        let prompt_idx = plan.len();
        plan.push(ClaudeExportItem {
            index: prompt_idx + 1,
            single_line_text: single_line.clone(),
            target_indices: vec![raw_idx],
        });
        active_by_key.push(EntryState {
            prompt_idx,
            style: dlg.style.clone(),
            norm_text: single_line,
            end_ms,
        });
    }

    plan
}

/// Membangun daftar item terjemahan bersih dari entri SRT dengan format single-line `\N`
pub fn build_claude_export_plan_for_srt(entries: &[SrtEntry]) -> Vec<ClaudeExportItem> {
    entries
        .iter()
        .enumerate()
        .map(|(i, e)| {
            let line = format_single_line_for_claude_export(&e.text);
            ClaudeExportItem {
                index: i + 1,
                single_line_text: if line.is_empty() {
                    e.text.trim().to_string()
                } else {
                    line
                },
                target_indices: vec![i],
            }
        })
        .collect()
}

/// Memetakan hasil terjemahan bernomor 1..plan.len() kembali ke vektor penuh 0..dialogues_len
pub fn expand_claude_translations_by_plan(
    total_len: usize,
    plan: &[ClaudeExportItem],
    prompt_translations: &[String],
) -> Vec<String> {
    let mut expanded = vec![String::new(); total_len];
    for (p_idx, item) in plan.iter().enumerate() {
        if let Some(text) = prompt_translations.get(p_idx) {
            for &raw_idx in &item.target_indices {
                if raw_idx < total_len {
                    expanded[raw_idx] = text.clone();
                }
            }
        }
    }
    expanded
}

/// Mendeteksi indeks bernomor tertinggi di teks hasil terjemahan AI (untuk kompatibilitas format ekspor lama vs bersih baru)
pub fn detect_highest_numbered_index(raw: &str) -> usize {
    let re = Regex::new(r"^\s*(?:\*\*)?(\d+)(?:\*\*)?(?::(?:\s|$)|[\.\)]\s)").unwrap();
    let mut max_idx = 0usize;
    for line in raw.lines() {
        let trimmed = line.trim();
        if let Some(caps) = re.captures(trimmed) {
            if let Ok(n) = caps[1].parse::<usize>() {
                max_idx = max_idx.max(n);
            }
        }
    }
    max_idx
}

/// Menentukan apakah pembacaan paste terminal multi-baris harus berhenti.
/// Mengizinkan baris kosong berturut-turut di dalam burst `Ctrl+V` (`gap_ms < 150`),
/// tetapi tetap berhenti pada `:done`/`:selesai` atau Enter 2x manual setelah jeda (`>= 150 ms`).
pub fn should_stop_paste_on_line(
    trimmed: &str,
    empty_streak: &mut usize,
    manual_exit_armed: &mut bool,
    has_content: bool,
    gap_ms: u128,
) -> bool {
    if trimmed == ":done" || trimmed == ":selesai" {
        return true;
    }
    if trimmed.is_empty() {
        if *empty_streak == 0 && has_content && gap_ms >= 150 {
            *manual_exit_armed = true;
        }
        *empty_streak += 1;
        (*manual_exit_armed && *empty_streak >= 2) || (has_content && *empty_streak >= 5)
    } else {
        *empty_streak = 0;
        *manual_exit_armed = false;
        false
    }
}

/// Mengonversi daftar dialog ASS menjadi struktur SrtEntry untuk diterjemahkan
pub fn ass_dialogues_to_srt_entries(dialogues: &[AssDialogue]) -> Vec<SrtEntry> {
    let mut srt_entries = Vec::new();
    for (i, dlg) in dialogues.iter().enumerate() {
        let start_ms = ass_time_to_ms(&dlg.start);
        let end_ms = ass_time_to_ms(&dlg.end);

        let start_srt = ms_to_srt_time(start_ms);
        let end_srt = ms_to_srt_time(end_ms);

        let text = if dlg.clean_text.is_empty() {
            // Jika kosong (misal pure tanda visual tanpa teks), beri placeholder atau titik
            ".".to_string()
        } else {
            dlg.clean_text.clone()
        };

        srt_entries.push(SrtEntry {
            index: i + 1,
            start: start_srt,
            end: end_srt,
            text,
        });
    }
    srt_entries
}

/// Membersihkan watermark seperti Kuramanime dan mengganti domain menjadi v1.jinwoostream.lol
pub fn sanitize_watermarks(text: &str) -> String {
    let url_regex = Regex::new(r"(?i)https?://(?:www\.)?kuramanime\.[a-z0-9.]+").unwrap();
    let domain_regex = Regex::new(r"(?i)\bkuramanime\.(?:net|org|com|me|pro|fun|tv|site|xyz|id|co|io|biz|info|top|cc)\b").unwrap();
    let name_regex = Regex::new(r"(?i)kuramanime").unwrap();

    let step1 = url_regex.replace_all(text, "https://v1.jinwoostream.lol");
    let step2 = domain_regex.replace_all(&step1, "v1.jinwoostream.lol");
    let step3 = name_regex.replace_all(&step2, "JinwooStream");
    step3.to_string()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JinwooBrandMode {
    Indonesian,
    International,
    StyleOnly,
}

#[derive(Debug, Clone)]
pub struct JinwooAssOptions {
    pub title: String,
    pub brand_mode: JinwooBrandMode,
}

impl JinwooAssOptions {
    pub fn indonesian() -> Self {
        Self::indonesian_with_label("Bahasa Indonesia")
    }

    pub fn indonesian_with_label(label: &str) -> Self {
        let clean = label.trim();
        let title = if clean.is_empty() {
            "JinwooStream".to_string()
        } else {
            format!("{} - JinwooStream", clean)
        };
        Self {
            title,
            brand_mode: JinwooBrandMode::Indonesian,
        }
    }

    pub fn international(label: &str) -> Self {
        let clean = label.trim();
        let title = if clean.is_empty() {
            "JinwooStream".to_string()
        } else {
            format!("{} - JinwooStream", clean)
        };
        Self {
            title,
            brand_mode: JinwooBrandMode::International,
        }
    }

    pub fn style_only(label: &str) -> Self {
        let clean = label.trim();
        let title = if clean.is_empty() {
            "JinwooStream".to_string()
        } else {
            format!("{} - JinwooStream", clean)
        };
        Self {
            title,
            brand_mode: JinwooBrandMode::StyleOnly,
        }
    }
}

fn resolve_credits_timer(dialogues: &[AssDialogue]) -> (String, String) {
    let last_default_dlg = dialogues
        .iter()
        .rev()
        .find(|d| d.style.eq_ignore_ascii_case("Default") || d.style.eq_ignore_ascii_case("main"));

    if let Some(def_dlg) = last_default_dlg {
        (def_dlg.start.clone(), def_dlg.end.clone())
    } else if let Some(last_any) = dialogues.last() {
        (last_any.start.clone(), last_any.end.clone())
    } else {
        ("0:23:10.00".to_string(), "0:23:15.00".to_string())
    }
}

fn format_ending_credit_line(start: &str, end: &str, mode: JinwooBrandMode) -> Option<String> {
    match mode {
        JinwooBrandMode::Indonesian => Some(format!(
            "Dialogue: 0,{},{},Credits,Credits,0,0,0,,Terjemahan Bahasa Indonesia\\NJINWOOSTREAM",
            start, end
        )),
        JinwooBrandMode::International => Some(format!(
            "Dialogue: 0,{},{},Credits,Credits,0,0,0,,JINWOOSTREAM",
            start, end
        )),
        JinwooBrandMode::StyleOnly => None,
    }
}

/// Memproses file .ass yang sudah jadi (misalnya dari fansub Kuramanime atau rilis Nyaa) untuk standar JinwooStream:
/// 1. Mengganti watermark Kuramanime menjadi JinwooStream & domain menjadi v1.jinwoostream.lol
/// 2. Mengubah Title menjadi "Bahasa Indonesia - JinwooStream"
/// 3. Menjaga seluruh gaya, efek, karaoke, dan typesetting asli 100% utuh
/// 4. Menambahkan "Style: Credits" di [V4+ Styles] jika belum ada
/// 5. Menambahkan 2 baris dialog brand JinwooStream di atas [Events]
/// 6. Menambahkan dialog kredit penutup dinamis di bawah [Events]
pub fn process_existing_ass_for_jinwoostream(raw_ass: &str) -> Result<String, String> {
    process_existing_ass_with_options(raw_ass, &JinwooAssOptions::indonesian())
}

/// Sama seperti `process_existing_ass_for_jinwoostream`, dengan opsi kustom Title dan mode branding
/// (Indonesian / International / StyleOnly untuk Forced track)
pub fn process_existing_ass_with_options(
    raw_ass: &str,
    options: &JinwooAssOptions,
) -> Result<String, String> {
    let ass = parse_ass(raw_ass);
    let mut out = String::new();

    // 1. [Script Info]
    out.push_str("[Script Info]\n");
    let target_title = format!("Title: {}", sanitize_watermarks(&options.title));
    let mut title_found = false;
    let mut scripttype_found = false;
    let mut playresx_found = false;
    let mut playresy_found = false;

    for line in &ass.script_info {
        let trimmed = line.trim();
        let lower = trimmed.to_lowercase();
        if lower.starts_with("title:") {
            out.push_str(&target_title);
            out.push('\n');
            title_found = true;
        } else if !trimmed.is_empty() {
            if lower.starts_with("scripttype:") {
                scripttype_found = true;
            } else if lower.starts_with("playresx:") {
                playresx_found = true;
            } else if lower.starts_with("playresy:") {
                playresy_found = true;
            }
            out.push_str(&sanitize_watermarks(line));
            out.push('\n');
        }
    }
    if !title_found {
        out.push_str(&target_title);
        out.push('\n');
    }
    if !scripttype_found {
        out.push_str("ScriptType: v4.00+\n");
    }
    if !playresx_found {
        out.push_str("PlayResX: 1920\n");
    }
    if !playresy_found {
        out.push_str("PlayResY: 1080\n");
    }
    out.push('\n');

    // 2. [Aegisub Project Garbage]
    if !ass.aegisub_garbage.is_empty() {
        out.push_str("[Aegisub Project Garbage]\n");
        for line in &ass.aegisub_garbage {
            out.push_str(line);
            out.push('\n');
        }
        out.push('\n');
    }

    // 3. [V4+ Styles]
    out.push_str("[V4+ Styles]\n");
    let credits_style = "Style: Credits,Arial,18,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,-1,0,0,0,100,100,0,0,1,2,1,8,30,30,18,0";
    let mut format_line_added = false;
    let mut has_credits_style = false;

    for line in &ass.v4_styles {
        let trimmed = line.trim();
        if trimmed.starts_with("Format:") {
            out.push_str(line);
            out.push('\n');
            format_line_added = true;
        } else if trimmed.starts_with("Style:") {
            if trimmed.starts_with("Style: Credits,") {
                has_credits_style = true;
            }
            out.push_str(line);
            out.push('\n');
        } else if !trimmed.is_empty() {
            out.push_str(line);
            out.push('\n');
        }
    }

    if !format_line_added {
        out.push_str("Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\n");
    }

    if options.brand_mode != JinwooBrandMode::StyleOnly && !has_credits_style {
        out.push_str(credits_style);
        out.push('\n');
    }
    out.push('\n');

    // 4. Extra Sections (jika ada)
    for (sec_name, sec_lines) in &ass.extra_sections {
        out.push_str(sec_name);
        out.push('\n');
        for line in sec_lines {
            out.push_str(&sanitize_watermarks(line));
            out.push('\n');
        }
        out.push('\n');
    }

    // 5. [Events]
    out.push_str("[Events]\n");
    let mut event_format_added = false;
    for line in &ass.events_header {
        let trimmed = line.trim();
        if trimmed.starts_with("Format:") {
            out.push_str(line);
            out.push('\n');
            event_format_added = true;
        } else if !trimmed.is_empty() {
            out.push_str(&sanitize_watermarks(line));
            out.push('\n');
        }
    }
    if !event_format_added {
        out.push_str("Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n");
    }

    // Injeksi 2 baris dialog brand JinwooStream di bagian atas [Events]
    let playres_y = get_playres_y(&ass.script_info);
    if let Some((brand1, brand2)) = generate_brand_dialogues_for_mode(playres_y, options.brand_mode) {
        out.push_str(&brand1);
        out.push('\n');
        out.push_str(&brand2);
        out.push('\n');
    }

    // Output dialogues asli dengan watermark disanitasi & mempertahankan seluruh tag/karaoke/gaya
    for dlg in &ass.dialogues {
        let sanitized_text = sanitize_watermarks(&dlg.raw_text);
        let sanitized_name = sanitize_watermarks(&dlg.name);
        let line = format!(
            "Dialogue: {},{},{},{},{},{},{},{},{},{}",
            dlg.layer,
            dlg.start,
            dlg.end,
            dlg.style,
            sanitized_name,
            dlg.margin_l,
            dlg.margin_r,
            dlg.margin_v,
            dlg.effect,
            sanitized_text
        );
        out.push_str(&line);
        out.push('\n');
    }

    // Injeksi baris Credits dinamis di baris paling bawah
    if options.brand_mode != JinwooBrandMode::StyleOnly {
        let (credit_start, credit_end) = resolve_credits_timer(&ass.dialogues);
        if let Some(credit_line) = format_ending_credit_line(&credit_start, &credit_end, options.brand_mode) {
            out.push_str(&credit_line);
            out.push('\n');
        }
    }

    Ok(out)
}

/// Memeriksa apakah suatu baris adalah dialog branding JinwooStream
pub fn is_brand_dialogue(line: &str) -> bool {
    line.contains("v1.jinwoostream.lol")
        || line.contains("JinwooStream: Streaming")
        || line.contains("JinwooStream: Watch")
        || line.contains("Terjemahan Bahasa Indonesia\\NJINWOOSTREAM")
        || (line.contains(",Credits,Credits,") && line.contains("JINWOOSTREAM"))
}

/// Mendapatkan nilai PlayResY dari [Script Info] untuk penyesuaian skala font
pub fn get_playres_y(script_info: &[String]) -> u32 {
    for line in script_info {
        let trimmed = line.trim();
        let lower = trimmed.to_lowercase();
        if lower.starts_with("playresy:") {
            if let Some(val_str) = trimmed.split(':').nth(1) {
                if let Ok(val) = val_str.trim().parse::<u32>() {
                    if val > 0 {
                        return val;
                    }
                }
            }
        }
    }
    1080
}

/// Membuat dua baris dialog brand JinwooStream sesuai mode (Indonesian / International / StyleOnly)
pub fn generate_brand_dialogues_for_mode(
    playres_y: u32,
    mode: JinwooBrandMode,
) -> Option<(String, String)> {
    let font_size = ((playres_y as f64) * (15.0 / 360.0)).round() as u32;
    let fs = font_size.max(12);

    match mode {
        JinwooBrandMode::Indonesian => Some((
            format!(
                "Dialogue: 0,0:00:04.00,0:00:08.50,Default,,0,0,0,,{{\\an8\\fnSans\\fs{}\\c&HFFFF00&\\fad(500,500)}}Dipersembahkan oleh v1.jinwoostream.lol",
                fs
            ),
            format!(
                "Dialogue: 0,0:00:09.00,0:00:14.00,Default,,0,0,0,,{{\\an8\\fnSans\\fs{}\\c&HFFFF00&\\fad(500,500)}}JinwooStream: Streaming & Download Anime Kualitas Premium. Nikmati Pengalaman Premium Secara Gratis.",
                fs
            ),
        )),
        JinwooBrandMode::International => Some((
            format!(
                "Dialogue: 0,0:00:04.00,0:00:08.50,Default,,0,0,0,,{{\\an8\\fnSans\\fs{}\\c&HFFFF00&\\fad(500,500)}}Presented by v1.jinwoostream.lol",
                fs
            ),
            format!(
                "Dialogue: 0,0:00:09.00,0:00:14.00,Default,,0,0,0,,{{\\an8\\fnSans\\fs{}\\c&HFFFF00&\\fad(500,500)}}JinwooStream: Watch & Download Anime in Premium Quality. Enjoy a Premium Experience for Free.",
                fs
            ),
        )),
        JinwooBrandMode::StyleOnly => None,
    }
}

/// Membuat dua baris dialog brand JinwooStream (Bahasa Indonesia) di bagian atas [Events]
/// dengan ukuran font yang otomatis menyesuaikan resolusi video (PlayResY)
pub fn generate_brand_dialogues(playres_y: u32) -> (String, String) {
    generate_brand_dialogues_for_mode(playres_y, JinwooBrandMode::Indonesian).unwrap()
}

/// Memeriksa apakah teks terjemahan kosong atau sekadar penanda bahwa Claude melewati baris (misal `[LIRIK LAGU ED - tidak diterjemahkan]`)
fn is_untranslated_placeholder(text: &str) -> bool {
    let t = text.trim();
    if t.is_empty() || t == "." {
        return true;
    }
    if t.starts_with('[') && t.ends_with(']') {
        let lower = t.to_lowercase();
        return lower.contains("tidak diterjemahkan")
            || lower.contains("not translated")
            || lower.contains("untranslated")
            || lower.contains("dilewati")
            || lower.contains("skipped")
            || lower.contains("biarkan asli")
            || lower.contains("tetap asli");
    }
    false
}

/// Memeriksa apakah baris merupakan elemen Sign/Typesetting/Eyecatch/Karaoke visual atau gambar vektor ASS (\p1)
fn is_visual_sign_or_vector_dialogue(dlg: &AssDialogue) -> bool {
    let style = dlg.style.trim().to_lowercase();
    is_ass_vector_drawing_text(&dlg.raw_text)
        || style.contains("sign")
        || style.contains("you can't see me")
        || style.contains("typeset")
        || style.contains("eyecatch")
        || style.contains("title")
        || style.contains("card")
        || style.contains("insert")
        || style.contains("kara")
        || style.contains("lyric")
        || style == "op"
        || style.starts_with("op ")
        || style.starts_with("op_")
        || style.starts_with("op-")
        || style == "ed"
        || style.starts_with("ed ")
        || style.starts_with("ed_")
        || style.starts_with("ed-")
}

/// Menghasilkan string file .ass yang telah direkonstruksi:
/// 1. Title diubah menjadi "Bahasa Indonesia - JinwooStream"
/// 2. Menambahkan "Style: Credits,Arial,18,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,-1,0,0,0,100,100,0,0,1,2,1,8,30,30,18,0" di baris terbawah styles
/// 3. Memasukkan teks terjemahan ke dialog
/// 4. Menganalisis timer baris Default terakhir dan menyisipkan baris Credits di baris paling akhir
pub fn reconstruct_ass(
    mut ass: AssFile,
    translated_texts: &[String],
) -> Result<String, String> {
    let mut out = String::new();

    // 1. Rekonstruksi [Script Info]
    out.push_str("[Script Info]\n");
    let target_title = "Title: Bahasa Indonesia - JinwooStream";
    let mut title_found = false;
    let mut scripttype_found = false;
    let mut playresx_found = false;
    let mut playresy_found = false;

    for line in &ass.script_info {
        let trimmed = line.trim();
        let lower = trimmed.to_lowercase();
        if lower.starts_with("title:") {
            out.push_str(target_title);
            out.push('\n');
            title_found = true;
        } else if !trimmed.is_empty() {
            if lower.starts_with("scripttype:") {
                scripttype_found = true;
            } else if lower.starts_with("playresx:") {
                playresx_found = true;
            } else if lower.starts_with("playresy:") {
                playresy_found = true;
            }
            out.push_str(line);
            out.push('\n');
        }
    }
    if !title_found {
        out.push_str(target_title);
        out.push('\n');
    }
    if !scripttype_found {
        out.push_str("ScriptType: v4.00+\n");
    }
    if !playresx_found {
        out.push_str("PlayResX: 640\n");
    }
    if !playresy_found {
        out.push_str("PlayResY: 360\n");
    }
    out.push('\n');

    // 1.5. Rekonstruksi [Aegisub Project Garbage] jika ada di file asli
    if !ass.aegisub_garbage.is_empty() {
        out.push_str("[Aegisub Project Garbage]\n");
        for line in &ass.aegisub_garbage {
            out.push_str(line);
            out.push('\n');
        }
        out.push('\n');
    }

    // 2. Rekonstruksi [V4+ Styles]
    out.push_str("[V4+ Styles]\n");
    let credits_style = "Style: Credits,Arial,18,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,-1,0,0,0,100,100,0,0,1,2,1,8,30,30,18,0";
    let mut format_line_added = false;

    for line in &ass.v4_styles {
        let trimmed = line.trim();
        if trimmed.starts_with("Format:") {
            out.push_str(line);
            out.push('\n');
            format_line_added = true;
        } else if trimmed.starts_with("Style:") {
            // Hindari duplikasi jika style Credits sudah pernah ada
            if !trimmed.starts_with("Style: Credits,") {
                out.push_str(line);
                out.push('\n');
            }
        } else if !trimmed.is_empty() {
            out.push_str(line);
            out.push('\n');
        }
    }

    if !format_line_added {
        out.push_str("Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\n");
    }

    // Tambahkan Style Credits di baris paling bawah Styles!
    out.push_str(credits_style);
    out.push_str("\n\n");

    // 3. Rekonstruksi Bagian Tambahan (jika ada, seperti [Graphics] atau [Aegisub Project Garbage])
    for (sec_name, sec_lines) in &ass.extra_sections {
        out.push_str(sec_name);
        out.push('\n');
        for line in sec_lines {
            out.push_str(line);
            out.push('\n');
        }
        out.push('\n');
    }

    // 4. Rekonstruksi [Events]
    out.push_str("[Events]\n");
    let mut event_format_added = false;
    for line in &ass.events_header {
        let trimmed = line.trim();
        if trimmed.starts_with("Format:") {
            out.push_str(line);
            out.push('\n');
            event_format_added = true;
        } else if !trimmed.is_empty() {
            out.push_str(line);
            out.push('\n');
        }
    }
    if !event_format_added {
        out.push_str("Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n");
    }

    // Injeksi 2 baris dialog brand JinwooStream di bagian atas [Events] setelah Header & Comments
    let playres_y = get_playres_y(&ass.script_info);
    let (brand1, brand2) = generate_brand_dialogues(playres_y);
    out.push_str(&brand1);
    out.push('\n');
    out.push_str(&brand2);
    out.push('\n');

    // Update teks dialog dengan hasil terjemahan & batasi maksimal 2 baris (untuk dialog percakapan)
    for (i, dlg) in ass.dialogues.iter_mut().enumerate() {
        if !is_ass_vector_drawing_text(&dlg.raw_text) {
            if let Some(trans_text) = translated_texts.get(i) {
                let clean_trans = trans_text.trim();
                if !is_untranslated_placeholder(clean_trans) {
                    let ass_text_format = if is_visual_sign_or_vector_dialogue(dlg) {
                        clean_trans
                            .replace("\\N", "\n")
                            .replace("\\n", "\n")
                            .lines()
                            .map(|l| l.trim())
                            .filter(|l| !l.is_empty())
                            .collect::<Vec<_>>()
                            .join("\\N")
                    } else {
                        enforce_max_two_lines(clean_trans).replace('\n', "\\N")
                    };
                    dlg.raw_text = format!("{}{}", dlg.tag_prefix, ass_text_format);
                }
            }
        }
        let line = format!(
            "Dialogue: {},{},{},{},{},{},{},{},{},{}",
            dlg.layer,
            dlg.start,
            dlg.end,
            dlg.style,
            dlg.name,
            dlg.margin_l,
            dlg.margin_r,
            dlg.margin_v,
            dlg.effect,
            dlg.raw_text
        );
        out.push_str(&line);
        out.push('\n');
    }

    // 5. Injeksi Baris Credits Dinamis di Baris Paling Bawah!
    let (credit_start, credit_end) = resolve_credits_timer(&ass.dialogues);
    if let Some(credit_line) =
        format_ending_credit_line(&credit_start, &credit_end, JinwooBrandMode::Indonesian)
    {
        out.push_str(&credit_line);
        out.push('\n');
    }

    Ok(out)
}

/// Mengonversi hasil terjemahan SRT ke format .ass standar JinwooStream
/// jika file asal sebelumnya berformat .srt (temp style kosong).
pub fn srt_to_jinwoostream_ass(
    entries: &[SrtEntry],
    translated_texts: &[String],
) -> Result<String, String> {
    srt_to_jinwoostream_ass_with_options(entries, translated_texts, &JinwooAssOptions::indonesian())
}

/// Sama seperti `srt_to_jinwoostream_ass`, dengan opsi kustom Title dan mode branding
/// (Indonesian / International / StyleOnly untuk Forced track)
pub fn srt_to_jinwoostream_ass_with_options(
    entries: &[SrtEntry],
    translated_texts: &[String],
    options: &JinwooAssOptions,
) -> Result<String, String> {
    let mut out = String::new();

    // 1. [Script Info]
    out.push_str("[Script Info]\n");
    out.push_str(&format!("Title: {}\n", sanitize_watermarks(&options.title)));
    out.push_str("ScriptType: v4.00+\n");
    out.push_str("WrapStyle: 0\n");
    out.push_str("ScaledBorderAndShadow: yes\n");
    out.push_str("PlayResX: 640\n");
    out.push_str("PlayResY: 360\n");
    out.push_str("YCbCr Matrix: TV.601\n");
    out.push_str("LayoutResX: 640\n");
    out.push_str("LayoutResY: 360\n\n");

    // 2. [V4+ Styles]
    out.push_str("[V4+ Styles]\n");
    out.push_str("Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\n");
    out.push_str("Style: Default,Gandhi Sans,24,&H00FFFFFF,&H000000FF,&H00000000,&HA0000000,-1,0,0,0,100,100,0,0,1,1.2,0.5,2,10,10,20,1\n");
    out.push_str("Style: italics,Gandhi Sans,24,&H00FFFFFF,&H000000FF,&H00000000,&HA0000000,-1,-1,0,0,100,100,0,0,1,1.2,0.5,2,10,10,20,0\n");
    out.push_str("Style: top,Gandhi Sans,24,&H00FFFFFF,&H000000FF,&H00000000,&HA0000000,-1,0,0,0,100,100,0,0,1,1.2,0.5,8,10,10,20,0\n");
    out.push_str("Style: italicstop,Gandhi Sans,24,&H00FFFFFF,&H000000FF,&H00000000,&HA0000000,-1,-1,0,0,100,100,0,0,1,1.2,0.5,8,10,10,20,0\n");
    out.push_str("Style: flashback,Gandhi Sans,24,&H00FFFFFF,&H000000FF,&H00400000,&HA0400000,-1,0,0,0,100,100,0,0,1,1.2,0.5,2,10,10,20,1\n");
    out.push_str("Style: sign_generic,Arial,20,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,2,0,8,10,10,18,1\n");
    out.push_str("Style: screen_text,Verdana,20,&H00F0E8E4,&H000000FF,&H006F635C,&H00000000,-1,0,0,0,100,100,0,0,1,1,0,8,10,10,10,1\n");
    if options.brand_mode != JinwooBrandMode::StyleOnly {
        out.push_str("Style: Credits,Arial,18,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,-1,0,0,0,100,100,0,0,1,2,1,8,30,30,18,0\n");
    }
    out.push('\n');

    // 3. [Events]
    out.push_str("[Events]\n");
    out.push_str("Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n");

    // Injeksi 2 baris dialog brand JinwooStream di bagian atas [Events]
    let playres_y = 360;
    if let Some((brand1, brand2)) = generate_brand_dialogues_for_mode(playres_y, options.brand_mode) {
        out.push_str(&brand1);
        out.push('\n');
        out.push_str(&brand2);
        out.push('\n');
    }

    let mut last_default_start = String::new();
    let mut last_default_end = String::new();
    let re_font_tag = Regex::new(r"(?i)</?font[^>]*>").unwrap();
    let re_full_italic_span = Regex::new(r"(?is)<i>.*?</i>").unwrap();

    for (i, dlg_or_entry) in entries.iter().enumerate() {
        let entry = dlg_or_entry;
        let start_ass = srt_time_to_ass_time(&entry.start);
        let end_ass = srt_time_to_ass_time(&entry.end);

        let trans_text = translated_texts
            .get(i)
            .map(|s| s.as_str())
            .filter(|s| !is_untranslated_placeholder(s))
            .unwrap_or(&entry.text);
        let max2_text = enforce_max_two_lines(trans_text);
        let mut clean_text = re_font_tag
            .replace_all(max2_text.trim(), "")
            .replace('\n', "\\N")
            .replace("<b>", "{\\b1}")
            .replace("</b>", "{\\b0}")
            .replace("<B>", "{\\b1}")
            .replace("</B>", "{\\b0}")
            .replace("<u>", "{\\u1}")
            .replace("</u>", "{\\u0}")
            .replace("<U>", "{\\u1}")
            .replace("</U>", "{\\u0}");

        let clean_has_italic = clean_text.contains("<i>")
            || clean_text.contains("<I>")
            || clean_text.contains("</i>")
            || clean_text.contains("</I>");
        let entry_has_italic = entry.text.contains("<i>") || entry.text.contains("<I>");
        let is_full_italic = if clean_has_italic {
            let without_spans = re_full_italic_span.replace_all(&clean_text, "");
            let rem = without_spans
                .replace("{\\an8}", "")
                .replace("\\N", "")
                .replace("<i>", "")
                .replace("</i>", "")
                .replace("<I>", "")
                .replace("</I>", "");
            rem.trim().is_empty()
        } else {
            entry_has_italic
        };

        let has_top = entry.text.contains("{\\an8}") || clean_text.contains("{\\an8}");

        let style = match (is_full_italic, has_top) {
            (true, true) => "italicstop",
            (true, false) => "italics",
            (false, true) => "top",
            (false, false) => "Default",
        };

        if clean_has_italic {
            if is_full_italic {
                clean_text = clean_text
                    .replace("<i>", "")
                    .replace("</i>", "")
                    .replace("<I>", "")
                    .replace("</I>", "");
            } else {
                clean_text = clean_text
                    .replace("<i>", "{\\i1}")
                    .replace("<I>", "{\\i1}")
                    .replace("</i>", "{\\i0}")
                    .replace("</I>", "{\\i0}");
            }
        }
        clean_text = sanitize_watermarks(&clean_text);

        if style == "Default" {
            last_default_start = start_ass.clone();
            last_default_end = end_ass.clone();
        }

        out.push_str(&format!(
            "Dialogue: 0,{},{},{},,0,0,0,,{}\n",
            start_ass, end_ass, style, clean_text
        ));
    }

    if options.brand_mode != JinwooBrandMode::StyleOnly {
        if last_default_start.is_empty() {
            if let Some(last) = entries.last() {
                last_default_start = srt_time_to_ass_time(&last.start);
                last_default_end = srt_time_to_ass_time(&last.end);
            } else {
                last_default_start = "0:23:10.00".to_string();
                last_default_end = "0:23:15.00".to_string();
            }
        }

        if let Some(credit_line) =
            format_ending_credit_line(&last_default_start, &last_default_end, options.brand_mode)
        {
            out.push_str(&credit_line);
            out.push('\n');
        }
    }

    Ok(out)
}

/// Mem-parsing konten terjemahan dari Claude AI dari berbagai format:
/// 1. File .ass utuh
/// 2. File .srt utuh
/// 3. Format teks bernomor (1: ... / 1. ...) dengan dukungan penuh multi-baris
/// 4. Format baris per baris polos
#[allow(dead_code)]
pub fn parse_claude_content(raw: &str, expected_count: usize) -> Vec<String> {
    let clean = raw.trim_start_matches('\u{feff}').trim();

    // 1. Deteksi file .ass
    if clean.contains("[Events]") && clean.contains("Dialogue:") {
        let parsed = parse_ass(clean);
        return parsed.dialogues.into_iter().map(|d| d.clean_text).collect();
    }

    // 2. Deteksi file .srt
    if clean.contains("-->") {
        let entries = crate::srt::parse_srt(clean);
        return entries.into_iter().map(|e| e.text).collect();
    }

    let re_cite_tag = Regex::new(r"(?i)\s*\[cite:\s*[\d,\s-]+\]").unwrap();
    let clean_no_cites = re_cite_tag.replace_all(clean, "");

    // 3. Deteksi format bernomor (1: ... / 1. ... / 1) ...) dengan penggabungan baris lanjutan
    // Membutuhkan spasi atau akhir baris setelah ':', '.', atau ')' agar tidak salah menangkap jam ("08:30") / "2-A"
    let mut mapped: std::collections::HashMap<usize, Vec<String>> = std::collections::HashMap::new();
    let re_numbered =
        Regex::new(r"^\s*(?:\*\*)?(\d+)(?:\*\*)?(?::(?:\s+(.*)|$)|[\.\)]\s+(.*))$").unwrap();
    let mut raw_lines = Vec::new();
    let mut current_idx: Option<usize> = None;
    let mut highest_seen_idx: usize = 0;

    for line in clean_no_cites.lines() {
        let trimmed = line.trim();
        // Blok markdown, pembatas, atau heading mengakhiri entri bernomor yang sedang aktif
        if trimmed.starts_with("```")
            || trimmed == "---"
            || trimmed == "==="
            || trimmed.starts_with("## ")
            || trimmed.starts_with("# ")
        {
            current_idx = None;
            continue;
        }
        if trimmed.is_empty() {
            continue;
        }

        if let Some(caps) = re_numbered.captures(trimmed) {
            if let Ok(idx) = caps[1].parse::<usize>() {
                let in_range = idx >= 1 && (expected_count == 0 || idx <= expected_count);
                let is_forward_or_new = idx > highest_seen_idx || !mapped.contains_key(&idx);
                if in_range && is_forward_or_new {
                    highest_seen_idx = highest_seen_idx.max(idx);
                    current_idx = Some(idx);
                    let rest = caps
                        .get(2)
                        .or_else(|| caps.get(3))
                        .map(|m| m.as_str().trim())
                        .unwrap_or("");
                    let entry = mapped.entry(idx).or_default();
                    if !rest.is_empty() {
                        entry.push(rest.to_string());
                    }
                    continue;
                }
            }
        }

        if let Some(idx) = current_idx {
            // Hentikan akumulasi jika sudah melewati baris akhir dan muncul catatan penutup Claude tanpa pemisah
            if expected_count > 0
                && highest_seen_idx >= expected_count
                && (trimmed.starts_with("**Catatan")
                    || trimmed.starts_with("*Catatan")
                    || trimmed.starts_with("Catatan:")
                    || trimmed.starts_with("Semoga "))
            {
                current_idx = None;
                continue;
            }
            mapped.entry(idx).or_default().push(trimmed.to_string());
        } else {
            raw_lines.push(trimmed.to_string());
        }
    }

    if !mapped.is_empty() {
        let mut results = Vec::with_capacity(expected_count);
        for i in 1..=expected_count {
            if let Some(lines_vec) = mapped.get(&i) {
                results.push(lines_vec.join("\n"));
            } else {
                // Jika Claude sengaja melewatkan nomor tertentu (mis. lirik lagu), biarkan kosong
                // agar reconstruct_ass menjaga teks aslinya.
                results.push(String::new());
            }
        }
        return results;
    }

    // 4. Fallback: baris per baris polos
    raw_lines
}

