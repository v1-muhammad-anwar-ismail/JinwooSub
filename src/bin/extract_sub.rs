use colored::Colorize;
use std::fs;
use std::io::{self, BufRead};
use std::path::{Path, PathBuf};

use jinwoosub::ass::{self, parse_claude_content};
use jinwoosub::file_dialog;
use jinwoosub::glossary;
use jinwoosub::mkv::{self, OcrToolInfo};
use jinwoosub::srt;
use jinwoosub::types::{AssFile, MkvTrack, SrtEntry, SubtitleFormat};
use jinwoosub::ui::{self, ask_select, ask_text, init_ctrl_c_handler};

fn print_extract_banner() {
    println!(
        "{}",
        "============================================================"
            .cyan()
            .bold()
    );
    println!(
        "{}",
        "       JINWOO EXTRACT SUB - SEMI-AUTO CLAUDE WORKFLOW       "
            .yellow()
            .bold()
    );
    println!(
        "{}",
        "  Ekstraksi, Offline OCR (.sup->.srt) & Rekonstruksi MKV    ".white()
    );
    println!(
        "{}",
        "  Input: .mkv (Teks / PGS), .srt, .ass, .sup, / Folder Batch ".dimmed()
    );
    println!(
        "{}",
        "============================================================"
            .cyan()
            .bold()
    );
    println!();
}

enum ExtractInput {
    File(PathBuf),
    Dir(PathBuf),
}

/// Membaca input path (.mkv / .srt / .ass / .sup / folder) dari argumen atau prompt pengguna
fn get_extract_input(initial_arg: Option<String>) -> Result<Option<ExtractInput>, String> {
    let input = if let Some(arg) = initial_arg {
        arg
    } else {
        let prompt =
            "Masukkan path file (.mkv / .srt / .ass / .sup) atau folder batch (drag & drop, 'b' browse, 'q' keluar): ";
        let answer = ask_text(prompt, None);

        let trimmed = answer.trim();
        if trimmed.is_empty()
            || trimmed.eq_ignore_ascii_case("q")
            || trimmed.eq_ignore_ascii_case("exit")
            || trimmed.eq_ignore_ascii_case("keluar")
        {
            return Ok(None);
        }

        if trimmed.eq_ignore_ascii_case("b") || trimmed.eq_ignore_ascii_case("browse") {
            println!("[*] Membuka dialog File Manager untuk memilih file input...");
            if let Some(picked) = file_dialog::pick_open_extract_input_dialog(None) {
                println!(
                    "{} File dipilih: {}",
                    "[+]".green().bold(),
                    picked.display().to_string().cyan().bold()
                );
                return Ok(Some(ExtractInput::File(picked)));
            } else {
                ui::print_warning("Pemilihan file melalui dialog dibatalkan.");
                return Err("Pemilihan file dibatalkan. Silakan coba lagi.".to_string());
            }
        }

        trimmed.to_string()
    };

    let cleaned = input.trim().trim_matches('"').trim_matches('\'').trim();
    if cleaned.is_empty() {
        return Err("Path tidak boleh kosong!".to_string());
    }

    let path = PathBuf::from(cleaned);
    if !path.exists() {
        return Err(format!("Path tidak ditemukan: {}", path.display()));
    }

    if path.is_dir() {
        return Ok(Some(ExtractInput::Dir(path)));
    }

    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();

    if !matches!(ext.as_str(), "mkv" | "srt" | "ass" | "sup") {
        return Err(
            "Input harus berupa file .mkv, .srt, .ass, .sup, atau folder berisi batch video/.sup!"
                .to_string(),
        );
    }

    Ok(Some(ExtractInput::File(path)))
}

fn print_local_ocr_install_guide(cwd: &Path) {
    println!();
    println!(
        "{}",
        "------------------------------------------------------------".cyan()
    );
    println!(
        "{}",
        "     PANDUAN PASANG CLI OCR LOKAL OFFLINE (.sup -> .srt)    "
            .yellow()
            .bold()
    );
    println!(
        "{}",
        "------------------------------------------------------------".cyan()
    );
    println!("1. Download rilis portable CLI OCR offline (tanpa CAPTCHA/internet):");
    println!(
        "   - {}",
        "https://github.com/mbolaric/pgs2srt/releases".cyan().bold()
    );
    println!(
        "   (atau alternatif: {})",
        "https://github.com/Tentacule/PgsToSrt/releases".dimmed()
    );
    let bin_label = if cfg!(windows) {
        "pgs2srt.exe / pgs2srt-cli.exe"
    } else {
        "pgs2srt-cli / pgs2srt (jalankan `chmod +x`)"
    };
    println!(
        "2. Ekstrak dan taruh {} (beserta model OCR jika terpisah) ke folder:",
        bin_label.green().bold()
    );
    println!(
        "   -> {} (atau subfolder {})",
        cwd.display().to_string().cyan(),
        cwd.join("pgs2srt").display().to_string().cyan()
    );
    println!("3. Jalankan ulang JinwooExtractSub — opsi Auto-OCR Offline akan aktif otomatis!");
    println!();
    println!("{}", "Jalur Hybrid Tanpa Instal (via subtitleone.cc):".yellow().bold());
    println!(" - Ekstrak .sup lewat menu JinwooExtractSub (bisa batch 1 folder),");
    println!(" - Drag & drop maks. 10 file .sup ke https://subtitleone.cc/conversion/sup-to-srt/,");
    println!(" - Lalu drag & drop file .srt hasilnya kembali ke JinwooExtractSub ini.");
    println!(
        "{}",
        "------------------------------------------------------------".cyan()
    );
    println!();
}

fn confirm_ocr_language(suggested_code: &str, mkvmerge_bin: &Path) -> String {
    let display = mkv::get_language_display_name(Some(mkvmerge_bin), suggested_code);
    let tess = mkv::map_lang_code_to_tesseract(suggested_code);
    let opt1 = format!(
        "1. Gunakan bahasa terdeteksi: {} [{}] (OCR: {}) (Direkomendasikan)",
        display, suggested_code, tess
    );
    let opt2 = if suggested_code == "en" {
        "2. Bahasa Indonesia [id] (OCR: ind)".to_string()
    } else {
        "2. English [en] (OCR: eng)".to_string()
    };
    let opt3 = "3. Japanese [ja] (OCR: jpn)".to_string();
    let opt4 = "4. Masukkan kode bahasa lain manual (mis. fra, deu, spa, chi-hans, auto)"
        .to_string();

    let choice = ask_select("Pilih bahasa teks di dalam subtitle .sup:", vec![opt1, opt2, opt3, opt4]);
    if choice.starts_with('1') {
        suggested_code.to_string()
    } else if choice.starts_with('2') {
        if suggested_code == "en" {
            "id".to_string()
        } else {
            "en".to_string()
        }
    } else if choice.starts_with('3') {
        "ja".to_string()
    } else {
        let manual = ask_text(
            "Masukkan kode bahasa OCR (mis. en, id, ja, fr, de, chi-hans, auto): ",
            Some(suggested_code),
        );
        let trimmed = manual.trim().to_lowercase();
        if trimmed.is_empty() {
            suggested_code.to_string()
        } else {
            trimmed
        }
    }
}

fn run_ocr_to_clean_srt(
    tool: &OcrToolInfo,
    sup_path: &Path,
    srt_out_path: &Path,
    lang_code: &str,
) -> Result<Vec<SrtEntry>, String> {
    let tess = mkv::map_lang_code_to_tesseract(lang_code);
    ui::print_step(&format!(
        "Menjalankan {} pada '{}' (bahasa OCR: '{}')...",
        tool.kind.display_name(),
        sup_path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("subtitle.sup"),
        tess
    ));
    mkv::run_local_ocr_sup_to_srt(tool, sup_path, srt_out_path, lang_code)?;

    let raw = srt::read_subtitle_file_lossy(srt_out_path)?;
    let mut entries = srt::parse_srt(&raw);
    let removed = srt::clean_ocr_srt_entries(&mut entries);
    if entries.is_empty() {
        return Err(
            "Hasil OCR tidak mengandung baris dialog SRT yang valid (kosong atau hanya tanda kosong)."
                .to_string(),
        );
    }
    let clean_srt = srt::entries_to_srt(&entries);
    fs::write(srt_out_path, &clean_srt)
        .map_err(|e| format!("Gagal menulis file .srt hasil pembersihan OCR: {}", e))?;

    if removed > 0 {
        ui::print_info(&format!(
            "Pembersihan OCR: {} frame kosong dihapus, tersisa {} baris dialog rapi.",
            removed,
            entries.len()
        ));
    } else {
        ui::print_success(&format!(
            "OCR selesai: {} baris dialog berhasil diekstrak ke .srt.",
            entries.len()
        ));
    }

    Ok(entries)
}

fn load_srt_or_ass_from_file(
    sub_path: &Path,
    temp_styles_file: &Path,
) -> Result<(Vec<SrtEntry>, Option<AssFile>), String> {
    let content = srt::read_subtitle_file_lossy(sub_path)?;
    let ext = sub_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();

    if ext == "ass" {
        if !content.contains("[Events]") {
            return Err("File .ass tidak valid (seksi [Events] tidak ditemukan).".to_string());
        }
        ui::print_step(
            "Format .ass terdeteksi: Menyimpan Styles, Script Info & Aegisub Garbage ke wadah temp...",
        );
        let ass_file = ass::parse_ass(&content);
        let mut temp_data = String::new();
        temp_data.push_str("[Script Info]\n");
        for line in &ass_file.script_info {
            temp_data.push_str(line);
            temp_data.push('\n');
        }
        if !ass_file.aegisub_garbage.is_empty() {
            temp_data.push_str("\n[Aegisub Project Garbage]\n");
            for line in &ass_file.aegisub_garbage {
                temp_data.push_str(line);
                temp_data.push('\n');
            }
        }
        temp_data.push_str("\n[V4+ Styles]\n");
        for line in &ass_file.v4_styles {
            temp_data.push_str(line);
            temp_data.push('\n');
        }
        let _ = fs::write(temp_styles_file, temp_data);
        ui::print_success(&format!(
            "Styles & Script Info berhasil disimpan di: {}",
            temp_styles_file.display()
        ));

        let srt_entries = ass::ass_dialogues_to_srt_entries(&ass_file.dialogues);
        if srt_entries.is_empty() {
            return Err("Tidak ditemukan baris dialog di dalam file .ass!".to_string());
        }
        ui::print_info(&format!("Ditemukan {} baris dialog.", srt_entries.len()));
        Ok((srt_entries, Some(ass_file)))
    } else {
        ui::print_info("Format .srt (SubRip) terdeteksi.");
        let _ = fs::write(temp_styles_file, "");
        let mut srt_entries = srt::parse_srt(&content);
        let removed = srt::clean_ocr_srt_entries(&mut srt_entries);
        if srt_entries.is_empty() {
            return Err("File .srt kosong atau tidak memiliki entri timecode yang valid!".to_string());
        }
        if removed > 0 {
            ui::print_info(&format!(
                "Ditemukan {} baris subtitle SubRip (.srt) ({} entri kosong dirapikan).",
                srt_entries.len(),
                removed
            ));
        } else {
            ui::print_info(&format!(
                "Ditemukan {} baris subtitle SubRip (.srt).",
                srt_entries.len()
            ));
        }
        Ok((srt_entries, None))
    }
}

fn select_or_update_glossary(
    base_name: &str,
    glossaries_dir: &Path,
) -> (String, bool, Option<String>) {
    const OPT_ADD_TITLE: &str = "[+ Tambah Judul Anime Baru]";
    const OPT_DEL_TITLE: &str = "[- Hapus Judul / Glosarium Tersimpan]";
    const OPT_SKIP_GLOS: &str = "[> Lanjut Tanpa Glosarium]";

    loop {
        let glossary_db = glossary::load_glossary_db(glossaries_dir);
        println!();
        let mut menu_items = Vec::new();
        for entry in &glossary_db.entries {
            menu_items.push(format!("[Glosarium] {}", entry.title));
        }
        menu_items.push(OPT_ADD_TITLE.to_string());
        if !glossary_db.entries.is_empty() {
            menu_items.push(OPT_DEL_TITLE.to_string());
        }
        menu_items.push(OPT_SKIP_GLOS.to_string());

        let selected_option = ask_select(
            "Pilih atau Tentukan Judul Anime untuk Subtitle Ini:",
            menu_items,
        );

        if selected_option == OPT_DEL_TITLE {
            println!();
            let mut del_options: Vec<String> = glossary_db
                .entries
                .iter()
                .map(|e| e.title.clone())
                .collect();
            del_options.push("[Batal]".to_string());

            let to_delete = ask_select(
                "Pilih judul anime yang ingin dihapus glosariumnya:",
                del_options,
            );
            if to_delete == "[Batal]" {
                continue;
            }
            if let Err(e) = glossary::delete_anime_glossary(glossaries_dir, &to_delete) {
                ui::print_error(&format!("Gagal menghapus glosarium: {}", e));
                continue;
            }
            ui::print_success(&format!(
                "Glosarium untuk judul '{}' berhasil dihapus dari sistem!",
                to_delete
            ));
            let (include, glos_text) = prompt_optional_new_glossary(glossaries_dir, &to_delete);
            return (to_delete, include, glos_text);
        } else if selected_option == OPT_ADD_TITLE {
            println!();
            let entered_title = ask_text("Masukkan Judul Anime: ", None);
            let clean_title = entered_title.trim();
            if clean_title.is_empty() {
                ui::print_warning("Judul tidak boleh kosong.");
                continue;
            }
            let (include, glos_text) = prompt_optional_new_glossary(glossaries_dir, clean_title);
            return (clean_title.to_string(), include, glos_text);
        } else if selected_option == OPT_SKIP_GLOS {
            ui::print_info("Melanjutkan proses tanpa menyertakan glosarium.");
            return (base_name.to_string(), false, None);
        } else if selected_option.starts_with("[Glosarium]") {
            let chosen_title = selected_option
                .trim_start_matches("[Glosarium] ")
                .trim()
                .to_string();

            ui::print_info(&format!(
                "Judul Anime: '{}' (Glosarium Tersedia)",
                chosen_title
            ));

            let needed_options = vec![
                "1. [Ya] Sertakan Glosarium ke File Claude (Episode 1 / Sesi Chat Baru)",
                "2. [Tidak] Tanpa Glosarium (Episode Lanjutan di Chat yang Sama - Hemat Token!)",
                "3. [Update] Ganti/Perbarui File Glosarium Judul Ini",
                "4. [Hapus] Hapus Glosarium Judul Ini & Masukkan File Baru (Opsional)",
                "5. [Kembali] Pilih Opsi Lain",
            ];

            let needed_choice = ask_select(
                "Apakah glosarium diperlukan untuk file translasi Claude ini?",
                needed_options,
            );

            if needed_choice.starts_with('1') {
                let content = glossary::get_anime_glossary_content(
                    glossaries_dir,
                    &glossary_db,
                    &chosen_title,
                );
                ui::print_success("-> Glosarium akan disertakan ke dalam file Claude AI.");
                return (chosen_title, true, content);
            } else if needed_choice.starts_with('2') {
                ui::print_info("-> Mode Hemat Token: Glosarium TIDAK disertakan (Claude memanfaatkan riwayat chat sebelumnya).");
                return (chosen_title, false, None);
            } else if needed_choice.starts_with('3') {
                println!();
                let file_prompt = format!(
                    "Masukkan file glosarium baru untuk '{}' (.pdf, .txt, .md, .csv) atau [Enter] jika batal: ",
                    chosen_title
                );
                let new_file = ask_text(&file_prompt, None);
                let clean_path = new_file.trim().trim_matches('"').trim_matches('\'').trim();
                if clean_path.is_empty() {
                    continue;
                }
                let p = Path::new(clean_path);
                if p.exists() {
                    match glossary::extract_text_from_file(p) {
                        Ok(text) => {
                            if let Err(e) =
                                glossary::save_anime_glossary(glossaries_dir, &chosen_title, &text)
                            {
                                ui::print_error(&format!("Gagal menyimpan pembaruan: {}", e));
                            } else {
                                ui::print_success(&format!(
                                    "Glosarium untuk '{}' berhasil diperbarui!",
                                    chosen_title
                                ));
                                return (chosen_title, true, Some(text));
                            }
                        }
                        Err(e) => ui::print_error(&format!("Gagal membaca file: {}", e)),
                    }
                } else {
                    ui::print_error("File tidak ditemukan.");
                }
            } else if needed_choice.starts_with('4') {
                if let Err(e) = glossary::delete_anime_glossary(glossaries_dir, &chosen_title) {
                    ui::print_error(&format!("Gagal menghapus: {}", e));
                } else {
                    ui::print_success(&format!(
                        "Glosarium untuk '{}' berhasil dihapus dari sistem!",
                        chosen_title
                    ));
                }
                let (include, glos_text) =
                    prompt_optional_new_glossary(glossaries_dir, &chosen_title);
                return (chosen_title, include, glos_text);
            } else {
                continue;
            }
        } else {
            ui::print_info("Melanjutkan proses tanpa menyertakan glosarium.");
            return (base_name.to_string(), false, None);
        }
    }
}

fn prompt_optional_new_glossary(glossaries_dir: &Path, anime_title: &str) -> (bool, Option<String>) {
    println!();
    let glos_prompt = format!(
        "Masukkan file glosarium untuk '{}' (.pdf, .txt, .md, .csv) atau tekan [Enter] jika tidak ada (opsional): ",
        anime_title
    );
    let glos_input = ask_text(&glos_prompt, None);
    let clean_p = glos_input.trim().trim_matches('"').trim_matches('\'').trim();
    if clean_p.is_empty() {
        ui::print_info(&format!("Melanjutkan tanpa glosarium untuk '{}'.", anime_title));
        return (false, None);
    }

    let p = Path::new(clean_p);
    if !p.exists() {
        ui::print_warning("File glosarium tidak ditemukan. Melanjutkan tanpa glosarium.");
        return (false, None);
    }

    match glossary::extract_text_from_file(p) {
        Ok(text) => {
            if let Err(e) = glossary::save_anime_glossary(glossaries_dir, anime_title, &text) {
                ui::print_warning(&format!("Gagal menyimpan glosarium ke database: {}", e));
            } else {
                ui::print_success(&format!(
                    "Glosarium untuk judul '{}' berhasil disimpan!",
                    anime_title
                ));
            }
            (true, Some(text))
        }
        Err(e) => {
            ui::print_warning(&format!(
                "Gagal membaca file: {}. Melanjutkan tanpa glosarium.",
                e
            ));
            (false, None)
        }
    }
}

fn prompt_claude_translation_input() -> String {
    let input_methods = vec![
        "1. Masukkan path file hasil terjemahan dari Claude (.md, .txt, .ass, atau .srt)",
        "2. Paste / COPAS teks terjemahan langsung di terminal ini",
    ];

    let selected_method = ask_select(
        "Bagaimana Anda ingin memasukkan hasil terjemahan dari Claude AI?",
        input_methods,
    );

    if selected_method.starts_with('1') {
        loop {
            let file_prompt =
                "Masukkan path file hasil terjemahan Claude (.md/.txt/.ass/.srt) (drag & drop file ke sini): ";
            let file_ans = ask_text(file_prompt, None);
            let clean_p = file_ans.trim().trim_matches('"').trim_matches('\'').trim();
            let p = Path::new(clean_p);
            if p.exists() {
                match fs::read_to_string(p) {
                    Ok(content) => return content,
                    Err(e) => ui::print_error(&format!("Gagal membaca file: {}. Coba lagi.", e)),
                }
            } else {
                ui::print_error(&format!(
                    "File '{}' tidak ditemukan. Pastikan path benar.",
                    clean_p
                ));
            }
        }
    } else {
        println!();
        println!(
            "{}",
            "Tempelkan (Paste) hasil terjemahan dari Claude AI di bawah ini:"
                .yellow()
                .bold()
        );
        println!(
            "{}",
            "(Ketik ':done' atau tekan Enter dua kali pada baris kosong jika sudah selesai)".dimmed()
        );
        println!(
            "{}",
            "------------------------------------------------------------".dimmed()
        );

        let mut pasted_lines = Vec::new();
        let stdin = io::stdin();
        let mut empty_streak = 0;
        let mut manual_exit_armed = false;
        let mut last_line_time = std::time::Instant::now();

        for line_res in stdin.lock().lines() {
            if let Ok(line) = line_res {
                let now = std::time::Instant::now();
                let gap_ms = now.duration_since(last_line_time).as_millis();
                last_line_time = now;

                let trimmed = line.trim();
                let has_content = !pasted_lines.is_empty();
                if ass::should_stop_paste_on_line(
                    trimmed,
                    &mut empty_streak,
                    &mut manual_exit_armed,
                    has_content,
                    gap_ms,
                ) {
                    break;
                }
                pasted_lines.push(line);
            }
        }
        pasted_lines.join("\n")
    }
}

fn prompt_exclude_target_subs_for_claude_mux(subtitle_tracks: &[MkvTrack]) -> Vec<u64> {
    let mut exclude_ids: Vec<u64> = Vec::new();

    let existing_id_subs: Vec<u64> = subtitle_tracks
        .iter()
        .filter(|t| mkv::is_indonesian_language(t) || mkv::is_kuramanime_track(t))
        .map(|t| t.id)
        .collect();

    if !existing_id_subs.is_empty() {
        let ids_label = existing_id_subs
            .iter()
            .map(|id| id.to_string())
            .collect::<Vec<_>>()
            .join(", ");
        ui::print_warning(&format!(
            "Video target sudah memiliki trek subtitle Bahasa Indonesia lama (Track ID {}).",
            ids_label
        ));
        let replace_opts = vec![
            "1. Ganti / hapus trek Bahasa Indonesia lama dengan hasil baru ini (Direkomendasikan)",
            "2. Pertahankan trek lama & tambahkan sebagai trek baru",
        ];
        let ans = ask_select("Pilih tindakan untuk trek Bahasa Indonesia lama:", replace_opts);
        if ans.starts_with('1') {
            exclude_ids.extend(existing_id_subs);
        }
    }

    let remaining: Vec<MkvTrack> = subtitle_tracks
        .iter()
        .filter(|t| !exclude_ids.contains(&t.id))
        .cloned()
        .collect();
    let (main_pgs, all_pgs) = mkv::split_pgs_main_and_other_ids(&remaining);

    if !all_pgs.is_empty() {
        let summary_pgs: Vec<String> = remaining
            .iter()
            .filter(|t| all_pgs.contains(&t.id))
            .map(|t| {
                let name = if t.properties.track_name.trim().is_empty() {
                    "Tanpa Judul"
                } else {
                    t.properties.track_name.trim()
                };
                format!("ID {} [{}] ({})", t.id, t.properties.language, name)
            })
            .collect();
        ui::print_info(&format!(
            "Ditemukan trek HDMV PGS (.sup) di video target: {}.",
            summary_pgs.join(", ")
        ));

        let has_split = !main_pgs.is_empty() && main_pgs.len() < all_pgs.len();
        let mut pgs_opts = vec![
            "1. Pertahankan semua trek PGS lama (Default = Tidak) & jadikan Bahasa Indonesia Default (Direkomendasikan)"
                .to_string(),
        ];
        if has_split {
            pgs_opts.push(
                "2. Hapus trek dialog PGS utama lama (mis. [Full] PGS), pertahankan Signs/Songs PGS lama"
                    .to_string(),
            );
            pgs_opts.push("3. Hapus SEMUA trek PGS lama".to_string());
        } else {
            pgs_opts.push("2. Hapus trek PGS lama".to_string());
        }

        let ans = ask_select("Pilih tindakan untuk trek PGS lama di video target:", pgs_opts);
        if has_split && ans.starts_with('2') {
            exclude_ids.extend(main_pgs);
        } else if (has_split && ans.starts_with('3')) || (!has_split && ans.starts_with('2')) {
            exclude_ids.extend(all_pgs);
        }
    }

    exclude_ids.sort_unstable();
    exclude_ids.dedup();
    exclude_ids
}

fn resolve_target_mkv_for_mux(
    auto_mkv: Option<&Path>,
    initial_browse_dir: Option<&Path>,
    started_from_mkv: bool,
) -> Option<PathBuf> {
    if started_from_mkv {
        return auto_mkv.map(|p| p.to_path_buf());
    }

    println!();
    if let Some(comp) = auto_mkv {
        let name = comp
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("video.mkv");
        ui::print_success(&format!("Video MKV pasangan terdeteksi: {}", comp.display()));
        let opts = vec![
            format!("1. Gabungkan ke MKV pasangan: {} (Direkomendasikan)", name),
            "2. Pilih file video .mkv lain (browse / path manual)".to_string(),
            "3. Hanya simpan file subtitle .ass mandiri (tanpa muxing MKV)".to_string(),
        ];
        let ans = ask_select("Tujuan akhir file subtitle Bahasa Indonesia:", opts);
        if ans.starts_with('1') {
            return Some(comp.to_path_buf());
        } else if ans.starts_with('3') {
            return None;
        }
    } else {
        let opts = vec![
            "1. Pilih file video .mkv target untuk digabungkan dengan subtitle .ass ini (Direkomendasikan)",
            "2. Hanya simpan file subtitle .ass mandiri (tanpa muxing MKV)",
        ];
        let ans = ask_select("Tujuan akhir file subtitle Bahasa Indonesia:", opts);
        if ans.starts_with('2') {
            return None;
        }
    }

    loop {
        let ans = ask_text(
            "Masukkan path video target .mkv (drag & drop, ketik 'b' browse, atau 'q' lewati muxing): ",
            None,
        );
        let trimmed = ans.trim();
        if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("q") {
            return None;
        }
        if trimmed.eq_ignore_ascii_case("b") || trimmed.eq_ignore_ascii_case("browse") {
            if let Some(picked) = file_dialog::pick_open_mkv_dialog(initial_browse_dir) {
                return Some(picked);
            }
            continue;
        }
        let clean = trimmed.trim_matches('"').trim_matches('\'').trim();
        let p = PathBuf::from(clean);
        if p.is_file()
            && p.extension()
                .and_then(|e| e.to_str())
                .map(|e| e.eq_ignore_ascii_case("mkv"))
                .unwrap_or(false)
        {
            return Some(p);
        }
        ui::print_error("File video target harus berformat .mkv dan valid!");
    }
}

#[allow(clippy::too_many_arguments)]
fn run_claude_translation_and_mux_workflow(
    base_name: &str,
    srt_entries: &[SrtEntry],
    ass_backup: Option<AssFile>,
    temp_styles_file: &Path,
    default_mkv: Option<&Path>,
    cached_mkv_tracks: Option<Vec<MkvTrack>>,
    started_from_mkv: bool,
    preferred_save_dir: &Path,
    temp_dir: &Path,
    output_dir: &Path,
    glossaries_dir: &Path,
    mkvmerge_bin: &Path,
    current_dir: &Path,
) {
    let (_anime_title, include_glossary, glossary_content) =
        select_or_update_glossary(base_name, glossaries_dir);

    let export_plan = if let Some(ref ass_file) = ass_backup {
        let plan = ass::build_claude_export_plan_for_ass(&ass_file.dialogues);
        if plan.is_empty() {
            ass::build_claude_export_plan_for_srt(srt_entries)
        } else {
            plan
        }
    } else {
        ass::build_claude_export_plan_for_srt(srt_entries)
    };

    if export_plan.len() < srt_entries.len() {
        ui::print_info(&format!(
            "Pembersihan subtitle otomatis: {} baris mentah -> {} baris siap terjemah (vektor \\p1, promo Discord eksternal, Romaji karaoke & duplikat layer dilewati otomatis).",
            srt_entries.len(),
            export_plan.len()
        ));
    }

    let claude_export_file = temp_dir.join(format!("{}_siap_translate_claude.md", base_name));
    let mut export_content = String::new();
    export_content.push_str("# PANDUAN TERJEMAHAN SUBTITLE ANIME - JINWOOSTREAM\n\n");
    export_content.push_str("Tolong terjemahkan seluruh baris subtitle anime berikut ke **Bahasa Indonesia gaya fansub** yang santai, luwes, dan alami (gunakan kata *aku/kamu*, hindari kata kaku *Anda/Saya*, dan pertahankan nama karakter asli tanpa diubah).\n\n");

    if include_glossary {
        if let Some(ref glos_text) = glossary_content {
            export_content.push_str("## PANDUAN GLOSARIUM & KETENTUAN ISTILAH (WAJIB DIIKUTI)\n\n");
            export_content.push_str(glos_text.trim());
            export_content.push_str("\n\n---\n\n");
        }
    }

    export_content.push_str("## DAFTAR DIALOG SUBTITLE\n");
    export_content.push_str("**PENTING**: Pertahankan format `nomor: teks` tetap **1 baris per nomor** persis seperti di bawah ini (pertahankan tanda `\\N` di dalam kalimat bila ada, dan jangan mengubah atau menghapus nomor baris):\n\n");

    for item in &export_plan {
        export_content.push_str(&format!("{}: {}\n", item.index, item.single_line_text));
    }

    if let Err(e) = fs::write(&claude_export_file, &export_content) {
        ui::print_error(&format!("Gagal membuat file ekspor untuk Claude: {}", e));
        return;
    }

    println!();
    println!(
        "{}",
        "============================================================"
            .green()
            .bold()
    );
    ui::print_success("FILE MARKDOWN (.md) SIAP TRANSLATE UNTUK CLAUDE AI TELAH DIBUAT!");
    println!(
        "{} File Markdown: {}",
        "[V]".green().bold(),
        claude_export_file.display().to_string().cyan().bold()
    );
    if include_glossary {
        println!(
            "{} Glosarium Termasuk: {}",
            "[i]".cyan(),
            "YA (Tabel Markdown Rapi & Terstruktur)".green()
        );
    } else {
        println!(
            "{} Glosarium Termasuk: {}",
            "[i]".cyan(),
            "TIDAK (Mode Ringkas / Hemat Token Claude)".yellow()
        );
    }
    println!(
        "{}",
        "============================================================"
            .green()
            .bold()
    );
    println!("{}", "Petunjuk Langkah:".yellow().bold());
    println!("1. Buka Claude AI (https://claude.ai) di browser Anda.");
    println!("2. Unggah langsung file .md di atas ke Claude (atau salin isinya).");
    println!(
        "3. Setelah Claude selesai menerjemahkan, salin jawabannya atau simpan sebagai file (.md, .txt, .ass, atau .srt)."
    );
    println!();

    let raw_claude_response = prompt_claude_translation_input();

    ui::print_step("Mem-parsing hasil terjemahan dari Claude AI...");
    let clean_resp = raw_claude_response.trim();
    let is_raw_sub_file =
        (clean_resp.contains("[Events]") && clean_resp.contains("Dialogue:")) || clean_resp.contains("-->");
    let highest_idx = ass::detect_highest_numbered_index(&raw_claude_response);

    let translated_texts = if is_raw_sub_file
        || (ass_backup.is_some()
            && srt_entries.len() > export_plan.len()
            && highest_idx > export_plan.len()
            && highest_idx <= srt_entries.len())
    {
        if !is_raw_sub_file && highest_idx > export_plan.len() {
            ui::print_info(&format!(
                "Deteksi format indeks lengkap ({} baris) -> dipetakan langsung ke seluruh dialog ASS.",
                srt_entries.len()
            ));
        }
        parse_claude_content(&raw_claude_response, srt_entries.len())
    } else {
        let prompt_translations = parse_claude_content(&raw_claude_response, export_plan.len());
        ass::expand_claude_translations_by_plan(
            srt_entries.len(),
            &export_plan,
            &prompt_translations,
        )
    };
    ui::print_success(&format!(
        "Berhasil memuat {} baris terjemahan dari Claude AI!",
        translated_texts.len()
    ));

    ui::print_step("Merekonstruksi file .ass standar JinwooStream:");
    ui::print_info("- Memasang Title -> 'Bahasa Indonesia - JinwooStream'");
    ui::print_info("- Menjaga [Script Info] lengkap (PlayResX, PlayResY, ScriptType, dll.)");
    ui::print_info("- Mempertahankan pengaturan [Aegisub Project Garbage] asli (jika ada)");
    ui::print_info("- Memulihkan [V4+ Styles] lengkap dan menambahkan 'Style: Credits' di baris paling bawah");
    ui::print_info("- Menerapkan aturan MAKSIMAL 2 BARIS per baris dialog");
    ui::print_info("- Menganalisis timer baris dialog Default/main terakhir dan menyisipkan Credits dinamis");

    let temp_has_content = fs::read_to_string(temp_styles_file)
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false);

    let final_content = if temp_has_content && ass_backup.is_some() {
        match ass::reconstruct_ass(ass_backup.unwrap(), &translated_texts) {
            Ok(content) => content,
            Err(e) => {
                ui::print_error(&format!("Gagal merekonstruksi file .ass: {}", e));
                return;
            }
        }
    } else {
        match ass::srt_to_jinwoostream_ass(srt_entries, &translated_texts) {
            Ok(content) => content,
            Err(e) => {
                ui::print_error(&format!("Gagal mengonversi ke format .ass: {}", e));
                return;
            }
        }
    };

    if let Some(last_line) = final_content.lines().last() {
        if last_line.contains("Credits,Credits") {
            ui::print_success(&format!(
                "Baris Kredit Dinamis Terpasang di Baris Terbawah:\n    {}",
                last_line.cyan()
            ));
        }
    }

    let temp_final_ass = temp_dir.join(format!("{}_ind.ass", base_name));
    if let Err(e) = fs::write(&temp_final_ass, &final_content) {
        ui::print_error(&format!("Gagal menyimpan file subtitle sementara: {}", e));
        return;
    }

    let target_mkv_opt =
        resolve_target_mkv_for_mux(default_mkv, Some(preferred_save_dir), started_from_mkv);

    if let Some(target_mkv) = target_mkv_opt {
        println!();
        println!(
            "{}",
            "============================================================"
                .cyan()
                .bold()
        );
        println!(
            "{}",
            "     PENGGABUNGAN (MULTIPLEXING) SUBTITLE KE VIDEO MKV     "
                .yellow()
                .bold()
        );
        println!(
            "{}",
            "============================================================"
                .cyan()
                .bold()
        );

        let target_base = target_mkv
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(base_name);
        let default_mkv_name = if target_base.starts_with("JinwooStream_") {
            format!("{}.mkv", target_base)
        } else {
            format!("JinwooStream_{}.mkv", target_base)
        };
        let initial_dir = target_mkv.parent();

        ui::print_step("Membuka dialog penyimpanan ('Save As')...");
        ui::print_info("Pilih folder tujuan dan nama file video MKV baru (seperti HandBrake).");

        let selected_save_path = file_dialog::pick_save_mkv_dialog(&default_mkv_name, initial_dir);
        let final_mkv_path_opt = match selected_save_path {
            Some(path) => Some(path),
            None => {
                ui::print_warning("Dialog penyimpanan 'Save As' dibatalkan oleh pengguna.");
                let manual_options = vec![
                    "1. Masukkan path / nama file simpan secara manual di terminal",
                    "2. Gunakan lokasi default di folder video asal",
                    "3. Lewati penggabungan MKV (hanya simpan file subtitle .ass)",
                ];
                let choice = ask_select("Bagaimana Anda ingin melanjutkan?", manual_options);
                if choice.starts_with('1') {
                    let manual_prompt = format!(
                        "Masukkan path/nama file output MKV (default: {}): ",
                        default_mkv_name
                    );
                    let ans = ask_text(&manual_prompt, Some(&default_mkv_name));
                    let clean_ans = ans.trim().trim_matches('"').trim_matches('\'').trim();
                    let p = PathBuf::from(clean_ans);
                    let mut resolved = if p.is_absolute() {
                        p
                    } else if let Some(parent) = target_mkv.parent() {
                        parent.join(p)
                    } else {
                        current_dir.join(p)
                    };
                    if resolved.extension().is_none() {
                        resolved.set_extension("mkv");
                    }
                    Some(resolved)
                } else if choice.starts_with('2') {
                    let mut def_path = if let Some(parent) = target_mkv.parent() {
                        parent.join(&default_mkv_name)
                    } else {
                        current_dir.join(&default_mkv_name)
                    };
                    if def_path.extension().is_none() {
                        def_path.set_extension("mkv");
                    }
                    Some(def_path)
                } else {
                    None
                }
            }
        };

        if let Some(final_mkv_path) = final_mkv_path_opt {
            if let Some(parent) = final_mkv_path.parent() {
                let _ = fs::create_dir_all(parent);
            }

            let target_sub_tracks = if default_mkv == Some(target_mkv.as_path()) {
                cached_mkv_tracks.unwrap_or_else(|| {
                    mkv::inspect_mkv(mkvmerge_bin, &target_mkv).unwrap_or_default()
                })
            } else {
                mkv::inspect_mkv(mkvmerge_bin, &target_mkv).unwrap_or_default()
            };

            let exclude_ids = prompt_exclude_target_subs_for_claude_mux(&target_sub_tracks);
            let audio_language_overrides =
                mkv::prompt_undetermined_audio_overrides_for_mkv(mkvmerge_bin, &target_mkv);

            let combine_cfg = mkv::CombinedSubtitleConfig {
                exclude_target_sub_ids: exclude_ids,
                audio_language_overrides,
                ..Default::default()
            };

            match mkv::mux_combine_video_with_config(
                mkvmerge_bin,
                &target_mkv,
                None,
                &[],
                &combine_cfg,
                &temp_final_ass,
                &final_mkv_path,
            ) {
                Ok(_) => {
                    println!();
                    ui::print_success("PENGGABUNGAN SUBTITLE & VIDEO MKV BERHASIL 100%!");
                    println!(
                        "{} Video MKV Baru: {}",
                        "[V]".green().bold(),
                        final_mkv_path.display().to_string().cyan().bold()
                    );
                    if let Ok(meta) = fs::metadata(&final_mkv_path) {
                        let mb = meta.len() as f64 / (1024.0 * 1024.0);
                        println!("{} Ukuran File: {:.2} MB", "[i]".blue().bold(), mb);
                    }
                    ui::print_info("Subtitle Bahasa Indonesia telah digabungkan langsung ke dalam MKV (file .ass sementara dibersihkan).");
                }
                Err(e) => {
                    ui::print_error(&format!("Gagal melakukan multiplexing MKV: {}", e));
                    let fallback_ass = final_mkv_path.with_extension("ass");
                    let _ = fs::write(&fallback_ass, &final_content);
                    ui::print_info(&format!(
                        "File subtitle .ass cadangan disimpan di: {}",
                        fallback_ass.display()
                    ));
                }
            }
        } else {
            save_standalone_ass(base_name, preferred_save_dir, output_dir, &final_content);
        }
    } else {
        save_standalone_ass(base_name, preferred_save_dir, output_dir, &final_content);
    }

    let _ = fs::remove_file(&temp_final_ass);
}

fn save_standalone_ass(
    base_name: &str,
    preferred_save_dir: &Path,
    output_dir: &Path,
    content: &str,
) {
    let save_dir = if preferred_save_dir.is_dir() {
        preferred_save_dir
    } else {
        output_dir
    };
    let standalone_ass = save_dir.join(format!("{}_ind.ass", base_name));
    if let Err(e) = fs::write(&standalone_ass, content) {
        ui::print_error(&format!("Gagal menyimpan file subtitle: {}", e));
    } else {
        ui::print_success(&format!(
            "File subtitle .ass mandiri tersimpan di: {}",
            standalone_ass.display().to_string().cyan().bold()
        ));
    }
}

fn batch_extract_sup_in_folder(
    folder: &Path,
    mkvmerge_bin: &Path,
    mkvextract_bin: &Path,
) {
    let mut mkvs: Vec<PathBuf> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.is_file()
                && p.extension()
                    .and_then(|e| e.to_str())
                    .map(|e| e.eq_ignore_ascii_case("mkv"))
                    .unwrap_or(false)
        })
        .collect();
    mkvs.sort();

    if mkvs.is_empty() {
        ui::print_warning("Tidak ditemukan file .mkv di dalam folder tersebut.");
        return;
    }

    let dest_choice = ask_select(
        "Simpan file .sup hasil batch ekstrak di mana?",
        vec![
            "1. Subfolder 'sup_batch' (Direkomendasikan agar rapi untuk upload subtitleone.cc)",
            "2. Langsung di folder yang sama dengan video MKV",
        ],
    );
    let dest_dir = if dest_choice.starts_with('1') {
        let sub = folder.join("sup_batch");
        let _ = fs::create_dir_all(&sub);
        sub
    } else {
        folder.to_path_buf()
    };

    let mut extracted_count = 0usize;
    let mut skipped_count = 0usize;
    let mut failed_count = 0usize;

    for (idx, mkv_file) in mkvs.iter().enumerate() {
        let file_label = mkv_file
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("video.mkv");
        ui::print_step(&format!(
            "[{}/{}] Memeriksa: {}",
            idx + 1,
            mkvs.len(),
            file_label
        ));

        let tracks = match mkv::inspect_mkv(mkvmerge_bin, mkv_file) {
            Ok(t) => t,
            Err(e) => {
                ui::print_error(&format!("  Gagal inspect {}: {}", file_label, e));
                failed_count += 1;
                continue;
            }
        };

        let pgs_tracks = mkv::find_pgs_tracks(&tracks);
        if pgs_tracks.is_empty() {
            ui::print_info("  Lewati: Tidak ada trek HDMV PGS (.sup).");
            skipped_count += 1;
            continue;
        }

        let picked = match mkv::select_pgs_track(&pgs_tracks, true) {
            Ok(t) => t,
            Err(e) => {
                ui::print_error(&format!("  Gagal memilih trek PGS: {}", e));
                failed_count += 1;
                continue;
            }
        };

        let sup_out = mkv::build_sup_extract_path(mkv_file, &picked, &dest_dir);
        if sup_out.exists() {
            ui::print_info(&format!(
                "  Lewati (sudah ada): {}",
                sup_out.file_name().and_then(|s| s.to_str()).unwrap_or("")
            ));
            skipped_count += 1;
            continue;
        }

        if let Err(e) = mkv::extract_track(mkvextract_bin, mkv_file, picked.id, &sup_out) {
            ui::print_error(&format!("  Gagal ekstrak: {}", e));
            failed_count += 1;
            continue;
        }

        ui::print_success(&format!(
            "  Tersimpan: {}",
            sup_out.file_name().and_then(|s| s.to_str()).unwrap_or("")
        ));
        extracted_count += 1;
    }

    println!();
    ui::print_success(&format!(
        "Batch ekstrak .sup selesai! Berhasil: {} | Dilewati: {} | Gagal: {}",
        extracted_count, skipped_count, failed_count
    ));
    println!(
        "{} Lokasi file .sup: {}",
        "[V]".green().bold(),
        dest_dir.display().to_string().cyan().bold()
    );
    if extracted_count > 10 {
        ui::print_info(
            "Tips subtitleone.cc: Upload maksimal 10 file .sup per batch (setting: SRT, Two-step OCR ON, Worker Medium).",
        );
    } else if extracted_count > 0 {
        ui::print_info(
            "Langkah berikutnya: Drag & drop file .sup ke https://subtitleone.cc/conversion/sup-to-srt/, lalu masukkan .srt hasilnya ke JinwooExtractSub.exe!",
        );
    }
}

fn batch_ocr_folder_with_tool(
    folder: &Path,
    ocr_tool: &OcrToolInfo,
    mkvmerge_bin: &Path,
    mkvextract_bin: &Path,
    temp_dir: &Path,
) {
    let mut sups: Vec<PathBuf> = Vec::new();
    let mut mkvs: Vec<PathBuf> = Vec::new();

    if let Ok(entries) = fs::read_dir(folder) {
        for ent in entries.flatten() {
            let p = ent.path();
            if !p.is_file() {
                continue;
            }
            if let Some(ext) = p.extension().and_then(|e| e.to_str()) {
                if ext.eq_ignore_ascii_case("sup") {
                    sups.push(p);
                } else if ext.eq_ignore_ascii_case("mkv") {
                    mkvs.push(p);
                }
            }
        }
    }
    sups.sort();
    mkvs.sort();

    let use_sups = if !sups.is_empty() && !mkvs.is_empty() {
        let choice = ask_select(
            "Ditemukan file .sup dan .mkv sekaligus. Apa yang ingin di-OCR batch?",
            vec![
                format!("1. OCR seluruh file .sup yang sudah ada di folder ({} file)", sups.len()),
                format!("2. Ekstrak & OCR seluruh file .mkv PGS di folder ({} file)", mkvs.len()),
            ],
        );
        choice.starts_with('1')
    } else {
        !sups.is_empty()
    };

    let mut lang_override: Option<String> = None;
    let lang_mode = ask_select(
        "Pengaturan bahasa OCR batch:",
        vec![
            "1. Deteksi otomatis per file dari tag nama/track (Default: English)",
            "2. Paksa semua file memakai satu bahasa OCR pilihan",
        ],
    );
    if lang_mode.starts_with('2') {
        lang_override = Some(confirm_ocr_language("en", mkvmerge_bin));
    }

    let mut ok_count = 0usize;
    let mut skipped_count = 0usize;
    let mut err_count = 0usize;

    if use_sups {
        for (idx, sup_path) in sups.iter().enumerate() {
            let srt_out = sup_path.with_extension("srt");
            let label = sup_path.file_name().and_then(|s| s.to_str()).unwrap_or("file.sup");
            if srt_out.exists() {
                ui::print_info(&format!("[{}/{}] Lewati (sudah ada .srt): {}", idx + 1, sups.len(), label));
                skipped_count += 1;
                continue;
            }
            let lang = lang_override
                .clone()
                .unwrap_or_else(|| mkv::infer_ocr_lang_from_filename(sup_path));
            ui::print_step(&format!("[{}/{}] OCR: {}", idx + 1, sups.len(), label));
            match run_ocr_to_clean_srt(ocr_tool, sup_path, &srt_out, &lang) {
                Ok(_) => ok_count += 1,
                Err(e) => {
                    ui::print_error(&format!("  {}", e));
                    err_count += 1;
                }
            }
        }
    } else {
        if mkvs.is_empty() {
            ui::print_warning("Tidak ditemukan file .mkv maupun .sup di folder ini.");
            return;
        }
        for (idx, mkv_file) in mkvs.iter().enumerate() {
            let label = mkv_file.file_name().and_then(|s| s.to_str()).unwrap_or("video.mkv");
            ui::print_step(&format!("[{}/{}] Memproses: {}", idx + 1, mkvs.len(), label));
            let tracks = match mkv::inspect_mkv(mkvmerge_bin, mkv_file) {
                Ok(t) => t,
                Err(e) => {
                    ui::print_error(&format!("  {}", e));
                    err_count += 1;
                    continue;
                }
            };
            let pgs_tracks = mkv::find_pgs_tracks(&tracks);
            if pgs_tracks.is_empty() {
                ui::print_info("  Lewati: Tidak memiliki trek PGS (.sup).");
                skipped_count += 1;
                continue;
            }
            let picked = match mkv::select_pgs_track(&pgs_tracks, true) {
                Ok(t) => t,
                Err(e) => {
                    ui::print_error(&format!("  {}", e));
                    err_count += 1;
                    continue;
                }
            };
            let sup_expected_name = mkv::build_sup_extract_path(mkv_file, &picked, folder);
            let srt_out = sup_expected_name.with_extension("srt");
            if srt_out.exists() {
                ui::print_info(&format!(
                    "  Lewati (sudah ada): {}",
                    srt_out.file_name().and_then(|s| s.to_str()).unwrap_or("")
                ));
                skipped_count += 1;
                continue;
            }

            let temp_sup = temp_dir.join(format!("batch_ocr_track{}.sup", picked.id));
            if let Err(e) = mkv::extract_track(mkvextract_bin, mkv_file, picked.id, &temp_sup) {
                ui::print_error(&format!("  Gagal ekstrak .sup: {}", e));
                err_count += 1;
                continue;
            }

            let eff_lang = mkv::resolve_effective_subtitle_language(&picked);
            let chosen_lang = lang_override.clone().unwrap_or_else(|| {
                if eff_lang.eq_ignore_ascii_case("und") {
                    "en".to_string()
                } else {
                    eff_lang
                }
            });

            match run_ocr_to_clean_srt(ocr_tool, &temp_sup, &srt_out, &chosen_lang) {
                Ok(_) => {
                    ui::print_success(&format!(
                        "  Tersimpan: {}",
                        srt_out.file_name().and_then(|s| s.to_str()).unwrap_or("")
                    ));
                    ok_count += 1;
                }
                Err(e) => {
                    ui::print_error(&format!("  {}", e));
                    err_count += 1;
                }
            }
            let _ = fs::remove_file(&temp_sup);
        }
    }

    println!();
    ui::print_success(&format!(
        "Batch OCR Offline selesai! Berhasil: {} | Dilewati: {} | Gagal: {}",
        ok_count, skipped_count, err_count
    ));
}

#[allow(clippy::too_many_arguments)]
fn handle_batch_folder(
    folder: &Path,
    local_ocr: Option<&OcrToolInfo>,
    mkvmerge_bin: &Path,
    mkvextract_bin: &Path,
    temp_dir: &Path,
    cwd: &Path,
) {
    ui::print_info(&format!("Mode Folder Batch: {}", folder.display()));
    let mut mkv_count = 0usize;
    let mut sup_count = 0usize;
    if let Ok(entries) = fs::read_dir(folder) {
        for ent in entries.flatten() {
            let p = ent.path();
            if p.is_file() {
                if let Some(ext) = p.extension().and_then(|e| e.to_str()) {
                    if ext.eq_ignore_ascii_case("mkv") {
                        mkv_count += 1;
                    } else if ext.eq_ignore_ascii_case("sup") {
                        sup_count += 1;
                    }
                }
            }
        }
    }
    ui::print_info(&format!(
        "Terdeteksi di folder ini: {} file .mkv | {} file .sup",
        mkv_count, sup_count
    ));

    let mut opts = Vec::new();
    if let Some(ocr) = local_ocr {
        opts.push(format!(
            "1. Batch OCR Offline (.sup/.mkv PGS -> .srt) memakai {} (Direkomendasikan)",
            ocr.kind.display_name()
        ));
    } else if sup_count > 0 || mkv_count > 0 {
        opts.push("1. Info & panduan pasang CLI OCR Offline (pgs2srt)".to_string());
    }
    if mkv_count > 0 {
        opts.push(
            "2. Batch Ekstrak .sup dari seluruh video .mkv PGS (siap upload ke subtitleone.cc)"
                .to_string(),
        );
    }
    opts.push("3. Kembali ke menu utama".to_string());

    let choice = ask_select("Pilih operasi batch pada folder ini:", opts);
    if choice.starts_with('1') {
        if let Some(ocr) = local_ocr {
            batch_ocr_folder_with_tool(folder, ocr, mkvmerge_bin, mkvextract_bin, temp_dir);
        } else {
            print_local_ocr_install_guide(cwd);
            if mkv_count > 0 {
                let next = ask_select(
                    "Apakah ingin langsung lanjut Batch Ekstrak .sup untuk subtitleone.cc sekarang?",
                    vec![
                        "1. Ya, Batch Ekstrak .sup sekarang",
                        "2. Tidak, kembali ke menu utama",
                    ],
                );
                if next.starts_with('1') {
                    batch_extract_sup_in_folder(folder, mkvmerge_bin, mkvextract_bin);
                }
            }
        }
    } else if choice.starts_with('2') && mkv_count > 0 {
        batch_extract_sup_in_folder(folder, mkvmerge_bin, mkvextract_bin);
    }
}

fn get_user_downloads_dir() -> Option<PathBuf> {
    if cfg!(windows) {
        if let Ok(profile) = std::env::var("USERPROFILE") {
            let dl = PathBuf::from(profile).join("Downloads");
            if dl.is_dir() {
                return Some(dl);
            }
        }
    } else {
        if let Ok(xdg_dl) = std::env::var("XDG_DOWNLOAD_DIR") {
            let p = PathBuf::from(xdg_dl);
            if p.is_dir() {
                return Some(p);
            }
        }
        if let Ok(home) = std::env::var("HOME") {
            for sub in ["Downloads", "Unduhan"] {
                let dl = PathBuf::from(&home).join(sub);
                if dl.is_dir() {
                    return Some(dl);
                }
            }
        }
    }
    None
}

fn open_subtitleone_and_select_sup(sup_path: &Path) {
    const SUBTITLEONE_URL: &str = "https://subtitleone.cc/conversion/sup-to-srt/";
    if cfg!(windows) {
        let _ = std::process::Command::new("explorer.exe")
            .arg(SUBTITLEONE_URL)
            .spawn();
        if sup_path.exists() {
            let _ = std::process::Command::new("explorer.exe")
                .arg(format!("/select,{}", sup_path.display()))
                .spawn();
        }
    } else {
        let _ = std::process::Command::new("xdg-open")
            .arg(SUBTITLEONE_URL)
            .spawn();
        if let Some(parent) = sup_path.parent() {
            if parent.is_dir() {
                let _ = std::process::Command::new("xdg-open").arg(parent).spawn();
            }
        }
    }
}

fn prompt_converted_subtitle_handoff(
    sup_path: &Path,
    search_dir: &Path,
    temp_styles_file: &Path,
) -> Option<(Vec<SrtEntry>, Option<AssFile>)> {
    println!();
    ui::print_info(&format!(
        "Petunjuk subtitleone.cc: buka https://subtitleone.cc/conversion/sup-to-srt/ -> drag '{}' -> pilih Subrip (SRT), Two-step OCR: ON, Worker: Medium -> Download SRT.",
        sup_path.file_name().and_then(|s| s.to_str()).unwrap_or("file.sup")
    ));

    loop {
        let opts = vec![
            "1. Masukkan file .srt / .ass hasil dari subtitleone.cc sekarang (lanjut terjemah Claude & gabung MKV) (Direkomendasikan)",
            "2. Buka subtitleone.cc di browser & sorot file .sup di Explorer, lalu tunggu input .srt",
            "3. Simpan file .sup saja & kembali ke menu utama",
        ];
        let action = ask_select(
            "Langkah berikutnya setelah file .sup siap:",
            opts,
        );

        if action.starts_with('3') {
            return None;
        }
        if action.starts_with('2') {
            open_subtitleone_and_select_sup(sup_path);
            ui::print_info(
                "Browser & Explorer dibuka! Setelah selesai download .srt dari subtitleone.cc, masukkan file-nya di bawah ini.",
            );
        }

        let dl_dir = get_user_downloads_dir();
        let mut extra_dirs = vec![search_dir.to_path_buf()];
        if let Some(ref d) = dl_dir {
            extra_dirs.push(d.clone());
        }

        loop {
            let auto_candidate = mkv::find_latest_matching_converted_sub(sup_path, &extra_dirs);
            let default_str = auto_candidate
                .as_ref()
                .map(|p| p.to_string_lossy().to_string());

            let prompt_msg = if auto_candidate.is_some() {
                "Masukkan path file .srt/.ass hasil subtitleone.cc ([Enter] pakai yg terdeteksi / drag & drop / 'b' browse / 'q' batal): "
            } else {
                "Masukkan path file .srt/.ass hasil subtitleone.cc (drag & drop / 'b' browse / 'q' batal): "
            };

            let ans = ask_text(prompt_msg, default_str.as_deref());
            let trimmed = ans.trim();
            if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("q") {
                break;
            }

            let chosen_path = if trimmed.eq_ignore_ascii_case("b")
                || trimmed.eq_ignore_ascii_case("browse")
            {
                let browse_start = dl_dir.as_deref().unwrap_or(search_dir);
                match file_dialog::pick_open_converted_sub_dialog(Some(browse_start)) {
                    Some(p) => p,
                    None => continue,
                }
            } else {
                PathBuf::from(trimmed.trim_matches('"').trim_matches('\'').trim())
            };

            if !chosen_path.is_file() {
                ui::print_error(&format!(
                    "File subtitle tidak ditemukan: {}",
                    chosen_path.display()
                ));
                continue;
            }

            let ext = chosen_path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_lowercase();
            if ext != "srt" && ext != "ass" {
                ui::print_error("File hasil konversi harus berformat .srt atau .ass!");
                continue;
            }

            match load_srt_or_ass_from_file(&chosen_path, temp_styles_file) {
                Ok(res) => return Some(res),
                Err(e) => {
                    ui::print_error(&e);
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn handle_sup_file(
    sup_path: &Path,
    local_ocr: Option<&OcrToolInfo>,
    mkvmerge_bin: &Path,
    temp_styles_file: &Path,
    temp_dir: &Path,
    output_dir: &Path,
    glossaries_dir: &Path,
    current_dir: &Path,
) {
    let base_name = sup_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("subtitle");
    let preferred_dir = sup_path.parent().unwrap_or(output_dir);

    let entries = if let Some(ocr) = local_ocr {
        let suggested_lang = mkv::infer_ocr_lang_from_filename(sup_path);
        let chosen_lang = confirm_ocr_language(&suggested_lang, mkvmerge_bin);
        let srt_out = sup_path.with_extension("srt");

        match run_ocr_to_clean_srt(ocr, sup_path, &srt_out, &chosen_lang) {
            Ok(e) => {
                ui::print_success(&format!(
                    "File .srt hasil OCR tersimpan di: {}",
                    srt_out.display().to_string().cyan().bold()
                ));
                let action = ask_select(
                    "Langkah berikutnya untuk hasil .srt ini:",
                    vec![
                        "1. Lanjut terjemahkan ke Bahasa Indonesia via alur Claude AI & gabung MKV (Direkomendasikan)",
                        "2. Cukup simpan file .srt saja (selesai)",
                    ],
                );
                if action.starts_with('2') {
                    return;
                }
                let _ = fs::write(temp_styles_file, "");
                (e, None)
            }
            Err(e) => {
                ui::print_error(&e);
                match prompt_converted_subtitle_handoff(sup_path, preferred_dir, temp_styles_file) {
                    Some(res) => res,
                    None => return,
                }
            }
        }
    } else {
        ui::print_warning(
            "CLI OCR lokal (pgs2srt / PgsToSrt) belum terpasang — gunakan jalur Hybrid subtitleone.cc.",
        );
        match prompt_converted_subtitle_handoff(sup_path, preferred_dir, temp_styles_file) {
            Some(res) => res,
            None => return,
        }
    };

    let companion_mkv = mkv::infer_mkv_companion_from_subtitle_path(sup_path);
    run_claude_translation_and_mux_workflow(
        base_name,
        &entries.0,
        entries.1,
        temp_styles_file,
        companion_mkv.as_deref(),
        None,
        false,
        preferred_dir,
        temp_dir,
        output_dir,
        glossaries_dir,
        mkvmerge_bin,
        current_dir,
    );
}

#[allow(clippy::too_many_arguments)]
fn extract_sup_and_handoff_to_claude(
    mkv_path: &Path,
    subtitle_tracks: &[MkvTrack],
    selected_pgs: &MkvTrack,
    base_name: &str,
    video_dir: &Path,
    mkvmerge_bin: &Path,
    mkvextract_bin: &Path,
    temp_styles_file: &Path,
    temp_dir: &Path,
    output_dir: &Path,
    glossaries_dir: &Path,
    current_dir: &Path,
) {
    let sup_out = mkv::build_sup_extract_path(mkv_path, selected_pgs, video_dir);
    ui::print_step(&format!(
        "Mengekstrak Track ID {} (.sup) ke '{}'...",
        selected_pgs.id,
        sup_out.display()
    ));
    if let Err(e) = mkv::extract_track(mkvextract_bin, mkv_path, selected_pgs.id, &sup_out) {
        ui::print_error(&e);
        return;
    }
    ui::print_success(&format!(
        "File .sup siap OCR tersimpan di: {}",
        sup_out.display().to_string().cyan().bold()
    ));
    let Some((srt_entries, ass_backup)) =
        prompt_converted_subtitle_handoff(&sup_out, video_dir, temp_styles_file)
    else {
        return;
    };
    run_claude_translation_and_mux_workflow(
        base_name,
        &srt_entries,
        ass_backup,
        temp_styles_file,
        Some(mkv_path),
        Some(subtitle_tracks.to_vec()),
        true,
        video_dir,
        temp_dir,
        output_dir,
        glossaries_dir,
        mkvmerge_bin,
        current_dir,
    );
}

#[allow(clippy::too_many_arguments)]
fn handle_pgs_only_mkv(
    mkv_path: &Path,
    subtitle_tracks: &[MkvTrack],
    local_ocr: Option<&OcrToolInfo>,
    mkvmerge_bin: &Path,
    mkvextract_bin: &Path,
    temp_styles_file: &Path,
    temp_dir: &Path,
    output_dir: &Path,
    glossaries_dir: &Path,
    current_dir: &Path,
) {
    let pgs_tracks = mkv::find_pgs_tracks(subtitle_tracks);
    if pgs_tracks.is_empty() {
        ui::print_error(
            "MKV ini tidak memiliki trek subtitle teks maupun HDMV PGS (.sup) yang bisa diekstrak.",
        );
        return;
    }

    let base_name = mkv_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("subtitle");
    let video_dir = mkv_path.parent().unwrap_or(output_dir);

    ui::print_warning(
        "MKV ini tidak memiliki subtitle TEKS (.srt/.ass); seluruh subtitle berupa gambar biner (HDMV PGS / .sup).",
    );
    for t in &pgs_tracks {
        let name = if t.properties.track_name.trim().is_empty() {
            "Tanpa Judul"
        } else {
            t.properties.track_name.trim()
        };
        println!(
            "    - Track ID {}: [{}] {} ({})",
            t.id, t.properties.language, name, t.codec
        );
    }
    println!();

    let mut menu_opts = Vec::new();
    if let Some(ocr) = local_ocr {
        menu_opts.push(format!(
            "1. OCR Otomatis Offline (.sup -> .srt via {}) & Lanjut Translate Claude AI (Direkomendasikan)",
            ocr.kind.display_name()
        ));
        menu_opts.push("2. OCR Offline ke file .srt saja (simpan di folder video)".to_string());
        menu_opts.push(
            "3. Ekstrak file .sup untuk subtitleone.cc & lanjut masukkan .srt ke Claude AI"
                .to_string(),
        );
        menu_opts.push(
            "4. Batch Ekstrak .sup / Batch OCR untuk SEMUA MKV di folder video ini".to_string(),
        );
        menu_opts.push("5. Kembali / Pilih file lain".to_string());
    } else {
        menu_opts.push(
            "1. Ekstrak file .sup untuk subtitleone.cc & lanjut masukkan .srt ke Claude AI (Direkomendasikan)"
                .to_string(),
        );
        menu_opts.push(
            "2. Batch Ekstrak .sup SEMUA video MKV di folder ini (maks 10/batch subtitleone.cc)"
                .to_string(),
        );
        menu_opts.push("3. Lihat panduan pasang CLI OCR Lokal Offline (pgs2srt)".to_string());
        menu_opts.push("4. Kembali / Pilih file lain".to_string());
    }

    let choice = ask_select("Pilih tindakan untuk subtitle PGS (.sup) pada MKV ini:", menu_opts);

    if let Some(ocr) = local_ocr {
        if choice.starts_with('5') {
            return;
        }
        if choice.starts_with('4') {
            handle_batch_folder(
                video_dir,
                Some(ocr),
                mkvmerge_bin,
                mkvextract_bin,
                temp_dir,
                current_dir,
            );
            return;
        }

        let selected_pgs = match mkv::select_pgs_track(&pgs_tracks, false) {
            Ok(t) => t,
            Err(e) => {
                ui::print_error(&e);
                return;
            }
        };

        if choice.starts_with('3') {
            extract_sup_and_handoff_to_claude(
                mkv_path,
                subtitle_tracks,
                &selected_pgs,
                base_name,
                video_dir,
                mkvmerge_bin,
                mkvextract_bin,
                temp_styles_file,
                temp_dir,
                output_dir,
                glossaries_dir,
                current_dir,
            );
            return;
        }

        let eff_lang = mkv::resolve_effective_subtitle_language(&selected_pgs);
        let default_lang = if eff_lang.eq_ignore_ascii_case("und") {
            "en".to_string()
        } else {
            eff_lang
        };
        let chosen_lang = confirm_ocr_language(&default_lang, mkvmerge_bin);

        let temp_sup = temp_dir.join(format!("extracted_track_{}.sup", selected_pgs.id));
        ui::print_step(&format!(
            "Mengekstrak Track ID {} (.sup) sementara untuk proses OCR...",
            selected_pgs.id
        ));
        if let Err(e) = mkv::extract_track(mkvextract_bin, mkv_path, selected_pgs.id, &temp_sup) {
            ui::print_error(&e);
            return;
        }

        let sup_based_name = mkv::build_sup_extract_path(mkv_path, &selected_pgs, video_dir);
        let srt_saved_path = sup_based_name.with_extension("srt");
        let (srt_entries, ass_backup) =
            match run_ocr_to_clean_srt(ocr, &temp_sup, &srt_saved_path, &chosen_lang) {
                Ok(e) => {
                    let _ = fs::remove_file(&temp_sup);
                    ui::print_success(&format!(
                        "File .srt hasil OCR tersimpan di: {}",
                        srt_saved_path.display().to_string().cyan().bold()
                    ));
                    if choice.starts_with('2') {
                        return;
                    }
                    let _ = fs::write(temp_styles_file, "");
                    (e, None)
                }
                Err(e) => {
                    ui::print_error(&e);
                    if let Err(ce) = fs::copy(&temp_sup, &sup_based_name) {
                        ui::print_warning(&format!("Gagal menyalin .sup ke folder video: {}", ce));
                        let _ = fs::remove_file(&temp_sup);
                        return;
                    }
                    let _ = fs::remove_file(&temp_sup);
                    ui::print_success(&format!(
                        "File .sup disimpan ke folder video untuk fallback subtitleone.cc: {}",
                        sup_based_name.display().to_string().cyan().bold()
                    ));
                    match prompt_converted_subtitle_handoff(
                        &sup_based_name,
                        video_dir,
                        temp_styles_file,
                    ) {
                        Some(res) => res,
                        None => return,
                    }
                }
            };

        run_claude_translation_and_mux_workflow(
            base_name,
            &srt_entries,
            ass_backup,
            temp_styles_file,
            Some(mkv_path),
            Some(subtitle_tracks.to_vec()),
            true,
            video_dir,
            temp_dir,
            output_dir,
            glossaries_dir,
            mkvmerge_bin,
            current_dir,
        );
    } else if choice.starts_with('1') {
        let selected_pgs = match mkv::select_pgs_track(&pgs_tracks, false) {
            Ok(t) => t,
            Err(e) => {
                ui::print_error(&e);
                return;
            }
        };
        extract_sup_and_handoff_to_claude(
            mkv_path,
            subtitle_tracks,
            &selected_pgs,
            base_name,
            video_dir,
            mkvmerge_bin,
            mkvextract_bin,
            temp_styles_file,
            temp_dir,
            output_dir,
            glossaries_dir,
            current_dir,
        );
    } else if choice.starts_with('2') {
        batch_extract_sup_in_folder(video_dir, mkvmerge_bin, mkvextract_bin);
    } else if choice.starts_with('3') {
        print_local_ocr_install_guide(current_dir);
    }
}

fn main() {
    init_ctrl_c_handler();
    print_extract_banner();

    let mkvmerge_bin = match mkv::find_tool("mkvmerge") {
        Ok(p) => p,
        Err(e) => {
            ui::print_error(&e);
            return;
        }
    };

    let mkvextract_bin = match mkv::find_tool("mkvextract") {
        Ok(p) => p,
        Err(e) => {
            ui::print_error(&e);
            return;
        }
    };

    let local_ocr = mkv::find_local_ocr_tool();
    if let Some(ref ocr) = local_ocr {
        ui::print_success(&format!(
            "CLI OCR Lokal aktif: {} ({})",
            ocr.kind.display_name(),
            ocr.executable.display()
        ));
    } else {
        ui::print_info(
            "CLI OCR Lokal (pgs2srt / PgsToSrt): belum terpasang — jalur Hybrid (.sup ekstrak / batch & input .srt subtitleone.cc) siap dipakai.",
        );
    }
    println!();

    let current_dir = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let temp_dir = current_dir.join("temp_sub");
    let _ = fs::create_dir_all(&temp_dir);
    let temp_styles_file = temp_dir.join("ass_styles_info.tmp");

    let output_dir = current_dir.join("output_sub");
    let _ = fs::create_dir_all(&output_dir);

    let glossaries_dir = glossary::get_glossaries_dir();
    let _ = fs::create_dir_all(&glossaries_dir);

    let mut initial_arg = std::env::args().nth(1);

    loop {
        println!(
            "{}",
            "------------------------------------------------------------".dimmed()
        );

        let extract_input = match get_extract_input(initial_arg.take()) {
            Ok(Some(item)) => item,
            Ok(None) => {
                println!("Keluar dari aplikasi JinwooExtractSub.");
                break;
            }
            Err(e) => {
                ui::print_error(&e);
                continue;
            }
        };

        match extract_input {
            ExtractInput::Dir(folder) => {
                handle_batch_folder(
                    &folder,
                    local_ocr.as_ref(),
                    &mkvmerge_bin,
                    &mkvextract_bin,
                    &temp_dir,
                    &current_dir,
                );
            }
            ExtractInput::File(file_path) => {
                let ext = file_path
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("")
                    .to_lowercase();

                if ext == "sup" {
                    handle_sup_file(
                        &file_path,
                        local_ocr.as_ref(),
                        &mkvmerge_bin,
                        &temp_styles_file,
                        &temp_dir,
                        &output_dir,
                        &glossaries_dir,
                        &current_dir,
                    );
                } else if ext == "srt" || ext == "ass" {
                    ui::print_info(&format!("Memproses file subtitle: {}", file_path.display()));
                    let (srt_entries, ass_backup) =
                        match load_srt_or_ass_from_file(&file_path, &temp_styles_file) {
                            Ok(res) => res,
                            Err(e) => {
                                ui::print_error(&e);
                                continue;
                            }
                        };
                    let base_name = file_path
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("subtitle");
                    let preferred_dir = file_path.parent().unwrap_or(&output_dir);
                    let companion_mkv = mkv::infer_mkv_companion_from_subtitle_path(&file_path);

                    run_claude_translation_and_mux_workflow(
                        base_name,
                        &srt_entries,
                        ass_backup,
                        &temp_styles_file,
                        companion_mkv.as_deref(),
                        None,
                        false,
                        preferred_dir,
                        &temp_dir,
                        &output_dir,
                        &glossaries_dir,
                        &mkvmerge_bin,
                        &current_dir,
                    );
                } else {
                    // ext == "mkv"
                    ui::print_info(&format!("Memproses file: {}", file_path.display()));
                    ui::print_step("Menganalisis seluruh trek subtitle di dalam file MKV...");
                    let subtitle_tracks = match mkv::inspect_mkv(&mkvmerge_bin, &file_path) {
                        Ok(tracks) => tracks,
                        Err(e) => {
                            ui::print_error(&e);
                            continue;
                        }
                    };

                    let has_text_subs = subtitle_tracks
                        .iter()
                        .any(|t| mkv::is_supported_text_subtitle(t));

                    if !has_text_subs {
                        handle_pgs_only_mkv(
                            &file_path,
                            &subtitle_tracks,
                            local_ocr.as_ref(),
                            &mkvmerge_bin,
                            &mkvextract_bin,
                            &temp_styles_file,
                            &temp_dir,
                            &output_dir,
                            &glossaries_dir,
                            &current_dir,
                        );
                    } else {
                        let selected_track = match mkv::select_subtitle_track(&subtitle_tracks) {
                            Ok(t) => t,
                            Err(e) => {
                                ui::print_error(&e);
                                continue;
                            }
                        };

                        let sub_format = mkv::detect_subtitle_format(&selected_track);
                        let sub_ext = match sub_format {
                            SubtitleFormat::Ass => "ass",
                            SubtitleFormat::Srt => "srt",
                        };

                        let temp_extracted_file = temp_dir.join(format!(
                            "extracted_track_{}.{}",
                            selected_track.id, sub_ext
                        ));

                        ui::print_step(&format!(
                            "Mengekstrak Track ID {} (format .{}) ke file sementara...",
                            selected_track.id, sub_ext
                        ));

                        if let Err(e) = mkv::extract_track(
                            &mkvextract_bin,
                            &file_path,
                            selected_track.id,
                            &temp_extracted_file,
                        ) {
                            ui::print_error(&e);
                            continue;
                        }
                        ui::print_success("Ekstraksi subtitle berhasil!");

                        let (srt_entries, ass_backup) = match load_srt_or_ass_from_file(
                            &temp_extracted_file,
                            &temp_styles_file,
                        ) {
                            Ok(res) => res,
                            Err(e) => {
                                ui::print_error(&e);
                                let _ = fs::remove_file(&temp_extracted_file);
                                continue;
                            }
                        };

                        let base_name = file_path
                            .file_stem()
                            .and_then(|s| s.to_str())
                            .unwrap_or("subtitle");
                        let video_dir = file_path.parent().unwrap_or(&output_dir);

                        run_claude_translation_and_mux_workflow(
                            base_name,
                            &srt_entries,
                            ass_backup,
                            &temp_styles_file,
                            Some(&file_path),
                            Some(subtitle_tracks),
                            true,
                            video_dir,
                            &temp_dir,
                            &output_dir,
                            &glossaries_dir,
                            &mkvmerge_bin,
                            &current_dir,
                        );

                        let _ = fs::remove_file(&temp_extracted_file);
                    }
                }
            }
        }

        println!();
        let continue_ans = ask_text(
            "Tekan [Enter] untuk memproses file/folder lain (atau ketik 'q' untuk keluar): ",
            None,
        );
        let trimmed_cmd = continue_ans.trim().to_lowercase();
        if trimmed_cmd == "q" || trimmed_cmd == "exit" || trimmed_cmd == "keluar" {
            println!("Sampai jumpa!");
            break;
        }
    }
}
