//! Raw JSON: piece table di atas file asli. Yang ada di memori hanya indeks
//! per blok 64 KB, daftar potongan, dan teks hasil edit.

use crate::save::commit;
use crate::{scan, splice, Format, HashReader, Patch, Saved};
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::Arc;

const BLOCK: u64 = 64 * 1024;
pub const RAW_WINDOW: u64 = 4096;

/// Status lexer di suatu posisi: (di dalam string, setelah backslash).
type Lex = (bool, bool);

fn lex(mut s: Lex, bytes: &[u8]) -> Lex {
    for &b in bytes {
        s = match (s, b) {
            (_, b'\n') => (false, false),
            ((true, true), _) => (true, false),
            ((true, false), b'\\') => (true, true),
            ((inside, _), b'"') => (!inside, false),
            ((inside, _), _) => (inside, false),
        };
    }
    s
}

fn newlines(b: &[u8]) -> u64 {
    b.iter().filter(|&&c| c == b'\n').count() as u64
}

#[derive(Clone)]
enum Piece {
    Base(u64, u64),
    Add(Arc<Vec<u8>>),
}

impl Piece {
    fn len(&self) -> u64 {
        match self {
            Piece::Base(_, n) => *n,
            Piece::Add(v) => v.len() as u64,
        }
    }
    fn cut(&self, from: u64, to: u64) -> Piece {
        match self {
            Piece::Base(o, _) => Piece::Base(o + from, to - from),
            Piece::Add(v) => Piece::Add(Arc::new(v[from as usize..to as usize].to_vec())),
        }
    }
}

fn base_read<R: Read + Seek>(src: &mut R, at: u64, n: u64) -> io::Result<Vec<u8>> {
    src.seek(SeekFrom::Start(at))?;
    let mut out = Vec::new();
    src.take(n).read_to_end(&mut out)?;
    Ok(out)
}

pub struct Raw {
    pub format: Format,
    pub hash: u64,
    base_len: u64,
    /// Untuk posisi k*BLOCK: (jumlah newline sebelumnya, status lexer).
    blocks: Vec<(u64, Lex)>,
    pieces: Vec<Piece>,
    undo: Vec<Vec<Piece>>,
    redo: Vec<Vec<Piece>>,
}

pub struct Window {
    pub start: u64,
    pub end: u64,
    pub line: u64,
    pub line_start: bool,
    pub in_string: bool,
    pub bytes: Vec<u8>,
}

impl Raw {
    pub fn open<R: Read + Seek>(src: &mut R, format: Format) -> io::Result<Raw> {
        src.seek(SeekFrom::Start(0))?;
        let mut h = HashReader::new(src);
        let (mut blocks, mut count, mut state, mut len) = (Vec::new(), 0, (false, false), 0);
        loop {
            let mut buf = Vec::new();
            (&mut h).take(BLOCK).read_to_end(&mut buf)?;
            blocks.push((count, state));
            count += newlines(&buf);
            state = lex(state, &buf);
            len += buf.len() as u64;
            if (buf.len() as u64) < BLOCK {
                break;
            }
        }
        let pieces = if len > 0 { vec![Piece::Base(0, len)] } else { vec![] };
        Ok(Raw { format, hash: h.hash, base_len: len, blocks, pieces, undo: vec![], redo: vec![] })
    }

    pub fn len(&self) -> u64 {
        self.pieces.iter().map(Piece::len).sum()
    }

    pub fn history(&self) -> (usize, usize) {
        (self.undo.len(), self.redo.len())
    }

    pub fn read<R: Read + Seek>(&self, src: &mut R, from: u64, n: u64) -> io::Result<Vec<u8>> {
        let (mut out, mut at, end) = (Vec::new(), 0, from.saturating_add(n));
        for p in &self.pieces {
            let next = at + p.len();
            if next > from && at < end {
                let (a, b) = (from.max(at) - at, end.min(next) - at);
                match p {
                    Piece::Base(o, _) => out.extend(base_read(src, o + a, b - a)?),
                    Piece::Add(v) => out.extend_from_slice(&v[a as usize..b as usize]),
                }
            }
            at = next;
        }
        Ok(out)
    }

    /// Jumlah newline file asli sebelum posisi `x`.
    fn base_lines<R: Read + Seek>(&self, src: &mut R, x: u64) -> io::Result<u64> {
        let k = ((x / BLOCK) as usize).min(self.blocks.len() - 1);
        let at = k as u64 * BLOCK;
        Ok(self.blocks[k].0 + newlines(&base_read(src, at, x - at)?))
    }

    /// Nomor baris (mulai 1) untuk posisi `pos`.
    pub fn line_of<R: Read + Seek>(&self, src: &mut R, pos: u64) -> io::Result<u64> {
        let (mut line, mut at) = (1, 0);
        for p in &self.pieces {
            if at >= pos {
                break;
            }
            let n = p.len().min(pos - at);
            line += match p {
                Piece::Base(o, _) => self.base_lines(src, o + n)? - self.base_lines(src, *o)?,
                Piece::Add(v) => newlines(&v[..n as usize]),
            };
            at += p.len();
        }
        Ok(line)
    }

    /// Posisi awal baris ke-`line`.
    pub fn line_offset<R: Read + Seek>(&self, src: &mut R, line: u64) -> io::Result<u64> {
        let mut left = line.saturating_sub(1);
        if left == 0 {
            return Ok(0);
        }
        let mut at = 0;
        for p in &self.pieces {
            match p {
                Piece::Add(v) => {
                    for (i, _) in v.iter().enumerate().filter(|(_, &c)| c == b'\n') {
                        left -= 1;
                        if left == 0 {
                            return Ok(at + i as u64 + 1);
                        }
                    }
                }
                Piece::Base(o, n) => {
                    let before = self.base_lines(src, *o)?;
                    let inside = self.base_lines(src, o + n)? - before;
                    if left <= inside {
                        let target = before + left;
                        let k = self.blocks.partition_point(|b| b.0 < target) - 1;
                        let buf = base_read(src, k as u64 * BLOCK, BLOCK)?;
                        let mut seen = self.blocks[k].0;
                        for (i, &c) in buf.iter().enumerate() {
                            seen += (c == b'\n') as u64;
                            if seen == target {
                                return Ok(at + (k as u64 * BLOCK + i as u64 + 1) - o);
                            }
                        }
                    }
                    left -= inside;
                }
            }
            at += p.len();
        }
        Err(io::Error::new(io::ErrorKind::InvalidInput, format!("file hanya {} baris", line - left)))
    }

    fn lex_at<R: Read + Seek>(&self, src: &mut R, pos: u64) -> io::Result<Lex> {
        let (mut state, mut at) = ((false, false), 0);
        for p in &self.pieces {
            if at >= pos {
                break;
            }
            let n = p.len().min(pos - at);
            state = match p {
                Piece::Add(v) => lex(state, &v[..n as usize]),
                Piece::Base(o, _) => {
                    // Loncat ke checkpoint terakhir di dalam potongan ini.
                    let k = (((o + n) / BLOCK) as usize).min(self.blocks.len() - 1);
                    let from = k as u64 * BLOCK;
                    let (from, state) = if from >= *o { (from, self.blocks[k].1) } else { (*o, state) };
                    lex(state, &base_read(src, from, o + n - from)?)
                }
            };
            at += p.len();
        }
        Ok(state)
    }

    /// Awal potongan di sekitar `pos`: awal baris bila dekat, atau batas karakter.
    pub fn align<R: Read + Seek>(&self, src: &mut R, pos: u64) -> io::Result<u64> {
        let pos = pos.min(self.len());
        let from = pos.saturating_sub(RAW_WINDOW / 4);
        let buf = self.read(src, from, pos - from + 1)?;
        let head = &buf[..(pos - from) as usize];
        if let Some(i) = head.iter().rposition(|&c| c == b'\n') {
            return Ok(from + i as u64 + 1);
        }
        if from == 0 {
            return Ok(0);
        }
        let mut i = (pos - from) as usize;
        while i > 0 && buf.get(i).is_some_and(|c| c & 0xC0 == 0x80) {
            i -= 1;
        }
        Ok(from + i as u64)
    }

    /// Potongan mulai `start`, ±4 KB, dipotong setelah newline atau koma.
    pub fn window<R: Read + Seek>(&self, src: &mut R, start: u64) -> io::Result<Window> {
        let mut bytes = self.read(src, start, RAW_WINDOW + 1)?;
        if bytes.len() as u64 > RAW_WINDOW {
            let head = &bytes[..RAW_WINDOW as usize];
            let after = |c: u8| head.iter().rposition(|&b| b == c).map(|i| i + 1).filter(|&i| i > 1024);
            let cut = after(b'\n').or_else(|| after(b',')).unwrap_or_else(|| {
                let mut i = RAW_WINDOW as usize;
                while bytes[i] & 0xC0 == 0x80 && i > 1 {
                    i -= 1;
                }
                i
            });
            bytes.truncate(cut);
        }
        Ok(Window {
            start,
            end: start + bytes.len() as u64,
            line: self.line_of(src, start)?,
            line_start: start == 0 || self.read(src, start - 1, 1)? == b"\n",
            in_string: self.lex_at(src, start)?.0,
            bytes,
        })
    }

    /// Cari teks (huruf ASCII tak dibedakan) mulai `from`, maksimal ±`budget`
    /// byte. Mengembalikan (posisi temuan, posisi lanjut).
    pub fn find<R: Read + Seek>(&self, src: &mut R, needle: &[u8], from: u64, budget: u64) -> io::Result<(Option<u64>, u64)> {
        let len = self.len();
        let needle = needle.to_ascii_lowercase();
        let mut at = from;
        while !needle.is_empty() && at < len && at - from < budget {
            let buf = self.read(src, at, BLOCK + needle.len() as u64 - 1)?.to_ascii_lowercase();
            if let Some(i) = buf.windows(needle.len()).position(|w| w == needle) {
                return Ok((Some(at + i as u64), at + i as u64 + 1));
            }
            at += BLOCK;
        }
        Ok((None, if needle.is_empty() { len } else { at.min(len) }))
    }

    /// Ganti [start, end) dengan `new`. Hanya bagian yang benar-benar berbeda
    /// yang dicatat, sehingga byte lain tetap milik file asli.
    pub fn edit<R: Read + Seek>(&mut self, src: &mut R, start: u64, end: u64, new: &[u8]) -> io::Result<bool> {
        let old = self.read(src, start, end - start)?;
        let pre = old.iter().zip(new).take_while(|(a, b)| a == b).count();
        let suf = old[pre..].iter().rev().zip(new[pre..].iter().rev()).take_while(|(a, b)| a == b).count();
        if pre == old.len() && pre == new.len() {
            return Ok(false);
        }
        let (a, b) = (start + pre as u64, start + (old.len() - suf) as u64);
        let add = &new[pre..new.len() - suf];
        let (mut head, mut tail, mut at) = (Vec::new(), Vec::new(), 0);
        for p in &self.pieces {
            let next = at + p.len();
            if at < a {
                head.push(p.cut(0, a.min(next) - at));
            }
            if next > b {
                tail.push(p.cut(b.max(at) - at, p.len()));
            }
            at = next;
        }
        if !add.is_empty() {
            head.push(Piece::Add(Arc::new(add.to_vec())));
        }
        head.extend(tail);
        self.undo.push(std::mem::replace(&mut self.pieces, head));
        self.redo.clear();
        Ok(true)
    }

    pub fn undo(&mut self) {
        if let Some(p) = self.undo.pop() {
            self.redo.push(std::mem::replace(&mut self.pieces, p));
        }
    }

    pub fn redo(&mut self) {
        if let Some(p) = self.redo.pop() {
            self.undo.push(std::mem::replace(&mut self.pieces, p));
        }
    }

    /// Perbedaan draft terhadap file asli.
    pub fn patches(&self) -> Vec<Patch> {
        let (mut out, mut add, mut at) = (Vec::new(), Vec::new(), 0);
        let end = Piece::Base(self.base_len, 0);
        for p in self.pieces.iter().chain([&end]) {
            match p {
                Piece::Add(v) => add.extend_from_slice(v),
                Piece::Base(o, n) => {
                    if *o > at || !add.is_empty() {
                        out.push(Patch { start: at, end: *o, bytes: std::mem::take(&mut add) });
                    }
                    at = o + n;
                }
            }
        }
        out
    }

    /// Simpan hanya bila hasilnya valid. Pesan error memuat "[byte N]".
    pub fn save(&self, file: &mut File, dir: &Path) -> io::Result<Saved> {
        let patches = self.patches();
        let format = self.format;
        commit(
            file,
            dir,
            self.hash,
            &patches,
            |src, out| splice(src, out, &patches),
            |src, tmp| {
                let after = scan(File::open(tmp)?, format, u64::MAX)?;
                if after.is_valid() {
                    return Ok(());
                }
                let mut bad = None;
                if format == Format::JsonLines {
                    // Record rusak lama boleh tetap ada, asal tidak disentuh edit.
                    src.seek(SeekFrom::Start(0))?;
                    let before = scan(&mut *src, format, u64::MAX)?;
                    let mut out = File::open(tmp)?;
                    let mut delta = 0i64;
                    for p in &patches {
                        let a = (p.start as i64 + delta) as u64;
                        let b = a + p.bytes.len() as u64;
                        delta += p.bytes.len() as i64 - (p.end - p.start) as i64;
                        for e in &after.errors {
                            let line = e.offset + 1 - e.column;
                            let mut text = Vec::new();
                            out.seek(SeekFrom::Start(line))?;
                            io::BufRead::read_until(&mut io::BufReader::new(&mut out), b'\n', &mut text)?;
                            if a <= line + text.len() as u64 && b >= line {
                                bad.get_or_insert(*e);
                            }
                        }
                    }
                    if after.error_count > before.error_count {
                        bad = bad.or(after.errors.first().copied());
                    }
                } else {
                    bad = after.errors.first().copied();
                }
                match bad {
                    None => Ok(()),
                    Some(e) => Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        format!("Tidak disimpan. {:?} di baris {} kolom {} [byte {}]", e.kind, e.line, e.column, e.offset),
                    )),
                }
            },
        )
    }
}
