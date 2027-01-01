//! Tujuh kriteria irisan pertama Fase 1. Dijalankan `cargo test` dan tombol
//! "Uji 7 kriteria" di HP, memakai kode yang sama dengan aplikasi.

use crate::{hash, restore, save, Child, Format, Index, Patch};
use std::fs::{self, File};
use std::io;
use std::path::Path;

type Check = Result<(), String>;

fn ensure(ok: bool, what: &str) -> io::Result<()> {
    ok.then_some(()).ok_or_else(|| io::Error::new(io::ErrorKind::Other, what.to_string()))
}

fn all(ix: &Index, p: &Path, parent: Option<u64>, page: usize) -> io::Result<Vec<Child>> {
    let mut out = Vec::new();
    loop {
        let (c, more) = ix.children(File::open(p)?, parent, out.len() as u64, page)?;
        ensure(c.len() <= page, "halaman melebihi limit")?;
        out.extend(c);
        if !more {
            return Ok(out);
        }
    }
}

fn open(p: &Path, f: Format) -> io::Result<Index> {
    // Ambang kecil agar jalur indeks ikut teruji.
    Ok(Index::open(File::open(p)?, f, 64)?.1)
}

fn record(i: usize) -> String {
    format!("{{\"id\": {i},\"big\":9007199254740993 , \"tags\":[\"a\\\"]\",{{\"deep\":[{i},true,null]}}],\"s\":\"é {{[\"}}")
}

/// Edit angka `id` pada elemen ke-`n`, simpan, periksa, lalu pulihkan.
fn edit(dir: &Path, p: &Path, f: Format, items: Option<u64>, n: usize) -> io::Result<()> {
    let ix = open(p, f)?;
    let before = fs::read(p)?;
    let list = all(&ix, p, items, 1000)?;
    let id = all(&ix, p, Some(list[n].start), 10)?.remove(0);
    let patch = Patch { start: id.start, end: id.end, bytes: b"-42".to_vec() };
    let mut file = File::options().read(true).write(true).open(p)?;
    save(&mut file, &dir.join("work"), f, &[patch.clone()], hash(before.as_slice())?)?;

    let after = fs::read(p)?;
    let (s, e) = (patch.start as usize, patch.end as usize);
    ensure(after[..s] == before[..s], "byte sebelum edit berubah")?;
    ensure(&after[s..s + 3] == b"-42", "nilai baru tidak tertulis")?;
    ensure(after[s + 3..] == before[e..], "byte sesudah edit berubah")?;
    let new = open(p, f)?;
    let now = all(&new, p, items, 1000)?;
    ensure(now.len() == list.len(), "jumlah elemen berubah")?;
    for (i, (a, b)) in list.iter().zip(&now).enumerate() {
        let same = before[a.start as usize..a.end as usize] == after[b.start as usize..b.end as usize];
        ensure(same == (i != n), "elemen lain ikut berubah")?;
    }
    restore(&mut file, &dir.join("work"))?;
    ensure(fs::read(p)? == before, "pemulihan tidak identik")
}

pub fn selftest(dir: &Path) -> Vec<(&'static str, Check)> {
    let _ = fs::remove_dir_all(dir);
    let json = dir.join("t.json");
    let jsonl = dir.join("t.jsonl");
    let records: Vec<String> = (0..2500).map(record).collect();
    let setup = fs::create_dir_all(dir)
        .and_then(|_| fs::write(&json, format!("{{ \"items\": [{}] }}", records.join(",\n "))))
        .and_then(|_| fs::write(&jsonl, records.join("\r\n") + "\n"));
    if let Err(e) = setup {
        return vec![("persiapan", Err(e.to_string()))];
    }
    let items = || -> io::Result<(Index, u64)> {
        let ix = open(&json, Format::Json)?;
        let root = all(&ix, &json, None, 1)?.remove(0);
        let items = all(&ix, &json, Some(root.start), 1)?.remove(0);
        Ok((ix, items.start))
    };
    let paging = || -> io::Result<()> {
        let (ix, at) = items()?;
        let full = all(&ix, &json, Some(at), 5000)?;
        ensure(full.len() == 2500, "jumlah elemen salah")?;
        for page in [7, 100, 999] {
            ensure(all(&ix, &json, Some(at), page)? == full, "pagination tidak konsisten")?;
        }
        // Loncat ke tengah, lalu periksa object dan array bersarang.
        let (mid, _) = ix.children(File::open(&json)?, Some(at), 2001, 3)?;
        ensure(mid == full[2001..2004], "loncat halaman salah")?;
        let fields = all(&ix, &json, Some(full[2001].start), 1)?;
        ensure(fields == all(&ix, &json, Some(full[2001].start), 100)?, "object bersarang")?;
        let tags = all(&ix, &json, Some(fields[2].start), 1)?;
        ensure(tags.len() == 2 && tags[1].kind == 'o', "array bersarang")
    };
    let lazy = || -> io::Result<()> {
        let (ix, at) = items()?;
        let (page, more) = ix.children(File::open(&json)?, Some(at), 0, 100)?;
        ensure(page.len() == 100 && more, "memuat lebih dari satu halaman")
    };
    let single = || -> io::Result<()> {
        let (_, at) = items()?;
        edit(dir, &json, Format::Json, Some(at), 1234)
    };
    let lines = || edit(dir, &jsonl, Format::JsonLines, None, 1500);
    let run = |r: io::Result<()>| r.map_err(|e| e.to_string());
    let edited = run(single());
    vec![
        ("1 pagination konsisten", run(paging())),
        ("2 expand tidak memuat semua", run(lazy())),
        ("3 hanya nilai terpilih berubah", edited.clone()),
        ("4 patch menjaga byte asli", edited.clone()),
        ("5 backup dapat dipulihkan", edited.clone()),
        ("6 perbandingan byte", edited),
        ("7 JSONL record lain utuh", run(lines())),
    ]
}
