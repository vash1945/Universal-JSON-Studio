//! Core Universal JSON Studio (spike Fase 0).

mod format;
mod history;
mod library;
mod raw;
mod recover;
mod save;
mod scanner;
mod search;
mod selftest;
mod tree;
pub use library::{all_backups, delete_stored, Stored};
pub use format::{reformat, same_tokens};
pub use history::{history, Change, Log, MAX_CHANGES};
pub use raw::{Raw, Window, RAW_WINDOW};
pub use recover::{recover, Recovery};
pub use save::{format_file, delete_backup, in_use, usage, backup, backups, restore_named, hash, pending, restore, save, verify_patched, HashReader, Saved};
pub use scanner::{Error, Kind, Scanner, Span, MAX_DEPTH, STEP};
pub use search::{Hit, Query, Searcher, Seg};
pub use selftest::selftest;
pub use tree::{Child, Index};

use std::io::{self, BufRead, Read, Seek, SeekFrom, Write};

pub const CHUNK: usize = 64 * 1024;
const MAX_ERRORS: usize = 100;
const LINE_STEP: u64 = STEP;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// Satu nilai JSON per file.
    Json,
    /// Satu nilai JSON per baris; setiap baris berdiri sendiri.
    JsonLines,
}

impl Format {
    pub fn from_name(name: &str) -> Option<Format> {
        let n = name.to_ascii_lowercase();
        if n.ends_with(".jsonl") {
            Some(Format::JsonLines)
        } else if n.ends_with(".json") {
            Some(Format::Json)
        } else {
            None
        }
    }
}

#[derive(Debug, Default)]
pub struct Report {
    pub bytes: u64,
    pub values: u64,
    pub max_depth: usize,
    /// JSON: indeks container besar.
    pub spans: Vec<Span>,
    /// JSONL: jumlah record (baris).
    pub records: u64,
    /// JSONL: offset awal baris ke-1, 1001, 2001, ...
    pub line_checkpoints: Vec<u64>,
    /// JSON: maksimal 1 error. JSONL: maksimal 100 error pertama.
    pub errors: Vec<Error>,
    pub error_count: u64,
}

impl Report {
    pub fn is_valid(&self) -> bool {
        self.error_count == 0
    }

    fn push_error(&mut self, e: Error) {
        self.error_count += 1;
        if self.errors.len() < MAX_ERRORS {
            self.errors.push(e);
        }
    }
}

pub fn scan<R: Read>(src: R, format: Format, min_span: u64) -> io::Result<Report> {
    let src = io::BufReader::with_capacity(CHUNK, src);
    match format {
        Format::Json => scan_json(src, min_span),
        Format::JsonLines => scan_lines(src, min_span),
    }
}

fn scan_json<R: BufRead>(mut src: R, min_span: u64) -> io::Result<Report> {
    let mut r = Report::default();
    // BOM UTF-8 dilewati (tetap ikut tersalin saat menyimpan).
    let mut head = Vec::new();
    (&mut src).take(3).read_to_end(&mut head)?;
    let bom = head == [0xEF, 0xBB, 0xBF];
    let mut sc = Scanner::at(min_span, if bom { 3 } else { 0 }, 1);
    let mut result = if bom { Ok(()) } else { sc.feed(&head) };
    r.bytes = head.len() as u64;
    while result.is_ok() {
        let buf = src.fill_buf()?;
        if buf.is_empty() {
            result = sc.finish();
            break;
        }
        let n = buf.len();
        result = sc.feed(buf);
        src.consume(n);
        r.bytes += n as u64;
    }
    if let Err(e) = result {
        r.push_error(e);
    }
    r.values = sc.values;
    r.max_depth = sc.max_depth;
    r.spans = sc.spans;
    Ok(r)
}

fn scan_lines<R: BufRead>(mut src: R, min_span: u64) -> io::Result<Report> {
    let mut r = Report::default();
    let mut sc = Scanner::at(min_span, 0, 1);
    let mut failed: Option<Error> = None;
    let mut in_line = false;
    loop {
        let buf = src.fill_buf()?;
        if buf.is_empty() {
            break;
        }
        let nl = buf.iter().position(|&b| b == b'\n');
        let body = &buf[..nl.unwrap_or(buf.len())];
        if !in_line {
            if r.records % LINE_STEP == 0 {
                r.line_checkpoints.push(r.bytes);
            }
            r.records += 1;
            in_line = true;
        }
        if failed.is_none() {
            failed = sc.feed(body).err();
        }
        let used = body.len() + nl.is_some() as usize;
        src.consume(used);
        r.bytes += used as u64;
        if nl.is_some() {
            end_line(&mut r, &mut sc, failed.take());
            sc = Scanner::at(min_span, r.bytes, r.records + 1);
            in_line = false;
        }
    }
    if in_line {
        end_line(&mut r, &mut sc, failed);
    }
    Ok(r)
}

fn end_line(r: &mut Report, sc: &mut Scanner, failed: Option<Error>) {
    if let Some(e) = failed.or_else(|| sc.finish().err()) {
        r.push_error(e);
    }
    r.values += sc.values;
    r.max_depth = r.max_depth.max(sc.max_depth);
}

/// Ganti byte [start, end) dengan `bytes`. Byte lain disalin persis.
#[derive(Debug, Clone)]
pub struct Patch {
    pub start: u64,
    pub end: u64,
    pub bytes: Vec<u8>,
}

fn invalid(msg: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, msg)
}

/// Tulis sumber + patch ke `out` secara streaming. Setiap pengganti harus
/// berupa satu nilai JSON valid; untuk JSONL tidak boleh berisi newline.
/// Pemanggil wajib memvalidasi hasil (`scan`) sebelum menimpa file asli.
pub fn apply_patches<R: Read + Seek, W: Write>(
    src: &mut R,
    out: &mut W,
    format: Format,
    patches: &[Patch],
) -> io::Result<()> {
    let len = src.seek(SeekFrom::End(0))?;
    let mut sorted: Vec<&Patch> = patches.iter().collect();
    sorted.sort_by_key(|p| p.start);
    let mut last = 0;
    for p in &sorted {
        if p.start < last || p.end < p.start || p.end > len {
            return Err(invalid("rentang patch tumpang tindih atau di luar file"));
        }
        if format == Format::JsonLines && p.bytes.contains(&b'\n') {
            return Err(invalid("nilai JSONL tidak boleh berisi newline"));
        }
        let mut sc = Scanner::new(u64::MAX);
        sc.feed(&p.bytes)
            .and_then(|_| sc.finish())
            .map_err(|_| invalid("pengganti bukan nilai JSON valid"))?;
        last = p.end;
    }
    splice(src, out, patches)
}

/// Salin sumber + patch tanpa memeriksa isi pengganti.
pub(crate) fn splice<R: Read + Seek, W: Write>(src: &mut R, out: &mut W, patches: &[Patch]) -> io::Result<()> {
    let len = src.seek(SeekFrom::End(0))?;
    let mut sorted: Vec<&Patch> = patches.iter().collect();
    sorted.sort_by_key(|p| p.start);
    src.seek(SeekFrom::Start(0))?;
    let mut pos = 0;
    for p in sorted {
        copy_exact(src, out, p.start - pos)?;
        out.write_all(&p.bytes)?;
        src.seek(SeekFrom::Start(p.end))?;
        pos = p.end;
    }
    copy_exact(src, out, len - pos)?;
    out.flush()
}

fn copy_exact<R: Read, W: Write>(src: &mut R, out: &mut W, n: u64) -> io::Result<()> {
    if io::copy(&mut src.take(n), out)? != n {
        return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "sumber berubah saat disalin"));
    }
    Ok(())
}
