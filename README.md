# Universal JSON Studio: Fase 1, irisan 5 (Raw JSON)

Build: push ke GitHub, workflow "Android APK (spike)", unduh APK (arm64).

## Uji di HP
Tombol "Uji": 16 pemeriksaan core harus LOLOS. Lalu di tab Raw:

| Kriteria | Cara |
|---|---|
| File besar / satu baris | Buka file minified besar, gulir, tekan > dan < |
| Highlight dan nomor baris | Periksa di batas potongan, termasuk string panjang |
| Cari teks | Cari teks yang ada jauh di file; "Lagi"; "Batal" |
| Ke baris | Nomor baris besar, dan nomor di luar file |
| File kecil (<= 100 KB) | "Edit" membuka seluruh file sebagai teks |
| File besar | "Edit" hanya potongan yang tampil |
| Undo/Redo | Dua edit di potongan berbeda, Undo, Redo |
| Validasi | Hapus satu kurung, Simpan: ditolak, "Ke lokasi error" |
| Byte asli + backup | Simpan edit valid; bandingkan dengan salinan awal; Pulihkan |
| .json rusak | Dibuka langsung di Raw, bisa diperbaiki lalu disimpan |

## Perilaku dan batasan
- Potongan +-4 KB, dipotong setelah newline atau koma.
- Cari teks: substring pada teks mentah, huruf besar ASCII tak dibedakan.
- .jsonl: simpan ditolak bila edit menghasilkan atau menyentuh record rusak;
  record rusak lama yang tidak disentuh dibiarkan.
- Draft Raw dan draft Pohon/Tabel/Koleksi tidak bisa aktif bersamaan.
- Draft dan riwayat Undo hanya di memori; hilang setelah simpan atau aplikasi ditutup.
