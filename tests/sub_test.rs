use jinwoosub::ass::{parse_ass, reconstruct_ass, ass_dialogues_to_srt_entries};
use jinwoosub::mkv::is_pure_english;
use jinwoosub::srt::{parse_srt, entries_to_srt, append_srt_credits};
use jinwoosub::types::{MkvTrack, MkvTrackProperties};

#[test]
fn test_ass_reconstruction_and_credits_timing() {
    let raw_ass = r#"[Script Info]
Title: Original Title
ScriptType: v4.00+

[V4+ Styles]
Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding
Style: Default,Arial,20,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,-1,0,0,0,100,100,0,0,1,2,1,2,10,10,10,1
Style: italics,Arial,20,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,-1,-1,0,0,100,100,0,0,1,2,1,2,10,10,10,1

[Events]
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text
Dialogue: 0,0:01:00.00,0:01:05.00,Default,Hero,0,0,0,,Hello world!
Dialogue: 0,0:22:02.09,0:22:03.36,Default,Seira,0,0,0,,I will help too!
Dialogue: 0,0:22:05.00,0:22:08.00,italics,Narrator,0,0,0,,The battle continues...
"#;

    let parsed = parse_ass(raw_ass);
    assert_eq!(parsed.dialogues.len(), 3);

    let translations = vec![
        "Halo dunia!".to_string(),
        "Aku juga akan membantu!".to_string(),
        "Pertempuran berlanjut...".to_string(),
    ];

    let reconstructed = reconstruct_ass(parsed, &translations).unwrap();

    // 1. Verifikasi Title diubah
    assert!(reconstructed.contains("Title: Bahasa Indonesia - JinwooStream"));

    // 2. Verifikasi Style Credits ditambahkan di baris bawah styles
    assert!(reconstructed.contains("Style: Credits,Arial,18,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,-1,0,0,0,100,100,0,0,1,2,1,8,30,30,18,0"));

    // 3. Verifikasi dialog diterjemahkan
    assert!(reconstructed.contains("Dialogue: 0,0:22:02.09,0:22:03.36,Default,Seira,0,0,0,,Aku juga akan membantu!"));

    // 4. Verifikasi baris credits dinamis mengambil timer baris 'Default' terakhir (0:22:02.09,0:22:03.36)
    // Walaupun ada baris 'italics' setelahnya di 0:22:05.00, credits HARUS mengikuti baris Default terakhir!
    let expected_credit_line = "Dialogue: 0,0:22:02.09,0:22:03.36,Credits,Credits,0,0,0,,Terjemahan Bahasa Indonesia & Encode oleh\\NJINWOOSTREAM";
    assert!(reconstructed.contains(expected_credit_line));

    // 5. Verifikasi credits berada di baris paling bawah dari teks
    let last_line = reconstructed.lines().last().unwrap();
    assert_eq!(last_line, expected_credit_line);
}

#[test]
fn test_ass_to_srt_conversion() {
    let raw_ass = r#"[Events]
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text
Dialogue: 0,0:00:04.00,0:00:08.50,Default,,0,0,0,,{\an8\fnSans\fs15}Welcome to JinwooStream\NEnjoy free streaming!
"#;
    let parsed = parse_ass(raw_ass);
    let srt_entries = ass_dialogues_to_srt_entries(&parsed.dialogues);

    assert_eq!(srt_entries.len(), 1);
    assert_eq!(srt_entries[0].start, "00:00:04,000");
    assert_eq!(srt_entries[0].end, "00:00:08,500");
    assert_eq!(srt_entries[0].text, "Welcome to JinwooStream\nEnjoy free streaming!");
}

#[test]
fn test_srt_parsing_and_credits() {
    let raw_srt = r#"1
00:00:01,000 --> 00:00:04,000
Halo dunia!

2
00:22:02,090 --> 00:22:03,360
Aku juga akan membantu!
"#;

    let mut entries = parse_srt(raw_srt);
    assert_eq!(entries.len(), 2);

    append_srt_credits(&mut entries);
    assert_eq!(entries.len(), 3);
    assert_eq!(entries[2].start, "00:22:02,090");
    assert_eq!(entries[2].end, "00:22:03,360");
    assert!(entries[2].text.contains("Terjemahan Bahasa Indonesia & Encode oleh\nJINWOOSTREAM"));

    let srt_output = entries_to_srt(&entries);
    assert!(srt_output.contains("Terjemahan Bahasa Indonesia & Encode oleh\nJINWOOSTREAM"));
}

#[test]
fn test_pure_english_filter() {
    let pure_en = MkvTrack {
        id: 14,
        track_type: "subtitles".to_string(),
        codec: "SubRip/SRT".to_string(),
        properties: MkvTrackProperties {
            language: "eng".to_string(),
            track_name: "English".to_string(),
            forced_track: false,
            ..Default::default()
        },
    };
    assert!(is_pure_english(&pure_en));

    let forced_en = MkvTrack {
        id: 15,
        track_type: "subtitles".to_string(),
        codec: "SubRip/SRT".to_string(),
        properties: MkvTrackProperties {
            language: "eng".to_string(),
            track_name: "Forced".to_string(),
            forced_track: true,
            ..Default::default()
        },
    };
    assert!(!is_pure_english(&forced_en));

    let sdh_en = MkvTrack {
        id: 16,
        track_type: "subtitles".to_string(),
        codec: "SubRip/SRT".to_string(),
        properties: MkvTrackProperties {
            language: "eng".to_string(),
            track_name: "English [SDH]".to_string(),
            forced_track: false,
            ..Default::default()
        },
    };
    assert!(!is_pure_english(&sdh_en));

    let dubtitle_en = MkvTrack {
        id: 17,
        track_type: "subtitles".to_string(),
        codec: "SubRip/SRT".to_string(),
        properties: MkvTrackProperties {
            language: "eng".to_string(),
            track_name: "English Dubtitle".to_string(),
            forced_track: false,
            ..Default::default()
        },
    };
    assert!(!is_pure_english(&dubtitle_en));
}

#[test]
fn test_srt_to_jinwoostream_ass_conversion() {
    use jinwoosub::ass::srt_to_jinwoostream_ass;

    let raw_srt = r#"1
00:00:16,474 --> 00:00:20,645
KOTAK BIRU MUSIM 2

2
00:22:20,964 --> 00:22:23,884
EPISODE 29
CINTA ADALAH PERASAAN YANG PALING KUAT
"#;

    let entries = parse_srt(raw_srt);
    let translations = vec![
        "KOTAK BIRU MUSIM 2".to_string(),
        "EPISODE 29\nCINTA ADALAH PERASAAN YANG PALING KUAT".to_string(),
    ];

    let ass_output = srt_to_jinwoostream_ass(&entries, &translations).unwrap();

    // 1. Verifikasi Title
    assert!(ass_output.contains("Title: Bahasa Indonesia - JinwooStream"));

    // 2. Verifikasi V4+ Styles
    assert!(ass_output.contains("Style: Credits,Arial,18,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,-1,0,0,0,100,100,0,0,1,2,1,8,30,30,18,0"));

    // 3. Verifikasi dialog dikonversi ke ASS
    assert!(ass_output.contains("Dialogue: 0,0:00:16.47,0:00:20.64,Default,,0,0,0,,KOTAK BIRU MUSIM 2"));

    // 4. Verifikasi baris kredit mengambil timer baris Default terakhir (0:22:20.96,0:22:23.88)
    let expected_credit = "Dialogue: 0,0:22:20.96,0:22:23.88,Credits,Credits,0,0,0,,Terjemahan Bahasa Indonesia & Encode oleh\\NJINWOOSTREAM";
    assert!(ass_output.contains(expected_credit));

    // 5. Verifikasi credits berada di baris paling bawah
    let last_line = ass_output.lines().last().unwrap();
    assert_eq!(last_line, expected_credit);
}

#[test]
fn test_enforce_max_two_lines() {
    use jinwoosub::ass::enforce_max_two_lines;

    // Kasus 3 baris seperti pada komplain user
    let three_lines = "Dia tidak sadarkan diri.\nKita harus menghentikan\npendarahannya sekarang!";
    let result = enforce_max_two_lines(three_lines);
    let result_lines: Vec<&str> = result.lines().collect();

    assert_eq!(result_lines.len(), 2);
    assert_eq!(result_lines[0], "Dia tidak sadarkan diri.");
    assert_eq!(result_lines[1], "Kita harus menghentikan pendarahannya sekarang!");

    // Kasus 3 baris dengan \N
    let three_lines_ass = "Dia tidak sadarkan diri.\\NKita harus menghentikan\\Npendarahannya sekarang!";
    let result_ass = enforce_max_two_lines(three_lines_ass);
    let result_ass_lines: Vec<&str> = result_ass.lines().collect();
    assert_eq!(result_ass_lines.len(), 2);
}

#[test]
fn test_bom_and_complete_script_info_preservation() {
    use jinwoosub::ass::{parse_ass, reconstruct_ass};

    // File ASS dengan awalan UTF-8 BOM (\u{feff})
    let ass_with_bom = "\u{feff}[Script Info]
; Script generated by Closed Caption Converter | www.closedcaptionconverter.com
Title: CCC
ScriptType: v4.00+
WrapStyle: 0
Collisions: Normal
ScaledBorderAndShadow: yes
YCbCr Matrix: TV.601
PlayResX: 640
PlayResY: 360
LayoutResX: 640
LayoutResY: 360

[V4+ Styles]
Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding
Style: main,Gandhi Sans,24,&H00FFFFFF,&H00FFFFFF,&H00000000,&HA0000000,-1,0,0,0,100,100,0,0,1,1.2,0.5,2,20,20,20,1

[Events]
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text
Dialogue: 0,0:00:01.50,0:00:04.09,main,,0,0,0,,She's unconscious.\\NWe gotta stop the bleeding now!
";

    let parsed = parse_ass(ass_with_bom);
    // Verifikasi Script Info berhasil di-parse walaupun ada BOM
    assert!(!parsed.script_info.is_empty());
    assert_eq!(parsed.dialogues.len(), 1);

    let translations = vec!["Dia tidak sadarkan diri.\nKita harus menghentikan\npendarahannya sekarang!".to_string()];
    let reconstructed = reconstruct_ass(parsed, &translations).unwrap();

    // Verifikasi Title diubah
    assert!(reconstructed.contains("Title: Bahasa Indonesia - JinwooStream"));

    // Verifikasi seluruh data Script Info tetap utuh!
    assert!(reconstructed.contains("; Script generated by Closed Caption Converter"));
    assert!(reconstructed.contains("ScriptType: v4.00+"));
    assert!(reconstructed.contains("WrapStyle: 0"));
    assert!(reconstructed.contains("Collisions: Normal"));
    assert!(reconstructed.contains("ScaledBorderAndShadow: yes"));
    assert!(reconstructed.contains("YCbCr Matrix: TV.601"));
    assert!(reconstructed.contains("PlayResX: 640"));
    assert!(reconstructed.contains("PlayResY: 360"));
    assert!(reconstructed.contains("LayoutResX: 640"));
    assert!(reconstructed.contains("LayoutResY: 360"));

    // Verifikasi aturan maksimal 2 baris diterapkan (tidak boleh 3 baris!)
    assert!(reconstructed.contains("Dialogue: 0,0:00:01.50,0:00:04.09,main,,0,0,0,,Dia tidak sadarkan diri.\\NKita harus menghentikan pendarahannya sekarang!"));
}

#[test]
fn test_aegisub_project_garbage_preservation() {
    use jinwoosub::ass::{parse_ass, reconstruct_ass};

    let ass_with_garbage = r#"[Script Info]
; Script generated by Aegisub r8732
Title: Default Aegisub file
ScriptType: v4.00+
PlayResX: 1920
PlayResY: 1080

[Aegisub Project Garbage]
Last Style Storage: Daimaou
Audio File: Ichiban Ushiro no Daimaou 01 [BDrip 1920x1080 x264].rus.jap.mkv
Video File: Ichiban Ushiro no Daimaou 01 [BDrip 1920x1080 x264].rus.jap.mkv
Keyframes File: Ichiban Ushiro no Daimaou 01 [BDrip 1920x1080 x264].rus.jap_new.pass
Video AR Mode: 4
Video AR Value: 1.777778
Video Zoom Percent: 0.500000
Scroll Position: 469
Active Line: 487
Video Position: 33927

[V4+ Styles]
Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding
Style: Daimaou main,Mentone Lig,85,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,-1,0,0,0,100,100,0,0,1,4.05,0,2,25,25,45,1

[Events]
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text
Dialogue: 0,0:01:42.88,0:01:44.59,Daimaou main,,0,0,0,,Let me help you.
"#;

    let parsed = parse_ass(ass_with_garbage);
    assert_eq!(parsed.aegisub_garbage.len(), 10);
    assert_eq!(parsed.dialogues.len(), 1);

    let translations = vec!["Biar kubantu.".to_string()];
    let reconstructed = reconstruct_ass(parsed, &translations).unwrap();

    // 1. Verifikasi [Aegisub Project Garbage] ada di hasil rekonstruksi
    assert!(reconstructed.contains("[Aegisub Project Garbage]"));
    assert!(reconstructed.contains("Last Style Storage: Daimaou"));
    assert!(reconstructed.contains("Video Position: 33927"));

    // 2. Verifikasi urutan: [Script Info] -> [Aegisub Project Garbage] -> [V4+ Styles]
    let pos_script_info = reconstructed.find("[Script Info]").unwrap();
    let pos_garbage = reconstructed.find("[Aegisub Project Garbage]").unwrap();
    let pos_styles = reconstructed.find("[V4+ Styles]").unwrap();
    let pos_events = reconstructed.find("[Events]").unwrap();

    assert!(pos_script_info < pos_garbage);
    assert!(pos_garbage < pos_styles);
    assert!(pos_styles < pos_events);
}

#[test]
fn test_polish_anime_indonesian() {
    use jinwoosub::translator::polish_anime_indonesian;

    // Perbaikan nama karakter "You Yanrii" yang salah diterjemahkan "Kamu Yanrii"
    let name_mistranslation = "Halo, nama saya Kamu Yanrii!";
    assert_eq!(polish_anime_indonesian(name_mistranslation), "Halo, nama aku You Yanrii!");

    // Perbaikan formalitas kaku "Anda" -> "Kamu" dan "Saya" -> "Aku"
    let formal_text = "Apakah Anda tahu di mana saya berada?";
    assert_eq!(polish_anime_indonesian(formal_text), "Apakah Kamu tahu di mana aku berada?");

    // Perbaikan idiom anime kaku
    let beast_text = "Kamu binatang buas!";
    assert_eq!(polish_anime_indonesian(beast_text), "Dasar biadab!");

    let priest_text = "Dia adalah Imam Besar kuil ini.";
    assert_eq!(polish_anime_indonesian(priest_text), "Dia adalah Pendeta Tertinggi kuil ini.");

    let mind_text = "Itu baru saja terlintas dalam pikiranku.";
    assert_eq!(polish_anime_indonesian(mind_text), "Aku baru saja melupakannya.");
}

#[test]
fn test_real_dmk_track4_preservation() {
    use std::fs;
    use jinwoosub::ass::{parse_ass, reconstruct_ass, enforce_max_two_lines};
    use jinwoosub::translator::polish_anime_indonesian;

    let path = "test_assets/dmk_track4_extracted.ass";
    if let Ok(content) = fs::read_to_string(path) {
        let parsed = parse_ass(&content);

        // Verifikasi garbage terbaca dari file asli Demon King Daimao
        assert!(!parsed.aegisub_garbage.is_empty());
        assert!(parsed.aegisub_garbage.iter().any(|l| l.contains("Last Style Storage: Daimaou")));
        assert!(parsed.aegisub_garbage.iter().any(|l| l.contains("Audio File:")));

        // Simulasi terjemahan untuk dialog-dialognya
        let translations: Vec<String> = parsed
            .dialogues
            .iter()
            .map(|d| {
                let polished = polish_anime_indonesian(&d.clean_text);
                enforce_max_two_lines(&polished)
            })
            .collect();

        let reconstructed = reconstruct_ass(parsed, &translations).unwrap();

        // 1. Verifikasi Script Info & Title
        assert!(reconstructed.contains("Title: Bahasa Indonesia - JinwooStream"));

        // 2. Verifikasi Aegisub Project Garbage utuh dan di posisi yang benar
        assert!(reconstructed.contains("[Aegisub Project Garbage]"));
        assert!(reconstructed.contains("Last Style Storage: Daimaou"));

        let pos_script_info = reconstructed.find("[Script Info]").unwrap();
        let pos_garbage = reconstructed.find("[Aegisub Project Garbage]").unwrap();
        let pos_styles = reconstructed.find("[V4+ Styles]").unwrap();
        let pos_events = reconstructed.find("[Events]").unwrap();

        assert!(pos_script_info < pos_garbage);
        assert!(pos_garbage < pos_styles);
        assert!(pos_styles < pos_events);

        // 3. Verifikasi Style Credits di bagian bawah styles
        assert!(reconstructed.contains("Style: Credits,Arial,18,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,-1,0,0,0,100,100,0,0,1,2,1,8,30,30,18,0"));

        // 4. Verifikasi baris kredit di baris paling bawah
        let last_line = reconstructed.lines().last().unwrap();
        assert!(last_line.contains("Credits,Credits,0,0,0,,Terjemahan Bahasa Indonesia & Encode oleh\\NJINWOOSTREAM"));
    }
}

#[test]
fn test_parse_claude_content() {
    use jinwoosub::ass::parse_claude_content;

    // 1. Teks bernomor dengan blok markdown
    let claude_md = r#"Tentu, ini hasil terjemahannya:
```text
1: Halo dunia
2: Biar kubantu
3: Terima kasih banyak
```
Semoga membantu!"#;

    let parsed = parse_claude_content(claude_md, 3);
    assert_eq!(parsed.len(), 3);
    assert_eq!(parsed[0], "Halo dunia");
    assert_eq!(parsed[1], "Biar kubantu");
    assert_eq!(parsed[2], "Terima kasih banyak");

    // 2. Format file SRT
    let srt_content = r#"1
00:00:01,000 --> 00:00:03,000
Halo dunia

2
00:00:04,000 --> 00:00:06,000
Biar kubantu
"#;
    let parsed_srt = parse_claude_content(srt_content, 2);
    assert_eq!(parsed_srt.len(), 2);
    assert_eq!(parsed_srt[0], "Halo dunia");
    assert_eq!(parsed_srt[1], "Biar kubantu");
}

#[test]
fn test_glossary_crud_operations() {
    use jinwoosub::glossary::{
        delete_anime_glossary, get_anime_glossary_content, load_glossary_db,
        save_anime_glossary,
    };
    use std::fs;
    use std::path::PathBuf;

    let test_dir = PathBuf::from("temp_sub").join("test_glossaries_dir");
    let _ = fs::remove_dir_all(&test_dir);
    let _ = fs::create_dir_all(&test_dir);

    // 1. Simpan judul anime baru
    let title = "Demon King Daimao";
    let terms = "Daimaou -> Raja Iblis\nHero -> Pahlawan";
    let save_res = save_anime_glossary(&test_dir, title, terms);
    assert!(save_res.is_ok());

    // 2. Baca isi glosarium tersimpan
    let db = load_glossary_db(&test_dir);
    assert_eq!(db.entries.len(), 1);
    assert_eq!(db.entries[0].title, title);

    let content = get_anime_glossary_content(&test_dir, &db, title);
    assert!(content.is_some());
    assert!(content.unwrap().contains("Raja Iblis"));

    // 3. Tambah judul anime kedua
    let title2 = "Sousou no Frieren";
    let terms2 = "Mage -> Penyihir";
    let _ = save_anime_glossary(&test_dir, title2, terms2);

    let db2 = load_glossary_db(&test_dir);
    assert_eq!(db2.entries.len(), 2);

    // 4. Hapus judul pertama
    let del_res = delete_anime_glossary(&test_dir, title);
    assert!(del_res.is_ok());

    let db3 = load_glossary_db(&test_dir);
    assert_eq!(db3.entries.len(), 1);
    assert_eq!(db3.entries[0].title, title2);

    // Verifikasi file judul pertama sudah terhapus
    let content_del = get_anime_glossary_content(&test_dir, &db3, title);
    assert!(content_del.is_none());

    // Bersihkan folder test
    let _ = fs::remove_dir_all(&test_dir);
}

#[test]
fn test_language_display_name_lookup() {
    use jinwoosub::mkv::get_language_display_name;

    // Aturan khusus user:
    assert_eq!(get_language_display_name(None, "id"), "Bahasa Indonesia");
    assert_eq!(get_language_display_name(None, "ind"), "Bahasa Indonesia");
    assert_eq!(get_language_display_name(None, "ja"), "Japanese");
    assert_eq!(get_language_display_name(None, "jpn"), "Japanese");
    assert_eq!(get_language_display_name(None, "en"), "English");
    assert_eq!(get_language_display_name(None, "eng"), "English");

    // Bahasa umum dunia:
    assert_eq!(get_language_display_name(None, "ko"), "Korean");
    assert_eq!(get_language_display_name(None, "zh"), "Chinese");
    assert_eq!(get_language_display_name(None, "de"), "German");
    assert_eq!(get_language_display_name(None, "fr"), "French");
    assert_eq!(get_language_display_name(None, "es"), "Spanish");
    assert_eq!(get_language_display_name(None, "ru"), "Russian");
    assert_eq!(get_language_display_name(None, "it"), "Italian");
    assert_eq!(get_language_display_name(None, "ar"), "Arabic");
    assert_eq!(get_language_display_name(None, "pt-br"), "Portuguese (Brazil)");
}

#[test]
fn test_track_name_missing_or_generic() {
    use jinwoosub::mkv::is_track_name_missing_or_generic;

    // Kosong atau spasi -> true (harus dinamai)
    assert!(is_track_name_missing_or_generic("", "en", "en"));
    assert!(is_track_name_missing_or_generic("   ", "ja", "ja"));

    // Hanya kode bahasa -> true (harus dinamai)
    assert!(is_track_name_missing_or_generic("en", "en", "en"));
    assert!(is_track_name_missing_or_generic("eng", "eng", "en"));
    assert!(is_track_name_missing_or_generic("ja", "ja", "ja"));
    assert!(is_track_name_missing_or_generic("und", "und", ""));

    // Placeholder generik -> true (harus dinamai)
    assert!(is_track_name_missing_or_generic("Audio", "en", "en"));
    assert!(is_track_name_missing_or_generic("Track 1", "ja", "ja"));
    assert!(is_track_name_missing_or_generic("subtitles", "en", "en"));

    // Nama deskriptif spesifik -> false (JANGAN di-overwrite)
    assert!(!is_track_name_missing_or_generic("Japanese (Yousei-Raws, 2.0 Ch 192kbps)", "ja", "ja"));
    assert!(!is_track_name_missing_or_generic("Dialogue (Tsundere)", "en", "en"));
    assert!(!is_track_name_missing_or_generic("Signs and Songs (A-C)", "en", "en"));
}

#[test]
fn test_brand_dialogues_and_resolution_scaling() {
    use jinwoosub::ass::{generate_brand_dialogues, parse_ass, reconstruct_ass};

    // 1. Skala font responsif terhadap resolusi PlayResY:
    // 360p -> \fs15
    let (b360_1, b360_2) = generate_brand_dialogues(360);
    assert!(b360_1.contains("\\fs15\\"));
    assert!(b360_2.contains("\\fs15\\"));

    // 720p -> \fs30
    let (b720_1, b720_2) = generate_brand_dialogues(720);
    assert!(b720_1.contains("\\fs30\\"));
    assert!(b720_2.contains("\\fs30\\"));

    // 1080p -> \fs45
    let (b1080_1, b1080_2) = generate_brand_dialogues(1080);
    assert!(b1080_1.contains("\\fs45\\"));
    assert!(b1080_2.contains("\\fs45\\"));

    // 4K (2160p) -> \fs90
    let (b4k_1, b4k_2) = generate_brand_dialogues(2160);
    assert!(b4k_1.contains("\\fs90\\"));
    assert!(b4k_2.contains("\\fs90\\"));

    // 2. Verifikasi posisi injeksi di bagian atas [Events] setelah Comment:
    let ass_raw = r#"[Script Info]
Title: Test Anime
ScriptType: v4.00+
PlayResX: 1920
PlayResY: 1080

[V4+ Styles]
Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding
Style: Default,Arial,20,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,2,0,2,10,10,10,1

[Events]
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text
Comment: 0,0:01:06.96,0:01:09.01,OP,,0,0,0,,=== OP ===
Comment: 0,0:02:37.01,0:02:39.01,Episode name,,0,0,0,,EP
Comment: 0,0:22:05.01,0:22:07.01,ED_rom,,0,0,0,,ED
Dialogue: 0,0:01:10.00,0:01:12.00,Default,,0,0,0,,Hello world
"#;

    let parsed = parse_ass(ass_raw);
    let trans = vec!["Halo dunia".to_string()];
    let res = reconstruct_ass(parsed, &trans).unwrap();

    // Verifikasi brand dialogue ada dan menggunakan \fs45 (karena PlayResY 1080)
    assert!(res.contains("Dialogue: 0,0:00:04.00,0:00:08.50,Default,,0,0,0,,{\\an8\\fnSans\\fs45\\c&HFFFF00&\\fad(500,500)}Dipersembahkan oleh v1.jinwoostream.lol"));
    assert!(res.contains("Dialogue: 0,0:00:09.00,0:00:14.00,Default,,0,0,0,,{\\an8\\fnSans\\fs45\\c&HFFFF00&\\fad(500,500)}JinwooStream: Streaming & Download Anime Kualitas Premium. Nikmati Pengalaman Premium Secara Gratis."));

    // Verifikasi posisi: Comment OP, EP, ED muncul SEBELUM brand dialogue, dan dialog anime muncul SETELAHNYA!
    let pos_ed = res.find("ED_rom").unwrap();
    let pos_brand = res.find("v1.jinwoostream.lol").unwrap();
    let pos_dialogue = res.find("Halo dunia").unwrap();

    assert!(pos_ed < pos_brand, "Comment ED harus sebelum brand dialogue");
    assert!(pos_brand < pos_dialogue, "Brand dialogue harus sebelum dialog anime");
}

#[test]
fn test_sanitize_watermarks() {
    use jinwoosub::ass::sanitize_watermarks;

    let sample1 = "Subtitle oleh Kuramanime untuk penonton setia.";
    assert_eq!(
        sanitize_watermarks(sample1),
        "Subtitle oleh JinwooStream untuk penonton setia."
    );

    let sample2 = "Kunjungi website kami di https://kuramanime.net/anime/isekai";
    assert_eq!(
        sanitize_watermarks(sample2),
        "Kunjungi website kami di https://v1.jinwoostream.lol/anime/isekai"
    );

    let sample3 = "Info rilis cek kuramanime.org atau kuramanime.com";
    assert_eq!(
        sanitize_watermarks(sample3),
        "Info rilis cek v1.jinwoostream.lol atau v1.jinwoostream.lol"
    );

    let sample4 = "KURAMANIME fansub terbaik!";
    assert_eq!(
        sanitize_watermarks(sample4),
        "JinwooStream fansub terbaik!"
    );
}

#[test]
fn test_process_existing_ass_for_jinwoostream() {
    use jinwoosub::ass::process_existing_ass_for_jinwoostream;

    let kurama_ass = r#"[Script Info]
Title: Kuramanime - Isekai Maou
ScriptType: v4.00+
PlayResX: 1920
PlayResY: 1080
ScaledBorderAndShadow: yes

[Aegisub Project Garbage]
Last Style Storage: Default
Audio File: ?video
Video File: Kuramanime.mkv

[V4+ Styles]
Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding
Style: Default,Comic Sans,24,&H00FFFFFF,&H000000FF,&H00000000,&HA0000000,-1,0,0,0,100,100,0,0,1,1.2,0.5,2,10,10,20,1
Style: Karaoke,Arial,30,&H0000FFFF,&H000000FF,&H00000000,&H00000000,-1,0,0,0,100,100,0,0,1,2,0,8,10,10,10,1

[Events]
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text
Comment: 0,0:00:01.00,0:00:03.00,Default,,0,0,0,,Watermark kuramanime.net
Dialogue: 0,0:00:15.00,0:00:18.00,Karaoke,,0,0,0,,{\k15}Se{\k25}kai{\k30} wa
Dialogue: 0,0:22:10.00,0:22:14.50,Default,Diablo,0,0,0,,Aku adalah Raja Iblis dari dunia lain!
"#;

    let processed = process_existing_ass_for_jinwoostream(kurama_ass).unwrap();

    // 1. Verifikasi Title diubah
    assert!(processed.contains("Title: Bahasa Indonesia - JinwooStream"));

    // 2. Verifikasi watermark disanitasi
    assert!(!processed.contains("kuramanime.net"));
    assert!(!processed.contains("Kuramanime - Isekai Maou"));
    assert!(processed.contains("v1.jinwoostream.lol"));

    // 3. Verifikasi Style Credits ditambahkan
    assert!(processed.contains("Style: Credits,Arial,18,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,-1,0,0,0,100,100,0,0,1,2,1,8,30,30,18,0"));

    // 4. Verifikasi Style asli dan tag karaoke tetap utuh
    assert!(processed.contains("Style: Karaoke,Arial,30"));
    assert!(processed.contains("{\\k15}Se{\\k25}kai{\\k30} wa"));

    // 5. Verifikasi 2 baris dialog brand JinwooStream disisipkan di atas [Events] dengan ukuran fs45 (PlayResY: 1080)
    assert!(processed.contains("Dialogue: 0,0:00:04.00,0:00:08.50,Default,,0,0,0,,{\\an8\\fnSans\\fs45\\c&HFFFF00&\\fad(500,500)}Dipersembahkan oleh v1.jinwoostream.lol"));
    assert!(processed.contains("Dialogue: 0,0:00:09.00,0:00:14.00,Default,,0,0,0,,{\\an8\\fnSans\\fs45\\c&HFFFF00&\\fad(500,500)}JinwooStream: Streaming & Download Anime Kualitas Premium. Nikmati Pengalaman Premium Secara Gratis."));

    // 6. Verifikasi baris closing credits dinamis dipasang di baris paling bawah mengikuti timer Default terakhir (0:22:10.00,0:22:14.50)
    let last_line = processed.lines().last().unwrap();
    assert_eq!(
        last_line,
        "Dialogue: 0,0:22:10.00,0:22:14.50,Credits,Credits,0,0,0,,Terjemahan Bahasa Indonesia & Encode oleh\\NJINWOOSTREAM"
    );
}

#[test]
fn test_select_indonesian_subtitle_track() {
    use jinwoosub::mkv::select_indonesian_subtitle_track;
    use jinwoosub::types::{MkvTrack, MkvTrackProperties};

    // Kasus 1: Trek dengan bahasa 'id' resmi
    let tracks_id = vec![
        MkvTrack {
            id: 0,
            track_type: "subtitles".to_string(),
            codec: "SubStationAlpha".to_string(),
            properties: MkvTrackProperties {
                language: "eng".to_string(),
                language_ietf: "en".to_string(),
                track_name: "English".to_string(),
                default_track: false,
                forced_track: false,
                ..Default::default()
            },
        },
        MkvTrack {
            id: 1,
            track_type: "subtitles".to_string(),
            codec: "SubStationAlpha".to_string(),
            properties: MkvTrackProperties {
                language: "ind".to_string(),
                language_ietf: "id".to_string(),
                track_name: "Indonesian".to_string(),
                default_track: true,
                forced_track: false,
                ..Default::default()
            },
        },
    ];
    let selected_id = select_indonesian_subtitle_track(&tracks_id).unwrap();
    assert_eq!(selected_id.id, 1);

    // Kasus 2: Trek Kuramanime dengan kode 'und' (undetermined)
    let tracks_kurama = vec![
        MkvTrack {
            id: 2,
            track_type: "subtitles".to_string(),
            codec: "SubStationAlpha".to_string(),
            properties: MkvTrackProperties {
                language: "und".to_string(),
                language_ietf: "".to_string(),
                track_name: "Kuramanime".to_string(),
                default_track: true,
                forced_track: false,
                ..Default::default()
            },
        },
    ];
    let selected_kurama = select_indonesian_subtitle_track(&tracks_kurama).unwrap();
    assert_eq!(selected_kurama.id, 2);
}

#[test]
fn test_kill_la_kill_sns_and_opsi1_selection() {
    use jinwoosub::mkv::{
        find_pure_english_candidates, is_pure_english, recommend_english_track_index,
    };
    use jinwoosub::types::{MkvTrack, MkvTrackProperties};

    let track_sns = MkvTrack {
        id: 3,
        track_type: "subtitles".to_string(),
        codec: "SubStationAlpha".to_string(),
        properties: MkvTrackProperties {
            language: "eng".to_string(),
            language_ietf: "en".to_string(),
            track_name: "S&S".to_string(),
            default_track: true,
            forced_track: false,
            tag_number_of_frames: "1810".to_string(),
            ..Default::default()
        },
    };
    assert!(!is_pure_english(&track_sns), "Track S&S harus ditolak");

    let track_dialog_forced = MkvTrack {
        id: 4,
        track_type: "subtitles".to_string(),
        codec: "SubStationAlpha".to_string(),
        properties: MkvTrackProperties {
            language: "eng".to_string(),
            language_ietf: "en".to_string(),
            track_name: "Dialog - ENG".to_string(),
            default_track: false,
            forced_track: true,
            tag_number_of_frames: "2203".to_string(),
            ..Default::default()
        },
    };

    // Opsi 1: S&S ditolak, Dialog berflag Forced juga ditolak oleh auto-select -> 0 kandidat otomatis -> user konfirmasi,
    // dengan rekomendasi mengarah ke Track 4 (Dialog - ENG)!
    let klk_tracks = vec![track_sns, track_dialog_forced];
    assert_eq!(find_pure_english_candidates(&klk_tracks).len(), 0);
    assert_eq!(recommend_english_track_index(&klk_tracks), Some(1));

    // Opsi 1 kasus multi-English (mis. "English" vs "Dialogue"): tidak asal ambil indeks 0, rekomendasi ke "Dialogue"
    let t_plain = MkvTrack {
        id: 2,
        track_type: "subtitles".to_string(),
        codec: "SubStationAlpha".to_string(),
        properties: MkvTrackProperties {
            language: "eng".to_string(),
            language_ietf: "en".to_string(),
            track_name: "English".to_string(),
            forced_track: false,
            ..Default::default()
        },
    };
    let t_dialog = MkvTrack {
        id: 3,
        track_type: "subtitles".to_string(),
        codec: "SubStationAlpha".to_string(),
        properties: MkvTrackProperties {
            language: "eng".to_string(),
            language_ietf: "en".to_string(),
            track_name: "Dialogue (Honorifics)".to_string(),
            forced_track: false,
            ..Default::default()
        },
    };
    let multi_en = vec![t_plain, t_dialog];
    assert_eq!(find_pure_english_candidates(&multi_en).len(), 2);
    assert_eq!(recommend_english_track_index(&multi_en), Some(1));
}

#[test]
fn test_build_mux_track_order_handbrake() {
    use jinwoosub::mkv::{build_mux_track_order, select_default_audio_id};
    use jinwoosub::types::{MkvTrack, MkvTrackProperties};

    let vid = MkvTrack {
        id: 0,
        track_type: "video".to_string(),
        codec: "HEVC".to_string(),
        properties: MkvTrackProperties::default(),
    };
    let aud_en = MkvTrack {
        id: 1,
        track_type: "audio".to_string(),
        codec: "Opus".to_string(),
        properties: MkvTrackProperties {
            language: "eng".to_string(),
            language_ietf: "en".to_string(),
            ..Default::default()
        },
    };
    let aud_ja = MkvTrack {
        id: 2,
        track_type: "audio".to_string(),
        codec: "Opus".to_string(),
        properties: MkvTrackProperties {
            language: "jpn".to_string(),
            language_ietf: "ja".to_string(),
            ..Default::default()
        },
    };
    let sub_en = MkvTrack {
        id: 3,
        track_type: "subtitles".to_string(),
        codec: "SubStationAlpha".to_string(),
        properties: MkvTrackProperties {
            language: "eng".to_string(),
            ..Default::default()
        },
    };

    let vids = vec![&vid];
    let auds = vec![&aud_en, &aud_ja];
    let subs = vec![&sub_en];

    let def_id = select_default_audio_id(&auds);
    assert_eq!(def_id, Some(2)); // Japanese

    // Track [ja] (0:2) harus pindah ke posisi tepat di bawah video (0:0)!
    let order_extract = build_mux_track_order(&vids, &auds, def_id, &subs, &[], 1);
    assert_eq!(order_extract, "0:0,0:2,0:1,0:3,1:0");

    // Dengan extra non-Indonesian subs dari sumber MKV (file 1) & ass baru (file 2)
    let extra_ms = MkvTrack {
        id: 4,
        track_type: "subtitles".to_string(),
        codec: "SubStationAlpha".to_string(),
        properties: MkvTrackProperties {
            language: "msa".to_string(),
            ..Default::default()
        },
    };
    let order_combine = build_mux_track_order(&vids, &auds, def_id, &subs, &[extra_ms], 2);
    assert_eq!(order_combine, "0:0,0:2,0:1,0:3,1:4,2:0");
}

#[test]
fn test_non_kuramanime_extra_subtitles_and_naming() {
    use jinwoosub::mkv::{
        get_non_indonesian_subtitle_tracks, get_track_language_display_name, is_kuramanime_mkv,
    };
    use jinwoosub::types::{MkvTrack, MkvTrackProperties};
    use std::path::Path;

    let kurama_sub = MkvTrack {
        id: 2,
        track_type: "subtitles".to_string(),
        codec: "SubStationAlpha".to_string(),
        properties: MkvTrackProperties {
            language: "und".to_string(),
            track_name: "Kuramanime".to_string(),
            ..Default::default()
        },
    };
    assert!(is_kuramanime_mkv(
        Path::new("Kuramanime-Ep01.mkv"),
        &[kurama_sub.clone()],
        &kurama_sub
    ));

    let s_eng = MkvTrack {
        id: 2,
        track_type: "subtitles".to_string(),
        codec: "SubStationAlpha".to_string(),
        properties: MkvTrackProperties {
            language: "eng".to_string(),
            language_ietf: "en".to_string(),
            track_name: "".to_string(),
            ..Default::default()
        },
    };
    let s_ind = MkvTrack {
        id: 3,
        track_type: "subtitles".to_string(),
        codec: "SubStationAlpha".to_string(),
        properties: MkvTrackProperties {
            language: "ind".to_string(),
            language_ietf: "id".to_string(),
            track_name: "Indonesian".to_string(),
            ..Default::default()
        },
    };
    let s_msa = MkvTrack {
        id: 4,
        track_type: "subtitles".to_string(),
        codec: "SubStationAlpha".to_string(),
        properties: MkvTrackProperties {
            language: "msa".to_string(),
            language_ietf: "ms".to_string(),
            track_name: "Malay (Official)".to_string(),
            ..Default::default()
        },
    };
    let s_ptbr = MkvTrack {
        id: 5,
        track_type: "subtitles".to_string(),
        codec: "SubStationAlpha".to_string(),
        properties: MkvTrackProperties {
            language: "por".to_string(),
            language_ietf: "pt-BR".to_string(),
            track_name: "pt-BR".to_string(),
            ..Default::default()
        },
    };

    let all_subs = vec![s_eng.clone(), s_ind.clone(), s_msa.clone(), s_ptbr.clone()];
    assert!(!is_kuramanime_mkv(
        Path::new("Bilibili_Ep01_MultiSub.mkv"),
        &all_subs,
        &s_ind
    ));
    assert!(!is_kuramanime_mkv(
        Path::new("Naruto_Kurama_Ep01.mkv"),
        &all_subs,
        &s_ind
    ));

    let extra = get_non_indonesian_subtitle_tracks(&all_subs, 3);
    assert_eq!(extra.len(), 3);
    assert_eq!(extra[0].id, 2);
    assert_eq!(extra[1].id, 4);
    assert_eq!(extra[2].id, 5);

    assert_eq!(get_track_language_display_name(None, &extra[0].properties), "English");
    assert_eq!(
        get_track_language_display_name(None, &extra[2].properties),
        "Portuguese (Brazil)"
    );
}

#[test]
fn test_e2e_kill_la_kill_real_mkv_inspection() {
    use jinwoosub::mkv::{
        build_mux_track_order, find_pure_english_candidates, find_tool, inspect_all_tracks,
        inspect_mkv, recommend_english_track_index, select_default_audio_id,
    };
    use std::path::Path;

    let klk = Path::new("test_assets/Kill La Kill - S01E01 - If Only I Had Thorns Like A Thistle.mkv");
    let mkvmerge = match find_tool("mkvmerge") {
        Ok(p) => p,
        Err(_) => return,
    };
    if !klk.exists() {
        return;
    }

    let sub_tracks = inspect_mkv(&mkvmerge, klk).unwrap();
    assert_eq!(sub_tracks.len(), 2);
    assert_eq!(sub_tracks[0].properties.track_name, "S&S");
    assert_eq!(sub_tracks[1].properties.track_name, "Dialog - ENG");
    assert!(sub_tracks[1].properties.forced_track);
    assert_eq!(sub_tracks[0].properties.tag_number_of_frames, "1810");
    assert_eq!(sub_tracks[1].properties.tag_number_of_frames, "2203");

    // Opsi 1: S&S ditolak, Dialog berflag Forced tidak lolos auto-select -> 0 kandidat, rekomendasi ke Track ID 4 (indeks 1)
    assert_eq!(find_pure_english_candidates(&sub_tracks).len(), 0);
    assert_eq!(recommend_english_track_index(&sub_tracks), Some(1));

    // Verifikasi urutan audio untuk HandBrake: Audio [ja] (Track ID 2) dipindah tepat di bawah Video (Track ID 0)
    let all_tracks = inspect_all_tracks(&mkvmerge, klk).unwrap();
    let vids: Vec<_> = all_tracks.iter().filter(|t| t.track_type == "video").collect();
    let auds: Vec<_> = all_tracks.iter().filter(|t| t.track_type == "audio").collect();
    let subs: Vec<_> = all_tracks.iter().filter(|t| t.track_type == "subtitles").collect();

    let def_aud = select_default_audio_id(&auds);
    assert_eq!(def_aud, Some(2));
    let order = build_mux_track_order(&vids, &auds, def_aud, &subs, &[], 1);
    assert_eq!(order, "0:0,0:2,0:1,0:3,0:4,1:0");
}

#[test]
fn test_e2e_mux_combine_video_real_mkvmerge() {
    use jinwoosub::ass::process_existing_ass_for_jinwoostream;
    use jinwoosub::mkv::{
        extract_track, find_tool, get_non_indonesian_subtitle_tracks, inspect_all_tracks,
        inspect_mkv, is_kuramanime_mkv, mux_combine_video, select_indonesian_subtitle_track,
    };
    use std::fs;
    use std::path::Path;
    use std::process::Command;

    let ffmpeg = match find_tool("ffmpeg") {
        Ok(p) => p,
        Err(_) => return,
    };
    let mkvmerge = match find_tool("mkvmerge") {
        Ok(p) => p,
        Err(_) => return,
    };
    let mkvextract = match find_tool("mkvextract") {
        Ok(p) => p,
        Err(_) => return,
    };

    let tmp = Path::new("temp_sub").join("test_e2e_mux");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();

    let write_ass = |name: &str, text: &str| {
        let p = tmp.join(name);
        let content = format!(
            "[Script Info]\nTitle: Orig\nScriptType: v4.00+\nPlayResX: 1920\nPlayResY: 1080\n\n[V4+ Styles]\nFormat: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\nStyle: Default,Arial,48,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,2,0,2,10,10,10,1\n\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\nDialogue: 0,0:00:00.10,0:00:00.90,Default,,0,0,0,,{}\n",
            text
        );
        fs::write(&p, content).unwrap();
        p
    };

    let ass_en = write_ass("en.ass", "Hello world");
    let ass_id = write_ass("id.ass", "Halo dunia");
    let ass_ms = write_ass("ms.ass", "Hai dunia");

    let tgt_raw = tmp.join("tgt_raw.mkv");
    let src_raw = tmp.join("src_multisub_raw.mkv");
    let out_mkv = tmp.join("out_combined.mkv");

    // Buat target MKV (Video + Audio EN bernama '[Judas]...' + Audio JA bernama 'Stereo')
    let tgt_ok = Command::new(&ffmpeg)
        .args([
            "-y", "-f", "lavfi", "-i", "color=c=black:s=160x90:d=1",
            "-f", "lavfi", "-i", "anullsrc=d=1",
            "-f", "lavfi", "-i", "anullsrc=d=1",
            "-i", ass_en.to_str().unwrap(),
            "-map", "0:v", "-map", "1:a", "-map", "2:a", "-map", "3:s",
            "-metadata:s:a:0", "language=eng",
            "-metadata:s:a:0", "title=[Judas] ENG Stereo (Opus 112Kbps)",
            "-metadata:s:a:1", "language=jpn",
            "-metadata:s:a:1", "title=[Judas] JAP Stereo (Opus 112Kbps)",
            "-metadata:s:s:0", "language=eng",
            "-c:v", "libx264", "-c:a", "aac", "-c:s", "ass",
            tgt_raw.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(tgt_ok.status.success(), "ffmpeg tgt gagal");

    // Buat source MKV Non-Kuramanime (Video + Sub EN + Sub ID + Sub MS tanpa nama)
    let src_ok = Command::new(&ffmpeg)
        .args([
            "-y", "-f", "lavfi", "-i", "color=c=black:s=160x90:d=1",
            "-i", ass_en.to_str().unwrap(),
            "-i", ass_id.to_str().unwrap(),
            "-i", ass_ms.to_str().unwrap(),
            "-map", "0:v", "-map", "1:s", "-map", "2:s", "-map", "3:s",
            "-metadata:s:s:0", "language=eng",
            "-metadata:s:s:1", "language=ind",
            "-metadata:s:s:2", "language=msa",
            "-c:v", "libx264", "-c:s", "ass",
            src_raw.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(src_ok.status.success(), "ffmpeg src gagal");

    let src_subs = inspect_mkv(&mkvmerge, &src_raw).unwrap();
    let selected_id = select_indonesian_subtitle_track(&src_subs).unwrap();
    assert_eq!(selected_id.id, 2);
    assert!(!is_kuramanime_mkv(&src_raw, &src_subs, &selected_id));

    let extra_subs = get_non_indonesian_subtitle_tracks(&src_subs, selected_id.id);
    assert_eq!(extra_subs.len(), 2);

    let extracted_id = tmp.join("ext_id.ass");
    extract_track(&mkvextract, &src_raw, selected_id.id, &extracted_id).unwrap();
    let processed_ass = process_existing_ass_for_jinwoostream(&fs::read_to_string(&extracted_id).unwrap()).unwrap();
    let final_ass = tmp.join("final_id.ass");
    fs::write(&final_ass, processed_ass).unwrap();

    mux_combine_video(
        &mkvmerge,
        &tgt_raw,
        Some(&src_raw),
        &extra_subs,
        &final_ass,
        &out_mkv,
    )
    .unwrap();

    let out_tracks = inspect_all_tracks(&mkvmerge, &out_mkv).unwrap();
    assert_eq!(out_tracks.len(), 7);

    // 0: Video "JinwooStream" default
    assert_eq!(out_tracks[0].track_type, "video");
    assert_eq!(out_tracks[0].properties.track_name, "JinwooStream");
    assert!(out_tracks[0].properties.default_track);

    // 1: Audio [ja] pindah tepat di bawah Video & dinamai "Japanese" (menggantikan "Stereo")
    assert_eq!(out_tracks[1].track_type, "audio");
    assert_eq!(out_tracks[1].properties.language, "jpn");
    assert_eq!(out_tracks[1].properties.track_name, "Japanese");
    assert!(out_tracks[1].properties.default_track);

    // 2: Audio [eng] di urutan kedua
    assert_eq!(out_tracks[2].track_type, "audio");
    assert_eq!(out_tracks[2].properties.language, "eng");
    assert_eq!(out_tracks[2].properties.track_name, "English");
    assert!(!out_tracks[2].properties.default_track);

    // 3: Subtitle target [eng] default=false
    assert_eq!(out_tracks[3].track_type, "subtitles");
    assert_eq!(out_tracks[3].properties.language, "eng");
    assert_eq!(out_tracks[3].properties.track_name, "English");
    assert!(!out_tracks[3].properties.default_track);

    // 4 & 5: Subtitle non-Indonesia dari sumber MKV non-Kuramanime ikut tersalin + diberi nama bahasa!
    assert_eq!(out_tracks[4].track_type, "subtitles");
    assert_eq!(out_tracks[4].properties.language, "eng");
    assert_eq!(out_tracks[4].properties.track_name, "English");
    assert!(!out_tracks[4].properties.default_track);

    assert_eq!(out_tracks[5].track_type, "subtitles");
    assert_eq!(out_tracks[5].properties.language, "may");
    assert_eq!(out_tracks[5].properties.track_name, "Malay");
    assert!(!out_tracks[5].properties.default_track);

    // 6: Subtitle Bahasa Indonesia baru standar JinwooStream
    assert_eq!(out_tracks[6].track_type, "subtitles");
    assert_eq!(out_tracks[6].properties.language, "ind");
    assert_eq!(out_tracks[6].properties.track_name, "Bahasa Indonesia");
    assert!(out_tracks[6].properties.default_track);

    // Verifikasi seluruh track Non-Indonesia dari Target & Extra Source kini terkonversi ke ASS & memakai Branding Inggris JinwooStream!
    let verify_specs = vec![
        (out_tracks[3].id, tmp.join("v_tgt_en.ass")),
        (out_tracks[4].id, tmp.join("v_src_en.ass")),
        (out_tracks[5].id, tmp.join("v_src_ms.ass")),
        (out_tracks[6].id, tmp.join("v_new_id.ass")),
    ];
    jinwoosub::mkv::extract_tracks_batch(&mkvextract, &out_mkv, &verify_specs).unwrap();

    for (path, expected_title) in [
        (&verify_specs[0].1, "Title: English - JinwooStream"),
        (&verify_specs[1].1, "Title: English - JinwooStream"),
        (&verify_specs[2].1, "Title: Malay - JinwooStream"),
    ] {
        let content = fs::read_to_string(path).unwrap();
        assert!(content.contains(expected_title), "Missing {} in {:?}", expected_title, path);
        assert!(content.contains("Presented by v1.jinwoostream.lol"));
        assert!(content.contains("JinwooStream: Watch & Download Anime in Premium Quality"));
        assert!(content.contains(",Credits,Credits,0,0,0,,JINWOOSTREAM"));
        assert!(!content.contains("Dipersembahkan oleh"));
    }

    let id_content = fs::read_to_string(&verify_specs[3].1).unwrap();
    assert!(id_content.contains("Title: Bahasa Indonesia - JinwooStream"));
    assert!(id_content.contains("Dipersembahkan oleh v1.jinwoostream.lol"));
    assert!(id_content.contains("Terjemahan Bahasa Indonesia & Encode oleh\\NJINWOOSTREAM"));

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn test_parse_claude_content_multiline_and_edge_cases() {
    use jinwoosub::ass::{parse_ass, parse_claude_content, reconstruct_ass};

    let raw_claude = r#"Berikut hasil terjemahannya:
```text
1: Lirik pembuka tetap
2: Pada 1933, Partai Pekerja Jerman 
Sosialis Nasional berkuasa.
3: Aku Gamagoori Ira, 
Ketua Komite Kedisiplinan!
4: SERAGAM

GOKU

BINTANG

SATU
5: Jam pelajaran dimulai 
08:30 pagi di kelas
2-A bersama guru.
```
Semoga membantu!"#;

    let parsed = parse_claude_content(raw_claude, 5);
    assert_eq!(parsed.len(), 5);
    assert_eq!(parsed[0], "Lirik pembuka tetap");
    assert_eq!(
        parsed[1],
        "Pada 1933, Partai Pekerja Jerman\nSosialis Nasional berkuasa."
    );
    assert_eq!(
        parsed[2],
        "Aku Gamagoori Ira,\nKetua Komite Kedisiplinan!"
    );
    assert_eq!(parsed[3], "SERAGAM\nGOKU\nBINTANG\nSATU");
    // 08:30 dan 2-A TIDAK boleh salah terdeteksi sebagai indeks baru
    assert_eq!(
        parsed[4],
        "Jam pelajaran dimulai\n08:30 pagi di kelas\n2-A bersama guru."
    );

    // Uji kasus Claude melewatkan nomor lirik & memakai placeholder [LIRIK LAGU ED - tidak diterjemahkan]
    let skipped_and_placeholder = "3: Hai kamu!\n4: [LIRIK LAGU ED - tidak diterjemahkan]";
    let parsed_skip = parse_claude_content(skipped_and_placeholder, 4);
    assert_eq!(parsed_skip[0], "");
    assert_eq!(parsed_skip[1], "");
    assert_eq!(parsed_skip[2], "Hai kamu!");

    let sample_ass = r#"[Script Info]
ScriptType: v4.00+
PlayResX: 1920
PlayResY: 1080

[V4+ Styles]
Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding
Style: Default,Arial,48,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,2,0,2,10,10,10,1
Style: Sign,Arial,48,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,2,0,5,10,10,10,1

[Events]
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text
Dialogue: 0,0:00:01.00,0:00:02.00,Default,,0,0,0,,Keep OP Lyric
Dialogue: 0,0:00:02.00,0:00:05.00,Default,,0,0,0,,Multi line 1\NMulti line 2
Dialogue: 0,0:00:05.00,0:00:07.00,Sign,,0,0,0,,{\pos(200,200)}ONE\N\NSTAR\N\NULTIMA\N\NUNIFORM
Dialogue: 0,0:00:07.00,0:00:10.00,Default,,0,0,0,,Original ED Lyric
"#;

    let trans_full = vec![
        "".to_string(),
        "Baris Pertama\nBaris Kedua".to_string(),
        "SERAGAM\n\nGOKU\n\nBINTANG\n\nSATU".to_string(),
        "[LIRIK LAGU ED - tidak diterjemahkan]".to_string(),
    ];
    let ass_parsed = parse_ass(sample_ass);
    let out_ass = reconstruct_ass(ass_parsed, &trans_full).unwrap();

    assert!(out_ass.contains("Keep OP Lyric"));
    assert!(out_ass.contains("Baris Pertama\\NBaris Kedua"));
    assert!(out_ass.contains("{\\pos(200,200)}SERAGAM\\NGOKU\\NBINTANG\\NSATU"));
    assert!(out_ass.contains("Original ED Lyric"));
    assert!(!out_ass.contains("[LIRIK LAGU ED - tidak diterjemahkan]"));
}

#[test]
fn test_e2e_kill_la_kill_episode1_terjemahan_id_reconstruction() {
    use jinwoosub::ass::{ass_dialogues_to_srt_entries, parse_ass, parse_claude_content, reconstruct_ass};
    use jinwoosub::mkv::{extract_track, find_tool};
    use std::fs;
    use std::path::Path;

    let klk = Path::new("test_assets/Kill La Kill - S01E01 - If Only I Had Thorns Like A Thistle.mkv");
    let claude_id = Path::new("temp_sub/Kill La Kill S01E01 terjemahan ID.md");
    let mkvextract = match find_tool("mkvextract") {
        Ok(p) => p,
        Err(_) => return,
    };
    if !klk.exists() || !claude_id.exists() {
        return;
    }

    let tmp_ass = Path::new("temp_sub").join("test_klk_track4_verify.ass");
    let _ = fs::remove_file(&tmp_ass);
    extract_track(&mkvextract, klk, 4, &tmp_ass).unwrap();

    let raw_ass = fs::read_to_string(&tmp_ass).unwrap();
    let _ = fs::remove_file(&tmp_ass);

    let parsed = parse_ass(&raw_ass);
    let entries = ass_dialogues_to_srt_entries(&parsed.dialogues);
    assert_eq!(entries.len(), 2203);

    let claude_content = fs::read_to_string(claude_id).unwrap();
    let translations = parse_claude_content(&claude_content, entries.len());
    assert_eq!(translations.len(), 2203);

    let rebuilt = reconstruct_ass(parsed, &translations).unwrap();

    // Verifikasi seluruh dialog multi-baris yang sebelumnya terpotong kini UTUH 100%:
    assert!(rebuilt.contains("Pada 1933, Partai Pekerja Jerman\\NSosialis Nasional berkuasa."));
    assert!(rebuilt.contains("Maaf, tapi kami sedang\\Nmengikuti pelajaran."));
    assert!(rebuilt.contains("Aku Gamagoori Ira,\\NKetua Komite Kedisiplinan!"));
    assert!(rebuilt.contains("SERAGAM\\NGOKU\\NBINTANG\\NSATU"));
    assert!(rebuilt.contains("adalah Kapten Klub Tenis,\\NHakodate Omiko."));
    assert!(rebuilt.contains("Krisis menimpa Ryuuko, yang tak mampu\\Nmengeluarkan kekuatanku dengan baik."));

    // Verifikasi lirik ED tidak berubah menjadi placeholder [LIRIK LAGU ED - tidak diterjemahkan]
    assert!(!rebuilt.contains("[LIRIK LAGU ED - tidak diterjemahkan]"));
    assert!(rebuilt.contains("dareka ga katteni kimeta readymade na"));
}

#[test]
fn test_e2e_mux_exclude_old_indonesian_track() {
    use jinwoosub::mkv::{
        find_tool, inspect_all_tracks, is_indonesian_language, mux_combine_video_with_exclusions,
    };
    use std::fs;
    use std::path::Path;
    use std::process::Command;

    let ffmpeg = match find_tool("ffmpeg") {
        Ok(p) => p,
        Err(_) => return,
    };
    let mkvmerge = match find_tool("mkvmerge") {
        Ok(p) => p,
        Err(_) => return,
    };

    let tmp = Path::new("temp_sub").join("test_e2e_replace_id");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();

    let ass_old = tmp.join("old_id.ass");
    let ass_new = tmp.join("new_id.ass");
    let content_base = "[Script Info]\nScriptType: v4.00+\n\n[V4+ Styles]\nFormat: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\nStyle: Default,Arial,24,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,2,0,2,10,10,10,1\n\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\nDialogue: 0,0:00:00.10,0:00:00.90,Default,,0,0,0,,Halo\n";
    fs::write(&ass_old, content_base).unwrap();
    fs::write(&ass_new, content_base).unwrap();

    let in_mkv = tmp.join("encoded_with_old_id.mkv");
    let out_mkv = tmp.join("fixed_output.mkv");

    let ok = Command::new(&ffmpeg)
        .args([
            "-y", "-f", "lavfi", "-i", "color=c=black:s=160x90:d=1",
            "-f", "lavfi", "-i", "anullsrc=d=1",
            "-i", ass_old.to_str().unwrap(),
            "-i", ass_old.to_str().unwrap(),
            "-map", "0:v", "-map", "1:a", "-map", "2:s", "-map", "3:s",
            "-metadata:s:a:0", "language=jpn",
            "-metadata:s:s:0", "language=ind",
            "-metadata:s:s:0", "title=Bahasa Indonesia",
            "-metadata:s:s:1", "language=eng",
            "-metadata:s:s:1", "title=Dialog - ENG",
            "-c:v", "libx264", "-c:a", "aac", "-c:s", "ass",
            in_mkv.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(ok.status.success());

    let tracks = inspect_all_tracks(&mkvmerge, &in_mkv).unwrap();
    let old_id_subs: Vec<u64> = tracks
        .iter()
        .filter(|t| t.track_type == "subtitles" && is_indonesian_language(t))
        .map(|t| t.id)
        .collect();
    assert_eq!(old_id_subs, vec![2]);

    mux_combine_video_with_exclusions(
        &mkvmerge,
        &in_mkv,
        None,
        &[],
        &old_id_subs,
        &ass_new,
        &out_mkv,
    )
    .unwrap();

    let fixed_tracks = inspect_all_tracks(&mkvmerge, &out_mkv).unwrap();
    let id_count = fixed_tracks
        .iter()
        .filter(|t| t.track_type == "subtitles" && is_indonesian_language(t))
        .count();
    assert_eq!(id_count, 1, "Trek Bahasa Indonesia lama harus diganti agar hanya ada 1");
    assert_eq!(fixed_tracks.len(), 4);

    // Uji juga overwrite in-place (output == input filename yang sama persis, tanpa _FIXED!)
    mux_combine_video_with_exclusions(
        &mkvmerge,
        &in_mkv,
        None,
        &[],
        &old_id_subs,
        &ass_new,
        &in_mkv,
    )
    .unwrap();
    let in_place_tracks = inspect_all_tracks(&mkvmerge, &in_mkv).unwrap();
    let in_place_id_count = in_place_tracks
        .iter()
        .filter(|t| t.track_type == "subtitles" && is_indonesian_language(t))
        .count();
    assert_eq!(in_place_id_count, 1);
    assert_eq!(in_place_tracks.len(), 4);

    // Pastikan track Non-Indonesia ('Dialog - ENG') di mux_combine_video_with_exclusions
    // dinormalisasi track name-nya sesuai ID bahasa ('English') & terpasang Title/Branding Inggris tanpa duplikasi saat overwrite in-place
    let eng_track = in_place_tracks
        .iter()
        .find(|t| t.track_type == "subtitles" && jinwoosub::mkv::is_english_language(t))
        .unwrap();
    assert_eq!(eng_track.properties.track_name, "English");
    let chk_eng = tmp.join("chk_eng_combine.ass");
    jinwoosub::mkv::extract_track(&find_tool("mkvextract").unwrap(), &in_mkv, eng_track.id, &chk_eng).unwrap();
    let chk_eng_content = fs::read_to_string(&chk_eng).unwrap();
    assert!(chk_eng_content.contains("Title: English - JinwooStream"));
    assert_eq!(
        chk_eng_content
            .lines()
            .filter(|l| l.contains("Presented by v1.jinwoostream.lol"))
            .count(),
        1
    );
    assert_eq!(
        chk_eng_content
            .lines()
            .filter(|l| l.contains(",Credits,Credits,0,0,0,,JINWOOSTREAM"))
            .count(),
        1
    );

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn test_detect_subtitle_language_from_content_accuracy() {
    use jinwoosub::mkv::detect_subtitle_language_from_content;
    use std::path::Path;

    // 1. English dialog murni dengan nama file netral
    let en_lines = [
        "What are you doing here?",
        "I don't think that's a good idea, because they will notice.",
        "We should leave before it's too late.",
    ];
    let res_en = detect_subtitle_language_from_content(Path::new("ep01.ass"), None, &en_lines);
    assert_eq!(res_en.lang_code, "en");
    assert_eq!(res_en.display_name, "English");
    assert!(res_en.is_confident);
    assert!(!res_en.is_forced);

    // 2. Indonesian dialog meskipun judul file mengandung kata Inggris ('To_Your_Eternity')
    let id_lines = [
        "Apa yang sedang kamu lakukan di sini?",
        "Aku rasa itu bukan ide yang bagus, karena mereka pasti tahu.",
        "Kita harus pergi sebelum semuanya terlambat.",
    ];
    let res_id = detect_subtitle_language_from_content(
        Path::new("To_Your_Eternity_01.ass"),
        None,
        &id_lines,
    );
    assert_eq!(res_id.lang_code, "id");
    assert_eq!(res_id.display_name, "Bahasa Indonesia");
    assert!(res_id.is_confident);

    // 3. Malay dialog unik
    let ms_lines = [
        "Awak hendak pergi ke mana sekarang?",
        "Kerana budak itu tiada di rumah.",
        "Sahaja awak buat macam ini.",
    ];
    let res_ms = detect_subtitle_language_from_content(Path::new("sub_my.srt"), None, &ms_lines);
    assert_eq!(res_ms.lang_code, "ms");
    assert!(res_ms.is_confident);

    // 4. Skrip Non-Latin (Japanese & Arabic)
    let ja_lines = ["ここに何をしているんだ？早く逃げろ！"];
    let res_ja = detect_subtitle_language_from_content(Path::new("track.ass"), None, &ja_lines);
    assert_eq!(res_ja.lang_code, "ja");
    assert!(res_ja.is_confident);

    let ar_lines = ["ماذا تفعل هنا؟ علينا أن نهرب الآن!"];
    let res_ar = detect_subtitle_language_from_content(Path::new("track.srt"), None, &ar_lines);
    assert_eq!(res_ar.lang_code, "ar");
    assert!(res_ar.is_confident);

    // 5. Signs pendek ambigu + petunjuk nama file Forced
    let short_signs = ["TAKESHI MORO", "CHAPTER ONE"];
    let res_forced = detect_subtitle_language_from_content(
        Path::new("HYUTICA_01.en.forced.ass"),
        None,
        &short_signs,
    );
    assert_eq!(res_forced.lang_code, "en");
    assert!(res_forced.is_forced);
    assert!(!res_forced.is_confident);
}

#[test]
fn test_e2e_combine_english_ass_and_default_rules() {
    use jinwoosub::ass::{process_existing_ass_with_options, JinwooAssOptions};
    use jinwoosub::mkv::{
        extract_tracks_batch, find_tool, inspect_all_tracks, mux_combine_video_with_config,
        track_matches_language_code, CombinedSubtitleConfig,
    };
    use std::fs;
    use std::path::Path;
    use std::process::Command;

    let ffmpeg = match find_tool("ffmpeg") {
        Ok(p) => p,
        Err(_) => return,
    };
    let mkvmerge = match find_tool("mkvmerge") {
        Ok(p) => p,
        Err(_) => return,
    };
    let mkvextract = match find_tool("mkvextract") {
        Ok(p) => p,
        Err(_) => return,
    };

    let tmp = Path::new("temp_sub").join("test_e2e_combine_english_ass");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();

    let base_ass = "[Script Info]\nScriptType: v4.00+\nPlayResX: 1920\nPlayResY: 1080\n\n[V4+ Styles]\nFormat: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\nStyle: Default,Arial,48,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,2,0,2,10,10,10,1\n\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\nDialogue: 0,0:00:01.00,0:00:03.00,Default,,0,0,0,,What are you doing here?\n";
    let old_sub_path = tmp.join("old_en.ass");
    fs::write(&old_sub_path, base_ass).unwrap();

    let new_en_ass_processed =
        process_existing_ass_with_options(base_ass, &JinwooAssOptions::international("English"))
            .unwrap();
    let new_en_ass_path = tmp.join("new_en_ready.ass");
    fs::write(&new_en_ass_path, &new_en_ass_processed).unwrap();

    // 1. Target MKV hanya memiliki sub English lama (belum ada Bahasa Indonesia) -> sub baru EN harus menjadi Default = Yes!
    let tgt_no_id = tmp.join("target_only_en.mkv");
    let ok = Command::new(&ffmpeg)
        .args([
            "-y", "-f", "lavfi", "-i", "color=c=black:s=160x90:d=1",
            "-f", "lavfi", "-i", "anullsrc=d=1",
            "-i", old_sub_path.to_str().unwrap(),
            "-map", "0:v", "-map", "1:a", "-map", "2:s",
            "-metadata:s:a:0", "language=jpn",
            "-metadata:s:s:0", "language=eng",
            "-metadata:s:s:0", "title=Old Full",
            "-disposition:s:0", "default",
            "-c:v", "libx264", "-c:a", "aac", "-c:s", "ass",
            tgt_no_id.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(ok.status.success());

    let tracks_before = inspect_all_tracks(&mkvmerge, &tgt_no_id).unwrap();
    let matching_en: Vec<u64> = tracks_before
        .iter()
        .filter(|t| t.track_type == "subtitles" && track_matches_language_code(t, "en"))
        .map(|t| t.id)
        .collect();
    assert_eq!(matching_en, vec![2]);

    // Pertahankan old_en -> old_en jadi default=false, new_en jadi default=true (karena belum ada sub ID)
    let out_keep = tmp.join("out_en_keep.mkv");
    let cfg_keep = CombinedSubtitleConfig {
        language_code: "en".to_string(),
        track_name: "English".to_string(),
        is_forced: false,
        exclude_target_sub_ids: Vec::new(),
        ..Default::default()
    };
    mux_combine_video_with_config(
        &mkvmerge,
        &tgt_no_id,
        None,
        &[],
        &cfg_keep,
        &new_en_ass_path,
        &out_keep,
    )
    .unwrap();

    let res_keep = inspect_all_tracks(&mkvmerge, &out_keep).unwrap();
    assert_eq!(res_keep.len(), 4);
    assert_eq!(res_keep[2].properties.track_name, "English");
    assert!(!res_keep[2].properties.default_track);
    assert_eq!(res_keep[3].properties.language, "eng");
    assert_eq!(res_keep[3].properties.track_name, "English");
    assert!(res_keep[3].properties.default_track);

    let chk_paths = vec![(res_keep[3].id, tmp.join("chk_added_en.ass"))];
    extract_tracks_batch(&mkvextract, &out_keep, &chk_paths).unwrap();
    let added_en = fs::read_to_string(&chk_paths[0].1).unwrap();
    assert!(added_en.contains("Title: English - JinwooStream"));
    assert!(added_en.contains("Presented by v1.jinwoostream.lol"));
    assert!(added_en.contains(",Credits,Credits,0,0,0,,JINWOOSTREAM"));
    assert!(!added_en.contains("Dipersembahkan oleh"));

    // 2. Jika target SUDAH memiliki sub Bahasa Indonesia, menambahkan English menjaga Indonesia tetap Default = Yes & English Default = No!
    let tgt_has_id = tmp.join("target_has_id.mkv");
    let ok2 = Command::new(&ffmpeg)
        .args([
            "-y", "-f", "lavfi", "-i", "color=c=black:s=160x90:d=1",
            "-f", "lavfi", "-i", "anullsrc=d=1",
            "-i", old_sub_path.to_str().unwrap(),
            "-map", "0:v", "-map", "1:a", "-map", "2:s",
            "-metadata:s:a:0", "language=jpn",
            "-metadata:s:s:0", "language=ind",
            "-metadata:s:s:0", "title=Bahasa Indonesia",
            "-disposition:s:0", "default",
            "-c:v", "libx264", "-c:a", "aac", "-c:s", "ass",
            tgt_has_id.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(ok2.status.success());

    let out_with_id = tmp.join("out_id_default_en_nondef.mkv");
    mux_combine_video_with_config(
        &mkvmerge,
        &tgt_has_id,
        None,
        &[],
        &cfg_keep,
        &new_en_ass_path,
        &out_with_id,
    )
    .unwrap();

    let res_id = inspect_all_tracks(&mkvmerge, &out_with_id).unwrap();
    assert_eq!(res_id.len(), 4);
    assert_eq!(res_id[2].properties.language, "ind");
    assert_eq!(res_id[2].properties.track_name, "Bahasa Indonesia");
    assert!(res_id[2].properties.default_track);
    assert_eq!(res_id[3].properties.language, "eng");
    assert_eq!(res_id[3].properties.track_name, "English");
    assert!(!res_id[3].properties.default_track);

    let _ = fs::remove_dir_all(&tmp);
}


#[test]
fn test_combine_standalone_srt_and_ass_formats() {
    use jinwoosub::ass::{process_existing_ass_for_jinwoostream, srt_to_jinwoostream_ass};
    use jinwoosub::mkv::{find_tool, inspect_all_tracks, mux_combine_video};
    use jinwoosub::srt::{parse_srt, read_subtitle_file_lossy};
    use std::fs;
    use std::path::Path;
    use std::process::Command;

    let tmp = Path::new("temp_sub").join("test_standalone_sub_formats");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();

    // 1. Uji pembacaan file .srt ber-BOM UTF-16 LE & tag HTML (<b>, <i>, <font>)
    let srt_text = "\u{feff}1\r\n00:00:01,000 --> 00:00:04,000\r\n<b>Tebal</b> dan <font color=\"#FFFF00\">warna</font> Kuramanime\r\n\r\n2\r\n00:00:05,000 --> 00:00:08,000\r\n<i>Bisikan hati</i>\r\n";
    let mut utf16_bytes = vec![0xFFu8, 0xFEu8];
    for u in srt_text.encode_utf16() {
        utf16_bytes.extend_from_slice(&u.to_le_bytes());
    }
    let srt_utf16_path = tmp.join("subdl_utf16.srt");
    fs::write(&srt_utf16_path, &utf16_bytes).unwrap();

    let loaded_srt = read_subtitle_file_lossy(&srt_utf16_path).unwrap();
    let entries = parse_srt(&loaded_srt);
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].index, 1);

    let raw_ass_from_srt = srt_to_jinwoostream_ass(&entries, &[]).unwrap();
    let processed_srt_ass = process_existing_ass_for_jinwoostream(&raw_ass_from_srt).unwrap();
    assert!(processed_srt_ass.contains("{\\b1}Tebal{\\b0} dan warna JinwooStream"));
    assert!(processed_srt_ass.contains(",italics,,0,0,0,,Bisikan hati"));
    assert!(!processed_srt_ass.contains("<font"));

    // Pastikan tidak ada duplikasi dialog branding ketika srt_to_jinwoostream_ass diproses ulang
    let brand_count = processed_srt_ass
        .lines()
        .filter(|l| l.contains("v1.jinwoostream.lol"))
        .count();
    assert_eq!(brand_count, 1);

    // 2. Uji E2E muxing standalone .srt & .ass ke MKV jika ffmpeg & mkvmerge tersedia
    let mkvmerge = match find_tool("mkvmerge") {
        Ok(p) => p,
        Err(_) => {
            let _ = fs::remove_dir_all(&tmp);
            return;
        }
    };
    if let Ok(ffmpeg) = find_tool("ffmpeg") {
        let tgt = tmp.join("target_only.mkv");
        let ok = Command::new(&ffmpeg)
            .args([
                "-y", "-f", "lavfi", "-i", "color=c=black:s=160x90:d=1",
                "-f", "lavfi", "-i", "anullsrc=d=1",
                "-map", "0:v", "-map", "1:a",
                "-metadata:s:a:0", "language=jpn",
                "-c:v", "libx264", "-c:a", "aac",
                tgt.to_str().unwrap(),
            ])
            .output()
            .unwrap();
        assert!(ok.status.success());

        let final_ass_path = tmp.join("ready_from_srt.ass");
        fs::write(&final_ass_path, &processed_srt_ass).unwrap();

        let out_mkv = tmp.join("combined_from_srt.mkv");
        mux_combine_video(&mkvmerge, &tgt, None, &[], &final_ass_path, &out_mkv).unwrap();

        let tracks = inspect_all_tracks(&mkvmerge, &out_mkv).unwrap();
        assert_eq!(tracks.len(), 3);
        assert_eq!(tracks[2].track_type, "subtitles");
        assert_eq!(tracks[2].properties.language, "ind");
        assert_eq!(tracks[2].properties.track_name, "Bahasa Indonesia");
        assert!(tracks[2].properties.default_track);
    }

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn test_ass_options_indonesian_international_and_forced_style_only() {
    use jinwoosub::ass::{
        process_existing_ass_with_options, srt_to_jinwoostream_ass_with_options, JinwooAssOptions,
    };
    use jinwoosub::srt::parse_srt;

    let sample_srt = "1\n00:00:10,000 --> 00:00:12,000\n{\\an8}<i>Judul Episode</i>\n\n2\n00:00:15,000 --> 00:00:18,000\nHello world!\n";
    let entries = parse_srt(sample_srt);

    // 1. Mode Indonesia
    let id_ass =
        srt_to_jinwoostream_ass_with_options(&entries, &[], &JinwooAssOptions::indonesian())
            .unwrap();
    assert!(id_ass.contains("Title: Bahasa Indonesia - JinwooStream"));
    assert!(id_ass.contains("Dipersembahkan oleh v1.jinwoostream.lol"));
    assert!(id_ass.contains("JinwooStream: Streaming & Download Anime Kualitas Premium"));
    assert!(id_ass.contains(",italicstop,,0,0,0,,{\\an8}Judul Episode"));
    assert!(id_ass.contains(
        "Dialogue: 0,0:00:15.00,0:00:18.00,Credits,Credits,0,0,0,,Terjemahan Bahasa Indonesia & Encode oleh\\NJINWOOSTREAM"
    ));

    // 2. Mode International (Subtitle selain Indonesia)
    let en_opts = JinwooAssOptions::international("English");
    let en_ass = srt_to_jinwoostream_ass_with_options(&entries, &[], &en_opts).unwrap();
    assert!(en_ass.contains("Title: English - JinwooStream"));
    assert!(en_ass.contains("Presented by v1.jinwoostream.lol"));
    assert!(en_ass.contains("JinwooStream: Watch & Download Anime in Premium Quality"));
    assert!(!en_ass.contains("Dipersembahkan oleh"));
    assert!(!en_ass.contains("Terjemahan Bahasa Indonesia"));
    assert!(en_ass.contains("Dialogue: 0,0:00:15.00,0:00:18.00,Credits,Credits,0,0,0,,JINWOOSTREAM"));

    // Idempotensi: memproses ulang ASS International tidak menduplikasi branding/credits
    let en_reprocessed = process_existing_ass_with_options(&en_ass, &en_opts).unwrap();
    assert_eq!(
        en_reprocessed
            .lines()
            .filter(|l| l.contains("Presented by v1.jinwoostream.lol"))
            .count(),
        1
    );
    assert_eq!(
        en_reprocessed
            .lines()
            .filter(|l| l.contains(",Credits,Credits,"))
            .count(),
        1
    );

    // 3. Mode Forced StyleOnly (Title + Style ASS saja, tanpa Branding Pembuka / Ending Credits)
    let forced_opts = JinwooAssOptions::style_only("English (Forced)");
    let forced_ass = srt_to_jinwoostream_ass_with_options(&entries, &[], &forced_opts).unwrap();
    assert!(forced_ass.contains("Title: English (Forced) - JinwooStream"));
    assert!(forced_ass.contains("Style: Default,Gandhi Sans"));
    assert!(!forced_ass.contains("Style: Credits"));
    assert!(!forced_ass.contains("v1.jinwoostream.lol"));
    assert!(!forced_ass.contains("Credits,Credits"));
}

#[test]
fn test_label_real_toonshub_track_planning_and_languages() {
    use jinwoosub::mkv::{
        find_tool, get_language_display_name, inspect_all_tracks, is_sdh_track,
        resolve_ass_track_title_label, resolve_effective_subtitle_language,
        resolve_labeled_track_name, select_default_audio_id, select_default_subtitle_id_for_label,
    };
    use std::path::Path;

    assert_eq!(get_language_display_name(None, "nob"), "Norwegian");
    assert_eq!(get_language_display_name(None, "nb"), "Norwegian");
    assert_eq!(get_language_display_name(None, "gre"), "Greek");
    assert_eq!(
        get_language_display_name(None, "pt-pt"),
        "Portuguese (Portugal)"
    );
    assert_eq!(get_language_display_name(None, "es-es"), "Spanish (Spain)");

    let sample_mkv = Path::new(
        "test_assets/Devils.Crest.S01E05.1080p.AMZN.WEB-DL.DUAL.DDP2.0.H.265.MSubs-ToonsHub.mkv",
    );
    let mkvmerge = match find_tool("mkvmerge") {
        Ok(p) => p,
        Err(_) => return,
    };
    if !sample_mkv.exists() {
        return;
    }

    let tracks = inspect_all_tracks(&mkvmerge, sample_mkv).unwrap();
    let audio: Vec<_> = tracks.iter().filter(|t| t.track_type == "audio").collect();
    let subs: Vec<_> = tracks
        .iter()
        .filter(|t| t.track_type == "subtitles")
        .collect();

    assert_eq!(audio.len(), 2);
    assert_eq!(subs.len(), 31);
    assert_eq!(select_default_audio_id(&audio), Some(1));
    assert_eq!(resolve_labeled_track_name(Some(&mkvmerge), audio[0]), "Japanese");
    assert_eq!(resolve_labeled_track_name(Some(&mkvmerge), audio[1]), "English");
    assert_eq!(select_default_subtitle_id_for_label(&subs), Some(18));

    // Verifikasi kasus penting pada 31 track ToonsHub:
    let tr_en = subs.iter().find(|t| t.id == 3).unwrap();
    assert_eq!(resolve_labeled_track_name(Some(&mkvmerge), tr_en), "English");
    assert_eq!(resolve_ass_track_title_label(Some(&mkvmerge), tr_en, "English"), "English");

    let tr_forced = subs.iter().find(|t| t.id == 4).unwrap();
    assert!(tr_forced.properties.forced_track);
    assert_eq!(resolve_labeled_track_name(Some(&mkvmerge), tr_forced), "Forced");
    assert_eq!(
        resolve_ass_track_title_label(Some(&mkvmerge), tr_forced, "Forced"),
        "English (Forced)"
    );

    let tr_zh_hans = subs.iter().find(|t| t.id == 6).unwrap();
    assert_eq!(
        resolve_labeled_track_name(Some(&mkvmerge), tr_zh_hans),
        "Chinese (Simplified)"
    );
    assert_eq!(
        resolve_ass_track_title_label(Some(&mkvmerge), tr_zh_hans, "Chinese (Simplified)"),
        "Chinese (Simplified)"
    );
    assert_eq!(resolve_effective_subtitle_language(tr_zh_hans), "zh-Hans");

    let tr_gre = subs.iter().find(|t| t.id == 14).unwrap();
    assert_eq!(resolve_labeled_track_name(Some(&mkvmerge), tr_gre), "Greek");

    let tr_ind = subs.iter().find(|t| t.id == 18).unwrap();
    assert_eq!(
        resolve_labeled_track_name(Some(&mkvmerge), tr_ind),
        "Bahasa Indonesia"
    );

    let tr_sdh = subs.iter().find(|t| t.id == 21).unwrap();
    assert!(is_sdh_track(tr_sdh));
    assert_eq!(resolve_labeled_track_name(Some(&mkvmerge), tr_sdh), "SDH");
    assert_eq!(
        resolve_ass_track_title_label(Some(&mkvmerge), tr_sdh, "SDH"),
        "Japanese (SDH)"
    );

    let tr_nob = subs.iter().find(|t| t.id == 24).unwrap();
    assert_eq!(resolve_labeled_track_name(Some(&mkvmerge), tr_nob), "Norwegian");

    // Verifikasi audio bernama grup rilis (mis. [Judas]) selalu dinormalisasi sesuai kode bahasanya
    let judas_ja = MkvTrack {
        id: 1,
        track_type: "audio".to_string(),
        codec: "Opus".to_string(),
        properties: MkvTrackProperties {
            language: "jpn".to_string(),
            language_ietf: "ja".to_string(),
            track_name: "[Judas] JAP Stereo (Opus 112Kbps)".to_string(),
            ..Default::default()
        },
    };
    let judas_en = MkvTrack {
        id: 2,
        track_type: "audio".to_string(),
        codec: "Opus".to_string(),
        properties: MkvTrackProperties {
            language: "eng".to_string(),
            language_ietf: "en".to_string(),
            track_name: "[Judas] ENG Stereo (Opus 112Kbps)".to_string(),
            ..Default::default()
        },
    };
    assert_eq!(resolve_labeled_track_name(Some(&mkvmerge), &judas_ja), "Japanese");
    assert_eq!(resolve_labeled_track_name(Some(&mkvmerge), &judas_en), "English");
}

#[test]
fn test_reject_pgs_image_subtitle_selection() {
    use jinwoosub::mkv::{
        is_image_subtitle, is_pure_english, is_supported_text_subtitle, select_subtitle_track,
    };
    use jinwoosub::types::{MkvTrack, MkvTrackProperties};

    let pgs_full = MkvTrack {
        id: 3,
        track_type: "subtitles".to_string(),
        codec: "HDMV PGS".to_string(),
        properties: MkvTrackProperties {
            language: "eng".to_string(),
            language_ietf: "en".to_string(),
            track_name: "English [Full] (PGS)".to_string(),
            codec_id: "S_HDMV/PGS".to_string(),
            ..Default::default()
        },
    };
    let pgs_signs = MkvTrack {
        id: 4,
        track_type: "subtitles".to_string(),
        codec: "HDMV PGS".to_string(),
        properties: MkvTrackProperties {
            language: "eng".to_string(),
            language_ietf: "en".to_string(),
            track_name: "English [Signs/Songs] (PGS)".to_string(),
            codec_id: "S_HDMV/PGS".to_string(),
            ..Default::default()
        },
    };

    assert!(is_image_subtitle(&pgs_full));
    assert!(!is_supported_text_subtitle(&pgs_full));
    assert!(!is_pure_english(&pgs_full));

    // Jika MKV hanya punya PGS, select_subtitle_track menolak dengan pesan jelas (bukan extract .sup sebagai .srt)
    let err = select_subtitle_track(&[pgs_full.clone(), pgs_signs]).unwrap_err();
    assert!(err.contains("HDMV PGS") || err.contains("PGS/VobSub"));
    assert!(err.contains("OCR"));

    // Jika ada campuran PGS + SRT/ASS teks, pilih otomatis track teksnya!
    let srt_en = MkvTrack {
        id: 5,
        track_type: "subtitles".to_string(),
        codec: "SubRip/SRT".to_string(),
        properties: MkvTrackProperties {
            language: "eng".to_string(),
            language_ietf: "en".to_string(),
            track_name: "English".to_string(),
            codec_id: "S_TEXT/UTF8".to_string(),
            ..Default::default()
        },
    };
    let picked = select_subtitle_track(&[pgs_full, srt_en]).unwrap();
    assert_eq!(picked.id, 5);
}

#[test]
fn test_e2e_mux_label_video_multisub_and_in_place() {
    use jinwoosub::ass::{srt_to_jinwoostream_ass_with_options, JinwooAssOptions};
    use jinwoosub::mkv::{
        extract_tracks_batch, find_tool, inspect_all_tracks, is_sdh_track, mux_label_video,
        resolve_ass_track_title_label, resolve_effective_subtitle_language,
        resolve_labeled_track_name, select_default_subtitle_id_for_label, LabelReplacedSubtitle,
    };
    use jinwoosub::srt::{parse_srt, read_subtitle_file_lossy};
    use std::fs;
    use std::path::Path;
    use std::process::Command;

    let ffmpeg = match find_tool("ffmpeg") {
        Ok(p) => p,
        Err(_) => return,
    };
    let mkvmerge = match find_tool("mkvmerge") {
        Ok(p) => p,
        Err(_) => return,
    };
    let mkvextract = match find_tool("mkvextract") {
        Ok(p) => p,
        Err(_) => return,
    };

    let tmp = Path::new("temp_sub").join("test_e2e_label_multisub");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();

    let s_en = tmp.join("en.srt");
    let s_forced = tmp.join("forced.srt");
    let s_sdh = tmp.join("sdh.srt");
    let s_id = tmp.join("id.srt");
    fs::write(&s_en, "1\n00:00:01,000 --> 00:00:03,000\nHello\n").unwrap();
    fs::write(&s_forced, "1\n00:00:02,000 --> 00:00:04,000\n{\\an8}CHAPTER ONE\n").unwrap();
    fs::write(&s_sdh, "1\n00:00:01,000 --> 00:00:03,000\n(Bell rings)\n").unwrap();
    fs::write(&s_id, "1\n00:00:01,000 --> 00:00:03,000\nHalo\n").unwrap();

    let raw_mkv = tmp.join("raw_nyaa_multisub.mkv");
    let ok = Command::new(&ffmpeg)
        .args([
            "-y", "-f", "lavfi", "-i", "color=c=black:s=320x180:d=2",
            "-f", "lavfi", "-i", "anullsrc=d=2",
            "-f", "lavfi", "-i", "anullsrc=d=2",
            "-i", s_en.to_str().unwrap(),
            "-i", s_forced.to_str().unwrap(),
            "-i", s_sdh.to_str().unwrap(),
            "-i", s_id.to_str().unwrap(),
            "-map", "0:v", "-map", "1:a", "-map", "2:a",
            "-map", "3:s", "-map", "4:s", "-map", "5:s", "-map", "6:s",
            "-metadata:s:v:0", "title=ToonsHub",
            "-metadata:s:a:0", "language=eng",
            "-metadata:s:a:0", "title=[Judas] ENG Stereo (Opus 112Kbps)",
            "-metadata:s:a:1", "language=jpn",
            "-metadata:s:a:1", "title=[Judas] JAP Stereo (Opus 112Kbps)",
            "-metadata:s:s:0", "language=eng", "-disposition:s:0", "default",
            "-metadata:s:s:1", "language=eng", "-metadata:s:s:1", "title=Forced", "-disposition:s:1", "forced",
            "-metadata:s:s:2", "language=jpn", "-metadata:s:s:2", "title=SDH",
            "-metadata:s:s:3", "language=ind", "-disposition:s:3", "0",
            "-c:v", "libx264", "-c:a", "aac", "-c:s", "srt",
            raw_mkv.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(ok.status.success(), "ffmpeg failed: {}", String::from_utf8_lossy(&ok.stderr));

    let tracks = inspect_all_tracks(&mkvmerge, &raw_mkv).unwrap();
    let subs: Vec<_> = tracks.iter().filter(|t| t.track_type == "subtitles").collect();
    let default_sub_id = select_default_subtitle_id_for_label(&subs);

    let extract_specs: Vec<(u64, std::path::PathBuf)> = subs
        .iter()
        .map(|s| (s.id, tmp.join(format!("ext_{}.srt", s.id))))
        .collect();
    extract_tracks_batch(&mkvextract, &raw_mkv, &extract_specs).unwrap();

    let mut replaced = Vec::new();
    for (s, (_, raw_path)) in subs.iter().zip(extract_specs.iter()) {
        let track_name = resolve_labeled_track_name(Some(&mkvmerge), s);
        let title_label = resolve_ass_track_title_label(Some(&mkvmerge), s, &track_name);
        let opts = if s.properties.forced_track {
            JinwooAssOptions::style_only(&title_label)
        } else if jinwoosub::mkv::is_indonesian_language(s) {
            JinwooAssOptions::indonesian()
        } else {
            JinwooAssOptions::international(&title_label)
        };
        let content = read_subtitle_file_lossy(raw_path).unwrap();
        let entries = parse_srt(&content);
        let ass_str = srt_to_jinwoostream_ass_with_options(&entries, &[], &opts).unwrap();
        let out_ass = tmp.join(format!("ready_{}.ass", s.id));
        fs::write(&out_ass, ass_str).unwrap();

        replaced.push(LabelReplacedSubtitle {
            original_track_id: s.id,
            ass_path: out_ass,
            language_code: resolve_effective_subtitle_language(s),
            track_name,
            is_default: Some(s.id) == default_sub_id,
            is_forced: s.properties.forced_track,
            is_hearing_impaired: is_sdh_track(s),
        });
    }

    // Mux ke output baru sekaligus uji in-place overwrite
    let labeled_mkv = tmp.join("JinwooStream_Labeled.mkv");
    mux_label_video(&mkvmerge, &raw_mkv, &replaced, None, &labeled_mkv).unwrap();
    mux_label_video(&mkvmerge, &labeled_mkv, &replaced, None, &labeled_mkv).unwrap();

    let out_tracks = inspect_all_tracks(&mkvmerge, &labeled_mkv).unwrap();
    assert_eq!(out_tracks.len(), 7);
    assert_eq!(out_tracks[0].properties.track_name, "JinwooStream");
    // Audio [ja] otomatis pindah tepat di bawah Video dan jadi default
    assert_eq!(out_tracks[1].track_type, "audio");
    assert_eq!(out_tracks[1].properties.language, "jpn");
    assert_eq!(out_tracks[1].properties.track_name, "Japanese");
    assert!(out_tracks[1].properties.default_track);
    assert_eq!(out_tracks[2].properties.language, "eng");
    assert_eq!(out_tracks[2].properties.track_name, "English");
    assert!(!out_tracks[2].properties.default_track);

    // Subtitle tetap mempertahankan urutan asli MKV dan semuanya ASS (S_TEXT/ASS)
    assert_eq!(out_tracks[3].properties.track_name, "English");
    assert!(!out_tracks[3].properties.default_track);
    assert_eq!(out_tracks[3].properties.codec_id, "S_TEXT/ASS");

    assert_eq!(out_tracks[4].properties.track_name, "Forced");
    assert!(out_tracks[4].properties.forced_track);
    assert!(!out_tracks[4].properties.default_track);

    assert_eq!(out_tracks[5].properties.track_name, "SDH");
    assert!(out_tracks[5].properties.flag_hearing_impaired);

    assert_eq!(out_tracks[6].properties.track_name, "Bahasa Indonesia");
    assert!(out_tracks[6].properties.default_track);

    // Ekstrak kembali track hasil mux & verifikasi konten ASS branding
    let check_specs = vec![
        (out_tracks[3].id, tmp.join("check_en.ass")),
        (out_tracks[4].id, tmp.join("check_forced.ass")),
        (out_tracks[5].id, tmp.join("check_sdh.ass")),
        (out_tracks[6].id, tmp.join("check_id.ass")),
    ];
    extract_tracks_batch(&mkvextract, &labeled_mkv, &check_specs).unwrap();

    let chk_en = fs::read_to_string(&check_specs[0].1).unwrap();
    assert!(chk_en.contains("Title: English - JinwooStream"));
    assert!(chk_en.contains("Presented by v1.jinwoostream.lol"));
    assert!(chk_en.contains(",Credits,Credits,0,0,0,,JINWOOSTREAM"));

    let chk_forced = fs::read_to_string(&check_specs[1].1).unwrap();
    assert!(chk_forced.contains("Title: English (Forced) - JinwooStream"));
    assert!(!chk_forced.contains("v1.jinwoostream.lol"));
    assert!(!chk_forced.contains("Credits,Credits"));

    let chk_sdh = fs::read_to_string(&check_specs[2].1).unwrap();
    assert!(chk_sdh.contains("Title: Japanese (SDH) - JinwooStream"));
    assert!(chk_sdh.contains("Presented by v1.jinwoostream.lol"));

    let chk_id = fs::read_to_string(&check_specs[3].1).unwrap();
    assert!(chk_id.contains("Title: Bahasa Indonesia - JinwooStream"));
    assert!(chk_id.contains("Dipersembahkan oleh v1.jinwoostream.lol"));
    assert!(chk_id.contains("Terjemahan Bahasa Indonesia & Encode oleh\\NJINWOOSTREAM"));

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn test_ocr_tool_detection_and_arg_generation() {
    use jinwoosub::mkv::{
        build_ocr_command_args, detect_ocr_kind_from_help_and_name, map_lang_code_to_tesseract,
        OcrToolKind,
    };
    use std::path::Path;

    assert_eq!(map_lang_code_to_tesseract("en"), "eng");
    assert_eq!(map_lang_code_to_tesseract("id"), "ind");
    assert_eq!(map_lang_code_to_tesseract("ja"), "jpn");
    assert_eq!(map_lang_code_to_tesseract("zh-Hans"), "chi_sim");
    assert_eq!(map_lang_code_to_tesseract("zh-Hant"), "chi_tra");
    assert_eq!(map_lang_code_to_tesseract("auto"), "auto");

    let pgs2srt_help = "Usage: pgs2srt.exe [OPTIONS] --pgs-file-name <FILE>\n  -p, --pgs-file-name <FILE>\n  -s, --srt-file-name <FILE>";
    assert_eq!(
        detect_ocr_kind_from_help_and_name(Path::new("pgs2srt.exe"), pgs2srt_help),
        Some(OcrToolKind::MbolaricPgs2Srt)
    );

    let pgstosrt_help = "Options:\n  --input  Input file\n  --output Output file\n  --tesseractlanguage Language";
    assert_eq!(
        detect_ocr_kind_from_help_and_name(Path::new("PgsToSrt.exe"), pgstosrt_help),
        Some(OcrToolKind::TentaculePgsToSrt)
    );
    assert_eq!(
        detect_ocr_kind_from_help_and_name(Path::new("ffmpeg.exe"), "ffmpeg version 7.0"),
        None
    );

    let args_mb = build_ocr_command_args(
        OcrToolKind::MbolaricPgs2Srt,
        Path::new("ep1.sup"),
        Path::new("ep1.srt"),
        "eng",
    );
    assert_eq!(args_mb, vec!["-p", "ep1.sup", "-s", "ep1.srt", "-l", "eng", "-f"]);

    let args_tn = build_ocr_command_args(
        OcrToolKind::TentaculePgsToSrt,
        Path::new("ep1.sup"),
        Path::new("ep1.srt"),
        "jpn",
    );
    assert_eq!(
        args_tn,
        vec![
            "--input",
            "ep1.sup",
            "--output",
            "ep1.srt",
            "--tesseractlanguage",
            "jpn"
        ]
    );
}

#[test]
fn test_ocr_srt_cleanup_and_partial_italic_ass() {
    use jinwoosub::ass::{srt_to_jinwoostream_ass_with_options, JinwooAssOptions};
    use jinwoosub::srt::{clean_ocr_srt_entries, parse_srt, sanitize_ocr_text};

    assert_eq!(
        sanitize_ocr_text("| think   |'m  ready!"),
        "I think I'm ready!"
    );

    let noisy_srt = "\u{feff}1\n00:00:01,000 --> 00:00:03,000\n| didn't   know.\n\n2\n00:00:04,000 --> 00:00:05,000\n   \u{200b}   \n\n3\n00:00:06,000 --> 00:00:08,000\n<i>Bisikan penuh</i>\n\n4\n00:00:09,000 --> 00:00:11,000\nWait, <i>what</i> did you say?\n";
    let mut entries = parse_srt(noisy_srt);
    assert_eq!(entries.len(), 4);

    let removed = clean_ocr_srt_entries(&mut entries);
    assert_eq!(removed, 1);
    assert_eq!(entries.len(), 3);
    assert_eq!(entries[0].index, 1);
    assert_eq!(entries[0].text, "I didn't know.");
    assert_eq!(entries[1].index, 2);
    assert_eq!(entries[2].index, 3);

    let ass_out =
        srt_to_jinwoostream_ass_with_options(&entries, &[], &JinwooAssOptions::international("English"))
            .unwrap();
    assert!(ass_out.contains(",Default,,0,0,0,,I didn't know."));
    assert!(ass_out.contains(",italics,,0,0,0,,Bisikan penuh"));
    assert!(ass_out.contains(",Default,,0,0,0,,Wait, {\\i1}what{\\i0} did you say?"));
}

#[test]
fn test_pgs_track_selection_companion_lookup_and_split_ids() {
    use jinwoosub::mkv::{
        build_sup_extract_path, find_pgs_tracks, infer_mkv_companion_from_subtitle_path,
        infer_ocr_lang_from_filename, select_pgs_track, split_pgs_main_and_other_ids,
    };
    use jinwoosub::types::{MkvTrack, MkvTrackProperties};
    use std::fs;
    use std::path::Path;

    let pgs_signs = MkvTrack {
        id: 3,
        track_type: "subtitles".to_string(),
        codec: "HDMV PGS".to_string(),
        properties: MkvTrackProperties {
            language: "eng".to_string(),
            language_ietf: "en".to_string(),
            track_name: "English [Signs/Songs] (PGS)".to_string(),
            codec_id: "S_HDMV/PGS".to_string(),
            tag_number_of_frames: "50".to_string(),
            ..Default::default()
        },
    };
    let pgs_full = MkvTrack {
        id: 4,
        track_type: "subtitles".to_string(),
        codec: "HDMV PGS".to_string(),
        properties: MkvTrackProperties {
            language: "eng".to_string(),
            language_ietf: "en".to_string(),
            track_name: "English [Full] (PGS)".to_string(),
            codec_id: "S_HDMV/PGS".to_string(),
            tag_number_of_frames: "420".to_string(),
            ..Default::default()
        },
    };

    let all = vec![pgs_signs.clone(), pgs_full.clone()];
    let pgs = find_pgs_tracks(&all);
    assert_eq!(pgs.len(), 2);

    let chosen = select_pgs_track(&pgs, true).unwrap();
    assert_eq!(chosen.id, 4);

    let (main_ids, all_ids) = split_pgs_main_and_other_ids(&all);
    assert_eq!(main_ids, vec![4]);
    assert_eq!(all_ids, vec![3, 4]);

    let tmp = Path::new("temp_sub").join("test_companion_lookup");
    let batch_dir = tmp.join("sup_batch");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&batch_dir).unwrap();

    let mkv_file = tmp.join("[Judas] Hagure Yuusha - S01E10.mkv");
    fs::write(&mkv_file, b"dummy").unwrap();

    let sup_path = build_sup_extract_path(&mkv_file, &pgs_full, &batch_dir);
    assert_eq!(
        sup_path.file_name().unwrap().to_str().unwrap(),
        "[Judas] Hagure Yuusha - S01E10_track4_[eng].sup"
    );
    assert_eq!(infer_ocr_lang_from_filename(&sup_path), "en");
    assert_eq!(
        infer_ocr_lang_from_filename(Path::new("show.jpn.sup")),
        "ja"
    );

    let srt_from_subtitleone =
        batch_dir.join("[Judas] Hagure Yuusha - S01E10_track4_[eng] (1).srt");
    let found = infer_mkv_companion_from_subtitle_path(&srt_from_subtitleone).unwrap();
    assert_eq!(
        found.file_name().unwrap().to_str().unwrap(),
        "[Judas] Hagure Yuusha - S01E10.mkv"
    );

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn test_e2e_local_ocr_mock_cli_and_hybrid_srt_workflow() {
    use jinwoosub::mkv::{run_local_ocr_sup_to_srt, OcrToolInfo, OcrToolKind};
    use jinwoosub::srt::{clean_ocr_srt_entries, parse_srt, read_subtitle_file_lossy};
    use std::fs;
    use std::path::Path;

    let tmp = Path::new("temp_sub").join("test_e2e_local_ocr_shim");
    let ocr_subdir = tmp.join("pgs2srt_dir");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&ocr_subdir).unwrap();

    let sup_path = tmp.join("ep01_track4_[eng].sup");
    let srt_out = tmp.join("ep01_track4_[eng].srt");
    fs::write(&sup_path, b"PG_MOCK").unwrap();

    // Buat shim CLI di subfolder terpisah untuk memverifikasi resolusi path relatif + argumen -p, -s, -l, -f
    #[cfg(windows)]
    let shim_path = {
        let p = ocr_subdir.join("pgs2srt_mock.cmd");
        let shim_body = "@echo off\r\nsetlocal\r\n:loop\r\nif \"%~1\"==\"\" goto done\r\nif \"%~1\"==\"-s\" (\r\n  set \"OUT=%~2\"\r\n  shift\r\n)\r\nshift\r\ngoto loop\r\n:done\r\n(\r\n  echo 1\r\n  echo 00:00:01,000 --^> 00:00:03,000\r\n  echo ^| think   this   works!\r\n  echo.\r\n  echo 2\r\n  echo 00:00:04,000 --^> 00:00:06,000\r\n  echo ^<i^>Whispering^<^/i^>\r\n) > \"%OUT%\"\r\n";
        fs::write(&p, shim_body).unwrap();
        p
    };

    #[cfg(not(windows))]
    let shim_path = {
        use std::os::unix::fs::PermissionsExt;
        let p = ocr_subdir.join("pgs2srt_mock.sh");
        let shim_body = "#!/bin/sh\nOUT=\"\"\nwhile [ $# -gt 0 ]; do\n  if [ \"$1\" = \"-s\" ]; then\n    OUT=\"$2\"\n    shift 2\n    continue\n  fi\n  shift\ndone\ncat << 'EOF' > \"$OUT\"\n1\n00:00:01,000 --> 00:00:03,000\n| think   this   works!\n\n2\n00:00:04,000 --> 00:00:06,000\n<i>Whispering</i>\nEOF\n";
        fs::write(&p, shim_body).unwrap();
        let mut perms = fs::metadata(&p).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&p, perms).unwrap();
        p
    };

    let tool = OcrToolInfo {
        kind: OcrToolKind::MbolaricPgs2Srt,
        executable: shim_path,
    };
    run_local_ocr_sup_to_srt(&tool, &sup_path, &srt_out, "en").unwrap();

    let raw = read_subtitle_file_lossy(&srt_out).unwrap();
    let mut entries = parse_srt(&raw);
    clean_ocr_srt_entries(&mut entries);
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].text, "I think this works!");
    assert_eq!(entries[1].text, "<i>Whispering</i>");

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn test_label_normalizes_fansub_subtitle_track_names_by_lang_id() {
    use jinwoosub::mkv::{
        find_tool, inspect_all_tracks, mux_label_video, prepare_branded_ass_tracks_for_subset,
        resolve_ass_track_title_label, resolve_labeled_track_name, select_default_subtitle_id_for_label,
    };
    use jinwoosub::types::{MkvTrack, MkvTrackProperties};
    use std::fs;
    use std::path::Path;
    use std::process::Command;

    let cases = [
        (2, "jpn", "ja", "Himejoshi · NF", "Japanese"),
        (3, "chi", "zh-Hans", "SweetSub", "Chinese (Simplified)"),
        (4, "chi", "zh-Hant", "SweetSub", "Chinese (Traditional)"),
        (5, "eng", "en", "Kaleido-subs", "English"),
        (6, "ara", "ar", "Himejoshi · ToonsHub", "Arabic"),
        (7, "spa", "es-419", "Himejoshi · ToonsHub", "Spanish (Latin America)"),
        (8, "spa", "es-ES", "Himejoshi · ToonsHub", "Spanish (Spain)"),
        (9, "fre", "fr", "Himejoshi · ToonsHub", "French"),
        (10, "ger", "de", "Himejoshi · ToonsHub", "German"),
        (11, "ind", "id", "Himejoshi · ToonsHub", "Bahasa Indonesia"),
        (12, "ita", "it", "Himejoshi · ToonsHub", "Italian"),
    ];

    for &(id, lang, ietf, orig_name, expected) in &cases {
        let track = MkvTrack {
            id,
            track_type: "subtitles".to_string(),
            codec: "SubStationAlpha".to_string(),
            properties: MkvTrackProperties {
                language: lang.to_string(),
                language_ietf: ietf.to_string(),
                track_name: orig_name.to_string(),
                codec_id: "S_TEXT/ASS".to_string(),
                ..Default::default()
            },
        };
        let resolved = resolve_labeled_track_name(None, &track);
        assert_eq!(resolved, expected, "Track ID {} ({})", id, ietf);
        assert_eq!(
            resolve_ass_track_title_label(None, &track, &resolved),
            expected
        );
    }

    // Pastikan penanda teknis Forced / SDH / Signs tetap bersih tanpa membawa nama grup fansub
    let forced_signs = MkvTrack {
        id: 20,
        track_type: "subtitles".to_string(),
        codec: "SubStationAlpha".to_string(),
        properties: MkvTrackProperties {
            language: "eng".to_string(),
            language_ietf: "en".to_string(),
            track_name: "Kaleido-subs Forced".to_string(),
            forced_track: true,
            codec_id: "S_TEXT/ASS".to_string(),
            ..Default::default()
        },
    };
    assert_eq!(resolve_labeled_track_name(None, &forced_signs), "Forced");

    let pure_signs = MkvTrack {
        id: 21,
        track_type: "subtitles".to_string(),
        codec: "HDMV PGS".to_string(),
        properties: MkvTrackProperties {
            language: "eng".to_string(),
            language_ietf: "en".to_string(),
            track_name: "English [Signs/Songs] (PGS)".to_string(),
            codec_id: "S_HDMV/PGS".to_string(),
            ..Default::default()
        },
    };
    assert_eq!(resolve_labeled_track_name(None, &pure_signs), "Signs/Songs");

    // E2E nyata dengan ffmpeg + mkvmerge: pastikan Himejoshi · NF / SweetSub / Himejoshi · ToonsHub diganti seluruhnya di MKV final
    let ffmpeg = match find_tool("ffmpeg") {
        Ok(p) => p,
        Err(_) => return,
    };
    let mkvmerge = match find_tool("mkvmerge") {
        Ok(p) => p,
        Err(_) => return,
    };
    let mkvextract = match find_tool("mkvextract") {
        Ok(p) => p,
        Err(_) => return,
    };

    let tmp = Path::new("temp_sub").join("test_e2e_himejoshi_names");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();

    let s_ja = tmp.join("ja.srt");
    let s_zh = tmp.join("zh.srt");
    let s_id = tmp.join("id.srt");
    fs::write(&s_ja, "1\n00:00:01,000 --> 00:00:03,000\nこんにちは\n").unwrap();
    fs::write(&s_zh, "1\n00:00:01,000 --> 00:00:03,000\n你好\n").unwrap();
    fs::write(&s_id, "1\n00:00:01,000 --> 00:00:03,000\nHalo\n").unwrap();

    let raw_mkv = tmp.join("Himejoshi_Sample.mkv");
    let ok = Command::new(&ffmpeg)
        .args([
            "-y", "-f", "lavfi", "-i", "color=c=black:s=320x180:d=2",
            "-f", "lavfi", "-i", "anullsrc=d=2",
            "-i", s_ja.to_str().unwrap(),
            "-i", s_zh.to_str().unwrap(),
            "-i", s_id.to_str().unwrap(),
            "-map", "0:v", "-map", "1:a", "-map", "2:s", "-map", "3:s", "-map", "4:s",
            "-metadata:s:a:0", "language=jpn",
            "-metadata:s:a:0", "title=[Himejoshi] JPN",
            "-metadata:s:s:0", "language=jpn",
            "-metadata:s:s:0", "title=Himejoshi · NF",
            "-metadata:s:s:1", "language=chi",
            "-metadata:s:s:1", "title=SweetSub",
            "-metadata:s:s:2", "language=ind",
            "-metadata:s:s:2", "title=Himejoshi · ToonsHub",
            "-c:v", "libx264", "-c:a", "aac", "-c:s", "srt",
            raw_mkv.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(ok.status.success(), "ffmpeg failed: {}", String::from_utf8_lossy(&ok.stderr));

    // Set sub ID 3 menjadi IETF zh-Hans via mkvmerge dulu agar identik dengan sumber Himejoshi
    let prep_mkv = tmp.join("Himejoshi_Prepared.mkv");
    let prep_ok = Command::new(&mkvmerge)
        .args([
            "-o", prep_mkv.to_str().unwrap(),
            "--language", "3:zh-Hans",
            raw_mkv.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(prep_ok.status.success());

    let tracks = inspect_all_tracks(&mkvmerge, &prep_mkv).unwrap();
    let subs: Vec<_> = tracks.iter().filter(|t| t.track_type == "subtitles").collect();
    let def_sub = select_default_subtitle_id_for_label(&subs);
    assert_eq!(def_sub, Some(4));

    let replaced = prepare_branded_ass_tracks_for_subset(
        &mkvmerge,
        &mkvextract,
        &prep_mkv,
        &subs,
        def_sub,
        &tmp,
        "lbl",
        false,
        |_, _| {},
    )
    .unwrap();

    let out_mkv = tmp.join("JinwooStream_Himejoshi.mkv");
    mux_label_video(&mkvmerge, &prep_mkv, &replaced, None, &out_mkv).unwrap();

    let final_tracks = inspect_all_tracks(&mkvmerge, &out_mkv).unwrap();
    assert_eq!(final_tracks[0].properties.track_name, "JinwooStream");
    assert_eq!(final_tracks[1].properties.track_name, "Japanese");
    assert_eq!(final_tracks[2].properties.track_name, "Japanese");
    assert_eq!(final_tracks[3].properties.track_name, "Chinese (Simplified)");
    assert_eq!(final_tracks[4].properties.track_name, "Bahasa Indonesia");
    assert!(final_tracks[4].properties.default_track);

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn test_sanitize_sup_merges_fragmented_ods_and_repairs_errors() {
    use jinwoosub::mkv::{
        find_local_ocr_tool, run_local_ocr_sup_to_srt, sanitize_sup_bytes_for_pgs2srt,
    };
    use std::fs;
    use std::path::Path;

    fn make_seg(pts: u32, dts: u32, stype: u8, payload: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(13 + payload.len());
        out.extend_from_slice(b"PG");
        out.extend_from_slice(&pts.to_be_bytes());
        out.extend_from_slice(&dts.to_be_bytes());
        out.push(stype);
        out.extend_from_slice(&(payload.len() as u16).to_be_bytes());
        out.extend_from_slice(payload);
        out
    }

    let mut pcs1 = vec![];
    pcs1.extend_from_slice(&1920u16.to_be_bytes());
    pcs1.extend_from_slice(&1080u16.to_be_bytes());
    pcs1.extend_from_slice(&[0x10, 0x00, 0x00, 0x80, 0x00, 0x00, 0x01]);
    pcs1.extend_from_slice(&[0x00, 0x00, 0x00, 0x00, 0x00, 0x64, 0x00, 0x64]);

    let wds_bad = [2u8, 0, 0, 100, 0, 100, 0, 10, 0, 10]; // mengklaim 2 window padahal hanya 1
    let pds_odd = [0u8, 0, 0, 16, 128, 128, 0, 1, 235, 128, 128, 255, 0x99]; // 1 byte sisa di akhir
    let rle = [0x00u8, 0x44, 0x01, 0x00, 0x00, 0x00, 0x44, 0x01, 0x00, 0x00];

    let mut ods_data = vec![];
    ods_data.extend_from_slice(&4u16.to_be_bytes());
    ods_data.extend_from_slice(&2u16.to_be_bytes());
    ods_data.extend_from_slice(&rle);

    // Cue 1: Fragmented ODS (0x80 + 0x40), pemicu utama "failed to fill whole buffer" pada pgs2srt 0.3.0
    let mut ods_frag1 = vec![0x00, 0x00, 0x00, 0x80];
    let total_len_b = (ods_data.len() as u32).to_be_bytes();
    ods_frag1.extend_from_slice(&total_len_b[1..4]);
    ods_frag1.extend_from_slice(&ods_data[..7]);

    let mut ods_frag2 = vec![0x00, 0x00, 0x00, 0x40];
    ods_frag2.extend_from_slice(&ods_data[7..]);

    // Cue 2: Single ODS dengan declared length kelebihan + tanpa END segment
    let mut ods_badlen = vec![0x00, 0x00, 0x00, 0xC0];
    let bad_len_b = ((ods_data.len() + 5) as u32).to_be_bytes();
    ods_badlen.extend_from_slice(&bad_len_b[1..4]);
    ods_badlen.extend_from_slice(&ods_data);

    // Cue 3: Oversized >64KB split ODS yang melebihi batas 1 segmen SUP (harus dilewati aman sebagai clear PCS)
    let mut big_chunk1 = vec![0x00, 0x00, 0x00, 0x80, 0x01, 0x10, 0x00, 0x00, 0x10, 0x00, 0x10];
    big_chunk1.resize(36000, 0x01);
    let mut big_chunk2 = vec![0x00, 0x00, 0x00, 0x40];
    big_chunk2.resize(36000, 0x01);

    let pcs_clear = [
        0x07u8, 0x80, 0x04, 0x38, 0x10, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00,
    ];

    let mut raw_sup = Vec::new();
    // Cue 1
    raw_sup.extend_from_slice(&make_seg(90000, 90000, 0x16, &pcs1));
    raw_sup.extend_from_slice(&make_seg(90000, 90000, 0x17, &wds_bad));
    raw_sup.extend_from_slice(&make_seg(90000, 90000, 0x14, &pds_odd));
    raw_sup.extend_from_slice(&make_seg(90000, 90000, 0x15, &ods_frag1));
    raw_sup.extend_from_slice(&make_seg(90000, 90000, 0x15, &ods_frag2));
    raw_sup.extend_from_slice(&make_seg(90000, 90000, 0x80, &[]));
    // Cue 2 (tanpa END, badlen)
    raw_sup.extend_from_slice(&make_seg(180000, 180000, 0x16, &pcs1));
    raw_sup.extend_from_slice(&make_seg(180000, 180000, 0x15, &ods_badlen));
    // Cue 3 (oversized > 64KB)
    raw_sup.extend_from_slice(&make_seg(270000, 270000, 0x16, &pcs1));
    raw_sup.extend_from_slice(&make_seg(270000, 270000, 0x15, &big_chunk1));
    raw_sup.extend_from_slice(&make_seg(270000, 270000, 0x15, &big_chunk2));
    raw_sup.extend_from_slice(&make_seg(270000, 270000, 0x80, &[]));
    // Clear + ekor terpotong
    raw_sup.extend_from_slice(&make_seg(360000, 360000, 0x16, &pcs_clear));
    raw_sup.extend_from_slice(&make_seg(360000, 360000, 0x80, &[]));
    raw_sup.extend_from_slice(b"\x00PG\x00\x01");

    let (repaired, report) = sanitize_sup_bytes_for_pgs2srt(&raw_sup).unwrap();
    assert_eq!(report.merged_fragmented_ods, 1);
    assert_eq!(report.fixed_ods_lengths, 1);
    assert_eq!(report.fixed_header_counts, 2); // WDS + PDS
    assert_eq!(report.dropped_oversized_or_broken_sets, 1);
    assert_eq!(report.added_end_segments, 1);
    assert_eq!(report.truncated_tail_bytes, 5);
    assert!(!repaired.is_empty());

    // Jika pgs2srt.exe nyata tersedia di folder pgs2srt/, buktikan auto-retry mengubah error menjadi sukses!
    if let Some(real_ocr) = find_local_ocr_tool() {
        let tmp = Path::new("temp_sub").join("test_e2e_real_pgs2srt_auto_repair");
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();

        let broken_path = tmp.join("broken_split_ods.sup");
        let out_srt = tmp.join("repaired_out.srt");
        fs::write(&broken_path, &raw_sup).unwrap();

        run_local_ocr_sup_to_srt(&real_ocr, &broken_path, &out_srt, "en").unwrap();
        assert!(out_srt.exists());

        let _ = fs::remove_dir_all(&tmp);
    }
}

#[test]
fn test_find_latest_matching_converted_sub() {
    use jinwoosub::mkv::find_latest_matching_converted_sub;
    use std::fs;
    use std::path::Path;

    let tmp = Path::new("temp_sub").join("test_find_converted_sub");
    let dl_dir = tmp.join("Downloads");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&dl_dir).unwrap();

    let sup_path = tmp.join("[Cleo]Show_-_02_track4_[eng].sup");
    fs::write(&sup_path, b"sup").unwrap();

    // File episode lain tidak boleh tertukar
    let other_srt = dl_dir.join("[Cleo]Show_-_03_track4_[eng].srt");
    fs::write(&other_srt, "1\n00:00:01,000 --> 00:00:02,000\nOther\n").unwrap();
    assert!(find_latest_matching_converted_sub(&sup_path, &[dl_dir.clone()]).is_none());

    // File hasil download subtitleone.cc dengan nama sama / (1) di folder Downloads harus terdeteksi otomatis
    let match_srt = dl_dir.join("[Cleo]Show_-_02_track4_[eng] (1).srt");
    fs::write(&match_srt, "1\n00:00:01,000 --> 00:00:02,000\nMatch\n").unwrap();
    let found = find_latest_matching_converted_sub(&sup_path, &[dl_dir]).unwrap();
    assert_eq!(found, match_srt);

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn test_file_dialog_filter_parsing() {
    use jinwoosub::file_dialog::parse_filter_pairs;

    let pairs = parse_filter_pairs(
        "Video & Subtitle (*.mkv;*.srt;*.ass)|*.mkv;*.srt;*.ass|Semua File (*.*)|*.*",
    );
    assert_eq!(pairs.len(), 2);
    assert_eq!(
        pairs[0],
        (
            "Video & Subtitle (*.mkv;*.srt;*.ass)".to_string(),
            "*.mkv *.srt *.ass".to_string()
        )
    );
    assert_eq!(
        pairs[1],
        ("Semua File (*.*)".to_string(), "*.*".to_string())
    );
}

#[test]
fn test_dubtitle_selection_and_ja_first_audio_order() {
    use jinwoosub::mkv::{
        build_label_track_order, build_mux_track_order, is_dubtitle_track,
        resolve_ass_track_title_label, resolve_labeled_track_name, select_default_audio_id,
        select_default_subtitle_id_for_label, select_default_subtitle_id_for_label_with_audio,
    };
    use jinwoosub::types::{MkvTrack, MkvTrackProperties};
    use std::collections::HashMap;

    let vid = MkvTrack {
        id: 0,
        track_type: "video".to_string(),
        codec: "AVC".to_string(),
        properties: MkvTrackProperties::default(),
    };
    let aud_en = MkvTrack {
        id: 1,
        track_type: "audio".to_string(),
        codec: "AAC".to_string(),
        properties: MkvTrackProperties {
            language: "eng".to_string(),
            language_ietf: "en".to_string(),
            default_track: true,
            ..Default::default()
        },
    };
    let aud_ja = MkvTrack {
        id: 2,
        track_type: "audio".to_string(),
        codec: "AAC".to_string(),
        properties: MkvTrackProperties {
            language: "jpn".to_string(),
            language_ietf: "ja".to_string(),
            ..Default::default()
        },
    };
    let aud_id = MkvTrack {
        id: 3,
        track_type: "audio".to_string(),
        codec: "AAC".to_string(),
        properties: MkvTrackProperties {
            language: "ind".to_string(),
            language_ietf: "id".to_string(),
            ..Default::default()
        },
    };

    let sub_en = MkvTrack {
        id: 10,
        track_type: "subtitles".to_string(),
        codec: "SubRip/SRT".to_string(),
        properties: MkvTrackProperties {
            language: "eng".to_string(),
            language_ietf: "en".to_string(),
            default_track: true,
            ..Default::default()
        },
    };
    let sub_id_norm = MkvTrack {
        id: 11,
        track_type: "subtitles".to_string(),
        codec: "SubRip/SRT".to_string(),
        properties: MkvTrackProperties {
            language: "ind".to_string(),
            language_ietf: "id".to_string(),
            ..Default::default()
        },
    };
    let sub_id_forced = MkvTrack {
        id: 12,
        track_type: "subtitles".to_string(),
        codec: "SubRip/SRT".to_string(),
        properties: MkvTrackProperties {
            language: "ind".to_string(),
            language_ietf: "id".to_string(),
            track_name: "Forced".to_string(),
            forced_track: true,
            ..Default::default()
        },
    };
    let sub_id_dub = MkvTrack {
        id: 13,
        track_type: "subtitles".to_string(),
        codec: "SubRip/SRT".to_string(),
        properties: MkvTrackProperties {
            language: "ind".to_string(),
            language_ietf: "id".to_string(),
            track_name: "Dubtitle".to_string(),
            ..Default::default()
        },
    };
    let sub_pt_dub = MkvTrack {
        id: 14,
        track_type: "subtitles".to_string(),
        codec: "SubRip/SRT".to_string(),
        properties: MkvTrackProperties {
            language: "por".to_string(),
            language_ietf: "pt-BR".to_string(),
            track_name: "Brazil | Dubtitle".to_string(),
            ..Default::default()
        },
    };

    let vids = vec![&vid];
    let auds = vec![&aud_en, &aud_ja, &aud_id];
    let subs = vec![&sub_en, &sub_id_norm, &sub_id_forced, &sub_id_dub, &sub_pt_dub];

    // Default Audio harus ID [id=3], namun track order harus tetap meletakkan Audio Japanese [id=2] di bawah Video [id=0]
    let def_aud = select_default_audio_id(&auds);
    assert_eq!(def_aud, Some(3));
    let mux_order = build_mux_track_order(&vids, &auds, def_aud, &subs, &[], 1);
    assert_eq!(mux_order, "0:0,0:2,0:3,0:1,0:10,0:11,0:12,0:13,0:14,1:0");

    let rep_map = HashMap::from([(10, 1), (11, 2), (12, 3), (13, 4), (14, 5)]);
    let lbl_order = build_label_track_order(&vids, &auds, def_aud, &subs, &rep_map);
    assert_eq!(lbl_order, "0:0,0:2,0:3,0:1,1:0,2:0,3:0,4:0,5:0");

    // Dubtitle detection & labeling
    assert!(is_dubtitle_track(&sub_id_dub));
    assert!(is_dubtitle_track(&sub_pt_dub));
    assert!(!is_dubtitle_track(&sub_id_norm));
    assert_eq!(resolve_labeled_track_name(None, &sub_id_norm), "Bahasa Indonesia");
    assert_eq!(resolve_labeled_track_name(None, &sub_id_forced), "Forced");
    assert_eq!(resolve_labeled_track_name(None, &sub_id_dub), "Dubtitle");
    assert_eq!(resolve_labeled_track_name(None, &sub_pt_dub), "Dubtitle");
    assert_eq!(
        resolve_ass_track_title_label(None, &sub_id_dub, "Dubtitle"),
        "Bahasa Indonesia (Dubtitle)"
    );
    assert_eq!(
        resolve_ass_track_title_label(None, &sub_pt_dub, "Dubtitle"),
        "Portuguese (Brazil) (Dubtitle)"
    );

    // Saat audio default = Indonesian -> pilih Dubtitle (13); saat bukan audio Indonesian -> pilih ID normal (11)
    assert_eq!(select_default_subtitle_id_for_label_with_audio(&subs, true), Some(13));
    assert_eq!(select_default_subtitle_id_for_label_with_audio(&subs, false), Some(11));
    assert_eq!(select_default_subtitle_id_for_label(&subs), Some(11));
}

#[test]
fn test_label_real_ramparts_dubtitle_track_planning() {
    use jinwoosub::ass::JinwooBrandMode;
    use jinwoosub::mkv::{
        build_ass_options_for_track, build_label_track_order, find_tool, inspect_all_tracks,
        is_indonesian_language, resolve_ass_track_title_label, resolve_labeled_track_name,
        select_default_audio_id, select_default_subtitle_id_for_label_with_audio,
    };
    use std::collections::HashMap;
    use std::path::Path;

    let sample_mkv = Path::new(
        "test_assets/The.Ramparts.of.Ice.S02E11.Weekend.1080p.NF.WEB-DL.MULTi.AAC2.0.H.264.MSubs-ToonsHub.mkv",
    );
    let mkvmerge = match find_tool("mkvmerge") {
        Ok(p) => p,
        Err(_) => return,
    };
    if !sample_mkv.exists() {
        return;
    }

    let all_tracks = inspect_all_tracks(&mkvmerge, sample_mkv).unwrap();
    let vids: Vec<_> = all_tracks.iter().filter(|t| t.track_type == "video").collect();
    let auds: Vec<_> = all_tracks.iter().filter(|t| t.track_type == "audio").collect();
    let subs: Vec<_> = all_tracks.iter().filter(|t| t.track_type == "subtitles").collect();

    // Audio ID 9 (ind) harus jadi Default, tetapi Track ID 1 (jpn) tetap tepat di bawah Video Track ID 0!
    let def_aud_id = select_default_audio_id(&auds);
    assert_eq!(def_aud_id, Some(9));
    let def_aud_is_id = def_aud_id
        .and_then(|id| auds.iter().find(|a| a.id == id).copied())
        .map(is_indonesian_language)
        .unwrap_or(false);
    assert!(def_aud_is_id);

    assert_eq!(resolve_labeled_track_name(Some(&mkvmerge), auds[0]), "Japanese");
    assert_eq!(
        resolve_labeled_track_name(Some(&mkvmerge), auds.iter().find(|a| a.id == 9).unwrap()),
        "Bahasa Indonesia"
    );

    let order = build_label_track_order(&vids, &auds, def_aud_id, &subs, &HashMap::new());
    assert!(
        order.starts_with("0:0,0:1,0:9,0:2,"),
        "Urutan harus Video(0) -> Audio Japanese(1) -> Audio Indonesian Default(9) -> lainnya, aktual: {}",
        &order[..order.len().min(32)]
    );

    // Subtitle Default harus Sub ID 51 (ind Dubtitle), bukan ID 49 (ind biasa) atau ID 19 (eng)
    assert_eq!(
        select_default_subtitle_id_for_label_with_audio(&subs, def_aud_is_id),
        Some(51)
    );

    let sub_49 = subs.iter().find(|s| s.id == 49).unwrap();
    let sub_50 = subs.iter().find(|s| s.id == 50).unwrap();
    let sub_51 = subs.iter().find(|s| s.id == 51).unwrap();
    let sub_67 = subs.iter().find(|s| s.id == 67).unwrap();

    assert_eq!(resolve_labeled_track_name(Some(&mkvmerge), sub_49), "Bahasa Indonesia");
    assert_eq!(resolve_labeled_track_name(Some(&mkvmerge), sub_50), "Forced");
    assert_eq!(resolve_labeled_track_name(Some(&mkvmerge), sub_51), "Dubtitle");
    assert_eq!(resolve_labeled_track_name(Some(&mkvmerge), sub_67), "Dubtitle");

    assert_eq!(
        resolve_ass_track_title_label(Some(&mkvmerge), sub_51, "Dubtitle"),
        "Bahasa Indonesia (Dubtitle)"
    );
    assert_eq!(
        resolve_ass_track_title_label(Some(&mkvmerge), sub_67, "Dubtitle"),
        "Portuguese (Brazil) (Dubtitle)"
    );
    let opts_51 = build_ass_options_for_track(&mkvmerge, sub_51, "Dubtitle");
    assert_eq!(opts_51.brand_mode, JinwooBrandMode::Indonesian);
    assert_eq!(opts_51.title, "Bahasa Indonesia (Dubtitle) - JinwooStream");
}

#[test]
fn test_e2e_label_indonesian_audio_keeps_ja_first_and_selects_dubtitle_default() {
    use jinwoosub::mkv::{
        extract_track, find_tool, inspect_all_tracks, is_indonesian_language, mux_label_video,
        prepare_branded_ass_tracks_for_subset, select_default_audio_id,
        select_default_subtitle_id_for_label_with_audio,
    };
    use std::fs;
    use std::path::Path;
    use std::process::Command;

    let ffmpeg = match find_tool("ffmpeg") {
        Ok(p) => p,
        Err(_) => return,
    };
    let mkvmerge = match find_tool("mkvmerge") {
        Ok(p) => p,
        Err(_) => return,
    };
    let mkvextract = match find_tool("mkvextract") {
        Ok(p) => p,
        Err(_) => return,
    };

    let tmp = Path::new("temp_sub").join("test_e2e_label_dubtitle");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();

    let s_en = tmp.join("en.srt");
    let s_id = tmp.join("id.srt");
    let s_id_forced = tmp.join("id_forced.srt");
    let s_id_dub = tmp.join("id_dub.srt");
    let s_pt_dub = tmp.join("pt_dub.srt");
    fs::write(&s_en, "1\n00:00:01,000 --> 00:00:03,000\nHello world\n").unwrap();
    fs::write(&s_id, "1\n00:00:01,000 --> 00:00:03,000\nHalo dunia\n").unwrap();
    fs::write(&s_id_forced, "1\n00:00:01,000 --> 00:00:03,000\nTULISAN LAYAR\n").unwrap();
    fs::write(&s_id_dub, "1\n00:00:01,000 --> 00:00:03,000\nHalo semuanya (versi dub)!\n").unwrap();
    fs::write(&s_pt_dub, "1\n00:00:01,000 --> 00:00:03,000\nOla pessoal!\n").unwrap();

    // Audio input sengaja [eng, jpn(default), ind] dan Sub [eng(default), ind, ind(Forced), ind(Dubtitle), por(Dubtitle)]
    let raw_mkv = tmp.join("raw_ramparts_sim.mkv");
    let ok = Command::new(&ffmpeg)
        .args([
            "-y", "-f", "lavfi", "-i", "color=c=black:s=320x180:d=2",
            "-f", "lavfi", "-i", "anullsrc=d=2",
            "-f", "lavfi", "-i", "anullsrc=d=2",
            "-f", "lavfi", "-i", "anullsrc=d=2",
            "-i", s_en.to_str().unwrap(),
            "-i", s_id.to_str().unwrap(),
            "-i", s_id_forced.to_str().unwrap(),
            "-i", s_id_dub.to_str().unwrap(),
            "-i", s_pt_dub.to_str().unwrap(),
            "-map", "0:v", "-map", "1:a", "-map", "2:a", "-map", "3:a",
            "-map", "4:s", "-map", "5:s", "-map", "6:s", "-map", "7:s", "-map", "8:s",
            "-metadata:s:v:0", "title=ToonsHub",
            "-metadata:s:a:0", "language=eng",
            "-metadata:s:a:1", "language=jpn", "-disposition:a:1", "default",
            "-metadata:s:a:2", "language=ind",
            "-metadata:s:s:0", "language=eng", "-disposition:s:0", "default",
            "-metadata:s:s:1", "language=ind", "-disposition:s:1", "0",
            "-metadata:s:s:2", "language=ind", "-metadata:s:s:2", "title=Forced", "-disposition:s:2", "forced",
            "-metadata:s:s:3", "language=ind", "-metadata:s:s:3", "title=Dubtitle", "-disposition:s:3", "0",
            "-metadata:s:s:4", "language=por", "-metadata:s:s:4", "title=Brazil | Dubtitle", "-disposition:s:4", "0",
            "-c:v", "libx264", "-c:a", "aac", "-c:s", "srt",
            raw_mkv.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(ok.status.success(), "ffmpeg failed: {}", String::from_utf8_lossy(&ok.stderr));

    // Set IETF pt-BR agar identik dengan rilis ToonsHub
    let prep_mkv = tmp.join("prep_ramparts_sim.mkv");
    let prep_ok = Command::new(&mkvmerge)
        .args([
            "-o", prep_mkv.to_str().unwrap(),
            "--language", "8:pt-BR",
            raw_mkv.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(prep_ok.status.success());

    let tracks = inspect_all_tracks(&mkvmerge, &prep_mkv).unwrap();
    let auds: Vec<_> = tracks.iter().filter(|t| t.track_type == "audio").collect();
    let subs: Vec<_> = tracks.iter().filter(|t| t.track_type == "subtitles").collect();

    let def_aud_id = select_default_audio_id(&auds);
    let def_aud_is_id = def_aud_id
        .and_then(|id| auds.iter().find(|a| a.id == id).copied())
        .map(is_indonesian_language)
        .unwrap_or(false);
    assert!(def_aud_is_id);

    let def_sub_id = select_default_subtitle_id_for_label_with_audio(&subs, def_aud_is_id);
    assert_eq!(def_sub_id, Some(7)); // sub_id_dub

    let replaced = prepare_branded_ass_tracks_for_subset(
        &mkvmerge,
        &mkvextract,
        &prep_mkv,
        &subs,
        def_sub_id,
        &tmp,
        "dub",
        false,
        |_, _| {},
    )
    .unwrap();

    let out_mkv = tmp.join("JinwooStream_Ramparts_Labeled.mkv");
    mux_label_video(&mkvmerge, &prep_mkv, &replaced, None, &out_mkv).unwrap();

    let final_tracks = inspect_all_tracks(&mkvmerge, &out_mkv).unwrap();
    assert_eq!(final_tracks[0].track_type, "video");
    assert_eq!(final_tracks[0].properties.track_name, "JinwooStream");

    // Audio [ja] HARUS berada tepat di bawah Video meski Default=No, diikuti Audio [id] dengan Default=Yes!
    assert_eq!(final_tracks[1].track_type, "audio");
    assert_eq!(final_tracks[1].properties.language, "jpn");
    assert_eq!(final_tracks[1].properties.track_name, "Japanese");
    assert!(!final_tracks[1].properties.default_track);

    assert_eq!(final_tracks[2].track_type, "audio");
    assert_eq!(final_tracks[2].properties.language, "ind");
    assert_eq!(final_tracks[2].properties.track_name, "Bahasa Indonesia");
    assert!(final_tracks[2].properties.default_track);

    assert_eq!(final_tracks[3].track_type, "audio");
    assert_eq!(final_tracks[3].properties.language, "eng");
    assert!(!final_tracks[3].properties.default_track);

    // Subtitle check: hanya Indonesian Dubtitle yang Default=Yes
    assert_eq!(final_tracks[4].properties.track_name, "English");
    assert!(!final_tracks[4].properties.default_track);

    assert_eq!(final_tracks[5].properties.track_name, "Bahasa Indonesia");
    assert!(!final_tracks[5].properties.default_track);

    assert_eq!(final_tracks[6].properties.track_name, "Forced");
    assert!(final_tracks[6].properties.forced_track);
    assert!(!final_tracks[6].properties.default_track);

    assert_eq!(final_tracks[7].properties.track_name, "Dubtitle");
    assert_eq!(final_tracks[7].properties.language, "ind");
    assert!(final_tracks[7].properties.default_track);

    assert_eq!(final_tracks[8].properties.track_name, "Dubtitle");
    assert_eq!(final_tracks[8].properties.language_ietf, "pt-BR");
    assert!(!final_tracks[8].properties.default_track);

    // Ekstrak kembali Dubtitle ID & pt-BR untuk verifikasi isi ASS Title + Branding JinwooStream
    let ext_id_dub = tmp.join("verify_id_dub.ass");
    extract_track(&mkvextract, &out_mkv, final_tracks[7].id, &ext_id_dub).unwrap();
    let id_dub_ass = fs::read_to_string(&ext_id_dub).unwrap();
    assert!(id_dub_ass.contains("Title: Bahasa Indonesia (Dubtitle) - JinwooStream"));
    assert!(id_dub_ass.contains("Terjemahan Bahasa Indonesia & Encode oleh\\NJINWOOSTREAM"));

    let ext_pt_dub = tmp.join("verify_pt_dub.ass");
    extract_track(&mkvextract, &out_mkv, final_tracks[8].id, &ext_pt_dub).unwrap();
    let pt_dub_ass = fs::read_to_string(&ext_pt_dub).unwrap();
    assert!(pt_dub_ass.contains("Title: Portuguese (Brazil) (Dubtitle) - JinwooStream"));

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn test_ass_vector_drawing_cite_strip_and_single_line_export() {
    use jinwoosub::ass::{
        build_claude_export_plan_for_ass, build_claude_export_plan_for_srt,
        detect_highest_numbered_index, expand_claude_translations_by_plan,
        is_ass_vector_drawing_text, is_romaji_or_kanji_karaoke_style, parse_ass,
        parse_claude_content, reconstruct_ass,
    };
    use jinwoosub::types::SrtEntry;

    // 1. Deteksi tag gambar vektor ASS (\p1..\p9), jangan sampai salah tangkap \pos() atau \p0
    assert!(is_ass_vector_drawing_text(
        r"{\an7\blur4.5\pos(0,0)\p1}m 325.875 975.75 b 313.625 963.5"
    ));
    assert!(is_ass_vector_drawing_text(
        r"{\move(267,834,777,717)\p1\t(1148,1315,\blur22.5)}m -150 -127.5"
    ));
    assert!(is_ass_vector_drawing_text(r"{\p2}m 0 0 l 10 10"));
    assert!(!is_ass_vector_drawing_text(r"{\pos(200,200)}Normal text"));
    assert!(!is_ass_vector_drawing_text(r"{\p0}Reset text"));

    // 2. Deteksi style Romaji / Kanji karaoke
    assert!(is_romaji_or_kanji_karaoke_style("OP Romaji"));
    assert!(is_romaji_or_kanji_karaoke_style("ED_Romaji"));
    assert!(is_romaji_or_kanji_karaoke_style("Kanji"));
    assert!(!is_romaji_or_kanji_karaoke_style("OP English"));
    assert!(!is_romaji_or_kanji_karaoke_style("Default"));

    // 3. Simulasi ASS kompleks: multi-baris \N, OP Romaji, duplikasi layer glow OP English, Eyecatch, dan gambar vektor \p1
    let sample_ass = r#"[Script Info]
ScriptType: v4.00+
PlayResX: 1920
PlayResY: 1080

[V4+ Styles]
Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding
Style: Default,Arial,75,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,2,0,2,10,10,10,1
Style: Eyecatch,Arial,60,&H00FDFDFD,&H000000FF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,0,0,4,15,15,15,1
Style: OP Romaji,Arial,68,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,2,0,8,10,10,10,1
Style: OP English,Arial,68,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,2,0,2,10,10,10,1
Style: Signs,Arial,75,&H00FDFDFD,&H000000FF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,0,0,5,15,15,15,1

[Events]
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text
Dialogue: 0,0:00:10.00,0:00:13.00,Default,,0,0,0,,We will leave 100 men\Nbehind to protect the town,
Dialogue: 2,0:01:08.29,0:01:14.67,OP Romaji,,0,0,0,,sen no koe ban no yume
Dialogue: 0,0:01:08.29,0:01:14.67,OP Romaji,,0,0,0,,sen no koe ban no yume
Dialogue: 2,0:01:08.29,0:01:14.67,OP English,,0,0,0,,Step over hundreds of voices
Dialogue: 0,0:01:08.29,0:01:14.67,OP English,,0,0,0,,Step over hundreds of voices
Dialogue: 1,0:01:24.14,0:01:25.47,Signs,,0,0,0,,{\pos(0,0)\p1}m -150 -127.5 b -150 -144
Dialogue: 1,0:12:15.46,0:12:20.01,Eyecatch,,0,0,0,,{\an7\pos(105,48)}Dragon Art\N\Nn. a technique;\NVeda.\N\N\h\h\hLey Admos (Tear air)
Dialogue: 0,0:12:15.46,0:12:20.01,Eyecatch,,0,0,0,,{\an7\pos(105,48)}Dragon Art\N\Nn. a technique;\NVeda.\N\N\h\h\hLey Admos (Tear air)
Dialogue: 0,0:24:00.00,0:24:02.00,Default,,0,0,0,,Please watch it.
"#;

    let parsed = parse_ass(sample_ass);
    assert_eq!(parsed.dialogues.len(), 9);
    // Baris vektor \p1 tidak menghasilkan teks koordinat SVG di clean_text
    assert_eq!(parsed.dialogues[5].clean_text, "");

    let plan = build_claude_export_plan_for_ass(&parsed.dialogues);
    // Hanya 4 item bersih: 1 dialog multi-baris, 1 lirik OP English (dedup), 1 Eyecatch (dedup), 1 penutup!
    assert_eq!(plan.len(), 4);
    assert_eq!(
        plan[0].single_line_text,
        r"We will leave 100 men\Nbehind to protect the town,"
    );
    assert_eq!(plan[1].single_line_text, "Step over hundreds of voices");
    assert_eq!(
        plan[2].single_line_text,
        r"Dragon Art\Nn. a technique;\NVeda.\NLey Admos (Tear air)"
    );
    assert_eq!(plan[3].single_line_text, "Please watch it.");

    // Pastikan setiap baris ekspor tepat 1 baris (tanpa literal '\n')
    for item in &plan {
        assert!(!item.single_line_text.contains('\n'));
    }

    // Uji SRT single-line export
    let srt_plan = build_claude_export_plan_for_srt(&[SrtEntry {
        index: 1,
        start: "00:00:01,000".to_string(),
        end: "00:00:03,000".to_string(),
        text: "Baris satu\nBaris dua".to_string(),
    }]);
    assert_eq!(srt_plan[0].single_line_text, r"Baris satu\NBaris dua");

    // Uji parse_claude_content membersihkan [cite: X] & expand menjaga semua layer + Eyecatch multi-baris
    let ai_reply = "1: Kita tinggalkan 100 orang\\Nuntuk melindungi kota,\n2: Langkahi ratusan suara\n3: Seni Naga\\Nn. sebuah teknik;\\NVeda.\\NLey Admos (Koyak udara)\n4: Nantikan kelanjutannya.[cite: 3]";
    assert_eq!(detect_highest_numbered_index(ai_reply), 4);
    let parsed_reply = parse_claude_content(ai_reply, plan.len());
    assert_eq!(parsed_reply[3], "Nantikan kelanjutannya.");

    let expanded = expand_claude_translations_by_plan(parsed.dialogues.len(), &plan, &parsed_reply);
    let rebuilt = reconstruct_ass(parsed, &expanded).unwrap();

    assert!(rebuilt.contains(r"Kita tinggalkan 100 orang\Nuntuk melindungi kota,"));
    assert!(rebuilt.contains("sen no koe ban no yume"));
    assert!(rebuilt.contains(r"{\pos(0,0)\p1}m -150 -127.5 b -150 -144"));
    // Kedua layer OP English dan kedua layer Eyecatch terupdate sinkron, dan Eyecatch TIDAK dipaksa 2 baris!
    assert_eq!(rebuilt.matches("Langkahi ratusan suara").count(), 2);
    assert_eq!(
        rebuilt
            .matches(r"Seni Naga\Nn. sebuah teknik;\NVeda.\NLey Admos (Koyak udara)")
            .count(),
        2
    );
    assert!(rebuilt.contains("Nantikan kelanjutannya."));
    assert!(!rebuilt.contains("[cite:"));

    // 4. Uji pembacaan paste terminal: 2-3 baris kosong cepat di tengah burst Ctrl+V TIDAK boleh memutus input di tengah!
    let mut streak = 0usize;
    let mut armed = false;
    assert!(!jinwoosub::ass::should_stop_paste_on_line("230: Viralt", &mut streak, &mut armed, false, 1000));
    assert!(!jinwoosub::ass::should_stop_paste_on_line("", &mut streak, &mut armed, true, 2));
    assert!(!jinwoosub::ass::should_stop_paste_on_line("", &mut streak, &mut armed, true, 1));
    assert!(!jinwoosub::ass::should_stop_paste_on_line("Lihat juga Arifar", &mut streak, &mut armed, true, 2));
    // Namun Enter 2x manual setelah jeda >= 150ms HARUS berhenti bersih
    assert!(!jinwoosub::ass::should_stop_paste_on_line("", &mut streak, &mut armed, true, 400));
    assert!(jinwoosub::ass::should_stop_paste_on_line("", &mut streak, &mut armed, true, 80));
    assert!(jinwoosub::ass::should_stop_paste_on_line(":done", &mut streak, &mut armed, true, 1));
}

#[test]
fn test_madan_no_ou_ass_clean_claude_export_and_hasil_roundtrip() {
    use jinwoosub::ass::{
        ass_dialogues_to_srt_entries, build_claude_export_plan_for_ass,
        detect_highest_numbered_index, expand_claude_translations_by_plan, parse_ass,
        parse_claude_content, reconstruct_ass,
    };
    use jinwoosub::mkv::{extract_track, find_tool};
    use std::fs;
    use std::path::Path;

    let mkv_path = Path::new(
        "test_assets/[Anitsu] Madan no Ou to Vanadis - 03 [BD 1080p x265 Opus][787ADCCE].mkv",
    );
    let hasil_path = Path::new("test_assets/Hasil.txt");
    let mkvextract = match find_tool("mkvextract") {
        Ok(p) => p,
        Err(_) => return,
    };
    if !mkv_path.exists() {
        return;
    }

    let tmp_ass = Path::new("temp_sub").join("test_madan_track4_verify.ass");
    let _ = fs::remove_file(&tmp_ass);
    extract_track(&mkvextract, mkv_path, 4, &tmp_ass).unwrap();
    let raw_ass = fs::read_to_string(&tmp_ass).unwrap();
    let _ = fs::remove_file(&tmp_ass);

    let parsed = parse_ass(&raw_ass);
    let entries = ass_dialogues_to_srt_entries(&parsed.dialogues);
    assert_eq!(entries.len(), 405);

    // 1. Uji ekspor bersih baru: jauh lebih ringkas, 0 koordinat \p1, 0 Romaji, 0 baris terpotong
    let plan = build_claude_export_plan_for_ass(&parsed.dialogues);
    assert!(
        plan.len() < entries.len() && plan.len() > 250,
        "Plan bersih harus menyaring vektor, Romaji, dan duplikat layer: {} vs {}",
        plan.len(),
        entries.len()
    );
    for item in &plan {
        assert!(!item.single_line_text.contains('\n'));
        assert!(!item.single_line_text.starts_with("m -150"));
        assert!(!item.single_line_text.starts_with("m 271.5"));
        assert!(!item.single_line_text.starts_with("m 325.875"));
        assert!(!item.single_line_text.contains("sen no koe ban no yume"));
    }

    // Pasti Eyecatch 'Dragon Art' & 'Dragon Gear' masing-masing muncul tepat 1 kali (bukan 2x layer)
    assert_eq!(
        plan.iter()
            .filter(|it| it.single_line_text.starts_with("Dragon Art"))
            .count(),
        1
    );
    assert_eq!(
        plan.iter()
            .filter(|it| it.single_line_text.starts_with("Dragon Gear"))
            .count(),
        1
    );

    // 2. Uji simulasi terjemahan plan -> expand -> reconstruct_ass menjaga gambar vektor & Romaji asli
    let dummy_trans: Vec<String> = plan
        .iter()
        .map(|it| format!("ID_{}: {}", it.index, it.single_line_text))
        .collect();
    let expanded = expand_claude_translations_by_plan(parsed.dialogues.len(), &plan, &dummy_trans);
    let rebuilt_clean = reconstruct_ass(parsed.clone(), &expanded).unwrap();
    assert!(rebuilt_clean.contains(r"\p1"));
    assert!(rebuilt_clean.contains("sen no koe ban no yume fumikoete yuke"));

    // 3. Uji kompatibilitas Hasil.txt lama (405 indeks): [cite: 3] terhapus & Eyecatch tetap multi-baris!
    if hasil_path.exists() {
        let hasil_raw = fs::read_to_string(hasil_path).unwrap();
        assert_eq!(detect_highest_numbered_index(&hasil_raw), 405);
        let parsed_hasil = parse_claude_content(&hasil_raw, entries.len());
        assert_eq!(parsed_hasil.len(), 405);
        assert_eq!(parsed_hasil[404], "Nantikan kelanjutannya.");

        let rebuilt_hasil = reconstruct_ass(parsed, &parsed_hasil).unwrap();
        assert!(!rebuilt_hasil.contains("[cite: 3]"));
        assert!(rebuilt_hasil.contains("Nantikan kelanjutannya."));
        // Eyecatch Seni Naga harus tetap punya >2 pemisah \N, tidak diratakan paksa jadi 2 baris!
        let seni_line = rebuilt_hasil
            .lines()
            .find(|l| l.contains(",Eyecatch,") && l.contains("Seni Naga"))
            .unwrap();
        assert!(
            seni_line.matches("\\N").count() >= 3,
            "Eyecatch Seni Naga tidak boleh diratakan menjadi 2 baris: {}",
            seni_line
        );
    }
}

#[test]
fn test_shridhuu_promo_filter_and_role_credit_sanitization() {
    use jinwoosub::ass::{
        build_claude_export_plan_for_ass, expand_claude_translations_by_plan, parse_ass,
        process_existing_ass_with_options, reconstruct_ass, sanitize_watermarks, JinwooAssOptions,
    };

    // 1. Uji proteksi dialog normal vs penggantian atribusi Encoder/Subtitle/Penerjemah
    assert_eq!(
        sanitize_watermarks("She works as a translator in the palace."),
        "She works as a translator in the palace."
    );
    assert_eq!(
        sanitize_watermarks("The scroll was translated by him yesterday."),
        "The scroll was translated by him yesterday."
    );
    assert_eq!(
        sanitize_watermarks("Turn on the subtitle before watching."),
        "Turn on the subtitle before watching."
    );

    assert_eq!(
        sanitize_watermarks("Encoder: Judas"),
        "Encoder: JinwooStream"
    );
    assert_eq!(
        sanitize_watermarks("Penerjemah: Anitsu | Subtitle: Shridhuu"),
        "Penerjemah: JinwooStream | Subtitle: JinwooStream"
    );
    assert_eq!(
        sanitize_watermarks("Encoded by HorribleSubs\\NTranslated by FansubX"),
        "Encoded by JinwooStream\\NTranslated by JinwooStream"
    );
    assert_eq!(
        sanitize_watermarks("Diterjemahkan oleh Siapa | Di-encode oleh AdminX"),
        "Diterjemahkan oleh JinwooStream | Di-encode oleh JinwooStream"
    );
    assert_eq!(
        sanitize_watermarks(
            "Adapted from the novel \"Dao of the Bizarre Immortal\" | Subtitles by @Shridhuu on Discord"
        ),
        "Adapted from the novel \"Dao of the Bizarre Immortal\" | Subtitles by JinwooStream"
    );

    // 2. Simulasi persis struktur ASS Shridhuu (promo Discord, animasi per-huruf S-h-r-i-Shridhuu-d-u, kredit campuran, dialog 14, T/N)
    let shridhuu_ass = r#"[Script Info]
ScriptType: v4.00+
PlayResX: 1920
PlayResY: 1080

[V4+ Styles]
Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding
Style: Default,Arial,72,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,2,0,2,10,10,10,1

[Events]
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text
Dialogue: 0,0:00:00.00,0:00:05.00,Default,,0,0,0,,Moving to a New Server!\NNew Server: Shridhuu's Crib\Nhttps://discord.gg/nZwpEP78SG\NShridhuu
Dialogue: 0,0:00:01.00,0:00:02.00,Default,,0,0,0,,S
Dialogue: 0,0:00:01.20,0:00:02.00,Default,,0,0,0,,h
Dialogue: 0,0:00:01.40,0:00:02.00,Default,,0,0,0,,r
Dialogue: 0,0:00:01.60,0:00:02.00,Default,,0,0,0,,i
Dialogue: 0,0:00:01.80,0:00:02.50,Default,,0,0,0,,Shridhuu
Dialogue: 0,0:00:02.00,0:00:02.50,Default,,0,0,0,,d
Dialogue: 0,0:00:02.20,0:00:02.50,Default,,0,0,0,,u
Dialogue: 0,0:00:06.00,0:00:09.00,Default,,0,0,0,,New Server: Shridhuu's Crib\Nhttps://discord.gg/nZwpEP78SG
Dialogue: 0,0:00:10.00,0:00:13.00,Default,,0,0,0,,Adapted from the novel | Subtitles by @Shridhuu on Discord
Dialogue: 0,0:00:13.00,0:00:16.00,Default,,0,0,0,,Recommended viewing age: 18 and above\NSubtitles by @Shridhuu on Discord
Dialogue: 0,0:00:16.50,0:00:19.00,Default,,0,0,0,,Have you gone mad too?
Dialogue: 0,0:00:19.50,0:00:22.00,Default,,0,0,0,,T/N: Classic idiom meaning strike first.
"#;

    let parsed = parse_ass(shridhuu_ass);
    let plan = build_claude_export_plan_for_ass(&parsed.dialogues);

    // Promo server & animasi huruf S/h/r/i/Shridhuu/d/u dibuang; tersisa hanya 4 baris valid: info novel, 18+, dialog 14, T/N
    assert_eq!(plan.len(), 4);
    assert_eq!(
        plan[0].single_line_text,
        "Adapted from the novel | Subtitles by JinwooStream"
    );
    assert_eq!(
        plan[1].single_line_text,
        "Recommended viewing age: 18 and above\\NSubtitles by JinwooStream"
    );
    assert_eq!(plan[2].single_line_text, "Have you gone mad too?");
    assert_eq!(
        plan[3].single_line_text,
        "T/N: Classic idiom meaning strike first."
    );

    let dummy_trans = vec![
        "Diadaptasi dari novel | Subtitle oleh JinwooStream".to_string(),
        "Usia 18+ | Subtitle oleh JinwooStream".to_string(),
        "Apa kamu sudah gila juga?".to_string(),
        "T/N: Idiom klasik yang berarti serang duluan.".to_string(),
    ];
    let expanded = expand_claude_translations_by_plan(parsed.dialogues.len(), &plan, &dummy_trans);
    let rebuilt = reconstruct_ass(parsed.clone(), &expanded).unwrap();

    assert!(!rebuilt.contains("discord.gg"));
    assert!(!rebuilt.contains("Shridhuu"));
    assert!(rebuilt.contains("Apa kamu sudah gila juga?"));
    assert!(rebuilt.contains("T/N: Idiom klasik yang berarti serang duluan."));
    assert!(rebuilt.contains("Terjemahan Bahasa Indonesia & Encode oleh\\NJINWOOSTREAM"));

    // Uji juga via process_existing_ass_with_options (dipakai JinwooLabel & JinwooCombine)
    let direct_branded =
        process_existing_ass_with_options(shridhuu_ass, &JinwooAssOptions::indonesian()).unwrap();
    assert!(!direct_branded.contains("discord.gg"));
    assert!(!direct_branded.contains("Shridhuu"));
    assert!(direct_branded.contains("Subtitles by JinwooStream"));
    assert!(direct_branded.contains("Have you gone mad too?"));
    assert!(direct_branded.contains("Terjemahan Bahasa Indonesia & Encode oleh\\NJINWOOSTREAM"));
}

#[test]
fn test_doomdos_undetermined_audio_detection_catalog_and_e2e_mux() {
    use jinwoosub::mkv::{
        apply_audio_language_overrides, find_tool, get_major_language_catalog, inspect_all_tracks,
        is_undetermined_audio_track, mux_combine_video_with_config,
        mux_label_video_with_audio_overrides, resolve_labeled_track_name,
        resolve_user_language_code_input, select_default_audio_id, CombinedSubtitleConfig,
    };
    use std::collections::HashMap;
    use std::fs;
    use std::path::Path;
    use std::process::Command;

    let ffmpeg = match find_tool("ffmpeg") {
        Ok(p) => p,
        Err(_) => return,
    };
    let mkvmerge = match find_tool("mkvmerge") {
        Ok(p) => p,
        Err(_) => return,
    };

    // 1. Uji daftar ID language (wajib memuat th -> Thai, zh -> Chinese, ja -> Japanese, id -> Bahasa Indonesia)
    let catalog = get_major_language_catalog(Some(&mkvmerge));
    assert!(catalog.contains(&("th".to_string(), "Thai".to_string())));
    assert!(catalog.contains(&("ja".to_string(), "Japanese".to_string())));
    assert!(catalog.contains(&("zh".to_string(), "Chinese".to_string())));
    assert!(catalog.contains(&("id".to_string(), "Bahasa Indonesia".to_string())));

    assert_eq!(
        resolve_user_language_code_input(Some(&mkvmerge), "th").unwrap(),
        ("th".to_string(), "Thai".to_string())
    );
    assert_eq!(
        resolve_user_language_code_input(Some(&mkvmerge), "tha").unwrap(),
        ("th".to_string(), "Thai".to_string())
    );
    assert!(resolve_user_language_code_input(Some(&mkvmerge), "und").is_err());
    assert!(resolve_user_language_code_input(Some(&mkvmerge), "xx999").is_err());

    // 2. Uji inspeksi langsung sample real [Doomdos] jika file ada
    let doomdos = Path::new(
        "test_assets/[Doomdos] - The Laid-Off Cheat-Granting Mage Enjoys a Second Lease on Life - S01E12 [2160p IQ WEB-DL].mkv",
    );
    if doomdos.exists() {
        let mut tracks = inspect_all_tracks(&mkvmerge, doomdos).unwrap();
        let aud_id = {
            let auds: Vec<_> = tracks.iter().filter(|t| t.track_type == "audio").collect();
            assert_eq!(auds.len(), 1);
            assert!(is_undetermined_audio_track(auds[0]));
            auds[0].id
        };

        apply_audio_language_overrides(&mut tracks, &HashMap::from([(aud_id, "zh".to_string())]));
        let aud_after: Vec<_> = tracks.iter().filter(|t| t.track_type == "audio").collect();
        assert!(!is_undetermined_audio_track(aud_after[0]));
        assert_eq!(
            resolve_labeled_track_name(Some(&mkvmerge), aud_after[0]),
            "Chinese"
        );
    }

    // 3. Uji E2E nyata dengan ffmpeg + mkvmerge: audio 'und' diubah ke 'zh' via JinwooLabel & ke 'th' via JinwooCombine
    let tmp = Path::new("temp_sub").join("test_e2e_und_audio_override");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();

    let raw_ass = tmp.join("id.ass");
    fs::write(
        &raw_ass,
        "[Script Info]\nScriptType: v4.00+\nPlayResX: 640\nPlayResY: 360\n\n[V4+ Styles]\nFormat: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\nStyle: Default,Gandhi Sans,24,&H00FFFFFF,&H000000FF,&H00000000,&HA0000000,-1,0,0,0,100,100,0,0,1,1.2,0.5,2,10,10,20,1\n\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\nDialogue: 0,0:00:01.00,0:00:02.00,Default,,0,0,0,,Halo\n",
    )
    .unwrap();

    let und_mkv = tmp.join("[Doomdos]_und_audio.mkv");
    let ok = Command::new(&ffmpeg)
        .args([
            "-y", "-f", "lavfi", "-i", "color=c=black:s=320x180:d=2",
            "-f", "lavfi", "-i", "anullsrc=d=2",
            "-map", "0:v", "-map", "1:a",
            "-metadata:s:a:0", "language=und",
            "-c:v", "libx264", "-c:a", "aac",
            und_mkv.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(ok.status.success(), "ffmpeg failed: {}", String::from_utf8_lossy(&ok.stderr));

    let in_tracks = inspect_all_tracks(&mkvmerge, &und_mkv).unwrap();
    let in_aud = in_tracks.iter().find(|t| t.track_type == "audio").unwrap();
    assert!(is_undetermined_audio_track(in_aud));

    // Uji JinwooLabel override -> Chinese [zh]
    let out_label_mkv = tmp.join("labeled_zh.mkv");
    mux_label_video_with_audio_overrides(
        &mkvmerge,
        &und_mkv,
        &[],
        None,
        &HashMap::from([(in_aud.id, "zh".to_string())]),
        &out_label_mkv,
    )
    .unwrap();
    let out_lbl_tracks = inspect_all_tracks(&mkvmerge, &out_label_mkv).unwrap();
    let out_lbl_aud = out_lbl_tracks.iter().find(|t| t.track_type == "audio").unwrap();
    assert_eq!(out_lbl_aud.properties.language_ietf, "zh");
    assert_eq!(out_lbl_aud.properties.track_name, "Chinese");
    assert!(out_lbl_aud.properties.default_track);
    assert_eq!(select_default_audio_id(&[out_lbl_aud]), Some(out_lbl_aud.id));

    // Uji JinwooCombine / JinwooExtractSub override -> Thai [th]
    let out_comb_mkv = tmp.join("combined_th.mkv");
    let cfg = CombinedSubtitleConfig {
        audio_language_overrides: HashMap::from([(in_aud.id, "th".to_string())]),
        ..Default::default()
    };
    mux_combine_video_with_config(
        &mkvmerge,
        &und_mkv,
        None,
        &[],
        &cfg,
        &raw_ass,
        &out_comb_mkv,
    )
    .unwrap();
    let out_cmb_tracks = inspect_all_tracks(&mkvmerge, &out_comb_mkv).unwrap();
    let out_cmb_aud = out_cmb_tracks.iter().find(|t| t.track_type == "audio").unwrap();
    assert_eq!(out_cmb_aud.properties.language_ietf, "th");
    assert_eq!(out_cmb_aud.properties.track_name, "Thai");
    assert!(out_cmb_aud.properties.default_track);

    let _ = fs::remove_dir_all(&tmp);
}










