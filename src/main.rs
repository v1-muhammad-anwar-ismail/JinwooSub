use std::fs;
use std::path::PathBuf;
use colored::Colorize;
use inquire::Text;

use jinwoosub::ass;
use jinwoosub::mkv;
use jinwoosub::srt;
use jinwoosub::translator;
use jinwoosub::types::{self, SubtitleFormat};
use jinwoosub::ui;

fn main() {
    ui::print_banner();

    // Cari tool binary mkvmerge & mkvextract di awal
    let mkvmerge_bin = match mkv::find_tool("mkvmerge") {
        Ok(p) => p,
        Err(e) => {
            ui::print_error(&e);
            wait_for_exit();
            return;
        }
    };

    let mkvextract_bin = match mkv::find_tool("mkvextract") {
        Ok(p) => p,
        Err(e) => {
            ui::print_error(&e);
            wait_for_exit();
            return;
        }
    };

    // Direktori kerja dan folder temp fisik
    let current_dir = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let temp_dir = current_dir.join("temp_sub");
    let _ = fs::create_dir_all(&temp_dir);
    let temp_styles_file = temp_dir.join("ass_styles_info.tmp");

    // Folder output
    let output_dir = current_dir.join("output_sub");
    let _ = fs::create_dir_all(&output_dir);

    // Loop utama agar pengguna tidak perlu membuka kembali aplikasi .exe
    let mut initial_arg = std::env::args().nth(1);

    loop {
        println!("{}", "------------------------------------------------------------".dimmed());
        
        let mkv_path = match get_mkv_input(initial_arg.take()) {
            Ok(Some(path)) => path,
            Ok(None) => {
                println!("Keluar dari aplikasi.");
                break;
            }
            Err(e) => {
                ui::print_error(&e);
                continue;
            }
        };

        ui::print_info(&format!("Memproses file: {}", mkv_path.display()));

        // 1. Analisis trek subtitle di dalam MKV
        ui::print_step("Menganalisis seluruh trek subtitle di dalam file MKV...");
        let subtitle_tracks = match mkv::inspect_mkv(&mkvmerge_bin, &mkv_path) {
            Ok(tracks) => tracks,
            Err(e) => {
                ui::print_error(&e);
                continue;
            }
        };

        // 2. Pilih trek: Deteksi otomatis bahasa Inggris murni atau prompt interaktif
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

        // 3. Ekstraksi trek subtitle yang dipilih
        let temp_extracted_file = temp_dir.join(format!("extracted_track_{}.{}", selected_track.id, sub_ext));

        ui::print_step(&format!(
            "Mengekstrak Track ID {} (format .{}) ke file sementara...",
            selected_track.id, sub_ext
        ));

        if let Err(e) = mkv::extract_track(&mkvextract_bin, &mkv_path, selected_track.id, &temp_extracted_file) {
            ui::print_error(&e);
            continue;
        }
        ui::print_success("Ekstraksi subtitle berhasil!");

        // 4. Penanganan format awal & pengelolaan wadah temp
        let extracted_content = match srt::read_subtitle_file_lossy(&temp_extracted_file) {
            Ok(c) => c,
            Err(e) => {
                ui::print_error(&format!("Gagal membaca file subtitle hasil ekstraksi: {}", e));
                let _ = fs::remove_file(&temp_extracted_file);
                continue;
            }
        };

        let (srt_entries, ass_backup) = match sub_format {
            SubtitleFormat::Ass => {
                ui::print_step("Format .ass terdeteksi: Menyimpan Styles & Script Info ke wadah temp...");
                let ass_file = ass::parse_ass(&extracted_content);

                // Tulis Styles & Script Info (dan Aegisub Garbage bila ada) ke file temp fisik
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
                let _ = fs::write(&temp_styles_file, temp_data);

                ui::print_success(&format!(
                    "Styles, Script Info & Aegisub Garbage berhasil disimpan di: {}",
                    temp_styles_file.display()
                ));

                let srt_entries = ass::ass_dialogues_to_srt_entries(&ass_file.dialogues);
                ui::print_info(&format!("Ditemukan {} baris dialog untuk dikonversi ke SubRip (.srt).", srt_entries.len()));
                (srt_entries, Some(ass_file))
            }
            SubtitleFormat::Srt => {
                ui::print_info("Format .srt (SubRip) terdeteksi.");
                // Kosongkan wadah temp fisik untuk menandai file asal adalah .srt
                let _ = fs::write(&temp_styles_file, "");
                ui::print_info(&format!(
                    "Wadah temp dikosongkan (0 bytes): {}",
                    temp_styles_file.display()
                ));

                let srt_entries = srt::parse_srt(&extracted_content);
                ui::print_info(&format!("Ditemukan {} baris subtitle SubRip (.srt).", srt_entries.len()));
                (srt_entries, None)
            }
        };

        // 5. Unggah dan terjemahkan via SubtitleCat
        let original_srt_str = srt::entries_to_srt(&srt_entries);
        let base_name = mkv_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("subtitle");

        let translator = translator::Translator::new();

        ui::print_step("Mengunggah subtitle ke situs SubtitleCat (https://subtitlecat.com)...");
        translator.notify_subtitlecat_orig(base_name, &original_srt_str);

        ui::print_step("Memulai proses alih bahasa ke BAHASA INDONESIA...");
        let translated_texts = match translator.translate_entries(&srt_entries) {
            Ok(texts) => texts,
            Err(e) => {
                ui::print_error(&format!("Terjadi kesalahan saat translasi: {}", e));
                continue;
            }
        };

        // 6. Daftarkan dan unduh hasil terjemahan dari SubtitleCat
        let translated_srt_str = {
            let mut final_entries = Vec::new();
            for (i, entry) in srt_entries.iter().enumerate() {
                let trans_text = translated_texts.get(i).cloned().unwrap_or_else(|| entry.text.clone());
                final_entries.push(types::SrtEntry {
                    index: entry.index,
                    start: entry.start.clone(),
                    end: entry.end.clone(),
                    text: trans_text,
                });
            }
            srt::entries_to_srt(&final_entries)
        };

        ui::print_step("Mendaftarkan dan mengunduh hasil terjemahan SubRip dari SubtitleCat...");
        let _ = translator.upload_and_fetch_from_subtitlecat(base_name, &translated_srt_str);
        ui::print_success("Hasil translasi SubRip (.srt) dari SubtitleCat siap diproses!");

        ui::print_step("Menganalisis hasil translasi & menerapkan aturan MAKSIMAL 2 BARIS per dialog...");

        // 7. Deteksi file temp: Periksa apakah temp kosong atau ada isinya
        ui::print_step(&format!(
            "Mendeteksi wadah file temp di '{}'...",
            temp_styles_file.display()
        ));

        let temp_has_content = fs::read_to_string(&temp_styles_file)
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false);

        let final_content = if temp_has_content && ass_backup.is_some() {
            // Wadah temp ADA ISINYA -> Asal file adalah .ass
            ui::print_success("Wadah temp TERISI: Format asal adalah .ass!");
            ui::print_info("- Memulihkan seluruh [Script Info] lengkap (PlayResX, PlayResY, ScriptType, dll.)");
            ui::print_info("- Mengubah Title -> 'Bahasa Indonesia - JinwooStream'");
            ui::print_info("- Memulihkan seluruh [V4+ Styles] asli dan menambahkan 'Style: Credits' di baris paling bawah");
            let ass_file = ass_backup.unwrap();
            if !ass_file.aegisub_garbage.is_empty() {
                ui::print_info("- Mempertahankan pengaturan [Aegisub Project Garbage] asli");
            }
            ui::print_info("- Menerapkan aturan maksimal 2 baris pada setiap baris dialog");
            ui::print_info("- Menganalisis timer baris dialog Default/main paling akhir untuk mencegah crash player");

            let reconstructed = match ass::reconstruct_ass(ass_file, &translated_texts) {
                Ok(content) => content,
                Err(e) => {
                    ui::print_error(&format!("Gagal merekonstruksi file .ass: {}", e));
                    continue;
                }
            };
            reconstructed
        } else {
            // Wadah temp KOSONG -> Asal file adalah .srt
            ui::print_info("Wadah temp KOSONG: Format asal adalah SubRip (.srt)");
            ui::print_step("Mengonversi SubRip ke format .ass berstandar JinwooStream...");
            ui::print_info("- Memasang [Script Info] lengkap dengan resolusi PlayResX: 640, PlayResY: 360");
            ui::print_info("- Memasang Title -> 'Bahasa Indonesia - JinwooStream'");
            ui::print_info("- Memasang [V4+ Styles] lengkap dan menambahkan 'Style: Credits' di baris paling bawah");
            ui::print_info("- Menerapkan aturan maksimal 2 baris pada setiap baris dialog");
            ui::print_info("- Menganalisis timer baris dialog Default paling akhir untuk mencegah crash player");

            let ass_from_srt = match ass::srt_to_jinwoostream_ass(&srt_entries, &translated_texts) {
                Ok(content) => content,
                Err(e) => {
                    ui::print_error(&format!("Gagal mengonversi ke format .ass: {}", e));
                    continue;
                }
            };
            ass_from_srt
        };

        // Ekstrak baris credits terakhir untuk konfirmasi visual ke user
        if let Some(last_line) = final_content.lines().last() {
            if last_line.contains("Credits,Credits") {
                ui::print_success(&format!("Baris Kredit Dinamis Terpasang di Baris Terbawah:\n    {}", last_line.cyan()));
            }
        }

        // 8. Input Nama File Output dari User
        let default_output_name = format!("{}_ind.ass", base_name);
        let output_name_prompt = format!("Masukkan nama file output (default: {}): ", default_output_name);

        let user_output_name = Text::new(&output_name_prompt)
            .with_default(&default_output_name)
            .prompt()
            .unwrap_or(default_output_name);

        let clean_output_name = if user_output_name.ends_with(".ass") {
            user_output_name
        } else {
            format!("{}.ass", user_output_name.trim_end_matches('.'))
        };

        let final_output_path = output_dir.join(&clean_output_name);

        if let Err(e) = fs::write(&final_output_path, &final_content) {
            ui::print_error(&format!("Gagal menyimpan file ke {}: {}", final_output_path.display(), e));
            continue;
        }

        // Bersihkan file ekstraksi sementara
        let _ = fs::remove_file(&temp_extracted_file);

        println!();
        ui::print_success("PROSES TRANSLASI & PENGKODEAN SELESAI!");
        println!(
            "{} File subtitle .ass tersimpan di: {}",
            "[V]".green().bold(),
            final_output_path.display().to_string().cyan().bold()
        );
        println!();

        // Tanya apakah ingin memproses file lagi
        let continue_prompt = Text::new("Tekan [Enter] untuk memproses file MKV lain (atau ketik 'q' untuk keluar): ")
            .prompt()
            .unwrap_or_default();

        let trimmed_cmd = continue_prompt.trim().to_lowercase();
        if trimmed_cmd == "q" || trimmed_cmd == "exit" || trimmed_cmd == "keluar" {
            println!("Sampai jumpa!");
            break;
        }
    }
}

/// Mendapatkan input file MKV dari argumen atau prompt terminal
fn get_mkv_input(initial_arg: Option<String>) -> Result<Option<PathBuf>, String> {
    if let Some(arg) = initial_arg {
        let clean = clean_path_input(&arg);
        let path = PathBuf::from(&clean);
        if path.exists() {
            return Ok(Some(path));
        }
    }

    loop {
        let input = Text::new("Masukkan path file video .mkv (drag & drop file ke sini, atau 'q' untuk keluar): ")
            .prompt()
            .map_err(|e| format!("Gagal membaca input: {}", e))?;

        let clean = clean_path_input(&input);
        if clean.eq_ignore_ascii_case("q") || clean.eq_ignore_ascii_case("exit") || clean.eq_ignore_ascii_case("keluar") {
            return Ok(None);
        }

        if clean.is_empty() {
            println!("Path tidak boleh kosong, silakan coba lagi.");
            continue;
        }

        let path = PathBuf::from(&clean);
        if !path.exists() {
            println!("File tidak ditemukan di '{}', silakan periksa kembali path file.", clean);
            continue;
        }

        if let Some(ext) = path.extension() {
            if ext.to_string_lossy().to_lowercase() != "mkv" {
                println!("Peringatan: File bukan berekstensi .mkv, tetap dilanjutkan...");
            }
        }

        return Ok(Some(path));
    }
}

/// Membersihkan tanda kutip ganda/tunggal jika pengguna melakukan drag-and-drop file ke terminal
fn clean_path_input(input: &str) -> String {
    let mut s = input.trim();
    if (s.starts_with('"') && s.ends_with('"')) || (s.starts_with('\'') && s.ends_with('\'')) {
        s = &s[1..s.len() - 1];
    }
    s.trim().to_string()
}

fn wait_for_exit() {
    if std::env::var("NO_WAIT").is_err() {
        println!("{}", "Tekan [Enter] untuk menutup aplikasi...".dimmed());
        let mut buf = String::new();
        let _ = std::io::stdin().read_line(&mut buf);
    }
}
