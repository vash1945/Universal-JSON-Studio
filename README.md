# Universal JSON Studio: Fase 2, irisan 2 (Riwayat + Diff Viewer)

Build: push ke main. Tombol "Uji": 19 pemeriksaan core harus LOLOS.

## Uji di HP (tombol "Riwayat")
| Kriteria | Cara |
|---|---|
| Tercatat | Simpan dari Pohon, edit massal, editor ✎, dan Raw: masing-masing muncul sebagai satu versi |
| Permanen | Tutup paksa aplikasi, buka file lagi: riwayat masih ada |
| Sebelum/sesudah | "Lihat": nilai lama (−) dan baru (+) beserta lokasinya |
| Pulihkan | "Pulihkan versi sebelumnya" mengembalikan isi sebelum penyimpanan itu |
| JSONL | Ulangi pada .jsonl: lokasi tampil sebagai "baris N: $..." |
| File besar | Simpan pada file > 50 MB: lokasi tampil sebagai nomor baris |

## Batasan
- Rincian maksimal 200 perubahan per versi; nilai dipotong pada 300 byte.
- Perubahan dari Raw ditampilkan sebagai potongan teks yang berbeda, bukan nilai utuh.
- Diff per penyimpanan; membandingkan dua versi sembarang belum ada.
- Tiap versi menyimpan salinan penuh file dan belum bisa dihapus.
- Riwayat hilang bila aplikasi dihapus. Penyimpanan sebelum versi ini tidak punya catatan.
