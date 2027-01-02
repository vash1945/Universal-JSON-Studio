# Universal JSON Studio: Fase 2, irisan 1-2

Build: push ke main. Tombol "Uji": 20 pemeriksaan core harus LOLOS.
Irisan belum selesai sebelum semua baris di bawah lolos di HP.

## Edit massal + Undo/Redo
| # | Uji | Lolos bila |
|---|---|---|
| 1 | Tombol di Cari dan Koleksi, layar preview | Terbaca dan muat, terang dan gelap, dengan keyboard terbuka |
| 2 | Isi dengan nilai, Ganti teks | Preview benar; Batal tidak mengubah apa pun |
| 3 | Lebih dari 5000 sasaran | Ditolak seluruhnya, tombol Terapkan mati |
| 4 | Terapkan, Undo, Redo | Satu langkah; file berubah hanya setelah Simpan |

## Riwayat, Diff, dan backup
| # | Uji | Lolos bila |
|---|---|---|
| 5 | Simpan dari Pohon, massal, editor pensil, Raw | Tiap penyimpanan jadi satu versi |
| 6 | Lihat | Nilai lama dan baru beserta lokasi tampil |
| 7 | Pulihkan versi lama (bukan yang terbaru) | Isi file sama persis dengan versi itu |
| 8 | Ruang | Ukuran per backup, total file ini, semua file, ruang kosong masuk akal |
| 9 | Hapus satu backup | Ada konfirmasi; hanya itu yang hilang |
| 10 | Hapus backup terakhir | Konfirmasi khusus; Batal mempertahankan |
| 11 | Paksa tutup saat menyimpan file besar | Tombol Pulihkan muncul; versi terkait berlabel "Dipakai" |

## Batasan
- Backup tidak pernah dihapus otomatis.
- Backup file lain hanya bisa dihapus dengan membuka file tersebut.
- Rincian riwayat maksimal 200 perubahan per versi.
