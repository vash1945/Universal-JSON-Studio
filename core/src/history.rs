//! Riwayat permanen: tiap backup hasil penyimpanan punya catatan `.log`
//! berisi nilai sebelum dan sesudah.

use crate::Patch;
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::Path;

/// Batas rincian per catatan; jumlah totalnya tetap dicatat.
pub const MAX_CHANGES: usize = 200;
const CLIP: u64 = 300;
const CONTEXT: u64 = 30;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub start: u64,
    pub line: u64,
    /// Teks di baris yang sama tepat sebelum perubahan.
    pub context: Vec<u8>,
    pub before: Vec<u8>,
    pub after: Vec<u8>,
}

#[derive(Debug, Default)]
pub struct Log {
    pub total: u64,
    pub changes: Vec<Change>,
}

fn read_at(f: &mut File, at: u64, n: u64) -> io::Result<Vec<u8>> {
    f.seek(SeekFrom::Start(at))?;
    let mut out = Vec::new();
    f.take(n).read_to_end(&mut out)?;
    Ok(out)
}

/// Kumpulkan rincian dari file SEBELUM ditimpa.
pub(crate) fn describe(file: &mut File, patches: &[Patch]) -> io::Result<Log> {
    let mut sorted: Vec<&Patch> = patches.iter().collect();
    sorted.sort_by_key(|p| p.start);
    let mut log = Log { total: sorted.len() as u64, changes: Vec::new() };
    let (mut pos, mut line) = (0, 1);
    for p in sorted.into_iter().take(MAX_CHANGES) {
        file.seek(SeekFrom::Start(pos))?;
        let mut r = BufReader::new((&mut *file).take(p.start - pos));
        loop {
            let buf = r.fill_buf()?;
            let n = buf.len();
            if n == 0 {
                break;
            }
            line += buf.iter().filter(|&&c| c == b'\n').count() as u64;
            r.consume(n);
        }
        drop(r);
        pos = p.start;
        let from = p.start.saturating_sub(CONTEXT);
        let mut context = read_at(file, from, p.start - from)?;
        if let Some(i) = context.iter().rposition(|&c| c == b'\n') {
            context.drain(..=i);
        }
        log.changes.push(Change {
            start: p.start,
            line,
            context,
            before: read_at(file, p.start, (p.end - p.start).min(CLIP))?,
            after: p.bytes[..p.bytes.len().min(CLIP as usize)].to_vec(),
        });
    }
    Ok(log)
}

pub(crate) fn write(backup: &Path, log: &Log) -> io::Result<()> {
    let part = backup.with_extension("logpart");
    let mut w = BufWriter::new(File::create(&part)?);
    writeln!(w, "{}", log.total)?;
    for c in &log.changes {
        writeln!(w, "{} {} {} {} {}", c.start, c.line, c.context.len(), c.before.len(), c.after.len())?;
        for bytes in [&c.context, &c.before, &c.after] {
            w.write_all(bytes)?;
        }
    }
    w.into_inner().map_err(|e| e.into_error())?.sync_all()?;
    fs::rename(part, backup.with_extension("log"))
}

/// None = backup tanpa catatan (manual, atau sebelum pemulihan).
pub fn history(dir: &Path, backup_name: &str) -> io::Result<Option<Log>> {
    let path = dir.join(backup_name).with_extension("log");
    if !path.exists() {
        return Ok(None);
    }
    let bad = || io::Error::new(io::ErrorKind::InvalidData, "catatan riwayat rusak");
    let mut r = BufReader::new(File::open(path)?);
    let mut line = String::new();
    r.read_line(&mut line)?;
    let mut log = Log { total: line.trim().parse().map_err(|_| bad())?, changes: Vec::new() };
    loop {
        line.clear();
        if r.read_line(&mut line)? == 0 {
            return Ok(Some(log));
        }
        let n: Vec<u64> = line.split_whitespace().filter_map(|v| v.parse().ok()).collect();
        let [start, at, a, b, c] = n[..] else { return Err(bad()) };
        let mut take = |len: u64| -> io::Result<Vec<u8>> {
            let mut out = vec![0; len.min(CLIP) as usize];
            r.read_exact(&mut out)?;
            Ok(out)
        };
        log.changes.push(Change { start, line: at, context: take(a)?, before: take(b)?, after: take(c)? });
    }
}
