# Universal JSON Studio: spike Android (Fase 0)

Menguji tiga hal di HP: jembatan Kotlin ke Rust, baca file lewat SAF, tulis file lewat SAF.
UI-nya sengaja polos. Package: com.habibiedoit.jsonstudio

## Build APK lewat GitHub Actions
1. Ekstrak, jadikan isi folder ini root sebuah repo GitHub, lalu push.
2. Buka tab Actions, workflow "Android APK (spike)".
3. Unduh artifact universal-json-studio-apk dan pasang di HP arm64.

APK ditandatangani dengan debug key, hanya untuk uji.

## Cara uji
Pakai salinan file, bukan satu-satunya data Anda.
1. "Buka file": pilih .json atau .jsonl.
2. "Simpan salinan": pilih lokasi.
3. Catat ms dan peakMb (puncak memori seluruh aplikasi sejak dibuka).

Ulangi untuk 1 MB, 100 MB, 500 MB; penyimpanan internal, kartu SD, dan Drive.
Buat file uji: `cargo run --release --manifest-path core/Cargo.toml -- gen d100.json 100`

## Status
Sudah diperiksa: test Rust, typecheck, expo prebuild, autolinking modul.
Belum: kompilasi Kotlin, build Android, dan jalan di perangkat.
