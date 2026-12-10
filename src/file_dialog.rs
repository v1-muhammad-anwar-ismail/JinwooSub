use std::path::{Path, PathBuf};

#[cfg(windows)]
#[repr(C)]
#[allow(non_snake_case)]
struct OPENFILENAMEW {
    lStructSize: u32,
    hwndOwner: *mut std::ffi::c_void,
    hInstance: *mut std::ffi::c_void,
    lpstrFilter: *const u16,
    lpstrCustomFilter: *mut u16,
    nMaxCustFilter: u32,
    nFilterIndex: u32,
    lpstrFile: *mut u16,
    nMaxFile: u32,
    lpstrFileTitle: *mut u16,
    nMaxFileTitle: u32,
    lpstrInitialDir: *const u16,
    lpstrTitle: *const u16,
    Flags: u32,
    nFileOffset: u16,
    nFileExtension: u16,
    lpstrDefExt: *const u16,
    lCustData: isize,
    lpfnHook: *mut std::ffi::c_void,
    lpTemplateName: *const u16,
    pvReserved: *mut std::ffi::c_void,
    dwReserved: u32,
    FlagsEx: u32,
}

#[cfg(windows)]
#[link(name = "comdlg32")]
extern "system" {
    fn GetSaveFileNameW(lpofn: *mut OPENFILENAMEW) -> i32;
    fn GetOpenFileNameW(lpofn: *mut OPENFILENAMEW) -> i32;
}

#[cfg(windows)]
fn to_wide(s: &str) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    std::ffi::OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

#[cfg(windows)]
fn filter_to_wide(filter: &str) -> Vec<u16> {
    // filter pairs separated by '|', end with double null
    let mut out: Vec<u16> = Vec::new();
    for part in filter.split('|') {
        for c in part.encode_utf16() {
            out.push(c);
        }
        out.push(0);
    }
    out.push(0);
    out
}

/// Mengurai string filter bergaya Win32 ("Label|*.ext1;*.ext2|...") menjadi pasangan `(label, space_globs)`
pub fn parse_filter_pairs(filter: &str) -> Vec<(String, String)> {
    let parts: Vec<&str> = filter.split('|').collect();
    let mut pairs = Vec::new();
    for pair in parts.chunks_exact(2) {
        let label = pair[0].trim().to_string();
        let globs = pair[1]
            .split(';')
            .map(|g| g.trim())
            .filter(|g| !g.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        if !globs.is_empty() {
            pairs.push((label, globs));
        }
    }
    pairs
}

/// Helper internal untuk membuka dialog native Windows "Open File" tanpa duplikasi struktur OPENFILENAMEW
#[cfg(windows)]
fn run_open_file_dialog(
    filter: &str,
    title: &str,
    def_ext: &str,
    initial_dir: Option<&Path>,
) -> Option<PathBuf> {
    let filter_wide = filter_to_wide(filter);
    let title_wide = to_wide(title);
    let def_ext_wide = to_wide(def_ext);

    let mut file_buf = vec![0u16; 1024];
    let initial_dir_wide = initial_dir.map(|p| to_wide(&p.to_string_lossy()));

    let mut ofn: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    ofn.lpstrFilter = filter_wide.as_ptr();
    ofn.lpstrFile = file_buf.as_mut_ptr();
    ofn.nMaxFile = file_buf.len() as u32;
    ofn.lpstrTitle = title_wide.as_ptr();
    ofn.lpstrDefExt = def_ext_wide.as_ptr();
    ofn.Flags = 0x00080000 | 0x00001000 | 0x00000800 | 0x00000008; // OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR

    if let Some(ref dir) = initial_dir_wide {
        ofn.lpstrInitialDir = dir.as_ptr();
    }

    let ret = unsafe { GetOpenFileNameW(&mut ofn) };
    if ret != 0 {
        use std::os::windows::ffi::OsStringExt;
        let len = file_buf.iter().position(|&c| c == 0).unwrap_or(file_buf.len());
        let os_str = std::ffi::OsString::from_wide(&file_buf[..len]);
        let path = PathBuf::from(os_str);
        if path.exists() {
            return Some(path);
        }
    }
    None
}

#[cfg(not(windows))]
fn has_linux_display() -> bool {
    std::env::var_os("DISPLAY").is_some() || std::env::var_os("WAYLAND_DISPLAY").is_some()
}

#[cfg(not(windows))]
fn linux_initial_dir_hint(initial_dir: Option<&Path>, default_name: Option<&str>) -> Option<String> {
    let base = initial_dir
        .filter(|d| d.is_dir())
        .map(|d| d.to_path_buf())
        .or_else(|| std::env::current_dir().ok())?;

    if let Some(name) = default_name {
        Some(base.join(name).to_string_lossy().to_string())
    } else {
        let mut s = base.to_string_lossy().to_string();
        if !s.ends_with('/') {
            s.push('/');
        }
        Some(s)
    }
}

#[cfg(not(windows))]
fn run_open_file_dialog(
    filter: &str,
    title: &str,
    _def_ext: &str,
    initial_dir: Option<&Path>,
) -> Option<PathBuf> {
    use std::process::Command;

    if !has_linux_display() {
        return None;
    }

    let pairs = parse_filter_pairs(filter);

    // 1. Coba Zenity (GTK / GNOME / XFCE / mayoritas distro Linux desktop)
    let mut z_cmd = Command::new("zenity");
    z_cmd.arg("--file-selection").arg(format!("--title={}", title));
    if let Some(hint) = linux_initial_dir_hint(initial_dir, None) {
        z_cmd.arg(format!("--filename={}", hint));
    }
    for (label, globs) in &pairs {
        z_cmd.arg(format!("--file-filter={} | {}", label, globs));
    }
    if let Ok(out) = z_cmd.output() {
        if out.status.success() {
            let picked = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !picked.is_empty() {
                let p = PathBuf::from(picked);
                if p.exists() {
                    return Some(p);
                }
            }
        }
        return None;
    }

    // 2. Fallback KDialog (KDE Plasma / Qt)
    let k_dir = initial_dir
        .filter(|d| d.is_dir())
        .map(|d| d.to_string_lossy().to_string())
        .unwrap_or_else(|| ".".to_string());
    let k_filter = pairs
        .first()
        .map(|(label, globs)| format!("{} ({})", label, globs))
        .unwrap_or_else(|| "*".to_string());
    if let Ok(out) = Command::new("kdialog")
        .args(["--getopenfilename", &k_dir, &k_filter, "--title", title])
        .output()
    {
        if out.status.success() {
            let picked = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !picked.is_empty() {
                let p = PathBuf::from(picked);
                if p.exists() {
                    return Some(p);
                }
            }
        }
    }

    None
}

/// Membuka dialog native "Open File" untuk memilih video MKV
pub fn pick_open_mkv_dialog(initial_dir: Option<&Path>) -> Option<PathBuf> {
    run_open_file_dialog(
        "Matroska Video (*.mkv)|*.mkv|Semua File (*.*)|*.*",
        "Pilih File Video MKV",
        "mkv",
        initial_dir,
    )
}

/// Membuka dialog native "Open File" untuk memilih Sumber Subtitle (MKV, ASS, atau SRT)
pub fn pick_open_subtitle_source_dialog(initial_dir: Option<&Path>) -> Option<PathBuf> {
    run_open_file_dialog(
        "File Video & Subtitle (*.mkv;*.ass;*.srt)|*.mkv;*.ass;*.srt|Matroska Video (*.mkv)|*.mkv|File Subtitle (*.ass;*.srt)|*.ass;*.srt|Semua File (*.*)|*.*",
        "Pilih File Sumber Subtitle (Video .mkv atau File .ass/.srt)",
        "mkv",
        initial_dir,
    )
}

/// Membuka dialog native "Open File" untuk input JinwooExtractSub (.mkv, .srt, .ass, atau .sup)
pub fn pick_open_extract_input_dialog(initial_dir: Option<&Path>) -> Option<PathBuf> {
    run_open_file_dialog(
        "Video & Subtitle (*.mkv;*.srt;*.ass;*.sup)|*.mkv;*.srt;*.ass;*.sup|Matroska Video (*.mkv)|*.mkv|Subtitle & PGS (*.srt;*.ass;*.sup)|*.srt;*.ass;*.sup|Semua File (*.*)|*.*",
        "Pilih File Video (.mkv) atau Subtitle (.srt / .ass / .sup)",
        "mkv",
        initial_dir,
    )
}

/// Membuka dialog native "Open File" untuk memilih file subtitle hasil konversi (.srt atau .ass)
pub fn pick_open_converted_sub_dialog(initial_dir: Option<&Path>) -> Option<PathBuf> {
    run_open_file_dialog(
        "File Subtitle (.srt;*.ass)|*.srt;*.ass|SubRip Subtitle (*.srt)|*.srt|ASS Subtitle (*.ass)|*.ass|Semua File (*.*)|*.*",
        "Pilih File Subtitle (.srt / .ass) Hasil Konversi OCR",
        "srt",
        initial_dir,
    )
}

/// Membuka dialog native "Save As" untuk memilih lokasi penyimpanan video MKV baru
pub fn pick_save_mkv_dialog(default_filename: &str, initial_dir: Option<&Path>) -> Option<PathBuf> {
    #[cfg(windows)]
    {
        let filter_wide = filter_to_wide("Matroska Video (*.mkv)|*.mkv|Semua File (*.*)|*.*");
        let title_wide = to_wide("Pilih Lokasi & Nama File Video MKV Baru");
        let def_ext_wide = to_wide("mkv");

        let mut file_buf = vec![0u16; 1024];
        let def_name_wide = to_wide(default_filename);
        let copy_len = def_name_wide.len().min(file_buf.len() - 1);
        file_buf[..copy_len].copy_from_slice(&def_name_wide[..copy_len]);

        let initial_dir_wide = initial_dir.map(|p| to_wide(&p.to_string_lossy()));

        let mut ofn: OPENFILENAMEW = unsafe { std::mem::zeroed() };
        ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
        ofn.lpstrFilter = filter_wide.as_ptr();
        ofn.lpstrFile = file_buf.as_mut_ptr();
        ofn.nMaxFile = file_buf.len() as u32;
        ofn.lpstrTitle = title_wide.as_ptr();
        ofn.lpstrDefExt = def_ext_wide.as_ptr();
        ofn.Flags = 0x00080000 | 0x00000002 | 0x00000800 | 0x00000008; // OFN_EXPLORER | OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR

        if let Some(ref dir) = initial_dir_wide {
            ofn.lpstrInitialDir = dir.as_ptr();
        }

        let ret = unsafe { GetSaveFileNameW(&mut ofn) };
        if ret != 0 {
            use std::os::windows::ffi::OsStringExt;
            let len = file_buf.iter().position(|&c| c == 0).unwrap_or(file_buf.len());
            let os_str = std::ffi::OsString::from_wide(&file_buf[..len]);
            let mut path = PathBuf::from(os_str);
            if path.extension().is_none() {
                path.set_extension("mkv");
            }
            return Some(path);
        }
    }

    #[cfg(not(windows))]
    {
        use std::process::Command;

        if !has_linux_display() {
            return None;
        }

        let mut z_cmd = Command::new("zenity");
        z_cmd
            .arg("--file-selection")
            .arg("--save")
            .arg("--confirm-overwrite")
            .arg("--title=Pilih Lokasi & Nama File Video MKV Baru")
            .arg("--file-filter=Matroska Video (*.mkv) | *.mkv")
            .arg("--file-filter=Semua File (*.*) | *");
        if let Some(hint) = linux_initial_dir_hint(initial_dir, Some(default_filename)) {
            z_cmd.arg(format!("--filename={}", hint));
        }

        if let Ok(out) = z_cmd.output() {
            if out.status.success() {
                let picked = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !picked.is_empty() {
                    let mut path = PathBuf::from(picked);
                    if path.extension().is_none() {
                        path.set_extension("mkv");
                    }
                    return Some(path);
                }
            }
            return None;
        }

        let start = linux_initial_dir_hint(initial_dir, Some(default_filename))
            .unwrap_or_else(|| default_filename.to_string());
        if let Ok(out) = Command::new("kdialog")
            .args([
                "--getsavefilename",
                &start,
                "Matroska Video (*.mkv)",
                "--title",
                "Pilih Lokasi & Nama File Video MKV Baru",
            ])
            .output()
        {
            if out.status.success() {
                let picked = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !picked.is_empty() {
                    let mut path = PathBuf::from(picked);
                    if path.extension().is_none() {
                        path.set_extension("mkv");
                    }
                    return Some(path);
                }
            }
        }
    }

    None
}
