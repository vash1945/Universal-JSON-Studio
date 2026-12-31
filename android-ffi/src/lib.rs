//! Jembatan JNI. Kotlin menyerahkan file descriptor SAF; fungsi di sini
//! mengambil alih kepemilikannya dan mengembalikan hasil sebagai teks JSON.

use jni::objects::JObject;
use jni::sys::{jboolean, jint, jstring};
use jni::JNIEnv;
use std::fs::{self, File};
use std::io::{self, BufWriter};
use std::os::fd::FromRawFd;
use std::os::unix::fs::MetadataExt;
use std::time::Instant;
use ujs_core::{apply_patches, scan, Format};

fn format(lines: bool) -> Format {
    if lines { Format::JsonLines } else { Format::Json }
}

fn peak_mb() -> u64 {
    fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            let l = s.lines().find(|l| l.starts_with("VmHWM:"))?;
            l.split_whitespace().nth(1)?.parse::<u64>().ok()
        })
        .map_or(0, |kb| kb / 1024)
}

fn failure(e: io::Error) -> String {
    format!("{{\"failure\":\"{}\"}}", e.to_string().replace(['"', '\\'], "'"))
}

/// # Safety
/// `fd` harus descriptor terbuka yang tidak dipakai pihak lain.
pub unsafe fn scan_fd(fd: i32, lines: bool) -> String {
    let file = File::from_raw_fd(fd);
    let t = Instant::now();
    match scan(file, format(lines), 64 * 1024) {
        Ok(r) => {
            let errors: Vec<String> = r
                .errors
                .iter()
                .take(5)
                .map(|e| format!("{{\"kind\":\"{:?}\",\"line\":{},\"column\":{}}}", e.kind, e.line, e.column))
                .collect();
            format!(
                "{{\"valid\":{},\"bytes\":{},\"values\":{},\"records\":{},\"errorCount\":{},\"errors\":[{}],\"ms\":{},\"peakMb\":{}}}",
                r.is_valid(), r.bytes, r.values, r.records, r.error_count,
                errors.join(","), t.elapsed().as_millis(), peak_mb()
            )
        }
        Err(e) => failure(e),
    }
}

/// Salin sumber ke tujuan lewat mesin patch (tanpa patch) untuk menguji tulis SAF.
///
/// # Safety
/// Keduanya harus descriptor terbuka yang tidak dipakai pihak lain.
pub unsafe fn copy_fd(src: i32, dst: i32, lines: bool) -> String {
    let mut src = File::from_raw_fd(src);
    let dst = File::from_raw_fd(dst);
    let t = Instant::now();
    let mut run = || -> io::Result<()> {
        let (a, b) = (src.metadata()?, dst.metadata()?);
        if (a.dev(), a.ino()) == (b.dev(), b.ino()) {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "tujuan sama dengan sumber"));
        }
        // Dikosongkan hanya setelah dipastikan bukan file sumber.
        dst.set_len(0)?;
        let mut w = BufWriter::new(&dst);
        apply_patches(&mut src, &mut w, format(lines), &[])?;
        drop(w);
        dst.sync_all()
    };
    match run() {
        Ok(()) => format!("{{\"ms\":{},\"peakMb\":{}}}", t.elapsed().as_millis(), peak_mb()),
        Err(e) => failure(e),
    }
}

fn to_java(env: JNIEnv, s: String) -> jstring {
    env.new_string(s).map_or(std::ptr::null_mut(), |v| v.into_raw())
}

#[no_mangle]
pub extern "system" fn Java_expo_modules_ujsengine_Native_scanFd<'a>(
    env: JNIEnv<'a>, _this: JObject<'a>, fd: jint, lines: jboolean,
) -> jstring {
    // SAFETY: Kotlin memanggil detachFd(), jadi kepemilikan berpindah ke sini.
    let out = unsafe { scan_fd(fd, lines != 0) };
    to_java(env, out)
}

#[no_mangle]
pub extern "system" fn Java_expo_modules_ujsengine_Native_copyFd<'a>(
    env: JNIEnv<'a>, _this: JObject<'a>, src: jint, dst: jint, lines: jboolean,
) -> jstring {
    // SAFETY: sama seperti di atas.
    let out = unsafe { copy_fd(src, dst, lines != 0) };
    to_java(env, out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::fd::IntoRawFd;

    fn rw(p: &std::path::Path) -> i32 {
        File::options().read(true).write(true).open(p).unwrap().into_raw_fd()
    }

    #[test]
    fn scan_dan_salin() {
        let dir = std::env::temp_dir();
        let (a, b) = (dir.join("ujs_a.json"), dir.join("ujs_b.json"));
        fs::write(&a, "{\"x\":[1,2]}").unwrap();
        fs::write(&b, "isi lama yang lebih panjang").unwrap();
        unsafe {
            assert!(scan_fd(rw(&a), false).contains("\"valid\":true"));
            assert!(copy_fd(rw(&a), rw(&b), false).contains("\"ms\""));
            assert!(copy_fd(rw(&a), rw(&a), false).contains("failure"));
        }
        assert_eq!(fs::read(&a).unwrap(), fs::read(&b).unwrap());
    }
}
