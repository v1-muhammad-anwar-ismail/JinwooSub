# JinwooSub Suite - Anime Subtitle & MKV Multiplexing CLI (Windows & Linux)

Kumpulan aplikasi CLI native berbasis **Rust** yang ringan, cepat, dan aman untuk menangani alur kerja subtitle **JinwooStream** secara otomatis di **Windows** maupun **Linux**, terintegrasi penuh dengan `mkvtoolnix` (`mkvmerge`, `mkvextract`) dan opsional CLI OCR lokal (`pgs2srt`).

---

## Daftar Aplikasi Utama

1. **`JinwooExtractSub`** *(Workflow Semi-Auto Claude AI + Offline OCR `.sup` + Hybrid `subtitleone.cc`)*
   - Menerima input **`.mkv` (teks maupun PGS `.sup`), `.srt`, `.ass`, `.sup`, atau folder batch**.
   - **Smart Filter (Opsi 1)**: memprioritaskan trek dialog Inggris murni, menolak `Signs & Songs`, `SDH`, `Dubtitle`, serta merekomendasikan kandidat terbaik.
   - **Integrasi CLI OCR Lokal & Perbaikan PGS Otomatis**: mendeteksi `pgs2srt` / `pgs2srt-cli` / `PgsToSrt`, otomatis menormalisasi segmen ODS Blu-ray PGS terfragmentasi yang memicu bug parser `UnexpectedEof`, plus opsi **Batch Ekstrak `.sup`** & **Handoff `subtitleone.cc`**.
   - **Manajemen Glosarium Anime** (`.txt`, `.md`, `.csv`, `.pdf` dengan ekstraksi Python/pdftotext) & ekspor `_siap_translate_claude.md`.
   - **Rekonstruksi ASS + Auto-Muxing MKV** (styling Gandhi Sans, maksimal 2 baris dialog, branding skala resolusi, ending credits dinamis, dan opsi membuang `[Full] PGS` lama sambil menjaga `Signs/Songs`).

2. **`JinwooCombine`** *(Penggabung Multi-Bahasa MKV / ASS / SRT -> MKV)*
   - Mendukung **2 input dinamis**: Video MKV Target + Sumber Subtitle (`.mkv`, `.ass`, atau `.srt`).
   - **Deteksi Bahasa Subtitle Otomatis + Konfirmasi 1-Klik**: mengenali Indonesia, English, Japanese, Malay, Korean, Mandarin, dll., serta memilih mode branding **Indonesia**, **Global (International)**, atau **Style Only (Forced)**.
   - Aturan `Default = Yes` otomatis untuk subtitle non-Indonesian bila target belum punya trek Bahasa Indonesia.

3. **`JinwooLabel`** *(Pelabelan & Branding Otomatis Video Multi-Sub)*
   - Memberi nama video menjadi `JinwooStream`, menormalisasi seluruh **Track Name Audio & Subtitle murni dari ID bahasa** (membersihkan tag grup fansub seperti `[Judas]`, `Himejoshi · NF`, `SweetSub`, `Kaleido-subs`), dan memasang ASS styling + branding pada seluruh trek subtitle teks.

4. **`JinwooSub`** *(Mode Otomatis via OpenRouter AI / SubtitleCat / GTX)*
   - Membaca `.env` (`AI_API_KEY`, `AI_BASE_URL`, `AI_MODEL` — lihat `.env.example`) atau fallback mesin SubtitleCat/GTX untuk terjemahan otomatis langsung ke `.ass`.

---

## Instalasi Dependensi di Linux & Windows

### Linux (Arch / CachyOS / EndeavourOS / Ubuntu / Pop!_OS / Fedora)
```bash
# Arch / CachyOS / EndeavourOS
sudo pacman -S mkvtoolnix-cli ffmpeg zenity

# Ubuntu / Pop!_OS / Debian
sudo apt update && sudo apt install -y mkvtoolnix ffmpeg zenity

# Fedora
sudo dnf install -y mkvtoolnix ffmpeg zenity
```
Ekstrak `JinwooSub-Suite-linux-x86_64.tar.gz` dari halaman **Releases** (berisi keempat binary Linux sekaligus: `JinwooExtractSub`, `JinwooCombine`, `JinwooLabel`, `JinwooSub`), atau unduh binary satuan `*-linux-x86_64` langsung, lalu pastikan file dapat dieksekusi:
```bash
chmod +x JinwooExtractSub JinwooCombine JinwooLabel JinwooSub
./JinwooExtractSub
```

### Windows 10 / 11
Pastikan `mkvmerge.exe` dan `mkvextract.exe` berada di folder yang sama dengan aplikasi (atau di `PATH` / `C:\Program Files\MKVToolNix`), dan opsional taruh `pgs2srt.exe` di subfolder `pgs2srt/`.

---

## Kompilasi dari Source

### Windows
```powershell
cargo build --release -j 1 --bin JinwooExtractSub --bin JinwooCombine --bin JinwooLabel --bin JinwooSub
```

### Linux
```bash
cargo build --release --bin JinwooExtractSub --bin JinwooCombine --bin JinwooLabel --bin JinwooSub
```

### Pengujian Unit & E2E
```bash
cargo test --locked
```

---

## Merilis Binary `.exe` & Linux Otomatis ke GitHub Releases

Repository ini dilengkapi workflow [`.github/workflows/release.yml`](.github/workflows/release.yml):
1. Buat dan push tag versi (misal `v1.0.0`):
   ```bash
   git tag v1.0.0
   git push origin v1.0.0
   ```
2. GitHub Actions otomatis meng-compile binary **Windows (`.exe` & `.zip`)** dan **Linux (`tar.gz`)** beserta `SHA256SUMS.txt` langsung ke tab **Releases**.
3. Atau jalankan secara manual dari tab **Actions -> Release Windows & Linux -> Run workflow**.
