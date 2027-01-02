# Universal JSON Studio: Fase 2, irisan 1 (Edit Massal + Undo/Redo)

Build: push ke main. Tombol "Uji" (18 pemeriksaan core, tidak berubah) harus tetap LOLOS.

## Uji di HP
| Kriteria | Cara |
|---|---|
| Sasaran | Koleksi: pilih key; atau Cari: isi teks/tipe; tekan "Edit massal" |
| Preview | Jumlah dan daftar "lama → baru" tampil; Batal tidak mengubah apa pun |
| Isi dengan nilai | Satu nilai (String/Number/Boolean/Null) ke semua sasaran |
| Ganti teks | Hanya nilai string yang memuat teks itu yang berubah |
| Konfirmasi | Terapkan hanya masuk draft; file berubah setelah Simpan |
| Undo/Redo | Satu edit massal = satu langkah; campur dengan edit satuan |
| Byte asli | Setelah Simpan, bagian lain tetap sama (cek di Raw) |
| Backup | Versi sebelum edit massal bisa dipulihkan |

## Batasan
- Maksimal 5000 sasaran per operasi (draft disimpan di memori).
- Hanya nilai skalar; object/array dilewati.
- "Ganti teks" melewati string lebih dari 200 byte dan melaporkan jumlahnya.
- Undo/Redo maksimal 50 langkah, dikosongkan setelah Simpan (riwayat permanen: irisan berikut).
- Tab Raw tetap punya Undo/Redo sendiri.
