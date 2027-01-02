//! Tujuh kriteria irisan pertama Fase 1. Dijalankan `cargo test` dan tombol
//! "Uji 7 kriteria" di HP, memakai kode yang sama dengan aplikasi.

use crate::{recover, format_file, all_backups, delete_stored, delete_backup, in_use, usage, history, backup, backups, hash, restore, restore_named, save, Child, Format, Hit, Index, Patch, Query, Raw, Searcher, RAW_WINDOW};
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

/// Teks acuan: multi-baris atau satu baris, dengan karakter multi-byte.
fn sample(sep: &str) -> Vec<u8> {
    let rows: Vec<String> = (0..6000).map(|i| format!("{{\"n\":{i},\"s\":\"é😀 {{,}}\\\" x\"}}")).collect();
    format!("[{sep}{}{sep}]", rows.join(&format!(",{sep}"))).into_bytes()
}

fn raw_view(p: &Path) -> io::Result<()> {
    for sep in ["\n", "\r\n", ""] {
        let model = sample(sep);
        fs::write(p, &model)?;
        let mut f = File::open(p)?;
        let raw = Raw::open(&mut f, Format::Json)?;
        let (mut at, mut seen) = (0, Vec::new());
        while at < raw.len() {
            let w = raw.window(&mut f, at)?;
            ensure(!w.bytes.is_empty() && w.bytes.len() as u64 <= RAW_WINDOW, "ukuran potongan")?;
            ensure(std::str::from_utf8(&w.bytes).is_ok(), "karakter terbelah")?;
            let lines = model[..at as usize].iter().filter(|&&c| c == b'\n').count() as u64;
            ensure(w.line == lines + 1, "nomor baris salah")?;
            if !sep.is_empty() {
                ensure(!w.in_string && w.line_start, "status potongan")?;
            }
            seen.extend(w.bytes);
            at = w.end;
        }
        ensure(seen == model, "gabungan potongan berbeda")?;
        if !sep.is_empty() {
            for line in [1, 2, 3000, 6002] {
                let at = raw.line_offset(&mut f, line)?;
                ensure(raw.line_of(&mut f, at)? == line, "lompat baris salah")?;
            }
            ensure(raw.line_offset(&mut f, 99_999).is_err(), "baris di luar file")?;
        }
        // Teks yang melintasi batas blok baca.
        let from = 64 * 1024 - 5;
        let needle = model[from..from + 11].to_vec();
        let want = model.windows(11).position(|w| w.eq_ignore_ascii_case(&needle)).unwrap() as u64;
        ensure(raw.find(&mut f, &needle, 0, u64::MAX)?.0 == Some(want), "pencarian teks")?;
    }
    Ok(())
}

fn raw_edit(p: &Path) -> io::Result<()> {
    let mut model = sample("\n");
    fs::write(p, &model)?;
    let mut f = File::open(p)?;
    let mut raw = Raw::open(&mut f, Format::Json)?;
    let mut history = vec![model.clone()];
    let mut seed = 7u64;
    for i in 0..40 {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        let a = (seed >> 16) as usize % model.len();
        let b = (a + i % 9).min(model.len());
        let new: &[u8] = [&b"X\nY"[..], b"", b"\"", b"123456"][i % 4];
        if raw.edit(&mut f, a as u64, b as u64, new)? {
            model.splice(a..b, new.iter().copied());
            history.push(model.clone());
        }
        ensure(raw.read(&mut f, 0, u64::MAX)? == model, "draft berbeda")?;
        let line = model[..a].iter().filter(|&&c| c == b'\n').count() as u64 + 1;
        ensure(raw.line_of(&mut f, a as u64)? == line, "baris setelah edit")?;
        let start = raw.line_offset(&mut f, line)? as usize;
        ensure(start <= a && !model[start..a].contains(&b'\n'), "awal baris setelah edit")?;
    }
    for want in history.iter().rev().skip(1) {
        raw.undo();
        ensure(&raw.read(&mut f, 0, u64::MAX)? == want, "undo salah")?;
    }
    ensure(raw.patches().is_empty(), "undo penuh harus kembali asli")?;
    for want in history.iter().skip(1) {
        raw.redo();
        ensure(&raw.read(&mut f, 0, u64::MAX)? == want, "redo salah")?;
    }
    Ok(())
}

fn raw_save(dir: &Path, p: &Path, f: Format) -> io::Result<()> {
    let line = "{\"a\": 1 , \"b\":9007199254740993}";
    let before = match f {
        Format::Json => format!("[\n{line},\n{line}\n]"),
        Format::JsonLines => format!("{line}\nrusak lama\n{line}\n"),
    };
    fs::write(p, &before)?;
    let mut file = File::options().read(true).write(true).open(p)?;
    let work = dir.join("raw-work");
    let mut raw = Raw::open(&mut file, f)?;
    let at = before.find('1').unwrap() as u64;
    raw.edit(&mut file, at, at + 1, b"1 oops")?;
    ensure(raw.save(&mut file, &work).is_err(), "draft tidak valid ikut tersimpan")?;
    ensure(fs::read(p)? == before.as_bytes(), "file berubah walau ditolak")?;
    raw.undo();
    raw.edit(&mut file, at, at + 1, b"[2,\"baru\"]")?;
    raw.save(&mut file, &work)?;
    let want = before.replacen('1', "[2,\"baru\"]", 1);
    ensure(fs::read(p)? == want.as_bytes(), "byte lain berubah")?;
    restore(&mut file, &work)?;
    ensure(fs::read(p)? == before.as_bytes(), "backup tidak identik")
}

fn manual_backup(dir: &Path) -> io::Result<()> {
    let (p, work) = (dir.join("b.json"), dir.join("b-work"));
    let mut file = {
        fs::write(&p, "[1]")?;
        File::options().read(true).write(true).open(&p)?
    };
    backup(&mut file, &work)?;
    let first = backups(&work)?[0].0.clone();
    fs::write(&p, "[1,2,3]")?;
    backup(&mut file, &work)?;
    ensure(backups(&work)?.len() == 2 && backups(&work)?[0].1 == 7, "daftar backup salah")?;
    restore_named(&mut file, &work, &first)?;
    ensure(fs::read(&p)? == b"[1]", "versi pilihan tidak pulih")?;
    ensure(backups(&work)?.len() == 3, "isi sebelum pulih tidak dibackup")?;
    ensure(restore_named(&mut file, &work, "../b.json").is_err(), "nama liar diterima")
}

/// Edit object/array: satu patch multi-baris, byte di luar rentang utuh.
fn container_edit(dir: &Path) -> io::Result<()> {
    let (p, work) = (dir.join("o.json"), dir.join("o-work"));
    let before = "{ \"a\" : {\n  \"x\": 1\n} , \"b\": 9007199254740993 }";
    fs::write(&p, before)?;
    let start = before.find("{\n").unwrap();
    let end = before.find("\n}").unwrap() + 2;
    let new = "{\n  \"x\": 1,\n  \"y\": [2]\n}";
    let patch = Patch { start: start as u64, end: end as u64, bytes: new.into() };
    let mut file = File::options().read(true).write(true).open(&p)?;
    save(&mut file, &work, Format::Json, &[patch], hash(before.as_bytes())?)?;
    let want = [&before[..start], new, &before[end..]].concat();
    ensure(fs::read(&p)? == want.as_bytes(), "byte di luar object berubah")
}

fn saved_history(dir: &Path) -> io::Result<()> {
    let (p, work) = (dir.join("h.json"), dir.join("h-work"));
    let v0 = "{\n \"a\": 1,\n \"b\": \"dua\"\n}";
    fs::write(&p, v0)?;
    let mut file = File::options().read(true).write(true).open(&p)?;
    let at = |s: &str, what: &str| s.find(what).unwrap() as u64;
    let one = Patch { start: at(v0, "1,"), end: at(v0, "1,") + 1, bytes: "100".into() };
    save(&mut file, &work, Format::Json, &[one], hash(v0.as_bytes())?)?;
    let v1 = fs::read_to_string(&p)?;
    let two = Patch { start: at(&v1, "\"dua"), end: at(&v1, "\"dua") + 5, bytes: "null".into() };
    save(&mut file, &work, Format::Json, &[two], hash(v1.as_bytes())?)?;

    let list = backups(&work)?;
    ensure(list.len() == 2, "jumlah versi salah")?;
    let get = |i: usize| history(&work, &list[i].0)?.ok_or_else(|| io::Error::new(io::ErrorKind::Other, "catatan hilang"));
    let (new, old) = (get(0)?, get(1)?);
    ensure(new.total == 1 && new.changes[0].before == b"\"dua\"" && new.changes[0].after == b"null", "sebelum/sesudah salah")?;
    ensure(new.changes[0].line == 3 && new.changes[0].context == b" \"b\": ", "lokasi salah")?;
    ensure(old.changes[0].before == b"1" && old.changes[0].after == b"100" && old.changes[0].line == 2, "catatan pertama salah")?;
    restore_named(&mut file, &work, &list[1].0)?;
    ensure(fs::read(&p)? == v0.as_bytes(), "versi lama tidak pulih")?;
    ensure(history(&work, &backups(&work)?[0].0)?.is_none(), "backup pemulihan tak boleh punya catatan")
}

fn delete_rules(dir: &Path) -> io::Result<()> {
    let (p, work) = (dir.join("d.json"), dir.join("d-work"));
    fs::write(&p, "[1]")?;
    let mut file = File::options().read(true).write(true).open(&p)?;
    for text in ["[1]", "[22]", "[333]"] {
        fs::write(&p, text)?;
        backup(&mut file, &work)?;
    }
    let list = backups(&work)?;
    ensure(usage(&work) == 3 + 4 + 5, "pemakaian ruang salah")?;
    delete_backup(&work, &list[1].0)?;
    ensure(backups(&work)? == vec![list[0].clone(), list[2].clone()], "backup lain ikut terhapus")?;
    // Simulasi penyimpanan terputus: versi di jurnal terkunci.
    fs::write(work.join("journal"), work.join(&list[2].0).to_string_lossy().as_bytes())?;
    ensure(in_use(&work) == Some(list[2].0.clone()), "versi terkunci salah")?;
    ensure(delete_backup(&work, &list[2].0).is_err(), "backup pemulihan bisa dihapus")?;
    restore(&mut file, &work)?;
    ensure(fs::read(&p)? == b"[1]", "pemulihan tidak utuh")?;
    ensure(delete_backup(&work, "../d.json").is_err() && p.exists(), "nama liar diterima")?;
    // Gagal validasi tidak meninggalkan draft sementara.
    let bad = Patch { start: 1, end: 2, bytes: "x".into() };
    ensure(save(&mut file, &work, Format::Json, &[bad], hash(&b"[1]"[..])?).is_err(), "patch rusak diterima")?;
    ensure(!work.join("draft.tmp").exists(), "draft sementara tertinggal")?;
    // Backup terakhir hanya hilang bila pengguna memintanya.
    ensure(backups(&work)?.len() == 2, "backup terhapus otomatis")
}

fn library(dir: &Path) -> io::Result<()> {
    let root = dir.join("lib");
    let (a, b) = (root.join("00000000000000aa"), root.join("00000000000000bb"));
    let (pa, pb) = (dir.join("la.json"), dir.join("lb.json"));
    for (work, src, text) in [(&a, &pa, "[1]"), (&b, &pb, "[22]")] {
        fs::write(src, text)?;
        let mut f = File::options().read(true).write(true).open(src)?;
        backup(&mut f, work)?;
        backup(&mut f, work)?;
    }
    fs::write(a.join("meta.txt"), "la.json\nUnduhan/la.json\ncontent://x")?;
    // Sumber hilang: backup tetap terdaftar dan bisa dihapus.
    fs::remove_file(&pa)?;
    let list = all_backups(&root)?;
    ensure(list.len() == 4 && usage(&root) >= 14, "daftar atau total salah")?;
    let orphan = list.iter().find(|s| s.id.ends_with("aa")).unwrap();
    ensure(orphan.source[0] == "la.json" && orphan.source[1] == "Unduhan/la.json", "info sumber salah")?;
    let before = usage(&root);
    delete_stored(&root, &orphan.id, &orphan.name)?;
    let left = all_backups(&root)?;
    ensure(left.len() == 3 && usage(&root) == before - orphan.size, "total tidak diperbarui")?;
    ensure(left.iter().filter(|s| s.id.ends_with("bb")).count() == 2, "backup file lain terhapus")?;
    ensure(fs::read(&pb)? == b"[22]", "file sumber tersentuh")?;
    // Nama milik folder lain atau jalur liar ditolak.
    let other = left.iter().find(|s| s.id.ends_with("bb")).unwrap();
    ensure(delete_stored(&root, &orphan.id, &other.name).is_err(), "hapus lintas file diterima")?;
    for id in ["..", "00000000000000aa/../00000000000000bb", ""] {
        ensure(delete_stored(&root, id, &other.name).is_err(), "folder liar diterima")?;
    }
    fs::write(b.join("journal"), b.join(&other.name).to_string_lossy().as_bytes())?;
    ensure(all_backups(&root)?.iter().any(|s| s.name == other.name && s.locked), "status Dipakai hilang")?;
    ensure(delete_stored(&root, &other.id, &other.name).is_err(), "backup Dipakai terhapus")
}

fn formatting(dir: &Path) -> io::Result<()> {
    let (p, work) = (dir.join("f.json"), dir.join("f-work"));
    let original = "\u{feff}{\"z\":[ ], \"a\" : {\"s\":\"{ , : ] \\\" é\\u00e9\"},\n\"n\":[9007199254740993,1.50e+3,{}]}\n";
    fs::write(&p, original)?;
    let mut file = File::options().read(true).write(true).open(&p)?;
    let mut run = |pretty: bool| -> io::Result<bool> {
        let h = hash(File::open(&p)?)?;
        Ok(format_file(&mut file, &work, Format::Json, pretty, h)?.is_some())
    };
    ensure(run(false)?, "minify tidak menulis")?;
    let min = "\u{feff}{\"z\":[],\"a\":{\"s\":\"{ , : ] \\\" é\\u00e9\"},\"n\":[9007199254740993,1.50e+3,{}]}\n";
    ensure(fs::read_to_string(&p)? == min, "hasil minify salah")?;
    ensure(!run(false)?, "file yang sama ditulis ulang")?;
    ensure(run(true)?, "pretty tidak menulis")?;
    let pretty = fs::read_to_string(&p)?;
    ensure(pretty.contains("\"z\": [],\n  \"a\": {\n    \"s\": ") && pretty.ends_with("{}\n  ]\n}\n"), "hasil pretty salah")?;
    ensure(run(false)? && fs::read_to_string(&p)? == min, "bolak-balik berbeda")?;
    // Tiga penulisan = tiga versi; yang tertua memulihkan file asli utuh.
    let list = backups(&work)?;
    ensure(list.len() == 3, "backup format salah")?;
    restore_named(&mut file, &work, &list[2].0)?;
    ensure(fs::read_to_string(&p)? == original, "format asli tidak pulih")?;

    let q = dir.join("f.jsonl");
    fs::write(&q, "{ \"a\" : 1 }\r\n[ 1, 2 ]\n")?;
    let mut f = File::options().read(true).write(true).open(&q)?;
    let h = hash(File::open(&q)?)?;
    ensure(format_file(&mut f, &dir.join("fl-work"), Format::JsonLines, true, h).is_err(), "pretty .jsonl diterima")?;
    format_file(&mut f, &dir.join("fl-work"), Format::JsonLines, false, h)?;
    ensure(fs::read(&q)? == b"{\"a\":1}\r\n[1,2]\n", "minify .jsonl salah")
}

fn recovery(dir: &Path) -> io::Result<()> {
    let (p, out) = (dir.join("x.json"), dir.join("x-out"));
    let run = |input: &str, f: Format| -> io::Result<Option<(String, crate::Recovery)>> {
        fs::write(&p, input)?;
        let result = recover(&mut File::open(&p)?, &out, f);
        ensure(fs::read(&p)? == input.as_bytes(), "file asli berubah")?;
        match result {
            Ok(r) => Ok(Some((fs::read_to_string(&out)?, r))),
            Err(_) => Ok(None),
        }
    };
    let (text, r) = run("{\"a\":[1,2,],\"s\":\",]\",}", Format::Json)?.unwrap();
    ensure(text == "{\"a\":[1,2],\"s\":\",]\"}" && r.lossless() && r.commas_removed == 2, "koma berlebih")?;
    // Terpotong: angka 45 mungkin belum lengkap, jadi tidak dipertahankan.
    let (text, r) = run("[{\"id\":1},{\"id\":2,\"n\":45", Format::Json)?.unwrap();
    ensure(text == "[{\"id\":1},{\"id\":2}]" && r.closers == "}]" && !r.lossless(), "file terpotong")?;
    let (text, r) = run("{\"a\":true} sampah", Format::Json)?.unwrap();
    ensure(text == "{\"a\":true}" && r.discarded == 6, "sisa di akhir")?;
    let (text, _) = run("[1, 2x, 3]", Format::Json)?.unwrap();
    ensure(text == "[1]", "angka rusak ikut dipertahankan")?;
    for hopeless in ["", "{\"a\":", "sampah", "[,]"] {
        ensure(run(hopeless, Format::Json)?.is_none() && !out.exists(), "mengaku pulih")?;
    }
    let (text, r) = run("{\"a\":1}\nrusak\n[2,]\n\n3\n", Format::JsonLines)?.unwrap();
    ensure(text == "{\"a\":1}\n[2]\n3\n" && r.dropped == 2 && r.dropped_lines == [2, 4], "jsonl")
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
        ("17 backup manual dan pilih versi", run(manual_backup(dir))),
        ("18 simpan edit object/array", run(container_edit(dir))),
        ("19 riwayat sebelum/sesudah", run(saved_history(dir))),
        ("20 hapus backup dan ruang", run(delete_rules(dir))),
        ("21 semua backup dan yatim", run(library(dir))),
        ("22 pretty print dan minify", run(formatting(dir))),
        ("23 recovery mode", run(recovery(dir))),
        ("14 raw: potongan, baris, cari", run(raw_view(&dir.join("r.json")))),
        ("15 raw: undo/redo", run(raw_edit(&dir.join("u.json")))),
        (
            "16 raw: simpan aman",
            run(raw_save(dir, &dir.join("v.json"), Format::Json)
                .and_then(|_| {
                    let _ = fs::remove_dir_all(dir.join("raw-work"));
                    raw_save(dir, &dir.join("v.jsonl"), Format::JsonLines)
                })),
        ),
    ]
}
