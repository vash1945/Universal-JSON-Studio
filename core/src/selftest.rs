//! Tujuh kriteria irisan pertama Fase 1. Dijalankan `cargo test` dan tombol
//! "Uji 7 kriteria" di HP, memakai kode yang sama dengan aplikasi.

use crate::{hash, restore, save, Child, Format, Hit, Index, Patch, Query, Searcher};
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

fn find(ix: &Index, p: &Path, text: &str, types: &str, drafts: &[(u64, &str)], batch: usize) -> io::Result<Vec<Hit>> {
    let q = Query { text: text.into(), in_key: true, in_value: true, types: types.into(), keys: Vec::new() };
    let drafts = drafts.iter().map(|&(at, v)| (at, v.into())).collect();
    let mut s = Searcher::new(File::open(p)?, q, drafts)?;
    let mut out = Vec::new();
    while !s.done {
        let hits = s.step(ix, batch, 4096)?;
        ensure(hits.len() <= batch, "batch melebihi limit")?;
        out.extend(hits);
    }
    Ok(out)
}

/// Semua node menurut Tree View, sebagai pembanding independen.
fn walk(ix: &Index, p: &Path, parent: Option<u64>, out: &mut Vec<(u64, char)>) -> io::Result<()> {
    for c in all(ix, p, parent, 500)? {
        out.push((c.start, c.kind));
        if matches!(c.kind, 'o' | 'a') {
            walk(ix, p, Some(c.start), out)?;
        }
    }
    Ok(())
}

fn starts(hits: &[Hit]) -> Vec<(u64, char)> {
    hits.iter().map(|h| (h.chain.last().unwrap().start, h.kind)).collect()
}

/// Jalur hasil harus bisa ditelusuri ulang lewat Tree View.
fn reachable(ix: &Index, p: &Path, hit: &Hit) -> io::Result<()> {
    let mut parent = None;
    for seg in &hit.chain {
        let (c, _) = ix.children(File::open(p)?, parent, seg.index, 1)?;
        ensure(c.first().is_some_and(|c| c.start == seg.start && c.key == seg.key), "lokasi salah")?;
        parent = Some(seg.start);
    }
    Ok(())
}

const N: usize = 1200;

fn accuracy(p: &Path, f: Format) -> io::Result<()> {
    let ix = open(p, f)?;
    let mut tree = Vec::new();
    walk(&ix, p, None, &mut tree)?;
    for batch in [1, 97, 5000] {
        ensure(starts(&find(&ix, p, "", "", &[], batch)?) == tree, "ada duplikat atau terlewat")?;
    }
    // Jumlah diketahui dari cara data dibuat.
    for (text, want) in [("deep", N), ("é {[", N), ("É {[", N), ("a\"]", N), ("😀", N), ("9007199254740993", N), ("tidak-ada", 0)] {
        let hits = find(&ix, p, text, "", &[], 100)?;
        ensure(hits.len() == want, &format!("'{text}': {} hasil, seharusnya {want}", hits.len()))?;
        for h in hits.iter().step_by(199) {
            reachable(&ix, p, h)?;
        }
    }
    Ok(())
}

fn types(p: &Path, f: Format) -> io::Result<()> {
    let ix = open(p, f)?;
    // Per record: 3 string, 3 number, 2 boolean, 2 null, 3 object, 2 array.
    let extra = (f == Format::Json) as usize;
    for (t, want) in [("s", 3 * N), ("n", 3 * N), ("b", 2 * N), ("z", 2 * N), ("o", 3 * N), ("a", 2 * N + extra)] {
        let hits = find(&ix, p, "", t, &[], 500)?;
        ensure(hits.len() == want, &format!("tipe {t}: {} hasil, seharusnya {want}", hits.len()))?;
        ensure(hits.iter().all(|h| t.starts_with(h.kind)), "tipe salah")?;
    }
    Ok(())
}

fn consistency(dir: &Path, p: &Path, f: Format) -> io::Result<()> {
    let ix = open(p, f)?;
    let before = fs::read(p)?;
    let target = find(&ix, p, "é {[", "", &[], 500)?.swap_remove(1100);
    let seg = target.chain.last().unwrap().clone();
    let old_end = all(&ix, p, Some(target.chain[target.chain.len() - 2].start), 50)?
        .into_iter()
        .find(|c| c.start == seg.start)
        .map(|c| c.end)
        .unwrap_or(0);
    // Draft belum disimpan: pencarian sudah melihat nilai baru.
    let draft = [(seg.start, "\"nilai-baru-panjang\"")];
    let hits = find(&ix, p, "nilai-baru", "", &draft, 10)?;
    ensure(hits.len() == 1 && hits[0].chain == target.chain, "draft tidak ditemukan")?;
    // Setelah disimpan posisi byte bergeser; cari ulang harus tetap tepat.
    let patch = Patch { start: seg.start, end: old_end, bytes: draft[0].1.into() };
    let mut file = File::options().read(true).write(true).open(p)?;
    save(&mut file, &dir.join("work"), f, &[patch], hash(before.as_slice())?)?;
    let new = open(p, f)?;
    let hits = find(&new, p, "nilai-baru", "", &[], 10)?;
    ensure(hits.len() == 1, "nilai tersimpan tidak ditemukan")?;
    reachable(&new, p, &hits[0])?;
    let path = |h: &Hit| h.chain.iter().map(|s| (s.index, s.key.clone())).collect::<Vec<_>>();
    ensure(path(&hits[0]) == path(&target), "jalur berubah")?;
    // Hasil sesudah titik edit juga harus tetap benar.
    let last = find(&new, p, "é {[", "", &[], 500)?.pop().unwrap();
    reachable(&new, p, &last)?;
    restore(&mut file, &dir.join("work"))
}

/// (jumlah, hasil) untuk beberapa key; `sort` = Some(menurun).
fn collect(ix: &Index, p: &Path, keys: &[&str], sort: Option<bool>) -> io::Result<Vec<Hit>> {
    let q = Query { keys: keys.iter().map(|k| k.to_string()).collect(), ..Default::default() };
    let mut s = Searcher::new(File::open(p)?, q, Default::default())?;
    if let Some(desc) = sort {
        s = s.sorted(desc);
    }
    let mut out = Vec::new();
    while !s.done {
        out.extend(s.step(ix, 100, 4096)?);
    }
    Ok(out)
}

fn values(hits: &[Hit]) -> Vec<String> {
    hits.iter().map(|h| String::from_utf8_lossy(&h.original).into_owned()).collect()
}

fn multi_key(p: &Path, f: Format) -> io::Result<()> {
    let ix = open(p, f)?;
    let both = collect(&ix, p, &["id", "s"], None)?;
    let (ids, ss) = (collect(&ix, p, &["id"], None)?, collect(&ix, p, &["s"], None)?);
    ensure(ids.len() == N && ss.len() == N && both.len() == 2 * N, "jumlah salah")?;
    let mut merged = [starts(&ids), starts(&ss)].concat();
    merged.sort();
    ensure(starts(&both) == merged, "ada duplikat atau terlewat")?;
    for h in both.iter().step_by(199) {
        reachable(&ix, p, h)?;
    }
    Ok(())
}

fn ordering(p: &Path, f: Format) -> io::Result<()> {
    let ix = open(p, f)?;
    let want: Vec<String> = (0..N).map(|i| i.to_string()).collect();
    ensure(values(&collect(&ix, p, &["id"], Some(false))?) == want, "urutan naik salah")?;
    let down: Vec<String> = want.iter().rev().cloned().collect();
    ensure(values(&collect(&ix, p, &["id"], Some(true))?) == down, "urutan turun salah")?;
    // Banyak nilai sama: tidak boleh ada yang hilang di batas halaman.
    ensure(collect(&ix, p, &["s"], Some(false))?.len() == N, "nilai kembar hilang")
}

fn edit_source(dir: &Path, p: &Path, f: Format) -> io::Result<()> {
    let ix = open(p, f)?;
    let before = fs::read(p)?;
    let old = collect(&ix, p, &["id"], None)?;
    let patch = Patch { start: old[700].chain.last().unwrap().start, end: old[700].end, bytes: b"-7".to_vec() };
    let mut file = File::options().read(true).write(true).open(p)?;
    save(&mut file, &dir.join("work"), f, &[patch], hash(before.as_slice())?)?;
    let new = values(&collect(&open(p, f)?, p, &["id"], None)?);
    let old = values(&old);
    ensure(new.len() == old.len() && new[700] == "-7", "nilai sumber tidak berubah")?;
    ensure((0..new.len()).all(|i| i == 700 || new[i] == old[i]), "lokasi lain ikut berubah")?;
    restore(&mut file, &dir.join("work"))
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
    // File terpisah untuk uji pencarian, dengan emoji ter-escape.
    let sj = dir.join("s.json");
    let sl = dir.join("s.jsonl");
    let rows: Vec<String> = (0..N)
        .map(|i| record(i).replace("{[\"}", "{[\",\"e\":\"\\ud83d\\ude00\",\"ok\":false,\"no\":null,\"o\":{}}"))
        .collect();
    let search = fs::write(&sj, format!("[{}]", rows.join(",\n"))).and_then(|_| fs::write(&sl, rows.join("\n")));
    let edited = run(single());
    vec![
        ("1 pagination konsisten", run(paging())),
        ("2 expand tidak memuat semua", run(lazy())),
        ("3 hanya nilai terpilih berubah", edited.clone()),
        ("4 patch menjaga byte asli", edited.clone()),
        ("5 backup dapat dipulihkan", edited.clone()),
        ("6 perbandingan byte", edited),
        ("7 JSONL record lain utuh", run(lines())),
        (
            "8 akurasi pencarian",
            run(search.as_ref().map_err(|e| io::Error::new(e.kind(), e.to_string())).cloned()
                .and_then(|_| accuracy(&sj, Format::Json))
                .and_then(|_| accuracy(&sl, Format::JsonLines))),
        ),
        ("9 filter tipe", run(types(&sj, Format::Json).and_then(|_| types(&sl, Format::JsonLines)))),
        (
            "10 lokasi benar setelah edit",
            run(consistency(dir, &sj, Format::Json).and_then(|_| consistency(dir, &sl, Format::JsonLines))),
        ),
        ("11 koleksi banyak key", run(multi_key(&sj, Format::Json).and_then(|_| multi_key(&sl, Format::JsonLines)))),
        ("12 koleksi terurut", run(ordering(&sj, Format::Json).and_then(|_| ordering(&sl, Format::JsonLines)))),
        (
            "13 edit koleksi hanya di sumbernya",
            run(edit_source(dir, &sj, Format::Json).and_then(|_| edit_source(dir, &sl, Format::JsonLines))),
        ),
    ]
}
