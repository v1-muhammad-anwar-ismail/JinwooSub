use colored::Colorize;
use std::fs;
use std::path::{Path, PathBuf};

use jinwoosub::ass::{self, JinwooAssOptions};
use jinwoosub::file_dialog;
use jinwoosub::mkv::{self, CombinedSubtitleConfig, DetectedSubtitleLang};
use jinwoosub::srt;
use jinwoosub::types::SubtitleFormat;
use jinwoosub::ui::{self, ask_select, ask_text, init_ctrl_c_handler};

fn print_combine_banner() {
    println!(
        "{}",
        "============================================================"
            .cyan()
            .bold()
    );
    println!(
        "{}",
        "         JINWOO COMBINE - SUBTITLE MULTIPLEXER TOOL         "
            .yellow()
            .bold()
    );
    println!(
        "{}",
        "   Penggabung Subtitle Multi-Bahasa (MKV / ASS / SRT) -> MKV ".white()
    );
    println!(
        "{}",
        "    Deteksi Bahasa Otomatis, Branding JinwooStream & Import Font ".dimmed()
    );
    println!(
        "{}",
        "============================================================"
            .cyan()
            .bold()
    );
    println!();
}

/// Membaca input path file MKV Target dari argumen atau prompt pengguna
fn get_target_mkv_input(initial_arg: Option<String>) -> Result<Option<PathBuf>, String> {
    let input = if let Some(arg) = initial_arg {
        arg
    } else {
        let prompt =
            "Masukkan path file video TARGET .mkv (drag & drop, ketik 'b' untuk browse explorer, atau 'q' untuk keluar): ";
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
            println!("[*] Membuka dialog File Manager untuk memilih file video TARGET MKV...");
            if let Some(picked) = file_dialog::pick_open_mkv_dialog(None) {
                println!(
                    "{} Video Target dipilih: {}",
                    "[+]".green().bold(),
                    picked.display().to_string().cyan().bold()
                );
                return Ok(Some(picked));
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
        return Err(format!("File target tidak ditemukan: {}", path.display()));
    }

    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();

    if ext != "mkv" {
        return Err("File video target harus berformat .mkv!".to_string());
    }

    Ok(Some(path))
}

/// Membaca input path sumber subtitle (bisa MKV lain, file .ass, atau file .srt)
fn get_subtitle_source_input(
    initial_arg: Option<String>,
    default_dir: Option<&Path>,
) -> Result<Option<PathBuf>, String> {
    let raw_path = if let Some(arg) = initial_arg {
        arg
    } else {
        let prompt =
            "Masukkan path SUMBER SUBTITLE (bisa video .mkv lain, file .ass, atau .srt)\n(drag & drop file, ketik 'b' untuk browse explorer, atau 'q' untuk batal): ";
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
            println!("[*] Membuka dialog File Manager untuk memilih sumber subtitle...");
            if let Some(picked) = file_dialog::pick_open_subtitle_source_dialog(default_dir) {
                println!(
                    "{} Sumber subtitle dipilih: {}",
                    "[+]".green().bold(),
                    picked.display().to_string().cyan().bold()
                );
                return Ok(Some(picked));
            } else {
                ui::print_warning("Pemilihan file melalui dialog dibatalkan.");
                return Err("Pemilihan file sumber subtitle dibatalkan. Silakan coba lagi.".to_string());
            }
        }

        trimmed.to_string()
    };

    let cleaned = raw_path.trim().trim_matches('"').trim_matches('\'').trim();
    if cleaned.is_empty() {
        return Err("Path sumber subtitle tidak boleh kosong!".to_string());
    }

    let path = PathBuf::from(cleaned);
    if !path.exists() {
        return Err(format!(
            "File sumber subtitle tidak ditemukan: {}",
            path.display()
        ));
    }

    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();

    if ext != "mkv" && ext != "ass" && ext != "srt" {
        return Err(
            "File sumber subtitle harus berformat .mkv, .ass, atau .srt!".to_string(),
        );
    }

    Ok(Some(path))
}

fn resolve_custom_manual_language(mkvmerge_bin: &Path, default_code: &str) -> (String, String, bool) {
    let raw = ask_text(
        "Masukkan kode bahasa ISO (mis. en, id, ja, ms, ar, fr) [tambah ' forced' bila forced]: ",
        Some(default_code),
    );
    let clean = raw.trim().to_lowercase();
    let is_forced = clean.contains("forced");
    let code_token = clean
        .split_whitespace()
        .find(|t| *t != "forced")
        .unwrap_or(default_code)
        .trim_end_matches("-forced")
        .trim();
    let final_code = if code_token.is_empty() {
        default_code.to_string()
    } else if mkv::is_indonesian_code(code_token) {
        "id".to_string()
    } else {
        code_token.to_string()
    };
    let display = mkv::get_language_display_name(Some(mkvmerge_bin), &final_code);
    let track_name = if is_forced {
        "Forced".to_string()
    } else if mkv::is_indonesian_code(&final_code) {
        "Bahasa Indonesia".to_string()
    } else {
        display
    };
    (final_code, track_name, is_forced)
}

fn confirm_detected_language(
    mkvmerge_bin: &Path,
    detected: DetectedSubtitleLang,
) -> (String, String, bool) {
    if detected.is_confident {
        ui::print_success(&format!(
            "Bahasa subtitle terdeteksi otomatis: {} [{}] ({})",
            detected.display_name, detected.lang_code, detected.summary
        ));
    } else {
        ui::print_warning(&format!(
            "Bahasa subtitle belum 100% pasti -> dugaan: {} [{}] ({})",
            detected.display_name, detected.lang_code, detected.summary
        ));
    }

    let is_det_id = mkv::is_indonesian_code(&detected.lang_code);
    let forced_tag = if detected.is_forced { " [Forced]" } else { "" };
    let opt1 = format!(
        "1. Gunakan hasil deteksi: {} [{}]{} (Direkomendasikan)",
        detected.display_name, detected.lang_code, forced_tag
    );
    let opt2 = if is_det_id {
        "2. Ubah ke: English [en]".to_string()
    } else {
        "2. Ubah ke: Bahasa Indonesia [id]".to_string()
    };
    let opt3 = if is_det_id {
        "3. Ubah ke: English [Forced] [en]".to_string()
    } else {
        format!(
            "3. Gunakan sebagai: {} [Forced] [{}]",
            detected.display_name, detected.lang_code
        )
    };
    let opt4 = "4. Masukkan kode bahasa lain secara manual (mis. ja, ms, ar, fr)".to_string();

    let choice = ask_select(
        "Konfirmasi bahasa untuk track subtitle yang akan digabungkan:",
        vec![opt1, opt2, opt3, opt4],
    );

    if choice.starts_with('1') {
        let code = if is_det_id {
            "id".to_string()
        } else {
            detected.lang_code
        };
        let name = if detected.is_forced {
            "Forced".to_string()
        } else if is_det_id {
            "Bahasa Indonesia".to_string()
        } else {
            detected.display_name
        };
        (code, name, detected.is_forced)
    } else if choice.starts_with('2') {
        if is_det_id {
            ("en".to_string(), "English".to_string(), false)
        } else {
            ("id".to_string(), "Bahasa Indonesia".to_string(), false)
        }
    } else if choice.starts_with('3') {
        if is_det_id {
            ("en".to_string(), "Forced".to_string(), true)
        } else {
            (detected.lang_code, "Forced".to_string(), true)
        }
    } else {
        resolve_custom_manual_language(mkvmerge_bin, &detected.lang_code)
    }
}

fn prompt_exclude_matching_target_subs(
    mkvmerge_bin: &Path,
    target_mkv: &Path,
    lang_code: &str,
    display_name: &str,
) -> Vec<u64> {
    let target_subs = mkv::inspect_mkv(mkvmerge_bin, target_mkv).unwrap_or_default();
    let matching: Vec<_> = target_subs
        .iter()
        .filter(|t| mkv::track_matches_language_code(t, lang_code))
        .collect();

    if matching.is_empty() {
        return Vec::new();
    }

    let summary_list: Vec<String> = matching
        .iter()
        .map(|t| {
            let tname = if t.properties.track_name.trim().is_empty() {
                "Tanpa Judul"
            } else {
                t.properties.track_name.trim()
            };
            format!("ID {} [{}] ({}) [{}]", t.id, t.properties.language, tname, t.codec)
        })
        .collect();

    if mkv::is_indonesian_code(lang_code) {
        ui::print_warning(&format!(
            "Video target sudah memiliki trek subtitle Bahasa Indonesia lama ({}).",
            summary_list.join(", ")
        ));
        let replace_opts = vec![
            "1. Ganti / hapus trek Bahasa Indonesia lama dengan hasil baru ini (Direkomendasikan)",
            "2. Pertahankan trek lama & tambahkan sebagai trek baru",
        ];
        let ans = ask_select(
            "Pilih tindakan untuk trek Bahasa Indonesia lama:",
            replace_opts,
        );
        if ans.starts_with('1') {
            return matching.iter().map(|t| t.id).collect();
        }
        return Vec::new();
    }

    ui::print_warning(&format!(
        "Video target sudah memiliki trek sejenis {} ({}).",
        display_name,
        summary_list.join(", ")
    ));

    let all_ids: Vec<u64> = matching.iter().map(|t| t.id).collect();
    let main_only_ids: Vec<u64> = matching
        .iter()
        .filter(|t| !t.properties.forced_track && !mkv::is_non_dialogue_keyword(&t.properties.track_name))
        .map(|t| t.id)
        .collect();

    let has_split_main_and_signs = !main_only_ids.is_empty() && main_only_ids.len() < all_ids.len();
    let mut opts = vec![format!(
        "1. Pertahankan trek {} lama (Default = Tidak) & tambahkan subtitle baru ini (Direkomendasikan)",
        display_name
    )];
    if has_split_main_and_signs {
        opts.push(format!(
            "2. Hapus trek {} utama lama (mis. [Full] PGS), pertahankan Signs/Songs/Forced lama",
            display_name
        ));
        opts.push(format!(
            "3. Hapus SEMUA trek {} lama di video target (termasuk PGS/Signs/Forced)",
            display_name
        ));
    } else {
        opts.push(format!(
            "2. Ganti / hapus trek {} lama dengan subtitle baru ini",
            display_name
        ));
    }

    let ans = ask_select(
        &format!("Pilih tindakan untuk trek {} lama di video target:", display_name),
        opts,
    );

    if ans.starts_with('1') {
        Vec::new()
    } else if has_split_main_and_signs && ans.starts_with('2') {
        main_only_ids
    } else {
        all_ids
    }
}

fn main() {
    init_ctrl_c_handler();
    print_combine_banner();

    // 1. Cari binary tool mkvmerge & mkvextract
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

    let current_dir = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let temp_dir = current_dir.join("temp_sub");
    let _ = fs::create_dir_all(&temp_dir);

    let output_dir = current_dir.join("output_sub");
    let _ = fs::create_dir_all(&output_dir);

    let mut initial_arg1 = std::env::args().nth(1);
    let mut initial_arg2 = std::env::args().nth(2);

    // Loop utama JinwooCombine
    loop {
        println!(
            "{}",
            "------------------------------------------------------------".dimmed()
        );

        // LANGKAH 1: Masukkan Target Video MKV
        let target_mkv = match get_target_mkv_input(initial_arg1.take()) {
            Ok(Some(path)) => path,
            Ok(None) => {
                println!("Keluar dari aplikasi JinwooCombine.");
                break;
            }
            Err(e) => {
                ui::print_error(&e);
                continue;
            }
        };

        let target_base_name = target_mkv
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("video_target");

        ui::print_info(&format!("Video Target: {}", target_mkv.display()));

        // LANGKAH 2: Masukkan Sumber Subtitle (.mkv, .ass, atau .srt) dengan retry loop agar tidak mengulang Input 1
        println!();
        let sub_source = loop {
            match get_subtitle_source_input(initial_arg2.take(), target_mkv.parent()) {
                Ok(Some(path)) => break Some(path),
                Ok(None) => {
                    ui::print_warning("Proses dibatalkan. Kembali ke pemilihan Video Target.");
                    break None;
                }
                Err(e) => {
                    ui::print_error(&e);
                }
            }
        };

        let Some(sub_source) = sub_source else {
            continue;
        };

        ui::print_info(&format!("Sumber Subtitle: {}", sub_source.display()));

        let source_ext = sub_source
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_lowercase();

        let mut temp_extracted_file: Option<PathBuf> = None;
        let mut source_mkv_for_fonts: Option<PathBuf> = None;
        let mut extra_source_subs: Vec<jinwoosub::types::MkvTrack> = Vec::new();
        let mut loaded_srt_entries: Option<Vec<jinwoosub::types::SrtEntry>> = None;
        let mut loaded_ass_content: Option<String> = None;
        let resolved_lang: (String, String, bool);

        if source_ext == "mkv" {
            ui::print_step("Menganalisis seluruh trek subtitle di dalam video sumber MKV...");
            let subtitle_tracks = match mkv::inspect_mkv(&mkvmerge_bin, &sub_source) {
                Ok(tracks) => tracks,
                Err(e) => {
                    ui::print_error(&e);
                    continue;
                }
            };

            let selected_track = match mkv::select_combine_source_subtitle_track(&subtitle_tracks) {
                Ok(t) => t,
                Err(e) => {
                    ui::print_error(&e);
                    continue;
                }
            };

            let selected_is_id =
                mkv::is_indonesian_language(&selected_track) || mkv::is_kuramanime_track(&selected_track);
            let is_kurama = mkv::is_kuramanime_mkv(&sub_source, &subtitle_tracks, &selected_track);
            if is_kurama {
                ui::print_info("Sumber terdeteksi sebagai Kuramanime: Hanya mengambil subtitle Indonesia & font attachments.");
            } else if selected_is_id {
                extra_source_subs =
                    mkv::get_non_indonesian_subtitle_tracks(&subtitle_tracks, selected_track.id);
                if extra_source_subs.is_empty() {
                    ui::print_info("Sumber terdeteksi sebagai Non-Kuramanime (tidak ada trek subtitle tambahan selain Bahasa Indonesia).");
                } else {
                    ui::print_info(&format!(
                        "Sumber terdeteksi sebagai Non-Kuramanime: Ditemukan {} trek subtitle selain Bahasa Indonesia yang akan ikut disalin ke video tujuan.",
                        extra_source_subs.len()
                    ));
                }
            }

            let sub_format = mkv::detect_subtitle_format(&selected_track);
            let ext = match sub_format {
                SubtitleFormat::Ass => "ass",
                SubtitleFormat::Srt => "srt",
            };

            let temp_sub_path = temp_dir.join(format!(
                "temp_combine_{}_track{}.{}",
                target_base_name, selected_track.id, ext
            ));

            ui::print_step(&format!(
                "Mengekstrak Track ID {} (format .{}) ke file sementara...",
                selected_track.id, ext
            ));

            if let Err(e) = mkv::extract_track(
                &mkvextract_bin,
                &sub_source,
                selected_track.id,
                &temp_sub_path,
            ) {
                ui::print_error(&format!("Gagal mengekstrak subtitle: {}", e));
                continue;
            }
            ui::print_success("Ekstraksi subtitle berhasil!");

            let content = match srt::read_subtitle_file_lossy(&temp_sub_path) {
                Ok(c) => c,
                Err(e) => {
                    ui::print_error(&format!("Gagal membaca file subtitle sementara: {}", e));
                    let _ = fs::remove_file(&temp_sub_path);
                    continue;
                }
            };

            temp_extracted_file = Some(temp_sub_path);
            source_mkv_for_fonts = Some(sub_source.clone());

            if sub_format == SubtitleFormat::Srt {
                let entries = srt::parse_srt(&content);
                if entries.is_empty() {
                    ui::print_error("File .srt hasil ekstraksi kosong atau format timecode tidak valid!");
                    continue;
                }
                if selected_is_id && !selected_track.properties.forced_track {
                    resolved_lang = ("id".to_string(), "Bahasa Indonesia".to_string(), false);
                } else {
                    let eff_code = mkv::resolve_effective_subtitle_language(&selected_track);
                    let det = if eff_code.eq_ignore_ascii_case("und") {
                        let line_refs: Vec<&str> = entries.iter().map(|e| e.text.as_str()).collect();
                        mkv::detect_subtitle_language_from_content(&sub_source, None, &line_refs)
                    } else {
                        DetectedSubtitleLang {
                            display_name: mkv::get_track_language_display_name(
                                Some(&mkvmerge_bin),
                                &selected_track.properties,
                            ),
                            lang_code: eff_code,
                            is_forced: selected_track.properties.forced_track,
                            is_confident: true,
                            summary: "Metadata track MKV sumber".to_string(),
                        }
                    };
                    resolved_lang = confirm_detected_language(&mkvmerge_bin, det);
                }
                loaded_srt_entries = Some(entries);
            } else {
                if !content.contains("[Events]") {
                    ui::print_error("File .ass hasil ekstraksi tidak valid (tidak ditemukan seksi [Events]).");
                    continue;
                }
                if selected_is_id && !selected_track.properties.forced_track {
                    resolved_lang = ("id".to_string(), "Bahasa Indonesia".to_string(), false);
                } else {
                    let eff_code = mkv::resolve_effective_subtitle_language(&selected_track);
                    let det = if eff_code.eq_ignore_ascii_case("und") {
                        let parsed = ass::parse_ass(&content);
                        let line_refs: Vec<&str> =
                            parsed.dialogues.iter().map(|d| d.clean_text.as_str()).collect();
                        mkv::detect_subtitle_language_from_content(&sub_source, None, &line_refs)
                    } else {
                        DetectedSubtitleLang {
                            display_name: mkv::get_track_language_display_name(
                                Some(&mkvmerge_bin),
                                &selected_track.properties,
                            ),
                            lang_code: eff_code,
                            is_forced: selected_track.properties.forced_track,
                            is_confident: true,
                            summary: "Metadata track MKV sumber".to_string(),
                        }
                    };
                    resolved_lang = confirm_detected_language(&mkvmerge_bin, det);
                }
                loaded_ass_content = Some(content);
            }
        } else if source_ext == "srt" {
            ui::print_step("Membaca dan mendeteksi bahasa file subtitle .srt...");
            let content = match srt::read_subtitle_file_lossy(&sub_source) {
                Ok(c) => c,
                Err(e) => {
                    ui::print_error(&format!("Gagal membaca file .srt: {}", e));
                    continue;
                }
            };
            let entries = srt::parse_srt(&content);
            if entries.is_empty() {
                ui::print_error("File .srt kosong atau tidak memiliki entri timecode yang valid!");
                continue;
            }
            ui::print_info(&format!("Ditemukan {} baris subtitle SubRip (.srt).", entries.len()));
            let line_refs: Vec<&str> = entries.iter().map(|e| e.text.as_str()).collect();
            let detected = mkv::detect_subtitle_language_from_content(&sub_source, None, &line_refs);
            resolved_lang = confirm_detected_language(&mkvmerge_bin, detected);
            loaded_srt_entries = Some(entries);
        } else {
            // source_ext == "ass"
            ui::print_step("Membaca dan mendeteksi bahasa file subtitle .ass...");
            let content = match srt::read_subtitle_file_lossy(&sub_source) {
                Ok(c) => c,
                Err(e) => {
                    ui::print_error(&format!("Gagal membaca file .ass: {}", e));
                    continue;
                }
            };
            if !content.contains("[Events]") {
                ui::print_error("File .ass tidak valid (tidak ditemukan seksi [Events]).");
                continue;
            }
            let parsed = ass::parse_ass(&content);
            let ass_title = parsed.script_info.iter().find_map(|l| {
                let t = l.trim();
                if t.to_lowercase().starts_with("title:") {
                    t.split_once(':').map(|(_, v)| v.trim().to_string())
                } else {
                    None
                }
            });
            let line_refs: Vec<&str> =
                parsed.dialogues.iter().map(|d| d.clean_text.as_str()).collect();
            let detected = mkv::detect_subtitle_language_from_content(
                &sub_source,
                ass_title.as_deref(),
                &line_refs,
            );
            resolved_lang = confirm_detected_language(&mkvmerge_bin, detected);
            loaded_ass_content = Some(content);
        }

        let (final_lang_code, final_track_name, final_is_forced) = resolved_lang;
        let final_is_indonesian = mkv::is_indonesian_code(&final_lang_code);
        let lang_display = mkv::get_language_display_name(Some(&mkvmerge_bin), &final_lang_code);
        let title_label = if final_is_forced {
            format!("{} (Forced)", lang_display)
        } else if final_is_indonesian {
            "Bahasa Indonesia".to_string()
        } else {
            lang_display.clone()
        };
        let ass_options = if final_is_forced {
            JinwooAssOptions::style_only(&title_label)
        } else if final_is_indonesian {
            JinwooAssOptions::indonesian()
        } else {
            JinwooAssOptions::international(&title_label)
        };

        // LANGKAH 3: Pemrosesan Subtitle (Title, Styling, Watermark & Branding Fleksibel)
        ui::print_step("Memproses subtitle sesuai standar JinwooStream:");
        ui::print_info(&format!("- Mengubah Title -> '{}'", ass_options.title));
        ui::print_info(&format!(
            "- Bahasa MKV Target: '{}' | Track Name: '{}'{}",
            final_lang_code,
            final_track_name,
            if final_is_forced { " [Forced]" } else { "" }
        ));
        ui::print_info("- Membersihkan watermark Kuramanime & mengganti URL ke 'v1.jinwoostream.lol'");
        ui::print_info("- Mempertahankan/memasang styling, font, efek karaoke, dan typesetting ASS");
        if final_is_forced {
            ui::print_info("- Mode Forced: tanpa dialog branding pembuka & ending credits");
        } else if final_is_indonesian {
            ui::print_info("- Mode Indonesia: branding pembuka Indonesia & kredit 'Terjemahan Bahasa Indonesia & Encode oleh'");
        } else {
            ui::print_info("- Mode Global: branding pembuka Inggris ('Presented by...') & kredit 'JINWOOSTREAM'");
        }

        let sanitized_ass_res = if let Some(ref entries) = loaded_srt_entries {
            ass::srt_to_jinwoostream_ass_with_options(entries, &[], &ass_options)
        } else if let Some(ref raw_ass) = loaded_ass_content {
            ass::process_existing_ass_with_options(raw_ass, &ass_options)
        } else {
            Err("Konten subtitle tidak ditemukan!".to_string())
        };

        let sanitized_ass_content = match sanitized_ass_res {
            Ok(c) => c,
            Err(e) => {
                ui::print_error(&format!("Gagal memproses subtitle: {}", e));
                if let Some(ref p) = temp_extracted_file {
                    let _ = fs::remove_file(p);
                }
                continue;
            }
        };

        let temp_final_ass = temp_dir.join(format!(
            "{}_combine_{}.ass",
            target_base_name, final_lang_code
        ));
        if let Err(e) = fs::write(&temp_final_ass, &sanitized_ass_content) {
            ui::print_error(&format!(
                "Gagal menyimpan file subtitle sementara: {}",
                e
            ));
            if let Some(ref p) = temp_extracted_file {
                let _ = fs::remove_file(p);
            }
            continue;
        }

        // LANGKAH 4: Dialog Pemilihan Lokasi Simpan Video MKV Baru (Explorer / Zenity / KDialog Save As)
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

        let default_mkv_name = if target_base_name.starts_with("JinwooStream_") {
            format!("{}.mkv", target_base_name)
        } else {
            format!("JinwooStream_{}.mkv", target_base_name)
        };
        let initial_dir = target_mkv.parent();

        ui::print_step("Membuka dialog penyimpanan ('Save As')...");
        ui::print_info("Pilih folder tujuan dan nama file video MKV baru (seperti HandBrake).");

        let selected_save_path =
            file_dialog::pick_save_mkv_dialog(&default_mkv_name, initial_dir);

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
                if choice.starts_with("1") {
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
                } else if choice.starts_with("2") {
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

        // LANGKAH 5: Multiplexing Video dengan mkvmerge
        if let Some(final_mkv_path) = final_mkv_path_opt {
            if let Some(parent) = final_mkv_path.parent() {
                let _ = fs::create_dir_all(parent);
            }

            let exclude_target_sub_ids = prompt_exclude_matching_target_subs(
                &mkvmerge_bin,
                &target_mkv,
                &final_lang_code,
                &lang_display,
            );

            let audio_language_overrides =
                mkv::prompt_undetermined_audio_overrides_for_mkv(&mkvmerge_bin, &target_mkv);

            let combine_cfg = CombinedSubtitleConfig {
                language_code: final_lang_code.clone(),
                track_name: final_track_name.clone(),
                is_forced: final_is_forced,
                exclude_target_sub_ids,
                audio_language_overrides,
            };

            match mkv::mux_combine_video_with_config(
                &mkvmerge_bin,
                &target_mkv,
                source_mkv_for_fonts.as_deref(),
                &extra_source_subs,
                &combine_cfg,
                &temp_final_ass,
                &final_mkv_path,
            ) {
                Ok(_) => {
                    println!();
                    ui::print_success("PENGGABUNGAN SUBTITLE & VIDEO TARGET MKV BERHASIL 100%!");
                    println!(
                        "{} Video MKV Baru: {}",
                        "[V]".green().bold(),
                        final_mkv_path.display().to_string().cyan().bold()
                    );
                    if let Ok(meta) = fs::metadata(&final_mkv_path) {
                        let mb = meta.len() as f64 / (1024.0 * 1024.0);
                        println!("{} Ukuran File: {:.2} MB", "[i]".blue().bold(), mb);
                    }
                    ui::print_info(&format!(
                        "Subtitle {} [{}] telah digabungkan langsung ke dalam MKV (file .ass sementara otomatis dibersihkan).",
                        final_track_name, final_lang_code
                    ));
                }
                Err(e) => {
                    ui::print_error(&format!("Gagal melakukan multiplexing MKV: {}", e));
                    let fallback_ass = final_mkv_path.with_extension("ass");
                    let _ = fs::write(&fallback_ass, &sanitized_ass_content);
                    ui::print_info(&format!(
                        "File subtitle .ass cadangan disimpan di: {}",
                        fallback_ass.display()
                    ));
                }
            }
        } else {
            // Pengguna memilih lewati muxing MKV
            let save_dir = target_mkv.parent().unwrap_or(&output_dir);
            let standalone_ass =
                save_dir.join(format!("{}_{}.ass", target_base_name, final_lang_code));
            if let Err(e) = fs::write(&standalone_ass, &sanitized_ass_content) {
                ui::print_error(&format!("Gagal menyimpan file subtitle: {}", e));
            } else {
                ui::print_success(&format!(
                    "File subtitle .ass mandiri tersimpan di: {}",
                    standalone_ass.display().to_string().cyan().bold()
                ));
            }
        }

        // LANGKAH 6: Pembersihan File Sementara (.ass & .srt)
        if let Some(ref p) = temp_extracted_file {
            let _ = fs::remove_file(p);
        }
        let _ = fs::remove_file(&temp_final_ass);

        println!();

        // Prompt melanjutkan
        let continue_prompt =
            "Tekan [Enter] untuk memproses file MKV lain (atau ketik 'q' untuk keluar): ";
        let continue_ans = ask_text(continue_prompt, None);

        let trimmed_cmd = continue_ans.trim().to_lowercase();
        if trimmed_cmd == "q" || trimmed_cmd == "exit" || trimmed_cmd == "keluar" {
            println!("Sampai jumpa!");
            break;
        }
    }
}
