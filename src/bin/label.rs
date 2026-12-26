use colored::Colorize;
use std::fs;
use std::path::{Path, PathBuf};

use jinwoosub::mkv;
use jinwoosub::types::MkvTrack;
use jinwoosub::ui;

fn print_label_banner() {
    println!(
        "{}",
        "============================================================"
            .cyan()
            .bold()
    );
    println!(
        "{}",
        "         JINWOO LABEL - MKV TRACK LABELER & BRANDING        "
            .yellow()
            .bold()
    );
    println!(
        "{}",
        "   Pelabelan Track Multi-Sub Nyaa + ASS Styling & Branding  "
            .white()
    );
    println!(
        "{}",
        "      Bahasa Indonesia Default + Branding Global Multi-Sub  "
            .dimmed()
    );
    println!(
        "{}",
        "============================================================"
            .cyan()
            .bold()
    );
    println!();
}

fn print_track_plan_summary(
    mkvmerge_bin: &Path,
    video_tracks: &[&MkvTrack],
    audio_tracks: &[&MkvTrack],
    default_audio_id: Option<u64>,
    sub_tracks: &[&MkvTrack],
    default_sub_id: Option<u64>,
) {
    ui::print_step("Rencana pelabelan & branding trek MKV:");

    for (i, v) in video_tracks.iter().enumerate() {
        if i == 0 {
            ui::print_info(&format!(
                "- Video ID {} -> Name: 'JinwooStream' [Default: Ya]",
                v.id
            ));
        } else {
            ui::print_info(&format!("- Video ID {} -> [Default: Tidak]", v.id));
        }
    }

    let has_ja_audio = audio_tracks.iter().any(|t| mkv::is_japanese_language(t));
    for a in audio_tracks {
        let name = mkv::resolve_labeled_track_name(Some(mkvmerge_bin), a);
        let is_def = Some(a.id) == default_audio_id;
        let def_str = if is_def {
            if mkv::is_japanese_language(a) || !has_ja_audio {
                "Ya, dipindah tepat di bawah Video"
            } else {
                "Ya (dipindah setelah Audio Japanese)"
            }
        } else if mkv::is_japanese_language(a) {
            "Tidak (dipindah tepat di bawah Video)"
        } else {
            "Tidak"
        };
        ui::print_info(&format!(
            "- Audio ID {} [{}] -> Name: '{}' [Default: {}]",
            a.id,
            mkv::resolve_effective_subtitle_language(a),
            name,
            def_str
        ));
    }

    let text_count = sub_tracks
        .iter()
        .filter(|s| mkv::is_supported_text_subtitle(s))
        .count();
    let binary_count = sub_tracks.len().saturating_sub(text_count);
    let forced_count = sub_tracks
        .iter()
        .filter(|s| s.properties.forced_track)
        .count();
    let has_indonesian = sub_tracks
        .iter()
        .any(|s| mkv::is_indonesian_language(s) || mkv::is_kuramanime_track(s));

    ui::print_info(&format!(
        "- Subtitle ditemukan: {} trek teks (.srt/.ass) + {} trek non-teks (PGS/VobSub)",
        text_count, binary_count
    ));
    if forced_count > 0 {
        ui::print_info(&format!(
            "- Track Forced terdeteksi ({} trek): diberi Title & ASS Style tanpa branding/credits",
            forced_count
        ));
    }

    if !has_indonesian && !sub_tracks.is_empty() {
        ui::print_warning(
            "Tidak ditemukan trek Bahasa Indonesia pada video ini; default subtitle dialihkan ke kandidat terbaik.",
        );
    }

    for s in sub_tracks {
        let name = mkv::resolve_labeled_track_name(Some(mkvmerge_bin), s);
        let lang = mkv::resolve_effective_subtitle_language(s);
        let is_def = Some(s.id) == default_sub_id;
        let mode_tag = if !mkv::is_supported_text_subtitle(s) {
            "Salin Utuh (Non-Teks)"
        } else if s.properties.forced_track {
            "ASS Style Only (Forced)"
        } else if mkv::is_indonesian_language(s) || mkv::is_kuramanime_track(s) {
            if mkv::is_dubtitle_track(s) {
                "ASS Style + Branding ID (Dubtitle)"
            } else {
                "ASS Style + Branding ID"
            }
        } else if mkv::is_sdh_track(s) {
            "ASS Style + Branding Global (SDH)"
        } else if mkv::is_dubtitle_track(s) {
            "ASS Style + Branding Global (Dubtitle)"
        } else {
            "ASS Style + Branding Global"
        };
        ui::print_info(&format!(
            "  * Sub ID {:>2} [{}] -> Name: '{}' | Default: {} | {}",
            s.id,
            lang,
            name,
            if is_def { "YA" } else { "Tidak" },
            mode_tag
        ));
    }
}

fn resolve_cli_output_path(
    out_arg: Option<String>,
    input_mkv: &Path,
    current_dir: &Path,
) -> Option<PathBuf> {
    if let Some(raw) = out_arg {
        let clean = raw.trim().trim_matches('"').trim_matches('\'').trim();
        if !clean.is_empty() {
            let p = PathBuf::from(clean);
            let mut resolved = if p.is_absolute() {
                p
            } else {
                current_dir.join(p)
            };
            if resolved.extension().is_none() {
                resolved.set_extension("mkv");
            }
            return Some(resolved);
        }
    }
    ui::prompt_save_mkv_path(input_mkv, current_dir)
}

fn process_single_video(
    mkvmerge_bin: &Path,
    mkvextract_bin: &Path,
    current_dir: &Path,
    input_mkv: &Path,
    cli_out_arg: Option<String>,
) -> Result<(), String> {
    ui::print_info(&format!("Video Input: {}", input_mkv.display()));
    ui::print_step("Menganalisis seluruh trek video, audio, dan subtitle MKV...");

    let mut all_tracks = mkv::inspect_all_tracks(mkvmerge_bin, input_mkv)?;
    let audio_overrides =
        mkv::prompt_and_apply_undetermined_audio_languages(mkvmerge_bin, &mut all_tracks);

    let video_tracks: Vec<&MkvTrack> = all_tracks
        .iter()
        .filter(|t| t.track_type.eq_ignore_ascii_case("video"))
        .collect();
    let audio_tracks: Vec<&MkvTrack> = all_tracks
        .iter()
        .filter(|t| t.track_type.eq_ignore_ascii_case("audio"))
        .collect();
    let sub_tracks: Vec<&MkvTrack> = all_tracks
        .iter()
        .filter(|t| t.track_type.eq_ignore_ascii_case("subtitles"))
        .collect();

    if video_tracks.is_empty() && audio_tracks.is_empty() && sub_tracks.is_empty() {
        return Err("Tidak ditemukan trek apa pun di dalam file MKV!".to_string());
    }

    let default_audio_id = mkv::select_default_audio_id(&audio_tracks);
    let default_audio_is_id = default_audio_id
        .and_then(|id| audio_tracks.iter().find(|a| a.id == id).copied())
        .map(mkv::is_indonesian_language)
        .unwrap_or(false);
    let default_sub_id =
        mkv::select_default_subtitle_id_for_label_with_audio(&sub_tracks, default_audio_is_id);

    println!();
    print_track_plan_summary(
        mkvmerge_bin,
        &video_tracks,
        &audio_tracks,
        default_audio_id,
        &sub_tracks,
        default_sub_id,
    );

    if default_audio_is_id {
        if let Some(def_sid) = default_sub_id {
            if let Some(def_sub) = sub_tracks.iter().find(|s| s.id == def_sid) {
                if mkv::is_dubtitle_track(def_sub) {
                    ui::print_success(&format!(
                        "Audio Indonesia + Subtitle Indonesia 'Dubtitle' (Sub ID {}) otomatis dipasangkan sebagai Default!",
                        def_sid
                    ));
                }
            }
        }
    }

    let temp_guard = mkv::TempDirGuard::create_unique("jinwoo_label")?;
    let text_sub_count = sub_tracks
        .iter()
        .filter(|s| mkv::is_supported_text_subtitle(s))
        .count();

    let replaced_subs = if text_sub_count > 0 {
        println!();
        ui::print_step(&format!(
            "Mengekstrak & memasang ASS Styling + Branding JinwooStream untuk {} trek subtitle...",
            text_sub_count
        ));
        let pb = ui::create_progress_bar(text_sub_count as u64, "Memproses trek subtitle...");
        let res = mkv::prepare_branded_ass_tracks_for_subset(
            mkvmerge_bin,
            mkvextract_bin,
            input_mkv,
            &sub_tracks,
            default_sub_id,
            temp_guard.path(),
            "jl",
            false,
            |done, _| pb.set_position(done as u64),
        );
        match res {
            Ok(list) => {
                pb.finish_with_message("Seluruh subtitle ASS standar JinwooStream siap!");
                list
            }
            Err(e) => {
                pb.abandon_with_message("Proses subtitle gagal");
                return Err(e);
            }
        }
    } else {
        Vec::new()
    };

    let default_binary_sub_id = default_sub_id.filter(|id| {
        !replaced_subs
            .iter()
            .any(|r| r.original_track_id == *id)
    });

    println!();
    println!(
        "{}",
        "============================================================"
            .cyan()
            .bold()
    );
    println!(
        "{}",
        "       PENYIMPANAN VIDEO MKV STANDAR JINWOOSTREAM           "
            .yellow()
            .bold()
    );
    println!(
        "{}",
        "============================================================"
            .cyan()
            .bold()
    );

    let Some(final_mkv_path) = resolve_cli_output_path(cli_out_arg, input_mkv, current_dir) else {
        ui::print_warning("Proses dibatalkan oleh pengguna sebelum penyimpanan.");
        return Ok(());
    };

    if let Some(parent) = final_mkv_path.parent() {
        let _ = fs::create_dir_all(parent);
    }

    mkv::mux_label_video_with_audio_overrides(
        mkvmerge_bin,
        input_mkv,
        &replaced_subs,
        default_binary_sub_id,
        &audio_overrides,
        &final_mkv_path,
    )?;

    println!();
    ui::print_success("PELABELAN TRACK & BRANDING MULTI-SUB JINWOOSTREAM BERHASIL 100%!");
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
        "{} trek subtitle teks berhasil di-styling/branding & seluruh file sementara otomatis dibersihkan.",
        replaced_subs.len()
    ));

    Ok(())
}

fn main() {
    ui::init_ctrl_c_handler();
    print_label_banner();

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

    let mut initial_arg = std::env::args().nth(1);
    let mut initial_out_arg = std::env::args().nth(2);
    let single_shot_cli = initial_arg.is_some() && initial_out_arg.is_some();

    loop {
        println!(
            "{}",
            "------------------------------------------------------------".dimmed()
        );

        let input_mkv = match ui::prompt_open_mkv_input(initial_arg.take()) {
            Ok(Some(path)) => path,
            Ok(None) => {
                println!("Keluar dari aplikasi JinwooLabel.");
                break;
            }
            Err(e) => {
                ui::print_error(&e);
                if single_shot_cli {
                    std::process::exit(1);
                }
                continue;
            }
        };

        if let Err(e) = process_single_video(
            &mkvmerge_bin,
            &mkvextract_bin,
            &current_dir,
            &input_mkv,
            initial_out_arg.take(),
        ) {
            ui::print_error(&e);
            if single_shot_cli {
                std::process::exit(1);
            }
        }

        if single_shot_cli {
            break;
        }

        println!();
        let continue_ans = ui::ask_text(
            "Tekan [Enter] untuk memproses file MKV lain (atau ketik 'q' untuk keluar): ",
            None,
        );
        let trimmed_cmd = continue_ans.trim().to_lowercase();
        if trimmed_cmd == "q" || trimmed_cmd == "exit" || trimmed_cmd == "keluar" {
            println!("Sampai jumpa!");
            break;
        }
    }
}
