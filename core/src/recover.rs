//! Recovery Mode: bekerja pada salinan, tidak pernah menulis ke file asli.
//! Hanya dua perbaikan: membuang koma berlebih, dan memotong di nilai utuh
//! terakhir lalu menutup kurung. Tidak ada data yang ditebak.

use crate::{scan, Format, Scanner};
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::Path;

const LISTED: usize = 50;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Recovery {
    pub commas_removed: u64,
    /// Kurung penutup yang ditambahkan (.json).
    pub closers: String,
    /// Byte bukan whitespace di akhir yang dibuang (.json).
    pub discarded: u64,
    /// .jsonl: nomor baris yang dibuang (50 pertama) dan jumlahnya.
    pub dropped_lines: Vec<u64>,
    pub dropped: u64,
}

impl Recovery {
    /// False bila ada data yang dibuang atau struktur harus ditutup paksa.
    pub fn lossless(&self) -> bool {
        self.closers.is_empty() && self.discarded == 0 && self.dropped == 0
    }
}

/// Salin sambil membuang koma tepat sebelum `}` atau `]` di luar string.
fn strip_commas<R: Read, W: Write>(src: R, out: &mut W) -> io::Result<u64> {
    let (mut inside, mut escaped, mut removed) = (false, false, 0);
    // Koma dan whitespace yang ditahan sampai tahu apa sesudahnya.
    let mut held: Vec<u8> = Vec::new();
    let mut last = 0;
    for b in BufReader::new(src).bytes() {
        let b = b?;
        if !held.is_empty() {
            if matches!(b, b' ' | b'\t' | b'\r' | b'\n') {
                held.push(b);
                continue;
            }
            // "[,]" atau ",," bukan koma penutup: biarkan sebagai error.
            if matches!(b, b'}' | b']') && !matches!(last, b'[' | b'{' | b',') {
                held.remove(0);
                removed += 1;
            }
            out.write_all(&held)?;
            held.clear();
        }
        if inside {
            inside = escaped || b != b'"';
            escaped = !escaped && b == b'\\';
        } else if b == b',' {
            held.push(b);
            continue;
        } else {
            inside = b == b'"';
        }
        if !matches!(b, b' ' | b'\t' | b'\r' | b'\n') {
            last = b;
        }
        out.write_all(&[b])?;
    }
    out.write_all(&held)?;
    Ok(removed)
}

fn nothing() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "tidak ada nilai utuh yang bisa diselamatkan")
}

fn recover_json(src: &mut File, out: &Path, r: &mut Recovery) -> io::Result<()> {
    let mut w = BufWriter::new(File::create(out)?);
    // BOM bukan bagian dari JSON; hasil pemulihan ditulis tanpa BOM.
    let mut head = Vec::new();
    (&mut *src).take(3).read_to_end(&mut head)?;
    if head != [0xEF, 0xBB, 0xBF] {
        src.seek(SeekFrom::Start(0))?;
    }
    r.commas_removed = strip_commas(&mut *src, &mut w)?;
    w.flush()?;
    drop(w);

    let mut sc = Scanner::new(u64::MAX);
    let mut input = BufReader::new(File::open(out)?);
    let mut failed = false;
    loop {
        let buf = input.fill_buf()?;
        if buf.is_empty() {
            failed = failed || sc.finish().is_err();
            break;
        }
        let n = buf.len();
        if sc.feed(buf).is_err() {
            failed = true;
            break;
        }
        input.consume(n);
    }
    if !failed {
        return Ok(());
    }
    let (end, closers) = sc.salvage().ok_or_else(nothing)?;
    let mut file = File::options().read(true).write(true).open(out)?;
    file.seek(SeekFrom::Start(end))?;
    let mut tail = BufReader::new(&file);
    loop {
        let buf = tail.fill_buf()?;
        let n = buf.len();
        if n == 0 {
            break;
        }
        r.discarded += buf.iter().filter(|b| !b.is_ascii_whitespace()).count() as u64;
        tail.consume(n);
    }
    file.set_len(end)?;
    file.seek(SeekFrom::Start(end))?;
    file.write_all(closers.as_bytes())?;
    r.closers = closers;
    Ok(())
}

fn recover_lines(src: &mut File, out: &Path, r: &mut Recovery) -> io::Result<()> {
    let mut input = BufReader::new(src);
    let mut w = BufWriter::new(File::create(out)?);
    let (mut line, mut number, mut kept) = (Vec::new(), 0, 0u64);
    loop {
        line.clear();
        if input.read_until(b'\n', &mut line)? == 0 {
            break;
        }
        number += 1;
        let mut fixed = Vec::new();
        let body = line.strip_suffix(b"\n").unwrap_or(&line);
        let removed = strip_commas(body, &mut fixed)?;
        let mut sc = Scanner::new(u64::MAX);
        if sc.feed(&fixed).and_then(|_| sc.finish()).is_ok() {
            r.commas_removed += removed;
            w.write_all(&fixed)?;
            w.write_all(b"\n")?;
            kept += 1;
        } else {
            r.dropped += 1;
            if r.dropped_lines.len() < LISTED {
                r.dropped_lines.push(number);
            }
        }
    }
    if kept == 0 {
        return Err(nothing());
    }
    w.flush()
}

/// Tulis hasil pemulihan ke `out`. Hasil dijamin valid atau fungsi gagal.
pub fn recover(src: &mut File, out: &Path, format: Format) -> io::Result<Recovery> {
    src.seek(SeekFrom::Start(0))?;
    let mut r = Recovery::default();
    let done = match format {
        Format::Json => recover_json(src, out, &mut r),
        Format::JsonLines => recover_lines(src, out, &mut r),
    }
    .and_then(|_| match scan(File::open(out)?, format, u64::MAX)?.is_valid() {
        true => Ok(()),
        false => Err(nothing()),
    });
    if done.is_err() {
        let _ = fs::remove_file(out);
    }
    done.map(|_| r)
}
