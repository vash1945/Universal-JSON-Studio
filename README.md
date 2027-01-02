# Universal JSON Studio: Fase 1, irisan penutup

Build: push ke main. APK ada di artifact; Telegram bersifat tambahan.

## Telegram gagal (400)?
Buka run di Actions: anotasi "Telegram gagal" berisi alasan dari Telegram.
- "chat not found": kirim /start ke bot (atau masukkan bot ke grup), lalu isi
  TELEGRAM_CHAT_ID dengan angka id. Grup diawali tanda minus (mis. -100...).
- Cek id: https://api.telegram.org/bot<TOKEN>/getUpdates setelah mengirim pesan ke bot.

## Uji di HP
Tombol "Uji": 18 pemeriksaan core harus LOLOS. Lalu:

| Kriteria | Cara |
|---|---|
| Editor Object/Array | Ikon pensil di Pohon: ubah, hapus, tambah anggota; Simpan; periksa Raw |
| Byte asli | Anggota yang tidak disentuh tetap sama persis (spasi, angka besar) |
| Batas | Object > 16 KB ditolak dengan pesan; .jsonl menolak baris baru |
| Backup manual | Backup > Buat backup; muncul di daftar dengan waktu dan ukuran |
| Pilih versi | Pulihkan versi lama; isi sebelumnya muncul sebagai backup baru |
| Tema | Biru, di mode terang dan gelap |

## Batasan
- Selama ada draft Object/Array: Cari, Koleksi, dan Tabel dinonaktifkan sampai disimpan.
- Backup memuat isi file di penyimpanan, bukan draft; belum ada hapus backup.
- Backup hilang bila aplikasi dihapus.
