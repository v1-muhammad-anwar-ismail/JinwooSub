use colored::*;
use indicatif::{ProgressBar, ProgressStyle};
use inquire::{Select, Text};
use std::path::{Path, PathBuf};

#[cfg(windows)]
extern "system" {
    fn SetConsoleCtrlHandler(
        handler: Option<unsafe extern "system" fn(ctrl_type: u32) -> i32>,
        add: i32,
    ) -> i32;
}

#[cfg(windows)]
unsafe extern "system" fn ctrl_c_handler(ctrl_type: u32) -> i32 {
    if ctrl_type == 0 || ctrl_type == 1 || ctrl_type == 2 {
        println!(
            "\n{}",
            "[!] Aplikasi dihentikan oleh pengguna (Ctrl+C). Sampai jumpa!"
                .yellow()
                .bold()
        );
        std::process::exit(0);
    }
    0
}

pub fn init_ctrl_c_handler() {
    #[cfg(windows)]
    unsafe {
        SetConsoleCtrlHandler(Some(ctrl_c_handler), 1);
    }
}

/// Helper input teks yang otomatis menangani Ctrl+C langsung keluar
pub fn ask_text(prompt: &str, default: Option<&str>) -> String {
    let mut builder = Text::new(prompt);
    if let Some(def) = default {
        builder = builder.with_default(def);
    }
    match builder.prompt() {
        Ok(ans) => ans,
        Err(inquire::InquireError::OperationInterrupted)
        | Err(inquire::InquireError::OperationCanceled) => {
            println!(
                "\n{}",
                "[!] Aplikasi dihentikan oleh pengguna (Ctrl+C). Sampai jumpa!"
                    .yellow()
                    .bold()
            );
            std::process::exit(0);
        }
        Err(_) => String::new(),
    }
}

/// Helper menu select yang otomatis menangani Ctrl+C langsung keluar
pub fn ask_select<T: std::fmt::Display>(prompt: &str, options: Vec<T>) -> T {
    match Select::new(prompt, options).prompt() {
        Ok(choice) => choice,
        Err(inquire::InquireError::OperationInterrupted)
        | Err(inquire::InquireError::OperationCanceled) => {
            println!(
                "\n{}",
                "[!] Aplikasi dihentikan oleh pengguna (Ctrl+C). Sampai jumpa!"
                    .yellow()
                    .bold()
            );
            std::process::exit(0);
        }
        Err(e) => {
            print_error(&format!("Gagal memilih opsi: {}", e));
            std::process::exit(1);
        }
    }
}

/// Membaca input path file MKV dari argumen, drag & drop, atau dialog Windows Explorer
pub fn prompt_open_mkv_input(initial_arg: Option<String>) -> Result<Option<PathBuf>, String> {
    let input = if let Some(arg) = initial_arg {
        arg
    } else {
        let prompt = "Masukkan path file video .mkv (drag & drop, ketik 'b' untuk browse explorer, atau 'q' untuk keluar): ";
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
            println!("[*] Membuka dialog File Manager untuk memilih file video MKV...");
            if let Some(picked) = crate::file_dialog::pick_open_mkv_dialog(None) {
                println!(
                    "{} File video dipilih: {}",
                    "[+]".green().bold(),
                    picked.display().to_string().cyan().bold()
                );
                return Ok(Some(picked));
            } else {
                print_warning("Pemilihan file melalui dialog dibatalkan.");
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
        return Err(format!("File tidak ditemukan: {}", path.display()));
    }

    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();

    if ext != "mkv" {
        return Err("File input harus berformat .mkv!".to_string());
    }

    Ok(Some(path))
}

/// Membuka dialog 'Save As' native OS (Explorer / Zenity / KDialog) dengan opsi fallback terminal jika dibatalkan
pub fn prompt_save_mkv_path(source_mkv: &Path, current_dir: &Path) -> Option<PathBuf> {
    let base_name = source_mkv
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("video_output");
    let default_mkv_name = if base_name.starts_with("JinwooStream_") {
        format!("{}.mkv", base_name)
    } else {
        format!("JinwooStream_{}.mkv", base_name)
    };
    let initial_dir = source_mkv.parent();

    print_step("Membuka dialog penyimpanan ('Save As')...");
    print_info("Pilih folder tujuan dan nama file video MKV baru (seperti HandBrake).");

    if let Some(path) = crate::file_dialog::pick_save_mkv_dialog(&default_mkv_name, initial_dir) {
        return Some(path);
    }

    print_warning("Dialog penyimpanan 'Save As' dibatalkan oleh pengguna.");
    let manual_options = vec![
        "1. Masukkan path / nama file simpan secara manual di terminal",
        "2. Gunakan lokasi default di folder video asal",
        "3. Batalkan proses penyimpanan video",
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
        } else if let Some(parent) = source_mkv.parent() {
            parent.join(p)
        } else {
            current_dir.join(p)
        };
        if resolved.extension().is_none() {
            resolved.set_extension("mkv");
        }
        Some(resolved)
    } else if choice.starts_with('2') {
        let mut def_path = if let Some(parent) = source_mkv.parent() {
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

pub fn print_banner() {
    println!("{}", "============================================================".cyan().bold());
    println!("{}", "         JINWOOSUB - MKV SUBTITLE TRANSLATOR CLI            ".yellow().bold());
    println!("{}", "     Penerjemah Subtitle MKV Otomatis ke Bahasa Indonesia    ".white());
    println!("{}", "       Powered by SubtitleCat & Google Translate Engine     ".dimmed());
    println!("{}", "============================================================".cyan().bold());
    println!();
}

pub fn print_step(step: &str) {
    println!("{} {}", "[*]".cyan().bold(), step.bold());
}

pub fn print_success(msg: &str) {
    println!("{} {}", "[+]".green().bold(), msg.green());
}

pub fn print_warning(msg: &str) {
    println!("{} {}", "[!]".yellow().bold(), msg.yellow());
}

pub fn print_error(msg: &str) {
    println!("{} {}", "[-]".red().bold(), msg.red());
}

pub fn print_info(msg: &str) {
    println!("{} {}", "[i]".blue().bold(), msg);
}

pub fn create_progress_bar(total: u64, message: &str) -> ProgressBar {
    let pb = ProgressBar::new(total);
    pb.set_style(
        ProgressStyle::default_bar()
            .template("{spinner:.green} [{elapsed_precise}] [{bar:40.cyan/blue}] {pos}/{len} ({percent}%) {msg}")
            .unwrap()
            .progress_chars("#>-"),
    );
    pb.set_message(message.to_string());
    pb
}

#[allow(dead_code)]
pub fn create_spinner(message: &str) -> ProgressBar {
    let pb = ProgressBar::new_spinner();
    pb.set_style(
        ProgressStyle::default_spinner()
            .template("{spinner:.yellow} {msg}")
            .unwrap(),
    );
    pb.set_message(message.to_string());
    pb.enable_steady_tick(std::time::Duration::from_millis(80));
    pb
}
