# Universal JSON Studio: Fase 1, irisan 4 (Table View)

Build: push ke GitHub, workflow "Android APK (spike)", unduh APK (arm64).

## Uji di HP
Tombol "Uji" (13 pemeriksaan core, tidak berubah) harus tetap LOLOS. Lalu di Table View:

| Kriteria | Cara |
|---|---|
| Buka | Tekan lama array of object di Pohon; .jsonl: tab Tabel langsung berisi record |
| Data tak seragam | [{"a":1},{"b":2},3,[4,5],{"a":6,"a":7}]: semua nilai tampil (kolom a, b, (nilai), [0], [1], a (2)) |
| Kolom | Sembunyikan/tampilkan kolom, ubah lebar |
| Halaman | Tombol > dan < pada array > 50 elemen |
| Edit | Ketuk sel, Simpan: tabel tetap di halaman yang sama, hanya sel itu berubah |
| Edit di luar tabel | Panjangkan nilai sebelum array, Simpan: tabel tetap menunjuk array yang sama |
| Lokasi | Ketuk nomor baris atau sel { } / [ ]: Pohon terbuka di sana |

## Perilaku
- Kolom dihitung dari 50 baris di halaman itu, bisa berbeda antarhalaman.
- Lebih dari 600 anggota per baris: ditandai "…", lihat sisanya di Pohon.
- Key/nilai rusak pada .jsonl tampil sebagai "record rusak".
