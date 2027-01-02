# Universal JSON Studio: Fase 2, irisan Auto-save

Build: push ke main. Tombol "Uji": 21 pemeriksaan core (tidak berubah) harus LOLOS.

## Uji di HP
| # | Uji | Lolos bila |
|---|---|---|
| 1 | Baru membuka file | "Auto: Mati" |
| 2 | Tekan "Auto: Mati" | Peringatan muncul; Batal tetap mati |
| 3 | Aktif, edit satu nilai | Tersimpan +-3 detik kemudian; cabang Pohon tetap terbuka |
| 4 | Edit beruntun cepat | Disimpan setelah berhenti, bukan tiap ketikan |
| 5 | Edit massal saat aktif | Preview dan konfirmasi tetap muncul sebelum ditulis |
| 6 | Dialog edit terbuka lama | Tidak menyimpan sampai dialog ditutup |
| 7 | File > 10 MB | Ditolak dengan penjelasan |
| 8 | Buka file lain | Kembali "Auto: Mati" |
| 9 | File diubah aplikasi lain, lalu edit | Auto-save mati, draft tetap ada |
| 10 | Riwayat | Tiap auto-save tercatat dan bisa dipulihkan |

Uji Semua Backup (pemulihan dan hapus backup yatim) dari irisan sebelumnya tetap
wajib lolos.

## Batasan
- Batas 10 MB; Auto-save tidak berlaku untuk draft Raw.
- Backup bertambah di setiap auto-save dan tidak dihapus otomatis.
- Undo dikosongkan setelah setiap simpan.

## Pretty Print dan Minify (tab Raw); "Uji" kini 22 baris
| # | Uji | Lolos bila |
|---|---|---|
| 11 | Pretty lalu Minify | Konfirmasi muncul; nilai, urutan key, dan angka besar tetap |
| 12 | Tekan Minify dua kali | Kedua kalinya tidak menulis apa pun |
| 13 | Pulihkan lewat Riwayat | Format asli kembali persis |
| 14 | .jsonl | Hanya ada Minify; jumlah record tetap |
| 15 | File > 10 MB | Alasan Auto-save tidak tersedia terlihat tanpa menekan apa pun |

## Recovery Mode; "Uji" kini 23 baris
Tombol "Pemulihan" muncul hanya bila file punya error.

| # | Uji | Lolos bila |
|---|---|---|
| 16 | [1,2,] | Dipulihkan menjadi [1,2], "tidak ada nilai dibuang" |
| 17 | File .json terpotong di tengah | Peringatan "TIDAK dapat dipastikan lengkap" dan rincian tampil |
| 18 | Isi acak | Gagal dengan pesan, tidak ada tombol simpan |
| 19 | .jsonl dengan satu baris rusak | Baris lain utuh, nomor baris yang dibuang tampil |
| 20 | Simpan sebagai | File baru; file asli tidak berubah sedikit pun |
| 21 | Batal di dialog simpan | Tidak ada yang ditulis |

Perbaikan hanya: membuang koma berlebih, memotong di nilai utuh terakhir lalu
menutup kurung, dan (.jsonl) membuang baris rusak. Error lain bisa diperbaiki
manual di tab Raw.
