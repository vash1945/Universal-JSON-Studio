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
use ujs_core::{pending, restore, save, selftest, Format, HashReader, Index, Patch};

/// Satu file terbuka pada satu waktu: (indeks, hash isi).
static SESSION: Mutex<Option<(Index, u64)>> = Mutex::new(None);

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

/// `patches`: satu baris per edit, "start end nilai".
fn parse(patches: &str) -> io::Result<Vec<Patch>> {
    patches
        .lines()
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
