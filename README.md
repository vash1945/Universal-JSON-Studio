# Universal JSON Studio: Fase 1, irisan 6 (editor per tipe, tema, peringatan keluar)

Build: push ke branch main. android.yml mengirim APK ke Telegram.

## Uji di HP
Tombol "Uji": 16 pemeriksaan core harus tetap LOLOS. Lalu:

| Kriteria | Cara |
|---|---|
| Editor String | Ketik baris baru dan tanda kutip tanpa escape, Simpan, cek di Raw |
| Editor Number | 9007199254740993 tersimpan utuh; "01" dan "1." ditolak |
| Editor Boolean / Null | Toggle; ganti tipe dari angka ke null dan sebaliknya |
| String tak diubah | Buka nilai ber-escape, Terapkan tanpa mengubah: "Simpan (0)" |
| Tema | Tombol tema: Sistem, Terang, Gelap; tetap tersimpan setelah aplikasi dibuka ulang |
| Tema gelap | Periksa Pohon, Cari, Koleksi, Tabel, Raw, dan dialog: semua terbaca |
| Keluar | Dengan draft, tekan Kembali: muncul konfirmasi |

## Batasan
- Editor per tipe hanya untuk nilai skalar. Object/Array diedit lewat Raw.
- Draft hanya bertahan selama sesi aplikasi.
- Peringatan keluar tidak mencakup aplikasi yang ditutup paksa dari daftar aplikasi.
