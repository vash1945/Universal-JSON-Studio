//! Jembatan JNI. File descriptor dari Kotlin diambil alih di sini; semua hasil
//! dikembalikan sebagai teks JSON ({"failure": "..."} bila gagal).

use jni::objects::{JObject, JString};
use jni::sys::{jboolean, jint, jlong, jstring};
use jni::JNIEnv;
use std::fs::File;
use std::io;
use std::os::fd::FromRawFd;
use std::path::Path;
use std::sync::Mutex;
use ujs_core::{recover, format_file, all_backups, delete_stored, delete_backup, in_use, usage, history, backup, backups, restore_named, pending, restore, save, selftest, Format, HashReader, Index, Patch, Query, Raw, Searcher, Window};

/// Satu file terbuka pada satu waktu: (indeks, hash isi).
static SESSION: Mutex<Option<(Index, u64)>> = Mutex::new(None);

/// Slot 0 = Cari, slot 1 = Koleksi, agar tidak saling menimpa.
static SEARCH: Mutex<[Option<Searcher<File>>; 2]> = Mutex::new([None, None]);

fn peak_mb() -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| s.lines().find(|l| l.starts_with("VmHWM:"))?.split_whitespace().nth(1)?.parse::<u64>().ok())
        .map_or(0, |kb| kb / 1024)
}

fn search_start(file: File, text: String, in_key: bool, in_value: bool, types: String, drafts: &str, keys: &str, sort: i32) -> io::Result<String> {
    let drafts = parse(drafts)?.into_iter().map(|p| (p.start, p.bytes)).collect();
    // `sort`: -1 pencarian biasa; koleksi: 0 urutan file, 1 naik, 2 turun.
    let slot = (sort >= 0) as usize;
    let keys = if sort < 0 { Vec::new() } else { keys.split('\0').map(String::from).collect() };
    let mut s = Searcher::new(file, Query { text, in_key, in_value, types, keys }, drafts)?;
    if sort > 0 {
        s = s.sorted(sort == 2);
    }
    SEARCH.lock().unwrap()[slot] = Some(s);
    Ok("{}".into())
}

fn search_step(slot: i32, limit: i32) -> io::Result<String> {
    let session = SESSION.lock().unwrap();
    let mut search = SEARCH.lock().unwrap();
    let ((index, _), s) = session.as_ref().zip(search[(slot == 1) as usize].as_mut()).ok_or_else(|| other("pencarian sudah ditutup"))?;
    // Maksimal 8 MB per langkah agar progres tampil dan pembatalan cepat.
    let hits: Vec<String> = s
        .step(index, limit.max(1) as usize, 8 << 20)?
        .iter()
        .map(|h| {
            let chain: Vec<String> = h
                .chain
                .iter()
                .map(|g| format!("{{\"start\":{},\"index\":{},\"key\":{}}}", g.start, g.index, g.key.as_deref().map_or("null".into(), text)))
                .collect();
            format!(
                "{{\"end\":{},\"original\":{},\"kind\":\"{}\",\"preview\":{},\"truncated\":{},\"chain\":[{}]}}",
                h.end, text(&h.original), h.kind, text(&h.preview), h.truncated, chain.join(",")
            )
        })
        .collect();
    // Daftar key hanya dikirim bila lintasan selesai.
    let names: Vec<String> = if s.done {
        s.names.iter().map(|(k, n)| format!("[{},{n}]", quote(k))).collect()
    } else {
        Vec::new()
    };
    Ok(format!(
        "{{\"names\":[{}],\"namesFull\":{},\"hits\":[{}],\"done\":{},\"scanned\":{},\"skipped\":{},\"peakMb\":{}}}",
        names.join(","), s.names_full, hits.join(","), s.done, s.position(), s.skipped, peak_mb()
    ))
}

static RAW: Mutex<Option<Raw>> = Mutex::new(None);

/// Semua "\n" berpasangan dengan "\r" dan sebaliknya.
fn is_crlf(b: &[u8]) -> bool {
    let pairs = b.windows(2).filter(|w| w == b"\r\n").count();
    pairs > 0 && pairs == b.iter().filter(|&&c| c == b'\n').count() && pairs == b.iter().filter(|&&c| c == b'\r').count()
}

fn state(raw: &Raw) -> String {
    let (undo, redo) = raw.history();
    format!("\"len\":{},\"undo\":{undo},\"redo\":{redo},\"dirty\":{}", raw.len(), !raw.patches().is_empty())
}

fn window(raw: &Raw, w: Window) -> String {
    let utf8 = std::str::from_utf8(&w.bytes).is_ok();
    let crlf = is_crlf(&w.bytes);
    let mut shown = String::from_utf8_lossy(&w.bytes).into_owned();
    if crlf {
        shown = shown.replace('\r', "");
    }
    format!(
        "{{\"start\":{},\"end\":{},\"line\":{},\"lineStart\":{},\"inString\":{},\"utf8\":{utf8},\"text\":{},{}}}",
        w.start, w.end, w.line, w.line_start, w.in_string, quote(&shown), state(raw)
    )
}

/// Satu pintu untuk semua operasi Raw JSON.
fn raw_op(mut file: File, dir: &str, op: &str, a: u64, b: u64, text: &str) -> io::Result<String> {
    let mut guard = RAW.lock().unwrap();
    if op == "open" {
        let format = if text == "jsonl" { Format::JsonLines } else { Format::Json };
        let raw = Raw::open(&mut file, format)?;
        let out = format!("{{{}}}", state(&raw));
        *guard = Some(raw);
        return Ok(out);
    }
    let raw = guard.as_mut().ok_or_else(|| other("buka Raw dulu"))?;
    let f = &mut file;
    match op {
        // b: 0 = sejajarkan, 1 = tepat di a, 2 = seluruh file (file kecil).
        "window" => {
            let w = if b == 2 {
                let bytes = raw.read(f, 0, u64::MAX)?;
                Window { start: 0, end: bytes.len() as u64, line: 1, line_start: true, in_string: false, bytes }
            } else {
                let at = if b == 1 { a } else { raw.align(f, a)? };
                raw.window(f, at)?
            };
            Ok(window(raw, w))
        }
        "line" => {
            let at = raw.line_offset(f, a)?;
            let w = raw.window(f, at)?;
            Ok(window(raw, w))
        }
        "find" => {
            let (found, next) = raw.find(f, text.as_bytes(), a, 8 << 20)?;
            Ok(format!("{{\"found\":{},\"next\":{next},\"done\":{}}}", found.map_or(-1, |v| v as i64), next >= raw.len()))
        }
        "edit" => {
            let old = raw.read(f, a, b - a)?;
            let new = if is_crlf(&old) { text.replace('\r', "").replace('\n', "\r\n") } else { text.to_string() };
            raw.edit(f, a, b, new.as_bytes())?;
            Ok(format!("{{{}}}", state(raw)))
        }
        "undo" | "redo" => {
            if op == "undo" {
                raw.undo()
            } else {
                raw.redo()
            }
            Ok(format!("{{{}}}", state(raw)))
        }
        "pretty" | "minify" => {
            let mut session = SESSION.lock().unwrap();
            let (index, hash) = session.as_ref().ok_or_else(|| other("buka ulang file dulu"))?;
            let written = format_file(f, Path::new(dir), index.format, op == "pretty", *hash)?.is_some();
            if written {
                // Semua posisi byte berubah.
                *session = None;
                *guard = None;
                *SEARCH.lock().unwrap() = [None, None];
            }
            Ok(format!("{{\"written\":{written}}}"))
        }
        "save" => {
            let saved = raw.save(f, Path::new(dir))?;
            *guard = None;
            *SESSION.lock().unwrap() = None;
            *SEARCH.lock().unwrap() = [None, None];
            Ok(format!("{{\"unchanged\":{}}}", saved.unchanged))
        }
        _ => Err(other("operasi tidak dikenal")),
    }
}

/// Teks sebuah object/array kecil untuk editornya.
fn read(mut file: File, start: u64, end: u64) -> io::Result<String> {
    use std::io::{Read, Seek};
    if end < start || end - start > 64 * 1024 {
        return Err(other("terlalu besar"));
    }
    file.seek(io::SeekFrom::Start(start))?;
    let mut buf = vec![0; (end - start) as usize];
    file.read_exact(&mut buf)?;
    let text = String::from_utf8(buf).map_err(|_| other("bukan UTF-8"))?;
    Ok(format!("{{\"text\":{}}}", quote(&text)))
}

/// op: "list", "create", atau "restore".
fn chain_json(chain: &[ujs_core::Seg]) -> String {
    let parts: Vec<String> = chain
        .iter()
        .map(|g| format!("{{\"start\":{},\"index\":{},\"key\":{}}}", g.start, g.index, g.key.as_deref().map_or("null".into(), text)))
        .collect();
    format!("[{}]", parts.join(","))
}

/// Jalur JSON tiap perubahan, dicari di file versi lama. Hanya untuk file <= 50 MB.
fn paths(backup: &Path, format: Format, at: std::collections::HashSet<u64>) -> io::Result<std::collections::HashMap<u64, String>> {
    let mut out = std::collections::HashMap::new();
    if std::fs::metadata(backup)?.len() > 50 << 20 {
        return Ok(out);
    }
    let (report, index) = Index::open(File::open(backup)?, format, 64 * 1024)?;
    if format == Format::Json && !report.is_valid() {
        return Ok(out);
    }
    let mut s = Searcher::new(File::open(backup)?, Query::default(), Default::default())?.targets(at);
    while !s.done {
        for hit in s.step(&index, 500, u64::MAX)? {
            if let Some(last) = hit.chain.last() {
                out.insert(last.start, chain_json(&hit.chain));
            }
        }
    }
    Ok(out)
}

fn detail(dir: &Path, name: &str, format: Format) -> io::Result<String> {
    if !backups(dir)?.iter().any(|b| b.0 == name) {
        return Err(other("versi tidak ditemukan"));
    }
    let log = history(dir, name)?.ok_or_else(|| other("versi ini tidak punya catatan perubahan"))?;
    let at = log.changes.iter().map(|c| c.start).collect();
    let found = paths(&dir.join(name), format, at)?;
    let changes: Vec<String> = log
        .changes
        .iter()
        .map(|c| {
            format!(
                "{{\"line\":{},\"context\":{},\"before\":{},\"after\":{},\"chain\":{}}}",
                c.line, text(&c.context), text(&c.before), text(&c.after),
                found.get(&c.start).map_or("null", String::as_str)
            )
        })
        .collect();
    Ok(format!("{{\"total\":{},\"changes\":[{}]}}", log.total, changes.join(",")))
}

fn backup_op(mut file: File, dir: &Path, op: &str, name: &str) -> io::Result<String> {
    match op {
        "create" => drop(backup(&mut file, dir)?),
        "restore" => restore_named(&mut file, dir, name)?,
        "delete" => delete_backup(dir, name)?,
        "detail" => return detail(dir, name, Format::Json),
        "detail-jsonl" => return detail(dir, name, Format::JsonLines),
        _ => {}
    }
    let locked = in_use(dir);
    let items: Vec<String> = backups(dir)?
        .iter()
        .map(|(n, size, ms)| {
            // Jumlah perubahan; null = backup tanpa catatan.
            let total = history(dir, n).ok().flatten().map_or("null".into(), |l| l.total.to_string());
            format!("{{\"name\":{},\"size\":{size},\"time\":{ms},\"changes\":{total},\"locked\":{}}}", quote(n), locked.as_deref() == Some(n.as_str()))
        })
        .collect();
    // `dir` = work/<file>; induknya memuat backup semua file.
    let all = dir.parent().map_or(0, usage);
    Ok(format!("{{\"items\":[{}],\"used\":{},\"usedAll\":{all}}}", items.join(","), usage(dir)))
}

/// Daftar semua backup; `delete` = (folder, nama) dihapus dulu bila diisi.
fn library(root: &Path, id: &str, name: &str) -> io::Result<String> {
    if !id.is_empty() {
        delete_stored(root, id, name)?;
    }
    let items: Vec<String> = all_backups(root)?
        .iter()
        .map(|s| {
            format!(
                "{{\"id\":{},\"name\":{},\"size\":{},\"time\":{},\"locked\":{},\"source\":{},\"location\":{},\"uri\":{}}}",
                quote(&s.id), quote(&s.name), s.size, s.time_ms, s.locked,
                quote(&s.source[0]), quote(&s.source[1]), quote(&s.source[2])
            )
        })
        .collect();
    Ok(format!("{{\"items\":[{}],\"usedAll\":{}}}", items.join(","), usage(root)))
}

/// Pulihkan ke file sementara; file sumber hanya dibaca.
fn recover_to(mut file: File, tmp: &Path, lines: bool) -> io::Result<String> {
    use std::io::Read;
    let format = if lines { Format::JsonLines } else { Format::Json };
    let r = recover(&mut file, tmp, format)?;
    let mut head = Vec::new();
    File::open(tmp)?.take(2048).read_to_end(&mut head)?;
    let dropped: Vec<String> = r.dropped_lines.iter().map(u64::to_string).collect();
    Ok(format!(
        "{{\"commas\":{},\"closers\":{},\"discarded\":{},\"dropped\":{},\"droppedLines\":[{}],\"lossless\":{},\"bytes\":{},\"preview\":{}}}",
        r.commas_removed, quote(&r.closers), r.discarded, r.dropped, dropped.join(","),
        r.lossless(), std::fs::metadata(tmp)?.len(), text(&head)
    ))
}

/// Salin hasil pemulihan ke file BARU, lalu cocokkan byte demi byte.
fn publish(src: File, mut dst: File, tmp: &Path) -> io::Result<String> {
    use std::io::{Seek, SeekFrom};
    use std::os::unix::fs::MetadataExt;
    let (a, b) = (src.metadata()?, dst.metadata()?);
    if (a.dev(), a.ino()) == (b.dev(), b.ino()) {
        return Err(other("tujuan tidak boleh file asli"));
    }
    dst.set_len(0)?;
    io::copy(&mut File::open(tmp)?, &mut dst)?;
    dst.sync_all()?;
    dst.seek(SeekFrom::Start(0))?;
    if ujs_core::hash(&mut dst)? != ujs_core::hash(File::open(tmp)?)? {
        return Err(other("verifikasi hasil tulis gagal"));
    }
    Ok("{}".into())
}

fn quote(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            c if c < ' ' => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out + "\""
}

fn text(bytes: &[u8]) -> String {
    quote(&String::from_utf8_lossy(bytes))
}

fn reply(r: io::Result<String>) -> String {
    r.unwrap_or_else(|e| format!("{{\"failure\":{}}}", quote(&e.to_string())))
}

fn other(msg: &str) -> io::Error {
    io::Error::new(io::ErrorKind::Other, msg.to_string())
}

fn open(file: File, lines: bool, dir: &str) -> io::Result<String> {
    let format = if lines { Format::JsonLines } else { Format::Json };
    let mut src = HashReader::new(file);
    let (r, index) = Index::open(&mut src, format, 64 * 1024)?;
    io::copy(&mut src, &mut io::sink())?;
    // .json rusak tidak punya Tree View.
    let tree = lines || r.is_valid();
    *SEARCH.lock().unwrap() = [None, None];
    *SESSION.lock().unwrap() = tree.then_some((index, src.hash));
    let error = r.errors.first().map_or("null".into(), |e| {
        quote(&format!("{:?} di baris {} kolom {}", e.kind, e.line, e.column))
    });
    Ok(format!(
        "{{\"tree\":{tree},\"bytes\":{},\"records\":{},\"errorCount\":{},\"error\":{error},\"pending\":{}}}",
        r.bytes, r.records, r.error_count, pending(Path::new(dir))
    ))
}

fn children(file: File, parent: i64, offset: i64, limit: i32) -> io::Result<String> {
    let guard = SESSION.lock().unwrap();
    let (index, _) = guard.as_ref().ok_or_else(|| other("buka file dulu"))?;
    let (items, more) = index.children(file, u64::try_from(parent).ok(), offset as u64, limit as usize)?;
    let items: Vec<String> = items
        .iter()
        .map(|c| {
            format!(
                "{{\"key\":{},\"start\":{},\"end\":{},\"kind\":\"{}\",\"preview\":{},\"truncated\":{}}}",
                c.key.as_deref().map_or("null".into(), text),
                c.start, c.end, c.kind, text(&c.preview), c.truncated
            )
        })
        .collect();
    Ok(format!("{{\"items\":[{}],\"more\":{more}}}", items.join(",")))
}

/// `patches`: "start end nilai", antar-edit dipisah NUL (nilai boleh multi-baris).
fn parse(patches: &str) -> io::Result<Vec<Patch>> {
    patches
        .split('\0')
        .filter(|l| !l.is_empty())
        .map(|l| {
            let mut p = l.splitn(3, ' ');
            let mut num = || p.next().and_then(|v| v.parse().ok()).ok_or_else(|| other("patch salah"));
            let (start, end) = (num()?, num()?);
            let bytes = p.next().ok_or_else(|| other("patch kosong"))?.as_bytes().to_vec();
            Ok(Patch { start, end, bytes })
        })
        .collect()
}

fn commit(mut file: File, dir: &str, patches: &str) -> io::Result<String> {
    let mut guard = SESSION.lock().unwrap();
    let (index, hash) = guard.as_ref().ok_or_else(|| other("buka file dulu"))?;
    let saved = save(&mut file, Path::new(dir), index.format, &parse(patches)?, *hash)?;
    // Posisi byte sudah berubah: paksa buka ulang.
    *guard = None;
    *SEARCH.lock().unwrap() = [None, None];
    Ok(format!("{{\"unchanged\":{}}}", saved.unchanged))
}

fn java(env: &mut JNIEnv, s: String) -> jstring {
    env.new_string(s).map_or(std::ptr::null_mut(), |v| v.into_raw())
}

fn rust(env: &mut JNIEnv, s: &JString) -> String {
    env.get_string(s).map(Into::into).unwrap_or_default()
}

// SAFETY untuk semua from_raw_fd: Kotlin memanggil detachFd(), jadi kepemilikan pindah.

#[no_mangle]
pub extern "system" fn Java_expo_modules_ujsengine_Native_open<'a>(
    mut env: JNIEnv<'a>, _t: JObject<'a>, fd: jint, lines: jboolean, dir: JString<'a>,
) -> jstring {
    let file = unsafe { File::from_raw_fd(fd) };
    let dir = rust(&mut env, &dir);
    java(&mut env, reply(open(file, lines != 0, &dir)))
}

#[no_mangle]
pub extern "system" fn Java_expo_modules_ujsengine_Native_children<'a>(
    mut env: JNIEnv<'a>, _t: JObject<'a>, fd: jint, parent: jlong, offset: jlong, limit: jint,
) -> jstring {
    let file = unsafe { File::from_raw_fd(fd) };
    java(&mut env, reply(children(file, parent, offset, limit)))
}

#[no_mangle]
pub extern "system" fn Java_expo_modules_ujsengine_Native_save<'a>(
    mut env: JNIEnv<'a>, _t: JObject<'a>, fd: jint, dir: JString<'a>, patches: JString<'a>,
) -> jstring {
    let file = unsafe { File::from_raw_fd(fd) };
    let (dir, patches) = (rust(&mut env, &dir), rust(&mut env, &patches));
    java(&mut env, reply(commit(file, &dir, &patches)))
}

#[no_mangle]
pub extern "system" fn Java_expo_modules_ujsengine_Native_restore<'a>(
    mut env: JNIEnv<'a>, _t: JObject<'a>, fd: jint, dir: JString<'a>,
) -> jstring {
    let mut file = unsafe { File::from_raw_fd(fd) };
    let dir = rust(&mut env, &dir);
    let out = restore(&mut file, Path::new(&dir)).map(|_| "{}".to_string());
    java(&mut env, reply(out))
}

#[no_mangle]
pub extern "system" fn Java_expo_modules_ujsengine_Native_selfTest<'a>(
    mut env: JNIEnv<'a>, _t: JObject<'a>, dir: JString<'a>,
) -> jstring {
    let dir = rust(&mut env, &dir);
    let lines: Vec<String> = selftest(Path::new(&dir))
        .into_iter()
        .map(|(name, r)| match r {
            Ok(()) => format!("LOLOS  {name}"),
            Err(e) => format!("GAGAL  {name}: {e}"),
        })
        .collect();
    java(&mut env, lines.join("\n"))
}

#[no_mangle]
pub extern "system" fn Java_expo_modules_ujsengine_Native_searchStart<'a>(
    mut env: JNIEnv<'a>, _t: JObject<'a>, fd: jint, query: JString<'a>, in_key: jboolean, in_value: jboolean,
    types: JString<'a>, drafts: JString<'a>, keys: JString<'a>, sort: jint,
) -> jstring {
    let file = unsafe { File::from_raw_fd(fd) };
    let (query, types, drafts) = (rust(&mut env, &query), rust(&mut env, &types), rust(&mut env, &drafts));
    let keys = rust(&mut env, &keys);
    let out = search_start(file, query, in_key != 0, in_value != 0, types, &drafts, &keys, sort);
    java(&mut env, reply(out))
}

#[no_mangle]
pub extern "system" fn Java_expo_modules_ujsengine_Native_searchStep<'a>(
    mut env: JNIEnv<'a>, _t: JObject<'a>, slot: jint, limit: jint,
) -> jstring {
    java(&mut env, reply(search_step(slot, limit)))
}

#[no_mangle]
pub extern "system" fn Java_expo_modules_ujsengine_Native_raw<'a>(
    mut env: JNIEnv<'a>, _t: JObject<'a>, fd: jint, dir: JString<'a>, op: JString<'a>, a: jlong, b: jlong,
    value: JString<'a>,
) -> jstring {
    let file = unsafe { File::from_raw_fd(fd) };
    let (dir, op, value) = (rust(&mut env, &dir), rust(&mut env, &op), rust(&mut env, &value));
    let out = raw_op(file, &dir, &op, a.max(0) as u64, b.max(0) as u64, &value);
    java(&mut env, reply(out))
}

#[no_mangle]
pub extern "system" fn Java_expo_modules_ujsengine_Native_read<'a>(
    mut env: JNIEnv<'a>, _t: JObject<'a>, fd: jint, start: jlong, end: jlong,
) -> jstring {
    let file = unsafe { File::from_raw_fd(fd) };
    java(&mut env, reply(read(file, start.max(0) as u64, end.max(0) as u64)))
}

#[no_mangle]
pub extern "system" fn Java_expo_modules_ujsengine_Native_backup<'a>(
    mut env: JNIEnv<'a>, _t: JObject<'a>, fd: jint, dir: JString<'a>, op: JString<'a>, name: JString<'a>,
) -> jstring {
    let file = unsafe { File::from_raw_fd(fd) };
    let (dir, op, name) = (rust(&mut env, &dir), rust(&mut env, &op), rust(&mut env, &name));
    java(&mut env, reply(backup_op(file, Path::new(&dir), &op, &name)))
}

#[no_mangle]
pub extern "system" fn Java_expo_modules_ujsengine_Native_library<'a>(
    mut env: JNIEnv<'a>, _t: JObject<'a>, root: JString<'a>, id: JString<'a>, name: JString<'a>,
) -> jstring {
    let (root, id, name) = (rust(&mut env, &root), rust(&mut env, &id), rust(&mut env, &name));
    java(&mut env, reply(library(Path::new(&root), &id, &name)))
}

#[no_mangle]
pub extern "system" fn Java_expo_modules_ujsengine_Native_recover<'a>(
    mut env: JNIEnv<'a>, _t: JObject<'a>, fd: jint, tmp: JString<'a>, lines: jboolean,
) -> jstring {
    let file = unsafe { File::from_raw_fd(fd) };
    let tmp = rust(&mut env, &tmp);
    java(&mut env, reply(recover_to(file, Path::new(&tmp), lines != 0)))
}

#[no_mangle]
pub extern "system" fn Java_expo_modules_ujsengine_Native_publish<'a>(
    mut env: JNIEnv<'a>, _t: JObject<'a>, src: jint, dst: jint, tmp: JString<'a>,
) -> jstring {
    let (src, dst) = unsafe { (File::from_raw_fd(src), File::from_raw_fd(dst)) };
    let tmp = rust(&mut env, &tmp);
    java(&mut env, reply(publish(src, dst, Path::new(&tmp))))
}
