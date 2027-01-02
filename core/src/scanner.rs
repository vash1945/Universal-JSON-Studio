//! Validator JSON inkremental (RFC 8259). Menerima potongan byte berukuran
//! apa pun; memori hanya tumbuh mengikuti kedalaman dan jumlah container besar.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Unexpected,
    UnexpectedEof,
    BadEscape,
    BadUtf8,
    ControlChar,
    TooDeep,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Error {
    pub kind: Kind,
    /// Offset byte dari awal file.
    pub offset: u64,
    /// Mulai dari 1.
    pub line: u64,
    /// Kolom dalam byte, mulai dari 1.
    pub column: u64,
}

/// Rentang byte [start, end) sebuah object/array.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    pub start: u64,
    pub end: u64,
    pub depth: u32,
    pub is_object: bool,
    /// Jumlah anak langsung.
    pub count: u64,
    /// Posisi anak ke-1000, 2000, ... (object: posisi key).
    pub checkpoints: Vec<u64>,
}

pub const STEP: u64 = 1000;

struct Frame {
    is_object: bool,
    start: u64,
    count: u64,
    checkpoints: Vec<u64>,
}

impl Frame {
    fn member(&mut self, at: u64) {
        if self.count > 0 && self.count % STEP == 0 {
            self.checkpoints.push(at);
        }
        self.count += 1;
    }
}

pub const MAX_DEPTH: usize = 10_000;

#[derive(Clone, Copy)]
enum Num { Minus, Zero, Int, Dot, Frac, Exp, ExpSign, ExpDigit }

#[derive(Clone, Copy)]
enum State {
    Value,
    ValueOrClose,
    KeyOrClose,
    Key,
    Colon,
    After,
    Str { key: bool },
    Esc { key: bool },
    Hex { key: bool, left: u8 },
    Utf8 { key: bool, left: u8, lo: u8, hi: u8 },
    Number(Num),
    Literal(&'static [u8]),
}

pub struct Scanner {
    state: State,
    stack: Vec<Frame>,
    offset: u64,
    line: u64,
    line_start: u64,
    min_span: u64,
    pub values: u64,
    pub max_depth: usize,
    pub spans: Vec<Span>,
    /// Akhir nilai utuh terakhir dan kedalamannya saat itu.
    safe: Option<(u64, usize)>,
}

impl Scanner {
    /// `min_span`: hanya container sebesar ini (byte) yang masuk indeks.
    pub fn new(min_span: u64) -> Self {
        Self::at(min_span, 0, 1)
    }

    pub(crate) fn at(min_span: u64, offset: u64, line: u64) -> Self {
        Scanner {
            state: State::Value,
            stack: Vec::new(),
            offset,
            line,
            line_start: offset,
            min_span,
            values: 0,
            max_depth: 0,
            spans: Vec::new(),
            safe: None,
        }
    }

    pub fn feed(&mut self, chunk: &[u8]) -> Result<(), Error> {
        let mut i = 0;
        while i < chunk.len() {
            // Jalur cepat: isi string ASCII biasa.
            if let State::Str { .. } = self.state {
                let n = chunk[i..]
                    .iter()
                    .position(|&b| b == b'"' || b == b'\\' || !(0x20..0x80).contains(&b))
                    .unwrap_or(chunk.len() - i);
                i += n;
                self.offset += n as u64;
                if i == chunk.len() {
                    break;
                }
            }
            self.step(chunk[i])?;
            self.offset += 1;
            i += 1;
        }
        Ok(())
    }

    pub fn finish(&mut self) -> Result<(), Error> {
        if let State::Number(n) = self.state {
            if !matches!(n, Num::Zero | Num::Int | Num::Frac | Num::ExpDigit) {
                return Err(self.error(Kind::UnexpectedEof));
            }
            self.state = State::After;
        }
        match self.state {
            State::After if self.stack.is_empty() => Ok(()),
            _ => Err(self.error(Kind::UnexpectedEof)),
        }
    }

    /// Titik potong aman dan kurung penutup yang diperlukan di sana.
    pub fn salvage(&self) -> Option<(u64, String)> {
        let (end, depth) = self.safe?;
        let closers = self.stack[..depth].iter().rev().map(|f| if f.is_object { '}' } else { ']' }).collect();
        Some((end, closers))
    }

    fn error(&self, kind: Kind) -> Error {
        Error {
            kind,
            offset: self.offset,
            line: self.line,
            column: self.offset - self.line_start + 1,
        }
    }

    fn open(&mut self, is_object: bool) -> Result<(), Error> {
        if self.stack.len() == MAX_DEPTH {
            return Err(self.error(Kind::TooDeep));
        }
        self.stack.push(Frame { is_object, start: self.offset, count: 0, checkpoints: Vec::new() });
        self.max_depth = self.max_depth.max(self.stack.len());
        self.state = if is_object { State::KeyOrClose } else { State::ValueOrClose };
        Ok(())
    }

    fn close(&mut self, is_object: bool) -> Result<(), Error> {
        match self.stack.pop() {
            Some(Frame { is_object: o, start, count, checkpoints }) if o == is_object => {
                let end = self.offset + 1;
                if end - start >= self.min_span {
                    self.spans.push(Span { start, end, depth: self.stack.len() as u32, is_object, count, checkpoints });
                }
                self.state = State::After;
                self.safe = Some((end, self.stack.len()));
                Ok(())
            }
            _ => Err(self.error(Kind::Unexpected)),
        }
    }

    fn step(&mut self, b: u8) -> Result<(), Error> {
        use State::*;
        let ws = matches!(b, b' ' | b'\t' | b'\r' | b'\n');
        match self.state {
            Value | ValueOrClose => match b {
                _ if ws => {}
                b']' if matches!(self.state, ValueOrClose) => return self.close(false),
                _ => {
                    self.values += 1;
                    let at = self.offset;
                    if let Some(f) = self.stack.last_mut().filter(|f| !f.is_object) {
                        f.member(at);
                    }
                    match b {
                        b'{' => return self.open(true),
                        b'[' => return self.open(false),
                        b'"' => self.state = Str { key: false },
                        b'-' => self.state = Number(Num::Minus),
                        b'0' => self.state = Number(Num::Zero),
                        b'1'..=b'9' => self.state = Number(Num::Int),
                        b't' => self.state = Literal(b"rue"),
                        b'f' => self.state = Literal(b"alse"),
                        b'n' => self.state = Literal(b"ull"),
                        _ => return Err(self.error(Kind::Unexpected)),
                    }
                }
            },
            KeyOrClose | Key => match b {
                _ if ws => {}
                b'"' => {
                    let at = self.offset;
                    if let Some(f) = self.stack.last_mut() {
                        f.member(at);
                    }
                    self.state = Str { key: true };
                }
                b'}' if matches!(self.state, KeyOrClose) => return self.close(true),
                _ => return Err(self.error(Kind::Unexpected)),
            },
            Colon => match b {
                _ if ws => {}
                b':' => self.state = Value,
                _ => return Err(self.error(Kind::Unexpected)),
            },
            After => match (b, self.stack.last().map(|f| f.is_object)) {
                _ if ws => {}
                (b',', Some(true)) => self.state = Key,
                (b',', Some(false)) => self.state = Value,
                (b'}', _) => return self.close(true),
                (b']', _) => return self.close(false),
                _ => return Err(self.error(Kind::Unexpected)),
            },
            Str { key } => match b {
                b'"' => {
                    self.state = if key { Colon } else { After };
                    if !key {
                        self.safe = Some((self.offset + 1, self.stack.len()));
                    }
                }
                b'\\' => self.state = Esc { key },
                0x00..=0x1F => return Err(self.error(Kind::ControlChar)),
                0x20..=0x7F => {}
                _ => {
                    let (left, lo, hi) = match b {
                        0xC2..=0xDF => (1, 0x80, 0xBF),
                        0xE0 => (2, 0xA0, 0xBF),
                        0xE1..=0xEC | 0xEE..=0xEF => (2, 0x80, 0xBF),
                        0xED => (2, 0x80, 0x9F),
                        0xF0 => (3, 0x90, 0xBF),
                        0xF1..=0xF3 => (3, 0x80, 0xBF),
                        0xF4 => (3, 0x80, 0x8F),
                        _ => return Err(self.error(Kind::BadUtf8)),
                    };
                    self.state = Utf8 { key, left, lo, hi };
                }
            },
            Utf8 { key, left, lo, hi } => {
                if b < lo || b > hi {
                    return Err(self.error(Kind::BadUtf8));
                }
                self.state = if left == 1 {
                    Str { key }
                } else {
                    Utf8 { key, left: left - 1, lo: 0x80, hi: 0xBF }
                };
            }
            Esc { key } => match b {
                b'"' | b'\\' | b'/' | b'b' | b'f' | b'n' | b'r' | b't' => self.state = Str { key },
                b'u' => self.state = Hex { key, left: 4 },
                _ => return Err(self.error(Kind::BadEscape)),
            },
            Hex { key, left } => {
                if !b.is_ascii_hexdigit() {
                    return Err(self.error(Kind::BadEscape));
                }
                self.state = if left == 1 { Str { key } } else { Hex { key, left: left - 1 } };
            }
            Literal(rest) => {
                if b != rest[0] {
                    return Err(self.error(Kind::Unexpected));
                }
                self.state = if rest.len() == 1 { After } else { Literal(&rest[1..]) };
                if rest.len() == 1 {
                    self.safe = Some((self.offset + 1, self.stack.len()));
                }
            }
            Number(n) => {
                let next = match (n, b) {
                    (Num::Minus, b'0') => Some(Num::Zero),
                    (Num::Minus, b'1'..=b'9') | (Num::Int, b'0'..=b'9') => Some(Num::Int),
                    (Num::Zero | Num::Int, b'.') => Some(Num::Dot),
                    (Num::Dot | Num::Frac, b'0'..=b'9') => Some(Num::Frac),
                    (Num::Zero | Num::Int | Num::Frac, b'e' | b'E') => Some(Num::Exp),
                    (Num::Exp, b'+' | b'-') => Some(Num::ExpSign),
                    (Num::Exp | Num::ExpSign | Num::ExpDigit, b'0'..=b'9') => Some(Num::ExpDigit),
                    _ => None,
                };
                match next {
                    Some(n) => self.state = Number(n),
                    None if matches!(n, Num::Zero | Num::Int | Num::Frac | Num::ExpDigit) => {
                        // Angka selesai; proses ulang byte ini.
                        // Hanya angka yang diikuti pemisah sah yang dianggap utuh.
                        if matches!(b, b',' | b'}' | b']' | b' ' | b'\t' | b'\r' | b'\n') {
                            self.safe = Some((self.offset, self.stack.len()));
                        }
                        self.state = After;
                        return self.step(b);
                    }
                    None => return Err(self.error(Kind::Unexpected)),
                }
            }
        }
        // Newline di luar string adalah satu-satunya newline yang sah.
        if b == b'\n' {
            self.line += 1;
            self.line_start = self.offset + 1;
        }
        Ok(())
    }
}
