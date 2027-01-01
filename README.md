# Universal JSON Studio: Fase 1, irisan 2 (Search)

Build: push ke GitHub, workflow "Android APK (spike)", unduh APK (arm64).

## Uji di HP
Tombol "Uji" menjalankan 10 pemeriksaan core; semua harus LOLOS. Lalu manual:

| Kriteria | Cara |
|---|---|
| Bertahap, bisa dibatalkan | File besar, cari teks yang tidak ada: progres MB naik; Batal menghentikan |
| Semua level, .json dan .jsonl | Cari teks yang ada di nested terdalam |
| Lokasi sumber | Tiap hasil menampilkan path |
| Ketuk hasil | Tree View terbuka di node itu (disorot), termasuk elemen jauh di array |
| Memori | Filter tipe saja, tekan "Berikutnya" berulang: angka puncak tidak terus naik |
| Akurasi | Jumlah hasil cocok dengan yang Anda ketahui ada di file uji |
| Filter tipe | Coba keenam tipe |
| Konsistensi | Edit nilai hasil, kembali ke Cari: diulang otomatis; ulangi setelah Simpan |

## Perilaku
- Teks: substring, tanpa membedakan huruf besar; angka dicocokkan sesuai teks aslinya (1e3 bukan 1000).
- Object/array hanya cocok lewat key atau tipe.
- Hasil per halaman 100; halaman sebelumnya: tekan Cari lagi.
- Draft ikut dicari. Setelah isi berubah, hasil diulang dari halaman pertama.
- Record JSONL rusak dilewati dan jumlahnya ditampilkan.
