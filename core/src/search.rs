//! Pencarian satu lintasan yang bisa dijeda. Yang disimpan hanya jalur dari akar
//! ke posisi sekarang, jadi memori tidak bergantung pada jumlah hasil.

use crate::tree::{Cur, WS};
use crate::{Format, Index};
use std::collections::HashMap;
use std::io::{self, BufReader, Read, Seek, SeekFrom};

const PREVIEW: usize = 200;
const KEY_MAX: usize = 4096;
const WINDOW: usize = 64 * 1024;

#[derive(Debug, Clone, Default)]
pub struct Query {
    /// Kosong = cocokkan berdasarkan tipe saja.
    pub text: String,
    pub in_key: bool,
    pub in_value: bool,
    /// Gabungan huruf "oasnbz"; kosong = semua tipe.
    pub types: String,
}

/// Satu langkah jalur: posisi node dan urutannya di dalam parent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seg {
    pub start: u64,
    pub index: u64,
    pub key: Option<Vec<u8>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    pub kind: char,
    pub preview: Vec<u8>,
    pub truncated: bool,
    /// Dari akar sampai node yang cocok.
    pub chain: Vec<Seg>,
}

struct Frame {
    seg: Seg,
    next: u64,
    object: bool,
}

/// Pencocok teks tanpa membedakan huruf besar, untuk string sepanjang apa pun.
struct Matcher<'a> {
    needle: &'a str,
    window: String,
    found: bool,
}

impl<'a> Matcher<'a> {
    fn new(needle: &'a str) -> Self {
        Matcher { needle, window: String::new(), found: false }
    }
    fn push(&mut self, c: char) {
        if self.found {
            return;
        }
        self.window.extend(c.to_lowercase());
        if self.window.len() > WINDOW + self.needle.len() {
            self.found = self.window.contains(self.needle);
            let mut cut = self.window.len() - self.needle.len();
            while !self.window.is_char_boundary(cut) {
                cut -= 1;
            }
            self.window.drain(..cut);
        }
    }
    fn found(&self) -> bool {
        self.found || self.window.contains(self.needle)
    }
}

pub struct Searcher<R: Read + Seek> {
    c: Cur<R>,
    query: Query,
    /// Nilai draft: posisi -> teks JSON pengganti (skalar).
    drafts: HashMap<u64, Vec<u8>>,
    stack: Vec<Frame>,
    record: u64,
    in_line: bool,
    started: bool,
    pub done: bool,
    /// Record JSONL rusak yang tidak dicari.
    pub skipped: u64,
}

fn byte<R: Read + Seek>(c: &mut Cur<R>) -> io::Result<u8> {
    let b = c.peek()?.ok_or_else(|| io::Error::new(io::ErrorKind::UnexpectedEof, "file berubah"))?;
    c.bump();
    Ok(b)
}

fn hex4<R: Read + Seek>(c: &mut Cur<R>, raw: &mut dyn FnMut(u8)) -> io::Result<u32> {
    let mut v = 0;
    for _ in 0..4 {
        let b = byte(c)?;
        raw(b);
        v = v * 16 + (b as char).to_digit(16).unwrap_or(0);
    }
    Ok(v)
}

/// Baca string (posisi di tanda kutip), kirim karakter hasil decode ke `m`
/// dan byte aslinya ke `raw`.
fn string<R: Read + Seek>(c: &mut Cur<R>, m: &mut Matcher, raw: &mut dyn FnMut(u8)) -> io::Result<()> {
    raw(byte(c)?);
    let mut high: Option<u32> = None;
    loop {
        let b = byte(c)?;
        raw(b);
        let code = match b {
            b'"' => break,
            b'\\' => {
                let e = byte(c)?;
                raw(e);
                match e {
                    b'n' => 10,
                    b't' => 9,
                    b'r' => 13,
                    b'b' => 8,
                    b'f' => 12,
                    b'u' => hex4(c, raw)?,
                    other => other as u32,
                }
            }
            0..=0x7F => b as u32,
            _ => {
                let mut utf = [b, 0, 0, 0];
                let n = if b >= 0xF0 { 4 } else if b >= 0xE0 { 3 } else { 2 };
                for slot in &mut utf[1..n] {
                    *slot = byte(c)?;
                    raw(*slot);
                }
                std::str::from_utf8(&utf[..n]).ok().and_then(|s| s.chars().next()).map_or(0xFFFD, |c| c as u32)
            }
        };
        match (high.take(), code) {
            (_, 0xD800..=0xDBFF) => high = Some(code),
            (Some(h), 0xDC00..=0xDFFF) => {
                let full = 0x10000 + ((h - 0xD800) << 10) + (code - 0xDC00);
                m.push(char::from_u32(full).unwrap_or('\u{FFFD}'));
            }
            _ => m.push(char::from_u32(code).unwrap_or('\u{FFFD}')),
        }
    }
    Ok(())
}

fn kind_of(first: u8) -> char {
    match first {
        b'{' => 'o',
        b'[' => 'a',
        b'"' => 's',
        b't' | b'f' => 'b',
        b'n' => 'z',
        _ => 'n',
    }
}

/// Baca satu skalar; kembalikan (cocok, preview, terpotong).
fn scalar<R: Read + Seek>(c: &mut Cur<R>, needle: &str) -> io::Result<(bool, Vec<u8>, bool)> {
    let mut m = Matcher::new(needle);
    let (mut preview, mut len) = (Vec::new(), 0usize);
    let mut keep = |b: u8| {
        len += 1;
        if preview.len() < PREVIEW {
            preview.push(b);
        }
    };
    if c.peek()? == Some(b'"') {
        string(c, &mut m, &mut keep)?;
    } else {
        while let Some(b) = c.peek()?.filter(|b| !matches!(b, b',' | b'}' | b']' | b' ' | b'\t' | b'\r' | b'\n')) {
            c.bump();
            keep(b);
            m.push(b as char);
        }
    }
    Ok((m.found(), preview, len > PREVIEW))
}

impl<R: Read + Seek> Searcher<R> {
    pub fn new(mut src: R, mut query: Query, drafts: HashMap<u64, Vec<u8>>) -> io::Result<Self> {
        src.seek(SeekFrom::Start(0))?;
        query.text = query.text.chars().flat_map(char::to_lowercase).collect();
        Ok(Searcher {
            c: Cur { r: BufReader::with_capacity(WINDOW, src), pos: 0 },
            query,
            drafts,
            stack: Vec::new(),
            record: 0,
            in_line: false,
            started: false,
            done: false,
            skipped: 0,
        })
    }

    pub fn position(&self) -> u64 {
        self.c.pos
    }

    /// Berhenti setelah `max` hasil, ±`budget` byte terbaca, atau file habis.
    pub fn step(&mut self, index: &Index, max: usize, budget: u64) -> io::Result<Vec<Hit>> {
        let from = self.c.pos;
        let mut hits = Vec::new();
        while !self.done && hits.len() < max && self.c.pos - from < budget {
            if let Some(hit) = self.advance(index)? {
                hits.push(hit);
            }
        }
        Ok(hits)
    }

    fn advance(&mut self, index: &Index) -> io::Result<Option<Hit>> {
        if let Some(top) = self.stack.last_mut() {
            let object = top.object;
            let at = top.next;
            if matches!(self.c.skip_while(b" \t\r\n,")?, None | Some(b'}' | b']')) {
                self.c.bump();
                self.stack.pop();
                return Ok(None);
            }
            top.next += 1;
            let (mut key, mut found) = (None, false);
            if object {
                let mut m = Matcher::new(&self.query.text);
                let mut raw = Vec::new();
                string(&mut self.c, &mut m, &mut |b| {
                    if raw.len() < KEY_MAX {
                        raw.push(b)
                    }
                })?;
                found = m.found();
                key = Some(raw);
                self.c.skip_while(b" \t\r\n:")?;
            }
            return self.visit(key, at, found);
        }
        match index.format {
            Format::Json => {
                if self.started {
                    self.done = true;
                    return Ok(None);
                }
                self.started = true;
                if self.c.peek()? == Some(0xEF) {
                    self.c.seek(3)?;
                }
                self.c.skip_while(WS)?;
                self.visit(None, 0, false)
            }
            Format::JsonLines => {
                if self.in_line {
                    index.skip_line(&mut self.c)?;
                    self.in_line = false;
                }
                if self.record >= index.records {
                    self.done = true;
                    return Ok(None);
                }
                let record = self.record;
                self.record += 1;
                let line = self.c.pos;
                if index.has_errors {
                    if !index.line_valid(&mut self.c)? {
                        self.skipped += 1;
                        return Ok(None);
                    }
                    self.c.seek(line)?;
                }
                self.in_line = true;
                self.c.skip_while(b" \t\r")?;
                self.visit(None, record, false)
            }
        }
    }

    fn visit(&mut self, key: Option<Vec<u8>>, at: u64, key_found: bool) -> io::Result<Option<Hit>> {
        let start = self.c.pos;
        let first = self.c.peek()?.unwrap_or(0);
        let seg = Seg { start, index: at, key };
        let mut kind = kind_of(first);
        let (mut value_found, mut preview, mut truncated) = (false, Vec::new(), false);
        let container = matches!(kind, 'o' | 'a');
        if container {
            self.c.bump();
        } else {
            (value_found, preview, truncated) = scalar(&mut self.c, &self.query.text)?;
            if let Some(new) = self.drafts.get(&start) {
                let mut d = Cur { r: BufReader::new(io::Cursor::new(new.clone())), pos: 0 };
                (value_found, preview, truncated) = scalar(&mut d, &self.query.text)?;
                kind = kind_of(new.first().copied().unwrap_or(0));
            }
        }
        let q = &self.query;
        let text_ok = q.text.is_empty() || (q.in_key && key_found) || (q.in_value && !container && value_found);
        let matched = text_ok && (q.types.is_empty() || q.types.contains(kind));
        let hit = matched.then(|| Hit {
            kind,
            preview,
            truncated,
            chain: self.stack.iter().map(|f| f.seg.clone()).chain([seg.clone()]).collect(),
        });
        if container {
            self.stack.push(Frame { seg, next: 0, object: first == b'{' });
        }
        Ok(hit)
    }
}
