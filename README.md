# Universal JSON Studio: Fase 1, irisan 1 (Tree View + edit aman)

Build: push ke GitHub, workflow "Android APK (spike)", unduh APK (arm64).
Cabut APK lama dulu bila instalasi ditolak karena tanda tangan berbeda.

## Uji di HP (pakai salinan file)
| # | Kriteria | Cara |
|---|---|---|
| semua | Logika core | Tombol "Uji 7": 7 baris harus LOLOS |
| 1 | Pagination | Buka array > 100 elemen, "Muat 100 lagi": urutan tak loncat/ganda, termasuk di nested |
| 2 | Lazy | Buka file besar: "Baris dimuat" hanya bertambah per halaman, turun saat collapse |
| 3, 4, 6 | Edit | Ubah satu nilai, Simpan; bandingkan dengan salinan awal: `cmp -l awal.json hasil.json` (nilai sama panjang) |
| 5 | Backup | Tekan Pulihkan, lalu `cmp awal.json hasil.json` harus tanpa keluaran |
| 7 | JSONL | Ubah satu record, periksa record lain |
| Tambahan | Terputus | Paksa tutup saat menyimpan file besar, buka lagi: ikuti pesan Pulihkan |

## Batasan irisan ini
- Edit hanya nilai skalar <= 200 byte; key, object, array belum bisa.
- .json rusak tidak punya Tree View (Recovery Mode: Fase 2).
- Backup tersimpan di penyimpanan privat aplikasi, terus bertambah, dan
  hilang bila aplikasi dihapus atau datanya dibersihkan.
- Draft hanya di memori.
