//! Simpan aman: temp, verifikasi byte, backup terverifikasi, jurnal, tulis.

use crate::{apply_patches, reformat, same_tokens, scan, Format, Patch};
use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

fn fail(msg: &str) -> io::Error {
    io::Error::new(io::ErrorKind::Other, msg.to_string())
}

/// FNV-1a; dipakai untuk mendeteksi file berubah sejak dibuka.
pub struct HashReader<R> {
    pub inner: R,
    pub hash: u64,
}

impl<R: Read> HashReader<R> {
    pub fn new(inner: R) -> Self {
        HashReader { inner, hash: 0xcbf29ce484222325 }
    }
}

impl<R: Read> Read for HashReader<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.inner.read(buf)?;
        for &b in &buf[..n] {
            self.hash = (self.hash ^ b as u64).wrapping_mul(0x100000001b3);
        }
        Ok(n)
    }
}

pub fn hash(src: impl Read) -> io::Result<u64> {
    let mut h = HashReader::new(src);
    io::copy(&mut h, &mut io::sink())?;
    Ok(h.hash)
}

/// Bandingkan `n` byte (u64::MAX = sampai habis, keduanya harus habis bersamaan).
fn same(a: &mut impl Read, b: &mut impl Read, n: u64) -> io::Result<()> {
    let (mut x, mut y) = (vec![0; 65536], vec![0; 65536]);
    let mut left = n;
    while left > 0 {
        let want = left.min(65536) as usize;
        let got = a.read(&mut x[..want])?;
        if got == 0 {
            if n == u64::MAX && b.read(&mut y[..1])? == 0 {
                return Ok(());
            }
            return Err(fail("verifikasi byte gagal: panjang berbeda"));
        }
        b.read_exact(&mut y[..got])?;
        if x[..got] != y[..got] {
            return Err(fail("verifikasi byte gagal: isi berbeda"));
        }
        left -= got as u64;
    }
    Ok(())
}

/// Pastikan `out` = `src` + patch, byte demi byte. Mengembalikan jumlah byte
/// tak diedit yang terbukti identik.
pub fn verify_patched<A: Read + Seek, B: Read>(src: &mut A, out: &mut B, patches: &[Patch]) -> io::Result<u64> {
    let len = src.seek(SeekFrom::End(0))?;
    src.seek(SeekFrom::Start(0))?;
    let mut sorted: Vec<&Patch> = patches.iter().collect();
    sorted.sort_by_key(|p| p.start);
    let (mut pos, mut unchanged) = (0, 0);
    for p in sorted {
        same(src, out, p.start - pos)?;
        unchanged += p.start - pos;
        same(&mut p.bytes.as_slice(), out, p.bytes.len() as u64)?;
        pos = src.seek(SeekFrom::Start(p.end))?;
    }
    same(src, out, u64::MAX)?;
    Ok(unchanged + len - pos)
}

fn rewound(f: &mut File) -> io::Result<&mut File> {
    f.seek(SeekFrom::Start(0))?;
    Ok(f)
}

fn overwrite(target: &mut File, from: &Path) -> io::Result<()> {
    let mut src = File::open(from)?;
    rewound(target)?.set_len(0)?;
    io::copy(&mut src, target)?;
    target.sync_all()?;
    same(rewound(target)?, &mut File::open(from)?, u64::MAX)
}

const JOURNAL: &str = "journal";

/// True bila penyimpanan sebelumnya terputus.
pub fn pending(dir: &Path) -> bool {
    dir.join(JOURNAL).exists()
}

fn latest_backup(dir: &Path) -> io::Result<PathBuf> {
    fs::read_dir(dir)?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "bak"))
        .max()
        .ok_or_else(|| fail("belum ada backup"))
}

pub struct Saved {
    pub backup: PathBuf,
    pub unchanged: u64,
}

/// `file` dibuka baca-tulis. `expected` = hash saat file dibuka.
pub fn save(file: &mut File, dir: &Path, format: Format, patches: &[Patch], expected: u64) -> io::Result<Saved> {
    commit(
        file,
        dir,
        expected,
        patches,
        |src, out| apply_patches(src, out, format, patches),
        |src, tmp| {
            let before = scan(rewound(src)?, format, u64::MAX)?;
            let after = scan(File::open(tmp)?, format, u64::MAX)?;
            if after.error_count > before.error_count || after.records != before.records {
                return Err(fail("hasil tidak valid; dibatalkan"));
            }
            Ok(())
        },
    )
}

/// Simpan berbasis patch: draft, validasi, cocokkan byte tak diedit.
pub(crate) fn commit(
    file: &mut File,
    dir: &Path,
    expected: u64,
    patches: &[Patch],
    write: impl FnOnce(&mut File, &mut BufWriter<File>) -> io::Result<()>,
    check: impl FnOnce(&mut File, &Path) -> io::Result<()>,
) -> io::Result<Saved> {
    replace(file, dir, expected, |file, tmp| {
        let mut w = BufWriter::new(File::create(tmp)?);
        write(file, &mut w)?;
        w.flush()?;
        check(file, tmp)?;
        let unchanged = verify_patched(file, &mut BufReader::new(File::open(tmp)?), patches)?;
        Ok((unchanged, crate::history::describe(file, patches)?))
    })
}

/// Pretty Print atau Minify seluruh file; hanya whitespace yang boleh berubah.
/// None = file sudah dalam bentuk itu.
pub fn format_file(file: &mut File, dir: &Path, format: Format, pretty: bool, expected: u64) -> io::Result<Option<Saved>> {
    let lines = format == Format::JsonLines;
    if lines && pretty {
        return Err(fail("Pretty Print tidak berlaku untuk .jsonl (satu record per baris)"));
    }
    let valid = scan(rewound(file)?, format, u64::MAX)?.is_valid();
    if !valid {
        return Err(fail("perbaiki dulu error JSON sebelum memformat"));
    }
    let mut unchanged = false;
    let result = replace(file, dir, expected, |file, tmp| {
        reformat(rewound(file)?, &mut BufWriter::new(File::create(tmp)?), pretty, lines)?;
        if !same_tokens(rewound(file)?, File::open(tmp)?, lines)? || !scan(File::open(tmp)?, format, u64::MAX)?.is_valid() {
            return Err(fail("hasil format berbeda isinya; dibatalkan"));
        }
        if same(rewound(file)?, &mut File::open(tmp)?, u64::MAX).is_ok() {
            unchanged = true;
            return Err(fail("sama"));
        }
        let change = crate::history::Change {
            start: 0,
            line: 1,
            context: Vec::new(),
            before: b"format sebelumnya".to_vec(),
            after: if pretty { b"Pretty Print".to_vec() } else { b"Minify".to_vec() },
        };
        Ok((0, crate::history::Log { total: 1, changes: vec![change] }))
    });
    match result {
        Err(_) if unchanged => Ok(None),
        other => other.map(Some),
    }
}

/// Urutan aman bersama: draft di file sementara, backup, jurnal, tulis, catat.
fn replace(
    file: &mut File,
    dir: &Path,
    expected: u64,
    build: impl FnOnce(&mut File, &Path) -> io::Result<(u64, crate::history::Log)>,
) -> io::Result<Saved> {
    fs::create_dir_all(dir)?;
    if pending(dir) {
        return Err(fail("ada penyimpanan yang terputus; pulihkan dulu"));
    }
    if hash(rewound(file)?)? != expected {
        return Err(fail("file berubah sejak dibuka; buka ulang"));
    }
    let tmp = dir.join("draft.tmp");
    let prepared = build(file, &tmp);
    if prepared.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    let (unchanged, log) = prepared?;

    let backup = copy_to_backup(file, dir)?;

    journal(dir, &backup)?;
    if let Err(e) = overwrite(file, &tmp) {
        // Coba kembalikan isi lama; jurnal tetap ada bila ini pun gagal.
        restore(file, dir)?;
        return Err(e);
    }
    fs::remove_file(dir.join(JOURNAL))?;
    fs::remove_file(&tmp)?;
    // Data sudah tersimpan: gagal mencatat riwayat tidak boleh dilaporkan sebagai gagal simpan.
    let _ = crate::history::write(&backup, &log);
    Ok(Saved { backup, unchanged })
}

fn journal(dir: &Path, backup: &Path) -> io::Result<()> {
    let mut j = File::create(dir.join(JOURNAL))?;
    j.write_all(backup.to_string_lossy().as_bytes())?;
    j.sync_all()
}

fn copy_to_backup(file: &mut File, dir: &Path) -> io::Result<PathBuf> {
    let ms = std::time::UNIX_EPOCH.elapsed().map_or(0, |d| d.as_nanos());
    let backup = dir.join(format!("{ms:024}.bak"));
    // Baru berakhiran .bak setelah terverifikasi, agar salinan setengah jadi tak dipakai.
    let part = backup.with_extension("part");
    let mut b = File::create(&part)?;
    io::copy(rewound(file)?, &mut b)?;
    b.sync_all()?;
    same(rewound(file)?, &mut File::open(&part)?, u64::MAX)?;
    fs::rename(&part, &backup)?;
    Ok(backup)
}

/// Backup manual atas isi file saat ini.
pub fn backup(file: &mut File, dir: &Path) -> io::Result<PathBuf> {
    fs::create_dir_all(dir)?;
    if pending(dir) {
        return Err(fail("ada penyimpanan yang terputus; pulihkan dulu"));
    }
    copy_to_backup(file, dir)
}

/// (nama, ukuran, waktu dalam milidetik), terbaru dulu.
pub fn backups(dir: &Path) -> io::Result<Vec<(String, u64, u64)>> {
    let mut out = Vec::new();
    if dir.exists() {
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().into_owned();
            if let Some(ns) = name.strip_suffix(".bak").and_then(|n| n.parse::<u128>().ok()) {
                out.push((name, entry.metadata()?.len(), (ns / 1_000_000) as u64));
            }
        }
    }
    out.sort_by(|a, b| b.0.cmp(&a.0));
    Ok(out)
}

/// Pulihkan versi pilihan. Isi sekarang dibackup dulu agar tidak hilang.
pub fn restore_named(file: &mut File, dir: &Path, name: &str) -> io::Result<()> {
    if !backups(dir)?.iter().any(|b| b.0 == name) {
        return Err(fail("backup tidak ditemukan"));
    }
    let from = dir.join(name);
    if !pending(dir) {
        copy_to_backup(file, dir)?;
    }
    journal(dir, &from)?;
    overwrite(file, &from)?;
    fs::remove_file(dir.join(JOURNAL))
}

/// Versi yang dibutuhkan untuk memulihkan penyimpanan yang terputus.
pub fn in_use(dir: &Path) -> Option<String> {
    if !pending(dir) {
        return None;
    }
    recovery_source(dir).ok()?.file_name().map(|n| n.to_string_lossy().into_owned())
}

fn recovery_source(dir: &Path) -> io::Result<PathBuf> {
    match fs::read_to_string(dir.join(JOURNAL)) {
        Ok(path) if Path::new(&path).exists() => Ok(PathBuf::from(path)),
        _ => latest_backup(dir),
    }
}

/// Hapus satu backup atas permintaan pengguna. Satu-satunya jalan backup dihapus.
pub fn delete_backup(dir: &Path, name: &str) -> io::Result<()> {
    if !backups(dir)?.iter().any(|b| b.0 == name) {
        return Err(fail("backup tidak ditemukan"));
    }
    if in_use(dir).as_deref() == Some(name) {
        return Err(fail("backup ini sedang dibutuhkan untuk pemulihan"));
    }
    let path = dir.join(name);
    fs::remove_file(&path)?;
    let _ = fs::remove_file(path.with_extension("log"));
    Ok(())
}

/// Total byte semua file di bawah `dir` (backup, catatan, dan sementara).
pub fn usage(dir: &Path) -> u64 {
    fs::read_dir(dir).map_or(0, |entries| {
        entries
            .flatten()
            .map(|e| match e.metadata() {
                Ok(m) if m.is_dir() => usage(&e.path()),
                Ok(m) => m.len(),
                Err(_) => 0,
            })
            .sum()
    })
}

/// Pulihkan dari backup yang dicatat jurnal, atau backup terbaru.
pub fn restore(file: &mut File, dir: &Path) -> io::Result<()> {
    let from = recovery_source(dir)?;
    journal(dir, &from)?;
    overwrite(file, &from)?;
    fs::remove_file(dir.join(JOURNAL))
}
