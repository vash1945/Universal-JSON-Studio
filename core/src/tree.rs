//! Daftar anak per halaman. Container besar dilompati memakai indeks, jadi
//! yang dibaca hanya sekitar halaman yang diminta.

use crate::{scan, Format, Report, Scanner, Span, STEP};
use std::collections::HashMap;
use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom};

const PREVIEW: usize = 200;
const KEY_MAX: usize = 4096;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Child {
    /// Teks key asli (termasuk tanda kutip); None untuk elemen array/record.
    pub key: Option<Vec<u8>>,
    pub start: u64,
    pub end: u64,
    /// o=object a=array s=string n=number b=boolean z=null x=record JSONL rusak
    pub kind: char,
    pub preview: Vec<u8>,
    pub truncated: bool,
}

pub struct Index {
    pub format: Format,
    big: HashMap<u64, Span>,
    pub(crate) lines: Vec<u64>,
    pub(crate) records: u64,
    pub(crate) has_errors: bool,
}

pub(crate) struct Cur<R: Read + Seek> {
    pub(crate) r: BufReader<R>,
    pub(crate) pos: u64,
}

impl<R: Read + Seek> Cur<R> {
    pub(crate) fn peek(&mut self) -> io::Result<Option<u8>> {
        Ok(self.r.fill_buf()?.first().copied())
    }
    pub(crate) fn bump(&mut self) {
        self.r.consume(1);
        self.pos += 1;
    }
    pub(crate) fn seek(&mut self, to: u64) -> io::Result<()> {
        self.r.seek_relative(to as i64 - self.pos as i64)?;
        self.pos = to;
        Ok(())
    }
    pub(crate) fn skip_while(&mut self, set: &[u8]) -> io::Result<Option<u8>> {
        while let Some(b) = self.peek()? {
            if !set.contains(&b) {
                return Ok(Some(b));
            }
            self.bump();
        }
        Ok(None)
    }
    pub(crate) fn string(&mut self, mut keep: Option<&mut Vec<u8>>) -> io::Result<()> {
        let (mut escaped, mut first) = (false, true);
        while let Some(b) = self.peek()? {
            self.bump();
            if let Some(k) = keep.as_deref_mut().filter(|k| k.len() < KEY_MAX) {
                k.push(b);
            }
            if !first && !escaped && b == b'"' {
                return Ok(());
            }
            escaped = !escaped && b == b'\\';
            first = false;
        }
        Ok(())
    }
}

pub(crate) const WS: &[u8] = b" \t\r\n";

impl Index {
    pub fn open<R: Read>(src: R, format: Format, min_span: u64) -> io::Result<(Report, Index)> {
        let mut r = scan(src, format, min_span)?;
        let index = Index {
            format,
            big: std::mem::take(&mut r.spans).into_iter().map(|s| (s.start, s)).collect(),
            lines: std::mem::take(&mut r.line_checkpoints),
            records: r.records,
            has_errors: r.error_count > 0,
        };
        Ok((r, index))
    }

    fn skip_value<R: Read + Seek>(&self, c: &mut Cur<R>) -> io::Result<u64> {
        let mut depth = 0u32;
        loop {
            match c.peek()? {
                Some(b'"') => c.string(None)?,
                Some(b'{' | b'[') => match self.big.get(&c.pos) {
                    Some(s) => c.seek(s.end)?,
                    None => {
                        depth += 1;
                        c.bump();
                        continue;
                    }
                },
                Some(b'}' | b']') => {
                    depth -= 1;
                    c.bump();
                }
                Some(_) if depth > 0 => {
                    c.bump();
                    continue;
                }
                Some(_) => {
                    while !matches!(c.peek()?, None | Some(b',' | b'}' | b']' | b' ' | b'\t' | b'\r' | b'\n')) {
                        c.bump();
                    }
                }
                None => return Ok(c.pos),
            }
            if depth == 0 {
                return Ok(c.pos);
            }
        }
    }

    fn child<R: Read + Seek>(&self, c: &mut Cur<R>, key: Option<Vec<u8>>) -> io::Result<Child> {
        let start = c.pos;
        let first = c.peek()?.unwrap_or(0);
        let end = self.skip_value(c)?;
        let kind = match first {
            b'{' => 'o',
            b'[' => 'a',
            b'"' => 's',
            b't' | b'f' => 'b',
            b'n' => 'z',
            _ => 'n',
        };
        let mut preview = Vec::new();
        if !matches!(kind, 'o' | 'a') {
            c.seek(start)?;
            (&mut c.r).take((end - start).min(PREVIEW as u64)).read_to_end(&mut preview)?;
            c.pos += preview.len() as u64;
            c.seek(end)?;
        }
        Ok(Child { key, start, end, kind, truncated: end - start > PREVIEW as u64, preview })
    }

    /// `parent` None = akar (.json: nilai akar; .jsonl: daftar record).
    /// Mengembalikan halaman dan apakah masih ada anak berikutnya.
    pub fn children<R: Read + Seek>(
        &self,
        mut src: R,
        parent: Option<u64>,
        offset: u64,
        limit: usize,
    ) -> io::Result<(Vec<Child>, bool)> {
        src.seek(SeekFrom::Start(0))?;
        let mut c = Cur { r: BufReader::new(src), pos: 0 };
        let mut out = Vec::new();
        let Some(p) = parent else {
            return match self.format {
                Format::Json => {
                    if c.peek()? == Some(0xEF) {
                        c.seek(3)?;
                    }
                    c.skip_while(WS)?;
                    if offset == 0 {
                        out.push(self.child(&mut c, None)?);
                    }
                    Ok((out, false))
                }
                Format::JsonLines => self.records(c, offset, limit),
            };
        };
        c.seek(p)?;
        let object = c.peek()? == Some(b'{');
        c.bump();
        let mut i = 0;
        if let Some(s) = self.big.get(&p) {
            let k = ((offset / STEP) as usize).min(s.checkpoints.len());
            if k > 0 {
                c.seek(s.checkpoints[k - 1])?;
                i = k as u64 * STEP;
            }
        }
        loop {
            match c.skip_while(b" \t\r\n,")? {
                None | Some(b'}' | b']') => return Ok((out, false)),
                _ if out.len() == limit => return Ok((out, true)),
                _ => {}
            }
            let mut key = None;
            if object {
                let mut k = Vec::new();
                c.string(Some(&mut k))?;
                key = Some(k);
                c.skip_while(b" \t\r\n:")?;
            }
            if i < offset {
                self.skip_value(&mut c)?;
            } else {
                out.push(self.child(&mut c, key)?);
            }
            i += 1;
        }
    }

    fn records<R: Read + Seek>(&self, mut c: Cur<R>, offset: u64, limit: usize) -> io::Result<(Vec<Child>, bool)> {
        let mut out = Vec::new();
        let mut i = offset / STEP * STEP;
        if offset < self.records {
            c.seek(self.lines[(offset / STEP) as usize])?;
        }
        while offset < self.records && i < self.records && out.len() < limit {
            let line = c.pos;
            if i >= offset {
                let valid = !self.has_errors || self.line_valid(&mut c)?;
                c.seek(line)?;
                if valid {
                    c.skip_while(b" \t\r")?;
                    out.push(self.child(&mut c, None)?);
                } else {
                    self.skip_line(&mut c)?;
                    out.push(Child { key: None, start: line, end: c.pos, kind: 'x', preview: Vec::new(), truncated: false });
                    i += 1;
                    continue;
                }
            }
            self.skip_line(&mut c)?;
            i += 1;
        }
        Ok((out, offset + (limit as u64) < self.records))
    }

    pub(crate) fn skip_line<R: Read + Seek>(&self, c: &mut Cur<R>) -> io::Result<()> {
        c.skip_while(b" \t\r")?;
        if let Some(s) = self.big.get(&c.pos) {
            c.seek(s.end)?;
        }
        while let Some(b) = c.peek()? {
            c.bump();
            if b == b'\n' {
                break;
            }
        }
        Ok(())
    }

    pub(crate) fn line_valid<R: Read + Seek>(&self, c: &mut Cur<R>) -> io::Result<bool> {
        let mut sc = Scanner::new(u64::MAX);
        while let Some(b) = c.peek()? {
            c.bump();
            if b == b'\n' {
                break;
            }
            if sc.feed(&[b]).is_err() {
                return Ok(false);
            }
        }
        Ok(sc.finish().is_ok())
    }
}
