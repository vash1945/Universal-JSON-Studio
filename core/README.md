# ujs-core (spike Fase 0)

Core Rust tanpa dependency: validasi streaming .json dan .jsonl, dan simpan berbasis patch.

## Jalankan (Rust stabil terbaru)

    cargo test
    cargo build --release
    ./target/release/ujs-core gen data.json 100
    ./target/release/ujs-core scan data.json
    ./target/release/ujs-core patch data.json hasil.json 16 17 999
    python3 tests/differential.py

## Perbedaan format

| | .json | .jsonl |
|---|---|---|
| Isi | satu nilai JSON | satu nilai per baris |
| Error | file tidak valid | terisolasi per baris (100 pertama dicatat) |
| Baris kosong | whitespace biasa | error |
| BOM | diterima | ditolak |
| Nilai hasil edit | boleh multi-baris | tanpa newline |

## Hasil ukur

Linux container, 1 core, file sintetis seragam, kemungkinan sudah ada di page cache.
Ini BUKAN angka Android.

| Ukuran | Format | Scan | Patch + validasi ulang + simpan |
|---|---|---|---|
| 100 MB | json | 0,16 s | 0,27 s |
| 100 MB | jsonl | 0,25 s | 0,32 s |
| 500 MB | json | 0,80 s | 1,34 s |
| 500 MB | jsonl | 1,30 s | 1,71 s |
| 1 GB | json | 1,81 s | 3,01 s |
| 1 GB | jsonl | 2,36 s | 3,28 s |

Puncak RSS terbaca sekitar 2 MB pada semua ukuran.

## Belum dikerjakan / belum diuji

- Jembatan React Native dan modul SAF (butuh Android SDK dan perangkat).
- WASM: library terkompilasi, tetapi belum ada export/binding dan belum dijalankan.
- Indeks hanya mencatat container >= 64 KiB; belum ada `get_children` atau checkpoint anak.
- Deteksi file sumber berubah, backup, jurnal pemulihan.
- File dengan nesting sangat dalam atau string raksasa.
