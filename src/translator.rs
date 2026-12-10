use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use regex::Regex;
use reqwest::blocking::Client;
use serde_json::Value;
use crate::types::SrtEntry;
use crate::ui;

/// Konfigurasi AI (OpenRouter atau endpoint OpenAI-Compatible lainnya)
#[derive(Debug, Clone)]
pub struct AiConfig {
    pub api_key: String,
    pub base_url: String,
    pub model: String,
}

/// Membaca konfigurasi AI dari variabel lingkungan atau file .env
pub fn load_ai_config() -> Option<AiConfig> {
    let mut env_map = HashMap::new();

    // Cek file .env di direktori kerja saat ini dan direktori executable
    let mut candidates = vec![PathBuf::from(".env")];
    if let Ok(exe_path) = std::env::current_exe() {
        if let Some(parent) = exe_path.parent() {
            candidates.push(parent.join(".env"));
        }
    }

    for path in &candidates {
        if path.exists() {
            if let Ok(content) = fs::read_to_string(path) {
                for line in content.lines() {
                    let trimmed = line.trim();
                    if trimmed.is_empty() || trimmed.starts_with('#') {
                        continue;
                    }
                    if let Some((k, v)) = trimmed.split_once('=') {
                        let key = k.trim().to_string();
                        let mut val = v.trim().to_string();
                        if (val.starts_with('"') && val.ends_with('"'))
                            || (val.starts_with('\'') && val.ends_with('\''))
                        {
                            if val.len() >= 2 {
                                val = val[1..val.len() - 1].to_string();
                            }
                        }
                        env_map.insert(key, val);
                    }
                }
                break;
            }
        }
    }

    let api_key = std::env::var("AI_API_KEY")
        .ok()
        .or_else(|| env_map.get("AI_API_KEY").cloned())
        .map(|s| s.trim().to_string())
        .unwrap_or_default();

    if api_key.is_empty() {
        return None;
    }

    let base_url = std::env::var("AI_BASE_URL")
        .ok()
        .or_else(|| env_map.get("AI_BASE_URL").cloned())
        .map(|s| s.trim().trim_end_matches('/').to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "https://openrouter.ai/api/v1".to_string());

    let model = std::env::var("AI_MODEL")
        .ok()
        .or_else(|| env_map.get("AI_MODEL").cloned())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "openrouter/free".to_string());

    Some(AiConfig {
        api_key,
        base_url,
        model,
    })
}

/// Membersihkan dan memperhalus subtitle agar sesuai dengan gaya bahasa anime fansub alami:
/// - Mengubah kata formal kaku "Anda" / "anda" menjadi "Kamu" / "kamu" atau "kau"
/// - Mengubah kata formal kaku "Saya" / "saya" menjadi "Aku" / "aku"
/// - Memperbaiki kesalahan terjemahan nama seperti "Kamu Yanrii" / "kamu Yanrii" -> "You Yanrii"
/// - Memperbaiki terjemahan harfiah kaku (contoh: "Kamu binatang buas" -> "Dasar biadab")
pub fn polish_anime_indonesian(text: &str) -> String {
    let mut s = text.to_string();

    // 1. Perbaiki nama karakter anime yang sering salah diterjemahkan secara harfiah
    s = s.replace("Kamu Yanrii", "You Yanrii");
    s = s.replace("kamu Yanrii", "You Yanrii");
    s = s.replace("Kau Yanrii", "You Yanrii");
    s = s.replace("kau Yanrii", "You Yanrii");

    // 2. Idiom & istilah khas anime yang sering diterjemahkan kaku oleh mesin
    s = s.replace("Kamu binatang buas!", "Dasar biadab!");
    s = s.replace("kamu binatang buas!", "dasar biadab!");
    s = s.replace("Kamu binatang buas", "Dasar biadab");
    s = s.replace("kamu binatang buas", "dasar biadab");
    s = s.replace("Imam Besar", "Pendeta Tertinggi");
    s = s.replace("imam besar", "pendeta tertinggi");
    s = s.replace("Sekte saya", "Agamaku");
    s = s.replace("sekte saya", "agamaku");
    s = s.replace("Itu baru saja terlintas dalam pikiranku", "Aku baru saja melupakannya");
    s = s.replace("itu baru saja terlintas dalam pikiranku", "aku baru saja melupakannya");

    // 3. Ubah kata ganti kaku Anda / Saya menjadi ragam akrab / anime fansub
    // Menggunakan regex boundaries (\b) agar tidak merusak kata seperti 'mandat', 'pandang', dll.
    let re_anda_cap = Regex::new(r"\bAnda\b").unwrap();
    s = re_anda_cap.replace_all(&s, "Kamu").to_string();

    let re_anda_low = Regex::new(r"\banda\b").unwrap();
    s = re_anda_low.replace_all(&s, "kamu").to_string();

    let re_saya_cap = Regex::new(r"\bSaya\b").unwrap();
    s = re_saya_cap.replace_all(&s, "Aku").to_string();

    let re_saya_low = Regex::new(r"\bsaya\b").unwrap();
    s = re_saya_low.replace_all(&s, "aku").to_string();

    s
}

/// Struktur respons dari upload_subtitles.php SubtitleCat
#[derive(Debug, serde::Deserialize)]
#[allow(dead_code)]
struct SubtitleCatResponse {
    echo: String,
    #[serde(default)]
    url: String,
    #[serde(default)]
    url_html: String,
}

pub struct Translator {
    client: Client,
    pub ai_config: Option<AiConfig>,
}

impl Translator {
    pub fn new() -> Self {
        let ua = if cfg!(windows) {
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36"
        } else {
            "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36"
        };
        let client = Client::builder()
            .timeout(Duration::from_secs(90))
            .user_agent(ua)
            .build()
            .unwrap_or_else(|_| Client::new());

        let ai_config = load_ai_config();
        if let Some(ref ai) = ai_config {
            ui::print_success(&format!(
                "AI Translator Aktif: Model [{}] via {}",
                ai.model, ai.base_url
            ));
        } else {
            ui::print_info("Mode Mesin: SubtitleCat & Google Translate GTX (Saran: Siapkan .env dengan AI_API_KEY untuk hasil fansub luwes)");
        }

        Translator { client, ai_config }
    }

    /// Melakukan upload inisial ke SubtitleCat (language: "orig")
    pub fn notify_subtitlecat_orig(&self, filename: &str, srt_content: &str) {
        let url = "https://subtitlecat.com/upload_subtitles.php";
        let params = [
            ("filename", filename),
            ("content", srt_content),
            ("language", "orig"),
        ];

        let _ = self.client.post(url).form(&params).send();
    }

    /// Mendaftarkan hasil terjemahan ke SubtitleCat dan mengunduh verifikasi URL
    pub fn upload_and_fetch_from_subtitlecat(
        &self,
        base_filename: &str,
        translated_srt: &str,
    ) -> Result<String, String> {
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();

        let clean_base = base_filename.trim_end_matches(".srt").trim_end_matches(".ass");
        let remote_filename = format!("{}_{}.srt", clean_base, timestamp);

        let url = "https://subtitlecat.com/upload_subtitles.php";
        let params = [
            ("filename", remote_filename.as_str()),
            ("content", translated_srt),
            ("language", "id"),
            ("orig_language", "en"),
            ("private_id", "0"),
        ];

        let resp = self
            .client
            .post(url)
            .form(&params)
            .send()
            .map_err(|e| format!("Gagal menghubungi server SubtitleCat: {}", e))?;

        if !resp.status().is_success() {
            return Err(format!("SubtitleCat mengembalikan HTTP status {}", resp.status()));
        }

        let body_text = resp
            .text()
            .map_err(|e| format!("Gagal membaca respons SubtitleCat: {}", e))?;

        if let Ok(json_res) = serde_json::from_str::<SubtitleCatResponse>(&body_text) {
            if json_res.echo == "ok" && !json_res.url.is_empty() {
                let download_url = format!("https://subtitlecat.com{}", json_res.url);
                ui::print_success(&format!(
                    "SubtitleCat berhasil memproses: {}",
                    download_url
                ));

                // Unduh hasil dari URL SubtitleCat
                if let Ok(dl_resp) = self.client.get(&download_url).send() {
                    if dl_resp.status().is_success() {
                        if let Ok(dl_content) = dl_resp.text() {
                            if !dl_content.trim().is_empty() {
                                return Ok(dl_content);
                            }
                        }
                    }
                }
            }
        }

        // Fallback: Jika SubtitleCat merespons "file exists" atau format respons variatif,
        // gunakan konten lokal terjemahan yang sudah selesai 100%.
        Ok(translated_srt.to_string())
    }

    /// Menerjemahkan batch kalimat menggunakan OpenAI-Compatible LLM (OpenRouter / Groq / dll.)
    fn translate_batch_ai(
        &self,
        texts: &[String],
        ai: &AiConfig,
    ) -> Result<Vec<String>, String> {
        let mut prompt_input = String::new();
        for (idx, line) in texts.iter().enumerate() {
            prompt_input.push_str(&format!("{}: {}\n", idx + 1, line));
        }

        let url = format!("{}/chat/completions", ai.base_url);
        let system_prompt = "You are an expert anime fansub translator specializing in translating English anime subtitles into natural, expressive, informal Indonesian for JinwooStream.\n\
Guidelines:\n\
1. Tone: Natural fansub Indonesian. Use informal pronouns (\"aku\", \"kamu\", \"kau\", \"kalian\"). NEVER use stiff formal words like \"Anda\" or \"Saya\" in casual, school, or comedy dialogue.\n\
2. Names & Terms: Keep Japanese and character names untranslated (e.g. \"You Yanrii\" MUST NOT become \"Kamu Yanrii\"; \"Sai Akuto\", \"Peterhausen\", etc. must remain exact).\n\
3. Idioms & Expressions: Translate idioms naturally according to the context (e.g. \"Oh shit\" -> \"Sial...\", \"It just slipped my mind\" -> \"Aku baru saja melupakannya\", \"Let me help you\" -> \"Biar kubantu\", \"Not at all\" -> \"Sama-sama / Tidak masalah\").\n\
4. Output format: Output EXACTLY in numbered list format:\n\
1: [translated text]\n\
2: [translated text]\n\
Do NOT add explanations, notes, or markdown formatting.";

        let payload = serde_json::json!({
            "model": ai.model,
            "messages": [
                {"role": "system", "content": system_prompt},
                {"role": "user", "content": format!("Translate the following subtitle lines:\n{}", prompt_input)}
            ],
            "temperature": 0.3
        });

        let resp = self
            .client
            .post(&url)
            .header("Authorization", format!("Bearer {}", ai.api_key))
            .header("Content-Type", "application/json")
            .header("HTTP-Referer", "https://jinwoostream.com")
            .header("X-Title", "JinwooSub")
            .json(&payload)
            .send()
            .map_err(|e| format!("Koneksi ke AI API ({}) gagal/timeout: {}", ai.base_url, e))?;

        let status = resp.status();
        let body_str = resp
            .text()
            .map_err(|e| format!("Gagal membaca body respons AI: {}", e))?;

        if !status.is_success() {
            return Err(format!("AI API HTTP {}: {}", status, body_str));
        }

        let val: Value = serde_json::from_str(&body_str)
            .map_err(|e| format!("Parsing JSON respons AI gagal: {}. Res: {:.100}", e, body_str))?;

        let content = val["choices"][0]["message"]["content"]
            .as_str()
            .ok_or_else(|| "Respons AI tidak memiliki teks jawaban".to_string())?;

        let line_re = Regex::new(r"^\s*(\d+)[:\.]\s*(.*)$").unwrap();
        let mut mapped_results: HashMap<usize, String> = HashMap::new();

        for line in content.lines() {
            let trimmed = line.trim();
            if let Some(caps) = line_re.captures(trimmed) {
                if let Ok(idx) = caps[1].parse::<usize>() {
                    let trans_text = caps[2].trim().to_string();
                    mapped_results.insert(idx, trans_text);
                }
            }
        }

        let mut final_results = Vec::with_capacity(texts.len());
        for i in 1..=texts.len() {
            if let Some(t) = mapped_results.get(&i) {
                final_results.push(t.clone());
            } else {
                let fallback = texts.get(i - 1).cloned().unwrap_or_default();
                final_results.push(fallback);
            }
        }

        Ok(final_results)
    }

    /// Menerjemahkan satu teks tunggal atau batch melalui Google Translate GTX (mesin SubtitleCat)
    fn translate_text_gtx(&self, text: &str, target_lang: &str) -> Result<String, String> {
        if text.trim().is_empty() {
            return Ok(String::new());
        }

        let encoded_text = urlencoding::encode(text);
        let url = format!(
            "https://translate.googleapis.com/translate_a/single?client=gtx&sl=auto&tl={}&dt=t&q={}",
            target_lang, encoded_text
        );

        let resp = self
            .client
            .get(&url)
            .send()
            .map_err(|e| format!("Gagal memanggil API terjemahan: {}", e))?;

        if !resp.status().is_success() {
            return Err(format!("API Translate mengembalikan status {}", resp.status()));
        }

        let json_val: Value = resp
            .json()
            .map_err(|e| format!("Gagal mem-parsing JSON terjemahan: {}", e))?;

        let mut result = String::new();
        if let Some(sentences) = json_val.get(0).and_then(|v| v.as_array()) {
            for s in sentences {
                if let Some(trans_part) = s.get(0).and_then(|v| v.as_str()) {
                    result.push_str(trans_part);
                }
            }
        }

        if result.is_empty() {
            Ok(text.to_string())
        } else {
            Ok(result)
        }
    }

    /// Menerjemahkan kumpulan SrtEntry ke Bahasa Indonesia dengan pembagian batch dan progress bar 0% - 100%
    pub fn translate_entries(&self, entries: &[SrtEntry]) -> Result<Vec<String>, String> {
        if entries.is_empty() {
            return Ok(Vec::new());
        }

        let total_entries = entries.len();
        let mut translated_texts: Vec<String> = Vec::with_capacity(total_entries);

        // JALUR 1: Jika konfigurasi AI aktif, gunakan model LLM untuk hasil fansub alami
        if let Some(ref ai) = self.ai_config {
            let pb = ui::create_progress_bar(
                total_entries as u64,
                &format!("Menerjemahkan dengan AI Fansub [{}]...", ai.model),
            );

            let chunk_size = 15;
            let mut consecutive_ai_failures = 0;

            for chunk in entries.chunks(chunk_size) {
                let texts: Vec<String> = chunk.iter().map(|e| e.text.clone()).collect();
                let mut chunk_translated = None;

                // Coba dengan AI jika belum gagal beruntun >= 3 kali
                if consecutive_ai_failures < 3 {
                    for attempt in 1..=2 {
                        match self.translate_batch_ai(&texts, ai) {
                            Ok(batch_res) => {
                                chunk_translated = Some(batch_res);
                                consecutive_ai_failures = 0;
                                break;
                            }
                            Err(e) => {
                                if attempt == 1 {
                                    std::thread::sleep(Duration::from_millis(1000));
                                } else {
                                    consecutive_ai_failures += 1;
                                    if consecutive_ai_failures >= 3 {
                                        pb.set_message("AI rate-limit terus menerus, beralih penuh ke SubtitleCat...");
                                        ui::print_warning(&format!("Batch AI gagal berulang kali ({}). Beralih ke fallback SubtitleCat untuk sisa dialog...", e));
                                    } else {
                                        ui::print_warning(&format!("Batch AI gagal ({}). Menggunakan fallback lokal untuk bagian ini...", e));
                                    }
                                }
                            }
                        }
                    }
                }

                if let Some(ai_texts) = chunk_translated {
                    for t in ai_texts {
                        translated_texts.push(polish_anime_indonesian(&t));
                        pb.inc(1);
                    }
                } else {
                    // Fallback untuk chunk ini menggunakan Google Translate GTX / SubtitleCat
                    for text in &texts {
                        let trans = self
                            .translate_text_gtx(text, "id")
                            .unwrap_or_else(|_| text.clone());
                        translated_texts.push(polish_anime_indonesian(&trans));
                        pb.inc(1);
                        std::thread::sleep(Duration::from_millis(20));
                    }
                }
            }

            pb.finish_with_message("Translasi 100% Selesai!");
            return Ok(translated_texts);
        }

        // JALUR 2: Mode Standar SubtitleCat / Google Translate GTX
        let pb = ui::create_progress_bar(total_entries as u64, "Menerjemahkan via SubtitleCat...");

        let mut cur_batch_texts: Vec<String> = Vec::new();
        let mut cur_batch_indices: Vec<usize> = Vec::new();
        let mut cur_batch_chars = 0;
        let max_batch_chars = 450;

        for (i, entry) in entries.iter().enumerate() {
            let line_text = entry.text.trim();
            let line_len = line_text.len();

            if !cur_batch_texts.is_empty() && (cur_batch_chars + line_len > max_batch_chars) {
                self.process_gtx_batch(
                    &cur_batch_texts,
                    &cur_batch_indices,
                    &mut translated_texts,
                    &pb,
                )?;
                cur_batch_texts.clear();
                cur_batch_indices.clear();
                cur_batch_chars = 0;
            }

            cur_batch_texts.push(line_text.to_string());
            cur_batch_indices.push(i);
            cur_batch_chars += line_len + 1;
        }

        if !cur_batch_texts.is_empty() {
            self.process_gtx_batch(
                &cur_batch_texts,
                &cur_batch_indices,
                &mut translated_texts,
                &pb,
            )?;
        }

        pb.finish_with_message("Translasi 100% Selesai!");
        Ok(translated_texts)
    }

    fn process_gtx_batch(
        &self,
        texts: &[String],
        _indices: &[usize],
        output_results: &mut Vec<String>,
        pb: &indicatif::ProgressBar,
    ) -> Result<(), String> {
        let combined = texts.join("\n");
        let trans_res = self.translate_text_gtx(&combined, "id");

        match trans_res {
            Ok(translated_str) => {
                let trans_lines: Vec<&str> = translated_str.lines().collect();
                if trans_lines.len() == texts.len() {
                    for line in trans_lines {
                        output_results.push(polish_anime_indonesian(line));
                        pb.inc(1);
                    }
                } else {
                    for text in texts {
                        let single_trans = self
                            .translate_text_gtx(text, "id")
                            .unwrap_or_else(|_| text.clone());
                        output_results.push(polish_anime_indonesian(&single_trans));
                        pb.inc(1);
                        std::thread::sleep(Duration::from_millis(15));
                    }
                }
            }
            Err(_) => {
                for text in texts {
                    std::thread::sleep(Duration::from_millis(50));
                    let single_trans = self
                        .translate_text_gtx(text, "id")
                        .unwrap_or_else(|_| text.clone());
                    output_results.push(polish_anime_indonesian(&single_trans));
                    pb.inc(1);
                }
            }
        }

        std::thread::sleep(Duration::from_millis(30));
        Ok(())
    }
}
