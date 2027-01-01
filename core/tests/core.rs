use std::io::{Cursor, Read};
use ujs_core::*;

/// Reader yang hanya memberi 1 byte per panggilan.
struct OneByte<'a>(&'a [u8]);
impl Read for OneByte<'_> {
    fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
        let n = self.0.len().min(b.len()).min(1);
        b[..n].copy_from_slice(&self.0[..n]);
        self.0 = &self.0[n..];
        Ok(n)
    }
}

fn json(s: &[u8]) -> Report {
    scan(s, Format::Json, 0).unwrap()
}
fn jsonl(s: &[u8]) -> Report {
    scan(s, Format::JsonLines, u64::MAX).unwrap()
}

#[test]
fn valid_json_semua_tipe() {
    for s in [
        r#"{"a":[1,-2.5e+3,0,true,false,null,"é 😀 \u00e9"],"b":{}}"#,
        "[]", "  12  ", "\"x\"", "null", "\u{feff}{\"a\":1}",
    ] {
        assert!(json(s.as_bytes()).is_valid(), "{s}");
    }
}

#[test]
fn invalid_json() {
    for s in [
        "", "{", "[1,]", "{\"a\":1,}", "01", "1.", "-", "+1", "NaN", "{'a':1}",
        "[1] [2]", "1}", "\"\t\"", "\"\\x\"", "{\"a\" 1}", "[1}", "tru",
    ] {
        assert!(!json(s.as_bytes()).is_valid(), "{s:?}");
    }
    assert_eq!(json(b"\"\xC0\xAF\"").errors[0].kind, Kind::BadUtf8);
}

#[test]
fn lokasi_error() {
    let e = json(b"{\n  \"a\": 1,\n  b\n}").errors[0];
    assert_eq!((e.line, e.column, e.offset), (3, 3, 14));
}

#[test]
fn potongan_satu_byte_sama_hasilnya() {
    let s = "{\"k\":[\"é\\n\",12.5,true]}".as_bytes();
    let a = scan(OneByte(s), Format::Json, 0).unwrap();
    let b = json(s);
    assert!(a.is_valid());
    assert_eq!((a.values, a.spans, a.bytes), (b.values, b.spans, b.bytes));
}

#[test]
fn sepuluh_kriteria() {
    let dir = std::env::temp_dir().join("ujs-selftest");
    for (name, result) in selftest(&dir) {
        assert!(result.is_ok(), "{name}: {result:?}");
    }
}

#[test]
fn jsonl_bukan_json() {
    let s = b"{\"a\":1}\r\n[2]\n3\n";
    let r = jsonl(s);
    assert!(r.is_valid());
    assert_eq!(r.records, 3);
    assert!(!json(s).is_valid());
}

#[test]
fn jsonl_error_terisolasi_per_baris() {
    let r = jsonl(b"{\"a\":1}\n{rusak\n\n{\"a\":2}\n{\n}");
    assert_eq!(r.records, 6);
    let lines: Vec<u64> = r.errors.iter().map(|e| e.line).collect();
    assert_eq!(lines, [2, 3, 5, 6]);
}

#[test]
fn jsonl_checkpoint_baris() {
    let r = jsonl("1\n".repeat(2500).as_bytes());
    assert_eq!(r.line_checkpoints, [0, 2000, 4000]);
}

fn patch(src: &str, format: Format, p: &[(u64, u64, &str)]) -> std::io::Result<String> {
    let patches: Vec<Patch> = p
        .iter()
        .map(|&(start, end, s)| Patch { start, end, bytes: s.into() })
        .collect();
    let mut out = Vec::new();
    apply_patches(&mut Cursor::new(src.as_bytes()), &mut out, format, &patches)?;
    Ok(String::from_utf8(out).unwrap())
}

#[test]
fn patch_menjaga_byte_lain() {
    let src = "{ \"z\" : 1,\n  \"a\":9007199254740993 }";
    let out = patch(src, Format::Json, &[(8, 9, "\"dua\"")]).unwrap();
    assert_eq!(out, "{ \"z\" : \"dua\",\n  \"a\":9007199254740993 }");
}

#[test]
fn patch_ditolak() {
    assert!(patch("[1,2]", Format::Json, &[(1, 2, "x")]).is_err());
    assert!(patch("[1,2]", Format::Json, &[(1, 4, "0"), (3, 4, "0")]).is_err());
    assert!(patch("[1,2]", Format::Json, &[(9, 10, "0")]).is_err());
    assert!(patch("1\n", Format::JsonLines, &[(0, 1, "[\n]")]).is_err());
}

#[test]
fn record_rusak_dan_lintas_checkpoint() {
    let src = format!("{}{{rusak\n[1]\n", "7\n".repeat(1005));
    let (_, ix) = Index::open(src.as_bytes(), Format::JsonLines, 64).unwrap();
    let (page, more) = ix.children(Cursor::new(src.as_bytes()), None, 1004, 5).unwrap();
    assert_eq!(page.iter().map(|c| c.kind).collect::<String>(), "nxa");
    assert!(!more);
}

#[test]
fn teks_di_batas_jendela_string_raksasa() {
    for pad in 65_500..65_560 {
        let src = format!("[\"{}JaRuM{}\"]", "a".repeat(pad), "b".repeat(70_000));
        let (_, ix) = Index::open(src.as_bytes(), Format::Json, 64).unwrap();
        let q = Query { text: "jarum".into(), in_value: true, ..Default::default() };
        let mut s = Searcher::new(Cursor::new(src.as_bytes()), q, Default::default()).unwrap();
        let mut found = 0;
        while !s.done {
            found += s.step(&ix, 10, 1000).unwrap().len();
        }
        assert_eq!(found, 1, "{pad}");
    }
}
