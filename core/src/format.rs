//! Pretty Print dan Minify: hanya whitespace di luar string yang berubah.

use std::io::{self, BufRead, BufReader, Read, Write};

#[derive(Clone, Copy, Default)]
struct Text {
    inside: bool,
    escaped: bool,
}

impl Text {
    /// True bila byte ini bagian dari string (termasuk tanda kutipnya).
    fn feed(&mut self, b: u8) -> bool {
        if self.inside {
            if !self.escaped && b == b'"' {
                self.inside = false;
            }
            self.escaped = !self.escaped && b == b'\\';
            return true;
        }
        self.inside = b == b'"';
        self.inside
    }
}

fn bytes<R: Read>(src: R) -> impl Iterator<Item = io::Result<u8>> {
    BufReader::with_capacity(64 * 1024, src).bytes()
}

/// Input harus sudah tervalidasi. `lines` = .jsonl (hanya minify).
pub fn reformat<R: Read, W: Write>(src: R, out: &mut W, pretty: bool, lines: bool) -> io::Result<()> {
    let mut src = BufReader::with_capacity(64 * 1024, src);
    // BOM dan newline penutup file dipertahankan.
    if src.fill_buf()?.starts_with(&[0xEF, 0xBB, 0xBF]) {
        out.write_all(&[0xEF, 0xBB, 0xBF])?;
        src.consume(3);
    }
    let mut text = Text::default();
    let (mut depth, mut open, mut newline, mut cr) = (0usize, false, false, false);
    fn indent<W: Write>(out: &mut W, depth: usize) -> io::Result<()> {
        out.write_all(b"\n")?;
        for _ in 0..depth {
            out.write_all(b"  ")?;
        }
        Ok(())
    }
    for b in src.bytes() {
        let b = b?;
        let in_string = text.inside || b == b'"';
        if !in_string && matches!(b, b' ' | b'\t' | b'\r' | b'\n') {
            if b == b'\r' {
                cr = true;
            }
            if b == b'\n' {
                // Di .jsonl newline memisahkan record.
                if lines {
                    out.write_all(if cr { b"\r\n" } else { b"\n" })?;
                }
                newline = true;
                cr = false;
            }
            continue;
        }
        newline = false;
        let close = !in_string && matches!(b, b'}' | b']');
        if pretty && open && !close {
            indent(out, depth)?;
        }
        if close {
            depth -= 1;
            if pretty && !open {
                indent(out, depth)?;
            }
        }
        open = false;
        out.write_all(&[b])?;
        text.feed(b);
        if !in_string {
            match b {
                b'{' | b'[' => {
                    depth += 1;
                    open = true;
                }
                b',' if pretty => indent(out, depth)?,
                b':' if pretty => out.write_all(b" ")?,
                _ => {}
            }
        }
    }
    if newline && !lines {
        out.write_all(b"\n")?;
    }
    out.flush()
}

/// Bukti bahwa kedua file hanya berbeda pada whitespace (dan, untuk .jsonl,
/// pemisah record tetap sama).
pub fn same_tokens<A: Read, B: Read>(a: A, b: B, lines: bool) -> io::Result<bool> {
    fn next(it: &mut impl Iterator<Item = io::Result<u8>>, text: &mut Text, lines: bool) -> io::Result<Option<u8>> {
        for b in it {
            let b = b?;
            if text.feed(b) || !(matches!(b, b' ' | b'\t' | b'\r') || (b == b'\n' && !lines)) {
                return Ok(Some(b));
            }
        }
        Ok(None)
    }
    let (mut a, mut b) = (bytes(a), bytes(b));
    let (mut ta, mut tb) = (Text::default(), Text::default());
    loop {
        match (next(&mut a, &mut ta, lines)?, next(&mut b, &mut tb, lines)?) {
            (None, None) => return Ok(true),
            (x, y) if x == y => {}
            _ => return Ok(false),
        }
    }
}
