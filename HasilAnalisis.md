# Analisis & Rencana Arsitektur Aplikasi CLI Translate Subtitle (JinwooSub)

Dokumen ini berisi pemahaman komprehensif alur kerja, analisis perbandingan teknologi (**Python vs Golang vs Kombinasi**), struktur logika manipulasi subtitle `.ass`, serta daftar alat dan bahan yang dibutuhkan untuk membangun aplikasi CLI `.exe`.

---

## 1. Jawaban Pertanyaan: Golang vs Python vs Rust vs Kombinasi?

### A. Perbandingan Objektif untuk Kebutuhan Aplikasi Ini

| Parameter | Rust | Golang (Go) | Python |
| :--- | :--- | :--- | :--- |
| **Hasil Akhir (.exe)** | **Sangat Sempurna**<br>Native binary murni tanpa GC (*Zero-cost abstraction*), ukuran sangat ringkas (~5–12 MB dengan `opt-level = "z"` / `strip`). | **Sangat Unggul**<br>Native binary mandiri dengan runtime GC mini, ukuran efisien (~15–25 MB). | **Cukup Baik**<br>Membutuhkan PyInstaller/Nuitka. Ukuran besar (35–90 MB) karena mengemas interpreter Python & runtime DLL. |
| **Kecepatan Startup CLI** | **Instan (0 ms)**<br>Langsung dieksekusi CPU tanpa runtime loading. | **Instan (< 10 ms)**<br>Sangat cepat tanpa jeda ekstraksi. | **Ada Jeda (0.5 – 1.5 dtk)**<br>Perlu waktu ekstraksi file virtual ke folder `%TEMP%`. |
| **Risiko False Positive Antivirus** | **Hampir 0% (Sangat Aman)**<br>Binary PE Windows murni. | **Sangat Rendah**<br>Sangat jarang dicurigai. | **Tinggi**<br>Sering dideteksi sebagai *false positive* oleh Windows Defender. |
| **Ekosistem CLI & Terminal UX** | **Luar Biasa**<br>Crate `inquire`/`dialoguer` (interaktif), `indicatif` (spinner & progress bar halus), `clap` (argumen). | **Sangat Bagus**<br>`charmbracelet/huh` & `survey`. | **Sangat Bagus**<br>`rich` & `questionary`. |
| **Manipulasi Subtitle & Network** | **Sangat Cepat & Presisi**<br>Type-safe parsing untuk tag `.ass`, crate `reqwest` untuk HTTP. | **Bagus & Mudah**<br>String parsing & package `net/http` bawaan. | **Sangat Kaya**<br>Library `pysubs2` siap pakai. |
| **Waktu Kompilasi (Build)** | Relatif lebih lama (20–40 dtk saat pertama kali build dependency). | Sangat cepat (2–4 dtk). | Tidak perlu kompilasi saat dev (namun bundling PyInstaller lambat). |
| **Kesiapan di Sistem Anda** | **Sudah Terinstal** (`rustc 1.98.1` & `cargo 1.98.1`). | **Sudah Terinstal** (`go 1.26.4`). | **Sudah Terinstal** (`python 3.13.13`). |

---

### B. Apakah Rust Lebih Recommended Dibandingkan Golang atau Python?

**YA, Rust SANGAT RECOMMENDED!**
Jika tujuan utama Anda adalah menghasilkan tool `.exe` portabel yang:
1. **Paling Ringan & Efisien**: Binary hasil kompilasi Rust tidak memerlukan *Garbage Collector* (GC) seperti Go dan tidak membutuhkan runtime interpreter seperti Python.
2. **Kualitas CLI Tingkat Tinggi**: Di ekosistem Rust, pustaka UI terminal seperti `inquire` (menu dropdown/pilihan interaktif dengan keyboard) dan `indicatif` (tampilan progress bar/spinner persentase yang sangat mulus) adalah standar industri modern yang sangat memuaskan pengguna.
3. **Anti Crash & Type-Safe**: Sistem tipe data Rust menjamin tidak ada *null pointer exception* atau *data race*, sangat cocok untuk manipulasi teks subtitle yang kompleks dan pemrosesan stream video.

---

### C. Apakah Bisa / Bagus Dikombinasikan (Rust + Golang atau Rust + Python)?

> [!CAUTION]
> **SANGAT TIDAK DISARANKAN untuk Mengombinasikannya!**

1. **Rust + Python**:
   * Walaupun kombinasi ini populer di backend data science (seperti PyO3/Maturin), untuk aplikasi berformat `.exe` tunggal, kombinasi ini **menghancurkan keunggulan Rust**. Anda tetap harus mendistribusikan runtime Python di dalam `.exe`, sehingga ukurannya tetap bengkak dan tetap rentan deteksi antivirus.
2. **Rust + Golang**:
   * Menggabungkan Rust dan Go melalui FFI / Cgo adalah bentuk **over-engineering**. Keduanya adalah bahasa *systems programming* yang sama-sama mampu menyelesaikan 100% tugas aplikasi ini (eksekusi mkvmerge, parsing text, HTTP upload, terminal UI) secara mandiri. Menggabungkan keduanya hanya menambah kerumitan kompilasi lintas ABI tanpa manfaat nyata.

**Kesimpulan:** Pilihlah **100% Pure Rust** atau **100% Pure Golang**. Jangan dibuat *hybrid*.


---

### C. Rekomendasi Pilihan Bahasa

* **Opsi 1 (Sangat Direkomendasikan untuk Stabilitas & Distribusi Bersih): Golang**
  * Jika Anda menginginkan aplikasi CLI yang berukuran ringkas, langsung jalan tanpa loading ekstraksi, bebas blokir Windows Defender, dan dapat langsung memanggil `mkvmerge.exe` serta `mkvextract.exe` yang sudah ada di folder projek.
* **Opsi 2 (Sangat Direkomendasikan untuk Kecepatan Rilis & Otomatisasi Web Kompleks): Python**
  * Jika proses upload ke SubtitleCat memerlukan interaksi browser headless yang berat (seperti bypass deteksi Cloudflare atau rendering DOM dinamis).

---

## 2. Pemahaman Alur Sistem (System Flowchart)

Berikut adalah diagram alir kerja sistem dari input video `.mkv` hingga menghasilkan output subtitle di folder `output_sub/`:

```mermaid
flowchart TD
    A[Mulai: Input Video .mkv] --> B[Analisis Trek Subtitle via mkvmerge -J / ffprobe]
    B --> C{Tersedia Subtitle English Murni?\nBukan Forced, SDH/CC, Dubtitle}
    
    C -- Ya --> D[Pilih Otomatis Trek English]
    C -- Tidak --> E[Tampilkan Daftar Trek di CLI\nUser Memilih Bahasa yang Tersedia]
    
    D --> F[Ekstrak Subtitle via mkvextract.exe]
    E --> F
    
    F --> G{Format Hasil Ekstraksi?}
    
    G -- .ass --> H[Simpan Header & Styles ke Temp\n[Script Info] & [V4+ Styles]]
    H --> I[Konversi .ass ke .srt Bersih Tanpa Tag Override]
    
    G -- .srt --> J[Tandai Flag Asal .srt\nTemp Styles Kosong]
    
    I --> K[Upload .srt ke subtitlecat.com/upload.php]
    J --> K
    
    K --> L[Pilih Bahasa Target: Indonesian]
    L --> M[Monitor Progress Translasi hingga 100%]
    M --> N[Unduh Hasil File Subtitle .srt Terjemahan]
    
    N --> O{Periksa Format Asal di Temp?}
    
    O -- Asal .ass --> P[Rekonstruksi File .ass:\n1. Title: Bahasa Indonesia - JinwooStream\n2. Pasang Ulang [V4+ Styles] Asli\n3. Tambah Style Credits di Baris Terbawah Styles\n4. Map Teks Dialog ID ke Style Asli\n5. Deteksi Timer Baris 'Default' Terakhir\n6. Tambah Dialogue Credits di Baris Paling Bawah]
    
    O -- Asal .srt --> Q[Pertahankan Format .srt\nTambahkan Kredit JinwooStream Sesuai Timer Terakhir]
    
    P --> R[CLI Meminta Input Nama File dari User]
    Q --> R
    
    R --> S[Simpan File Final ke Folder output_sub/]
    S --> T[Selesai!]
```

---

## 3. Rincian Teknis & Aturan Khusus Proyek

### 1. Deteksi Bahasa Inggris Murni (Filter Ketat)
Trek subtitle harus memenuhi kriteria:
* **Bahasa**: `eng` / `en` / `English`.
* **Bukan Forced Track**: Properti `forced_track == false`.
* **Bukan CC / SDH / Dubtitle / Sign**: Nama trek (*track name* / *title*) tidak boleh mengandung kata kunci (case-insensitive):
  `forced`, `cc`, `sdh`, `dub`, `dubtitle`, `commentary`, `signs`, `songs`, `insert`.
* **Fallback Interaktif**: Jika tidak ada yang cocok, sistem menyajikan menu interaktif bernomor agar pengguna memilih trek secara manual.

---

### 2. Penanganan & Rekonstruksi Format `.ass`
Berdasarkan sampel referensi [`JinwooStream_TEMPAL_05_1080p_DubJPEN_MultiSub_track17_[ind].ass`](file:///d:/Projek%20Web/JinwooSub/JinwooStream_TEMPAL_05_1080p_DubJPEN_MultiSub_track17_%5Bind%5D.ass), struktur yang diterapkan:

#### A. Bagian `[Script Info]`
Ubah atau set nilai `Title`, dan pertahankan **100% metadata asli** video (`PlayResX`, `PlayResY`, `WrapStyle`, `ScaledBorderAndShadow`, `YCbCr Matrix`, dll.) termasuk penanganan file ber-encoding UTF-8 BOM:
```ini
[Script Info]
; Script generated by Closed Caption Converter | www.closedcaptionconverter.com
Title: Bahasa Indonesia - JinwooStream
ScriptType: v4.00+
WrapStyle: 0
Collisions: Normal
ScaledBorderAndShadow: yes
YCbCr Matrix: TV.601
PlayResX: 640
PlayResY: 360
LayoutResX: 640
LayoutResY: 360
```
> [!IMPORTANT]
> Parameter resolusi kanvas `PlayResX: 640` dan `PlayResY: 360` dijamin selalu ada agar ukuran font pada pemutar media (VLC/MPV) tidak menjadi raksasa dan tidak memicu auto word-wrap menjadi 3 baris.

#### B. Aturan Wajib Maksimal 2 Baris per Dialog
Hasil terjemahan dari mesin penerjemah (SubtitleCat) terkadang menghasilkan 3 baris teks. Sistem menerapkan fungsi filter `enforce_max_two_lines`:
- Jika teks memiliki 3 baris atau lebih, sistem menggabungkannya kembali menjadi **maksimal 2 baris yang seimbang secara gramatikal** (memisahkan berdasarkan tanda titik/koma/klausa kalimat).
- Menjamin setiap baris dialog hanya memiliki maksimal satu `\N` (maksimal 2 baris visual di layar).

#### C. Preservasi Pengaturan `[Aegisub Project Garbage]`
Bila file `.ass` asal mengandung seksi `[Aegisub Project Garbage]`, sistem secara otomatis menyimpannya di wadah temp dan merekonstruksinya tepat di antara seksi `[Script Info]` dan `[V4+ Styles]`:
```ini
[Aegisub Project Garbage]
Last Style Storage: Daimaou
Audio File: ...
Video File: ...
Keyframes File: ...
Video AR Mode: 4
Video AR Value: 1.777778
Video Zoom Percent: 0.500000
Scroll Position: 469
Active Line: 487
Video Position: 33927
```
> [!NOTE]
> Preservasi ini menjamin bahwa seluruh posisi scroll, bookmark, dan metadata editor Aegisub asli tetap utuh dan tidak hilang saat dibuka kembali di software Aegisub.

#### D. Bagian `[V4+ Styles]`
Pertahankan seluruh style bawaan video (seperti `Default`, `main`, `italics`, `top`, `flashback`, `sign_generic`, dll.), lalu pada baris **paling bawah** seksi styles tambahkan:
```ini
Style: Credits,Arial,18,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,-1,0,0,0,100,100,0,0,1,2,1,8,30,30,18,0
```

#### E. Injeksi Dialogue Credits Dinamis (Mencegah Crash Pemutar Video)
Sistem melakukan scanning mundur dari seksi `[Events]` untuk mencari baris dialog terakhir yang menggunakan style `Default` (atau `main`):
```text
Contoh baris Default terakhir:
Dialogue: 0,0:22:02.09,0:22:03.36,Default,Seira,0,0,0,,Aku juga akan membantu!
             ^^^^^^^^^^ ^^^^^^^^^^ (Start & End diambil dari sini)
```
Kemudian di baris **paling akhir file**, masukkan baris credits dengan timer dinamis tersebut:
```ini
Dialogue: 0,0:22:02.09,0:22:03.36,Credits,Credits,0,0,0,,Terjemahan Bahasa Indonesia\NJINWOOSTREAM
```
> [!NOTE]
> Timer kredit mengikuti baris dialog `Default` terakhir agar durasinya presisi dan tidak melebihi batas waktu tayangan anime/film, sehingga mencegah crash pada player maupun desinkronisasi.

---

### 3. Peningkatan Kualitas Terjemahan: Solusi Bahasa Kaku ("Anda/Saya") & Hasil Uji DuckDuckGo vs OpenRouter

#### A. Mengapa Terjemahan SubtitleCat / Mesin Biasa Terasa Kaku?
Berdasarkan perbandingan antara hasil Claude.ai (`[AkihitoSubs] Demon King Daimao`) vs SubtitleCat:
1. SubtitleCat menerjemahkan kata demi kata secara formal: *"Saya akan membawakan koper Anda ke atas"*, *"Kamu binatang buas"*, *"Imam Besar"*, *"Itu baru saja terlintas dalam pikiranku"*, dan fatalnya nama tokoh *"You Yanrii"* diterjemahkan menjadi *"Kamu Yanrii"*.
2. Subtitle anime fansub membutuhkan bahasa yang santai/informal (*"aku/kamu/kau"*, *"Dasar biadab"*, *"Pendeta Tertinggi"*, *"Aku baru saja melupakannya"*, nama orang tidak boleh diubah).

#### B. Hasil Pengujian DuckDuckGo AI di Indonesia
* Pengujian langsung koneksi SSL ke DuckDuckGo AI menghasilkan error: `[SSL: SSLV3_ALERT_HANDSHAKE_FAILURE]`.
* **Penyebab**: Domain DuckDuckGo telah **diblokir secara nasional oleh Kominfo / TrustPositif Indonesia sejak Agustus 2024** (DNS dialihkan/di-reset ke IP sinkhole Telkom). Sehingga DuckDuckGo AI **TIDAK BISA** diakses tanpa VPN di Indonesia.

#### C. Solusi Terbaik: Integrasi OpenRouter / OpenAI-Compatible API (`.env`)
1. **Bebas Akses di Indonesia (100% Berhasil)**: OpenRouter (`https://openrouter.ai/api/v1`) dapat diakses langsung tanpa VPN (HTTP 200 OK via Cloudflare Singapore).
2. **Model AI Gratis Tersedia**: Menyediakan model gratis berkualitas tinggi seperti `openrouter/free`, `google/gemma-4-31b-it:free`, `meta-llama/llama-3.3-70b-instruct:free`, dan `nvidia/nemotron-3.5-lightning:free`.
3. **Sangat Ringan untuk Laptop Berumur (Acer Aspire 3 A314-23M)**: Karena inferensi AI berjalan di cloud OpenRouter, laptop Anda tidak dibebani komputasi berat ataupun panas GPU.
4. **Konfigurasi Mudah via File `.env`**:
   ```env
   AI_API_KEY=your_openrouter_api_key_here
   AI_BASE_URL=https://openrouter.ai/api/v1
   AI_MODEL=openrouter/free
   ```
5. **Dua Lapis Pengamanan (Fallback & Polish Filter)**:
   - Jika `AI_API_KEY` tidak diisi, sistem tetap berjalan menggunakan SubtitleCat & Google Translate GTX.
   - Fungsi `polish_anime_indonesian` secara otomatis menyaring dan mengubah kata kaku ("Anda" -> "Kamu", "Saya" -> "Aku", "Kamu Yanrii" -> "You Yanrii", "Kamu binatang buas" -> "Dasar biadab") sehingga hasil terjemahan tetap luwes dan nyaman dibaca penonton JinwooStream!

---

### 3. Interaksi dengan SubtitleCat (`subtitlecat.com`)
Berdasarkan hasil analisis terhadap sumber halaman dan script `translate.js`:
* SubtitleCat menerima file `.srt` via upload.
* Di sisi klien/web, proses translasi membagi baris dialog menjadi *batch* (~500 karakter), memproses alih bahasa ke bahasa target `Indonesian` (`id`), dan menampilkan progress bar hingga `100.0% done`.
* Setelah selesai, halaman menyediakan tautan download file `.srt` hasil terjemahan.
* Sistem CLI kita akan mengotomatisasi pengiriman file, pemilihan bahasa target Indonesia, pemantauan progress status, hingga pengunduhan file hasil ke direktori kerja sementara.

---

### 4. Varian Tool Semi-Otomatis Claude AI: `JinwooExtractSub.exe`

Selain aplikasi `JinwooSub.exe` yang menerjemahkan secara otomatis via API/SubtitleCat, tersedia juga binary **`JinwooExtractSub.exe`** yang dirancang khusus untuk alur kerja terintegrasi dengan **Claude AI Web (`claude.ai`)**:

```mermaid
flowchart TD
    A[Mulai: Input Video .mkv] --> B[Ekstraksi Otomatis Trek Subtitle English Murni]
    B --> C[Simpan Setting ASS:\n1. Title JinwooStream\n2. Script Info Resolusi Asli\n3. Aegisub Project Garbage\n4. V4+ Styles & Style Credits]
    C --> D[Ekspor File Teks Dialog Siap Kirim:\ntemp_sub/nama_siap_translate_claude.txt]
    D --> E[User Mengunggah / COPAS ke claude.ai]
    E --> F[CLI Menunggu Input Hasil Claude:\n1. Drag & Drop File .txt / .md / .ass / .srt\n2. Atau COPAS Langsung di Terminal]
    F --> G[Sistem Merekonstruksi ASS Otomatis:\n- Aturan Max 2 Baris\n- Injeksi Baris Kredit Dinamis di Baris Terbawah]
    G --> H[Simpan File Final ke output_sub/]
    H --> I[Looping Otomatis ke Awal untuk Video Selanjutnya]
```

Keunggulan `JinwooExtractSub.exe`:
1. **Tidak Perlu Repot Edit Styling Manual**: Pengguna tidak perlu lagi mengetik atau memodifikasi Title, Style Credits, Aegisub Garbage, maupun timer baris kredit di baris terbawah.
2. **Kualitas Bahasa Sempurna**: Menggunakan hasil langsung dari Claude AI yang terkenal sangat luwes dan mengerti konteks anime.
3. **Fleksibel & Multi-Format**: Menerima hasil terjemahan dari Claude baik berupa teks bernomor di dalam markdown fence, file `.txt`, file `.md`, file `.ass`, maupun file `.srt`.
4. **Looping Tanpa Henti**: Pengguna dapat memproses video demi video secara terus menerus tanpa membuka ulang aplikasi.

---

## 5. Alat dan Bahan yang Dibutuhkan

### A. Alat Binary Eksternal (Sudah Tersedia di Folder Projek)
1. [`mkvmerge.exe`](file:///d:/Projek%20Web/JinwooSub/mkvmerge.exe): Digunakan untuk inspeksi trek secara instan via output JSON (`mkvmerge -J <file.mkv>`).
2. [`mkvextract.exe`](file:///d:/Projek%20Web/JinwooSub/mkvextract.exe): Digunakan untuk mengekstrak trek subtitle yang dipilih langsung dari file MKV.
3. [`ffmpeg.exe`](file:///d:/Projek%20Web/JinwooSub/ffmpeg.exe) & [`ffprobe.exe`](file:///d:/Projek%20Web/JinwooSub/ffprobe.exe): Sebagai *fallback utility* untuk inspeksi media atau konversi format subtitle alternatif.

### B. Kebutuhan Perangkat Lunak / Dependensi Pengembangan

#### Jika Menggunakan Rust (Paling Direkomendasikan untuk Single Native .exe):
* **Rust Compiler & Cargo**: Sudah terinstal di sistem Anda (`rustc 1.98.1` & `cargo 1.98.1`).
* **Crate CLI Interaktif & UX**:
  * `inquire`: Prompt terminal interaktif untuk memilih trek subtitle & input nama file.
  * `indicatif`: Progress bar dan spinner modern yang sangat halus.
  * `colored` / `console`: Pewarnaan teks terminal aesthetic.
* **Crate Network & Parser**:
  * `reqwest` (dengan fitur `multipart` dan `json`): Mengirim file ke SubtitleCat dan memantau status.
  * `serde` & `serde_json`: Membaca output JSON dari `mkvmerge -J`.
* **Crate Subtitle & Regex**: `regex` untuk parsing tag `[Script Info]`, `[V4+ Styles]`, dan seksi `[Events]`.
* **Build Command**: `cargo build --release` (menghasilkan `JinwooSub.exe` mandiri berukuran ~8–12 MB).

#### Jika Menggunakan Golang:
* **Go Compiler**: Sudah terinstal di sistem Anda (`go 1.26.4`).
* **CLI UX Library**: `github.com/charmbracelet/huh` atau `survey` untuk prompt interaktif.
* **Automation / HTTP Library**: `net/http` + multipart form writer untuk komunikasi direct API.
* **Build Command**: `go build -ldflags="-s -w" -o JinwooSub.exe main.go`.

#### Jika Menggunakan Python:
* **Python Runtime**: Python 3.10+ (sudah terinstal `python 3.13.13` di sistem).
* **Library Subtitle**: `pysubs2` (manipulasi timecode, style ASS, export/import SRT).
* **Library Browser Automation / Network**: `playwright` (headless) atau `curl_cffi` / `requests`.
* **Library CLI Terminal**: `rich` dan `questionary` untuk tampilan UI CLI yang interaktif.
* **Executable Compiler**: `PyInstaller` (`pyinstaller --onefile --clean main.py`).

### C. Direktori & Struktur Kerja
* Folder input video: Parameter input dari user.
* Folder sementara (*temp*): Folder lokal sementara untuk menyimpan metadata styling `.ass` dan file `.srt` hasil ekstrak.
* Folder output: [`d:\Projek Web\JinwooSub\output_sub\`](file:///d:/Projek%20Web/JinwooSub/output_sub).

---

## 6. Fitur Baru: `JinwooExtractSub.exe` (Alur Semi-Otomatis Claude AI & Glosarium Mandiri)

Untuk mengatasi keterbatasan kuota token Claude AI dan durasi translasi otomatis yang lambat, dibuatlah binary pendamping **[`JinwooExtractSub.exe`](file:///d:/Projek%20Web/JinwooSub/JinwooExtractSub.exe)** dengan alur kerja semi-otomatis cerdas:

```mermaid
flowchart TD
    A[Mulai: Drag & Drop MKV atau Tekan 'b' Browse Explorer] --> B[Ekstraksi Subtitle & Simpan Styles/Script Info]
    B --> C[Prompt Glosarium: Drag & Drop File .pdf / .txt / .md / .csv]
    C --> D[Ekstraksi Teks Glosarium Secara Lokal di Laptop]
    D --> E[Buat File Markdown Siap Translate:\ntemp_sub/NamaVideo_siap_translate_claude.md]
    E --> F[User Unggah / Copas File Teks ke Claude AI]
    F --> G[Claude Menerjemahkan Sesuai Glosarium & Gaya Alami]
    G --> H[User Masukkan Balasan Claude ke CLI:\nBisa File .md/.txt/.ass/.srt ATAU COPAS Terminal]
    H --> I[Rekonstruksi ASS JinwooStream Otomatis:\nTitle, V4+ Styles, Aegisub Garbage, Max 2 Baris, Credits Dinamis]
    I --> J[Buka Dialog Windows Explorer 'Save As' Gaya HandBrake\nUser Bebas Memilih Folder & Nama File MKV]
    J --> K[Otomasi Multiplexing mkvmerge:\n1. Video Name 'JinwooStream' & Default: Ya\n2. Sub Baru 'id' - 'Bahasa Indonesia' & Default: Ya\n3. Sub Asli Default: Tidak\n4. Audio Default Prioritas: id > ja > en\n5. Auto-name Trek Audio & Sub yang Belum Bernama\n6. Seluruh Font/Attachments & Chapters Utuh]
    K --> L[File MKV & Subtitle .ass Tersimpan di Folder Pilihan User]
    L --> M[Looping Otomatis ke Video Berikutnya]
```

### Keunggulan Utama Alur Ini:
1. **Format Markdown (.md) Terstruktur & Tabel Rapi**: Ekspor siap translate kini berbentuk file `.md`. Isi glosarium dari PDF/CSV otomatis diekstrak menjadi tabel Markdown standar (`| Kolom 1 | Kolom 2 | ... |`), membuat Claude AI memahaminya dengan sangat presisi dan rapi.
2. **Hemat Token Ekstrem di Claude AI**: File `.pdf` glosarium tidak diunggah langsung ke Claude yang biasanya memakan ribuan token formatting dokumen. Teks dan tabelnya diekstrak secara lokal di komputer, lalu disimpan di database folder `glossaries/`.
3. **Penyimpanan Glosarium Berdasarkan Judul Anime**: Sistem mengingat judul anime yang pernah dimasukkan beserta glosariumnya.
4. **Pilihan Cerdas "Apakah Glosarium Diperlukan?" (Mode Anti Boros Token)**:
   - **Episode 1 / Sesi Baru**: Pilih `[Ya]` agar panduan istilah dimasukkan ke dalam file Claude.
   - **Episode 2 & Seterusnya (di chat yang sama)**: Pilih `[Tidak]` agar hanya dialog saja yang dikirim ke Claude. Claude memanfaatkan ingatan dari chat sebelumnya, menghemat token secara drastis sehingga 1 akun Claude bisa menerjemahkan 2 episode atau lebih!
5. **Fitur Hapus Judul & Input Glosarium Pengganti**: Pengguna dapat menghapus judul anime dan file glosariumnya kapan saja agar penyimpanan tidak menumpuk, dan sistem langsung memberikan kesempatan memasukkan file glosarium baru secara opsional.
6. **Dukungan Keluar Instan `Ctrl+C`**: Menekan tombol `Ctrl+C` di terminal pada langkah mana pun akan langsung menghentikan aplikasi secara bersih tanpa loop pesan error.
7. **Format ASS Utuh JinwooStream**: Seluruh pengaturan asli `[Script Info]`, `[Aegisub Project Garbage]`, `[V4+ Styles]`, aturan maksimal 2 baris, dan penempatan baris `Style: Credits` serta dialog kredit dinamis terbawah otomatis terpasang sempurna.
8. **Fleksibilitas Input & Preservasi Multi-Baris Utuh**: Menerima balasan Claude baik berupa file download `.md` / `.txt` / `.ass` / `.srt` maupun tempel (*paste*) langsung, **menjaga seluruh baris lanjutan (baris ke-2 dst. pada dialog `\N` maupun Sign vertikal)**, serta otomatis mempertahankan teks/lirik asli apabila Claude melewati baris tertentu atau memberi penanda `[...tidak diterjemahkan...]`.
9. **Ganti Trek Subtitle Indonesia Lama (Tanpa Re-Encode)**: Jika video input sudah memiliki trek subtitle `Bahasa Indonesia` lama (misal video hasil encode HandBrake sebelumnya), sistem otomatis menawarkan opsi mengganti trek lama tersebut dengan hasil rekonstruksi baru dalam hitungan detik tanpa proses encode ulang video/audio.

---

## 7. Fitur Otomasi Multiplexing MKV & Dialog File Explorer Dinamis

Aplikasi `JinwooExtractSub.exe` kini mengintegrasikan seluruh fungsi muxing MKVToolNix dan file picker native Windows Explorer tanpa perlu membuka GUI aplikasi eksternal:

### A. Otomasi Multiplexing MKV Langsung (Menggantikan MKVToolNix GUI)
Setelah subtitle bahasa Indonesia selesai direkonstruksi, sistem otomatis menggabungkannya ke dalam video MKV asli dengan konfigurasi presisi:
* **Trek Video**:
  * Track Name: diisi `"JinwooStream"`.
  * Default track flag: diaktifkan (`Yes`).
* **Trek Subtitle Baru (Bahasa Indonesia)**:
  * Language: di-set ke `"id"` (Indonesian).
  * Track Name: diisi `"Bahasa Indonesia"`.
  * Default track flag: diaktifkan (`Yes`).
* **Trek Subtitle Bawaan Video**:
  * Default track flag: dinonaktifkan (`No`), sehingga pemutar video (VLC, MPV, PotPlayer, TV) akan langsung memprioritaskan subtitle bahasa Indonesia.
* **Prioritas & Pemindahan Posisi Trek Audio Default (HandBrake Friendly)**:
  1. `id` / `ind` (Bahasa Indonesia jika tersedia) -> Default: `Yes`.
  2. `ja` / `jpn` (Japanese) -> Default: `Yes` (jika tidak ada audio Indonesia).
  3. `en` / `eng` (English) -> Default: `Yes` (jika tidak ada audio Indonesia atau Jepang).
  4. Trek audio lainnya otomatis di-set ke Default: `No`.
  5. Via `--track-order`, trek audio default (atau `[ja]`) otomatis dipindahkan ke posisi **paling atas tepat di bawah trek video**, sehingga saat dibuka di HandBrake langsung menempati Audio Track #1.
* **Penamaan Otomatis Track Name (Auto-Naming)**:
  * Jika trek audio atau subtitle bawaan belum memiliki nama yang sesuai (misal kosong `""`, hanya berupa kode seperti `"en"`, `"ja"`, atau placeholder generik `"Track 1"`, `"Audio"`), sistem secara otomatis mengisinya dengan nama bahasa resmi MKVToolNix (seperti `"English"`, `"Japanese"`, `"Bahasa Indonesia"`, `"German"`, `"French"`, dll.).
  * Jika trek sudah memiliki nama deskriptif (misal: `"Japanese (Yousei-Raws, 2.0 Ch 192kbps)"` atau `"Dialogue (Tsundere)"`), nama asli tersebut dipertahankan 100%.
  * Sistem mendukung seluruh kode bahasa ISO 639-1, 639-2, dan 639-3 yang terdaftar di MKVToolNix (lebih dari 8.700 bahasa di dunia).
* **Preservasi Aset Lengkap**:
  * Seluruh *Attachments* (font TTF/OTF), *Chapters*, dan *Tags* dari video asli tetap dipertahankan utuh.

### B. Dialog Penyimpanan Dinamis Native Windows Explorer (Gaya HandBrake)
* **Bebas dari Hardcoded Folder**: Lokasi output tidak lagi dipaksa ke folder `output_sub/`.
* **Pemilihan Folder & File Name Fleksibel**:
  * Begitu subtitle siap digabungkan, sistem langsung memanggil dialog native Windows **"Save As"** (`GetSaveFileNameW` via `comdlg32.dll`) seperti pada HandBrake.
  * Folder awal (*initial directory*) otomatis diarahkan ke folder video asli, dengan saran nama `JinwooStream_[NamaVideo].mkv`.
  * Pengguna bebas mengarahkan ke disk/drive mana pun (misal `D:\Anime\...`), membuat folder baru, atau mengganti nama file sesuka hati.
* **Hemat Ruang Disk (Pembersihan File .ass Otomatis)**: Subtitle langsung di-mux ke dalam file `.mkv`, dan file subtitle sementara `.ass` segera dibersihkan secara otomatis sehingga menghemat ruang penyimpanan laptop.
* **Input Dialog 'Open File'**: Pada input video awal, pengguna juga dapat mengetik `b` atau `browse` untuk membuka dialog Windows Explorer "Open File" selain fitur Drag & Drop.

### C. Pemantauan Real-Time Progress Multiplexing (0% - 100%)
* Selama proses `mkvmerge` berlangsung, sistem mem-parsing output `Progress: X%` secara *streaming* dan menampilkannya dalam bentuk progress bar visual interaktif.
* Pengguna dapat memantau estimasi waktu dan persentase penggabungan secara akurat, sangat membantu saat memproses episode berdurasi panjang, bitrate tinggi, atau file berukuran besar (5–10 GB+).

---

## 8. Standar Branding JinwooStream & Skala Font Responsif

Setiap file subtitle yang diproses oleh sistem JinwooStream secara otomatis dilengkapi dengan identitas branding resmi di dua posisi:

### A. Dialog Header Branding (Bagian Atas `[Events]`)
Dua baris dialog pengantar disisipkan tepat di bagian atas seksi `[Events]`, diletakkan langsung setelah baris `Format: Layer, ...` atau setelah baris `Comment:` pembuka (seperti label OP/EP/ED):
1. `Dialogue: 0,0:00:04.00,0:00:08.50,Default,,0,0,0,,{\an8\fnSans\fs{FS}\c&HFFFF00&\fad(500,500)}Dipersembahkan oleh v1.jinwoostream.lol`
2. `Dialogue: 0,0:00:09.00,0:00:14.00,Default,,0,0,0,,{\an8\fnSans\fs{FS}\c&HFFFF00&\fad(500,500)}JinwooStream: Streaming & Download Anime Kualitas Premium. Nikmati Pengalaman Premium Secara Gratis.`

### B. Ukuran Font Responsif Sesuai Resolusi Video (PlayResY)
Agar teks branding terbaca proporsional dan tidak kekecilan pada video berkualitas tinggi, ukuran font `\fs{FS}` dihitung secara dinamis mengikuti skala tinggi resolusi video:
$$\text{FontSize} = \text{round}\left(\text{PlayResY} \times \frac{15}{360}\right)$$

* **360p** (`PlayResY: 360`) $\rightarrow$ `\fs15`
* **480p** (`PlayResY: 480`) $\rightarrow$ `\fs20`
* **720p** (`PlayResY: 720`) $\rightarrow$ `\fs30`
* **1080p** (`PlayResY: 1080`) $\rightarrow$ `\fs45`
* **4K UHD** (`PlayResY: 2160`) $\rightarrow$ `\fs90`

### C. Baris Kredit Terbawah (Dynamic Ending Credits)
Di akhir subtitle, baris kredit dinamis tetap disematkan mengikuti timecode dialog utama terakhir:
`Dialogue: 0,{Start},{End},Credits,Credits,0,0,0,,Terjemahan Bahasa Indonesia\NJINWOOSTREAM`

---

## 9. Aplikasi CLI JinwooCombine.exe (Penggabung Subtitle & Video Instan)

Aplikasi `JinwooCombine.exe` dirancang khusus untuk skenario di mana pengguna sudah memiliki subtitle berbahasa Indonesia (misalnya hasil unduhan dari fansub/situs streaming seperti **Kuramanime**, atau file mandiri `.ass` / `.srt`), dan ingin menggabungkannya ke video target berkualitas tinggi (misalnya BD 1080p Dual Audio) secara instan tanpa melalui proses penerjemahan Claude AI.

```mermaid
flowchart TD
    A[Mulai: Jalankan JinwooCombine.exe] --> B[Input 1: Video TARGET MKV\nBD 1080p / Dual Audio / Raw]
    B --> C[Input 2: SUMBER SUBTITLE\nVideo MKV Kuramanime / File .ass / .srt]
    
    C --> D{Format Sumber Subtitle?}
    
    D -- Video .mkv --> E[Analisis Seluruh Trek Subtitle]
    E --> F{Cek Bahasa Subtitle?}
    F -- Kode 'id' / 'ind' --> G[Otomatis Dipilih sebagai Subtitle Indonesia]
    F -- Kode 'und' + Nama 'Kuramanime' --> H[Otomatis Dipilih & Ditetapkan ke 'id' / 'Bahasa Indonesia']
    F -- Kode 'und' Lainnya --> I[Prompt Interaktif: User Memilih Trek Subtitle]
    
    G --> J[Ekstrak Trek Subtitle ke File Temp]
    H --> J
    I --> J
    J --> K[Tandai Video Sumber untuk Ekstraksi Font Attachments]
    
    D -- File .ass --> L[Baca Konten .ass Langsung]
    D -- File .srt --> M[Konversi .srt ke Format ASS JinwooStream]
    
    K --> N[Pemrosesan Standar JinwooStream:\n1. Sanitasi Watermark: 'Kuramanime' -> 'JinwooStream'\n2. Ganti Domain: kuramanime.net/org/com -> 'v1.jinwoostream.lol'\n3. Title: 'Bahasa Indonesia - JinwooStream'\n4. Preservasi 100% Font, Karaoke, Gaya, dan Typesetting Asli\n5. Sisipkan 2 Baris Dialog Branding JinwooStream di Atas\n6. Sisipkan Baris Kredit Penutup Dinamis di Bawah]
    L --> N
    M --> N
    
    N --> O[Buka Dialog Windows Explorer 'Save As'\nPilih Folder & Nama File MKV Baru]
    O --> P[Proses Multiplexing mkvmerge dengan Real-Time Progress 0% - 100%:\n- Video: 'JinwooStream' Default: Ya\n- Audio: Prioritas id > ja > en\n- Subtitle Asli: Default Tidak\n- Subtitle Baru: Language 'id', Name 'Bahasa Indonesia', Default Ya\n- Impor Seluruh Font Attachments dari Sumber MKV]
    P --> Q[Pembersihan File Temp .ass / .srt Otomatis]
    Q --> R[Video MKV Baru Siap Ditonton & Dibagikan!]
```

### Fitur & Keunggulan Khusus JinwooCombine:
1. **Dua Tahap Input Fleksibel**:
   - **Input 1 (Target Video)**: Video berkualitas tinggi yang ingin dijadikan output (mendukung Drag & Drop, path manual, atau ketik `b` untuk dialog Windows Explorer).
   - **Input 2 (Sumber Subtitle)**: Video sumber atau file `.ass` / `.srt`.
2. **Deteksi Cerdas Subtitle Kuramanime**:
   - Jika video sumber berasal dari Kuramanime yang biasanya memiliki kode bahasa `und` (undetermined) dan track name `Kuramanime`, sistem **secara cerdas langsung mengenalinya** sebagai subtitle Indonesia dan otomatis menetapkan kode bahasa `id` serta nama track `"Bahasa Indonesia"`.
3. **Pembersihan Watermark & Domain Otomatis (Sanitasi Bersih)**:
   - Seluruh teks `Kuramanime` otomatis diganti menjadi `JinwooStream`.
   - Domain fansub (`kuramanime.net`, `kuramanime.org`, `kuramanime.com`, dll.) otomatis diganti menjadi domain resmi `v1.jinwoostream.lol`.
4. **Preservasi 100% Font Attachments & Typesetting**:
   - Jika sumber subtitle adalah file MKV (seperti Kuramanime yang menyertakan puluhan file font custom di dalamnya), `JinwooCombine` secara otomatis menyalin seluruh font attachments tersebut ke dalam MKV target baru menggunakan parameter `--no-video --no-audio --no-subtitles`. Subtitle tidak akan pernah kehilangan font aslinya!
   - Semua efek karaoke (`\k`), pemosisian (`\pos`), rotasi, dan warna typesetting asli dipertahankan 100% tanpa ada yang dirusak.
5. **Standar Identitas JinwooStream Lengkap**:
   - Mengubah Title menjadi `"Bahasa Indonesia - JinwooStream"`.
   - Menambahkan 2 baris dialog branding pengantar di awal episode dengan ukuran font responsif sesuai `PlayResY`.
   - Menambahkan baris kredit penutup dinamis di akhir episode.
6. **Otomatis Bersih & Hemat Disk**:
   - File subtitle sementara `.ass` segera dihapus setelah penggabungan MKV selesai 100%. Tidak ada sampah file yang tersisa di komputer.
7. **Urutan Trek Ramah HandBrake (`--track-order`)**:
   - Baik `JinwooExtractSub.exe` maupun `JinwooCombine.exe` secara otomatis memindahkan trek audio utama (`[id]` atau `[ja]`) ke posisi **tepat di bawah trek video** (Audio #1), sehingga saat di-encode di HandBrake audio Jepang langsung menjadi trek utama secara fisik maupun flag default.
8. **Salin Subtitle Tambahan pada Sumber Non-Kuramanime**:
   - Apabila video sumber subtitle berasal dari non-Kuramanime (misalnya rilis *multi-subtitle* seperti Bilibili/Netflix/Crunchyroll), seluruh trek subtitle selain Bahasa Indonesia (seperti `English`, `Malay`, `Arabic`, dll.) ikut disalin beserta nama aslinya (dengan flag `Default: Tidak`), dan bila belum bernama/generik otomatis dinamai sesuai kode bahasanya (aturan standar `JinwooExtractSub.exe`).
9. **Deteksi English Cerdas (Opsi 1 Anti Salah Pilih `S&S` / *Dubtitle*)**:
   - Filter kata kunci menolak singkatan non-dialog seperti `S&S`, `S/S`, `Signs & Songs`, `Typesetting`, `Karaoke`, dll.
   - Auto-select hanya aktif bila ada tepat 1 trek English murni (`!forced_track`). Bila terdapat $\ge 2$ kandidat English atau hanya ada trek `Dialog` berflag `[Forced]`, sistem menampilkan menu konfirmasi interaktif lengkap dengan jumlah baris & tanda `[★ Rekomendasi]`.




