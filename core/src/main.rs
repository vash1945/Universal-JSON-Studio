//! CLI untuk uji Fase 0: scan, gen, patch.

use std::fs::{self, File};
use std::io::{self, BufWriter, Write};
use std::time::Instant;
use ujs_core::{apply_patches, scan, Format, Patch};

fn peak_rss_mb() -> Option<u64> {
    let s = fs::read_to_string("/proc/self/status").ok()?;
    let line = s.lines().find(|l| l.starts_with("VmHWM:"))?;
    Some(line.split_whitespace().nth(1)?.parse::<u64>().ok()? / 1024)
}

fn gen(path: &str, mb: u64, format: Format) -> io::Result<()> {
    let mut w = BufWriter::new(File::create(path)?);
    let lines = format == Format::JsonLines;
    let (mut size, mut i) = (0u64, 0u64);
    if !lines {
        w.write_all(b"{\"items\":[")?;
    }
    while size < mb * 1024 * 1024 {
        let sep = if lines || i == 0 { "" } else { "," };
        let rec = format!(
            "{sep}{{\"id\":{i},\"name\":\"Item {i}\",\"description\":\"Deskripsi é \\\"{i}\\\"\",\"price\":{}.50,\"active\":{},\"tags\":[\"a\",\"b\"],\"note\":null}}{}",
            i % 1000, i % 2 == 0, if lines { "\n" } else { "" }
        );
        w.write_all(rec.as_bytes())?;
        size += rec.len() as u64;
        i += 1;
    }
    if !lines {
        w.write_all(b"]}")?;
    }
    w.flush()
}

fn main() -> io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let usage = || io::Error::new(io::ErrorKind::InvalidInput,
        "pakai: scan <file> | gen <file> <MB> | patch <file> <out> <start> <end> <json>");
    let path = args.get(1).ok_or_else(usage)?;
    let format = Format::from_name(path).ok_or_else(usage)?;
    match (args[0].as_str(), args.len()) {
        ("gen", 3) => gen(path, args[2].parse().map_err(|_| usage())?, format)?,
        ("scan", 2) => {
            let t = Instant::now();
            let r = scan(File::open(path)?, format, 64 * 1024)?;
            let secs = t.elapsed().as_secs_f64();
            println!(
                "format={format:?} valid={} bytes={} values={} records={} spans={} waktu={secs:.2}s MB/s={:.0} puncakRSS={:?}MB",
                r.is_valid(), r.bytes, r.values, r.records, r.spans.len(),
                r.bytes as f64 / 1048576.0 / secs, peak_rss_mb()
            );
            for e in r.errors.iter().take(5) {
                println!("  {:?} baris {} kolom {} (byte {})", e.kind, e.line, e.column, e.offset);
            }
            if !r.is_valid() {
                std::process::exit(1);
            }
        }
        ("patch", 6) => {
            let out = &args[2];
            let patch = Patch {
                start: args[3].parse().map_err(|_| usage())?,
                end: args[4].parse().map_err(|_| usage())?,
                bytes: args[5].clone().into_bytes(),
            };
            let t = Instant::now();
            // Temp + validasi + rename: target tidak pernah setengah jadi.
            let tmp = format!("{out}.tmp");
            let mut w = BufWriter::new(File::create(&tmp)?);
            apply_patches(&mut File::open(path)?, &mut w, format, &[patch])?;
            w.into_inner().map_err(|e| e.into_error())?.sync_all()?;
            if !scan(File::open(&tmp)?, format, u64::MAX)?.is_valid() {
                fs::remove_file(&tmp)?;
                return Err(io::Error::new(io::ErrorKind::InvalidData, "hasil tidak valid, dibatalkan"));
            }
            fs::rename(&tmp, out)?;
            println!("tersimpan {out} dalam {:.2}s puncakRSS={:?}MB", t.elapsed().as_secs_f64(), peak_rss_mb());
        }
        _ => return Err(usage()),
    }
    Ok(())
}
