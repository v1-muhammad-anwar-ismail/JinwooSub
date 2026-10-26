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
Ubah atau set nilai `Title`:
```ini
[Script Info]
Title: Bahasa Indonesia - JinwooStream
ScriptType: v4.00+
...
```

#### B. Bagian `[V4+ Styles]`
Pertahankan seluruh style bawaan video (seperti `Default`, `italics`, `top`, `flashback`, `sign_generic`, dll.), lalu pada baris **paling bawah** seksi styles tambahkan:
```ini
Style: Credits,Arial,18,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,-1,0,0,0,100,100,0,0,1,2,1,8,30,30,18,0
```

#### C. Injeksi Dialogue Credits Dinamis (Mencegah Crash Pemutar Video)
Sistem melakukan scanning mundur dari seksi `[Events]` untuk mencari baris dialog terakhir yang menggunakan style `Default`:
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

### 3. Interaksi dengan SubtitleCat (`subtitlecat.com`)
Berdasarkan hasil analisis terhadap sumber halaman dan script `translate.js`:
* SubtitleCat menerima file `.srt` via upload.
* Di sisi klien/web, proses translasi membagi baris dialog menjadi *batch* (~500 karakter), memproses alih bahasa ke bahasa target `Indonesian` (`id`), dan menampilkan progress bar hingga `100.0% done`.
* Setelah selesai, halaman menyediakan tautan download file `.srt` hasil terjemahan.
* Sistem CLI kita akan mengotomatisasi pengiriman file, pemilihan bahasa target Indonesia, pemantauan progress status, hingga pengunduhan file hasil ke direktori kerja sementara.

---

## 4. Alat dan Bahan yang Dibutuhkan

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

## 5. Kesimpulan & Langkah Selanjutnya

Pemahaman terhadap alur sistem, penanganan subtitle `.ass`, injeksi kredit ber-timer dinamis, dan mekanisme translasi SubtitleCat telah **sepenuhnya dipahami dan siap diimplementasikan**.

Di sistem Anda saat ini, **Rust (`rustc 1.98.1`), Go (`go 1.26.4`), dan Python (`python 3.13.13`) sudah tersedia semuanya**.

Rekomendasi terbaik:
1. **Rust (Pilihan Juara)**: Menghasilkan `.exe` paling kecil, paling cepat, zero-dependency, tampilan CLI interaktif termodern (`inquire` + `indicatif`), dan zero false-positive.
2. **Golang (Pilihan Alternatif Terbaik)**: Waktu kompilasi cepat, binary mandiri, dan sangat mudah dirawat.
3. **Python (Paling Cepat Dibuat)**: Cocok untuk script cepat, namun menghasilkan `.exe` yang membengkak karena membundel seluruh interpreter Python.

