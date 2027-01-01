# Universal JSON Studio: Fase 1, irisan 3 (Value Collection)

Build: push ke GitHub, workflow "Android APK (spike)", unduh APK (arm64).

## Uji di HP
Tombol "Uji" menjalankan 13 pemeriksaan core; semua harus LOLOS. Lalu manual di tab Koleksi:

| Kriteria | Cara |
|---|---|
| Satu dan banyak key | Muat daftar key, pilih 1 lalu 2-3 key |
| Pengelompokan | "Per key": semua nilai key ke-1, lalu ke-2 (urutan sesuai nomor chip) |
| Urutan | A → Z dan Z → A, termasuk "Berikutnya" |
| Lokasi sumber | Tiap nilai menampilkan path; ketuk path membuka Tree View |
| Edit hanya di sumber | Ketuk nilai, ubah, Simpan; nilai kembar di lokasi lain tetap |
| Tab tidak saling ganggu | Cari, pindah ke Koleksi, kembali, tekan "Berikutnya" |

## Perilaku
- Nama key harus persis (huruf besar dibedakan).
- Urutan nilai: null, boolean, angka, string, object/array.
- String diurutkan berdasarkan 200 byte pertama.
- A → Z / Z → A memindai file sekali untuk SETIAP halaman, agar memori tetap kecil.
- Nilai draft tampil berwarna; posisi urutnya baru berubah setelah dikumpulkan ulang.
