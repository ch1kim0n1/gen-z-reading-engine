//! Measurements for ADR 0018 (issue #181): reading book files that are
//! encrypted on the disk. A prototype. The app does not use it, and it only
//! touches made-up files in a temporary folder.
//!
//! `cargo run --release -p gzre-desktop --example sealed_files`
//!
//! The layout follows Google Tink's AES-GCM-HKDF streaming encryption with
//! 1 MiB segments: each file has its own key, made from the library's file key
//! and a random salt, and each segment has its own tag. The segment number and
//! a mark on the last one are part of the nonce, so a moved, missing or cut-off
//! segment does not open.

use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use gzre_ingestion::{PdfiumEngine, rasterize_pdf_page};
use gzre_storage::{Sealer, StorageKey};
use ring::aead::{AES_256_GCM, Aad, LessSafeKey, Nonce, UnboundKey};
use ring::hkdf::{HKDF_SHA256, Salt};
use ring::rand::{SecureRandom, SystemRandom};
use sha2::{Digest, Sha256};

type Res<T> = Result<T, Box<dyn std::error::Error>>;

const SEGMENT: usize = 1 << 20;
const TAG: usize = 16;
/// One length byte, a 32-byte salt and a 7-byte nonce prefix.
const HEADER: usize = 40;
const MB: usize = 1 << 20;

/// `name` is what the file is. It goes into the key, so one sealed file can't
/// stand in for another.
fn file_key(library: &[u8; 32], salt: &[u8], name: &str) -> Res<LessSafeKey> {
    let secret = Salt::new(HKDF_SHA256, salt).extract(library);
    let info = [name.as_bytes()];
    let okm = secret
        .expand(&info, &AES_256_GCM)
        .map_err(|_| "key derivation failed")?;
    Ok(LessSafeKey::new(UnboundKey::from(okm)))
}

fn nonce(prefix: &[u8], segment: usize, last: bool) -> Res<Nonce> {
    let mut n = [0; 12];
    n[..7].copy_from_slice(prefix);
    n[7..11].copy_from_slice(&u32::try_from(segment)?.to_be_bytes());
    n[11] = last.into();
    Ok(Nonce::assume_unique_for_key(n))
}

fn seal(library: &[u8; 32], name: &str, plain: &[u8], to: &mut impl Write) -> Res<()> {
    let mut header = [0; HEADER];
    header[0] = HEADER as u8;
    SystemRandom::new()
        .fill(&mut header[1..])
        .map_err(|_| "no random bytes")?;
    let key = file_key(library, &header[1..33], name)?;
    to.write_all(&header)?;
    let (mut left, mut segment) = (plain, 0);
    loop {
        // The header takes its place from the first segment.
        let room = SEGMENT - TAG - if segment == 0 { HEADER } else { 0 };
        let (now, rest) = left.split_at(room.min(left.len()));
        let mut out = Vec::with_capacity(now.len() + TAG);
        out.extend_from_slice(now);
        let n = nonce(&header[33..], segment, rest.is_empty())?;
        key.seal_in_place_append_tag(n, Aad::empty(), &mut out)
            .map_err(|_| "sealing failed")?;
        to.write_all(&out)?;
        if rest.is_empty() {
            return Ok(());
        }
        (left, segment) = (rest, segment + 1);
    }
}

/// Decrypts inside the buffer it was read into, so it needs no more memory
/// than reading the plain file does.
fn open(library: &[u8; 32], name: &str, mut data: Vec<u8>) -> Res<Vec<u8>> {
    if data.len() < HEADER + TAG || usize::from(data[0]) != HEADER {
        return Err("not a sealed file".into());
    }
    let key = file_key(library, &data[1..33], name)?;
    let prefix: [u8; 7] = data[33..HEADER].try_into()?;
    let (mut from, mut out, mut segment) = (HEADER, 0, 0);
    loop {
        let end = ((segment + 1) * SEGMENT).min(data.len());
        let n = nonce(&prefix, segment, end == data.len())?;
        out += key
            .open_within(n, Aad::empty(), &mut data[out..end], from - out..)
            .map_err(|_| "the file was changed or the key is wrong")?
            .len();
        if end == data.len() {
            data.truncate(out);
            return Ok(data);
        }
        (from, segment) = (end, segment + 1);
    }
}

fn read(library: &[u8; 32], name: &str, path: &Path) -> Res<Vec<u8>> {
    open(library, name, fs::read(path)?)
}

/// One segment out of the middle, without reading the rest.
fn read_segment(library: &[u8; 32], name: &str, path: &Path, segment: usize) -> Res<Vec<u8>> {
    let mut file = File::open(path)?;
    let mut header = [0; HEADER];
    file.read_exact(&mut header)?;
    file.seek(SeekFrom::Start((segment * SEGMENT) as u64))?;
    let mut data = vec![0; SEGMENT];
    file.read_exact(&mut data)?;
    let key = file_key(library, &header[1..33], name)?;
    let plain = key
        .open_in_place(
            nonce(&header[33..], segment, false)?,
            Aad::empty(),
            &mut data,
        )
        .map_err(|_| "the file was changed or the key is wrong")?
        .len();
    data.truncate(plain);
    Ok(data)
}

/// Must hold before any number is worth printing.
fn check(library: &[u8; 32]) -> Res<()> {
    let first = SEGMENT - TAG - HEADER;
    let next = SEGMENT - TAG;
    for size in [
        0,
        1,
        first - 1,
        first,
        first + 1,
        first + next,
        first + next + 1,
        3 * MB,
    ] {
        let plain = bytes(size);
        let mut sealed = vec![];
        seal(library, "a", &plain, &mut sealed)?;
        assert!(open(library, "a", sealed.clone())? == plain, "{size} bytes");
        assert!(open(library, "b", sealed.clone()).is_err(), "another name");
        assert!(open(&[9; 32], "a", sealed.clone()).is_err(), "another key");
        for at in [0, 5, 35, HEADER, sealed.len() / 2, sealed.len() - 1] {
            let mut bad = sealed.clone();
            bad[at] ^= 1;
            assert!(open(library, "a", bad).is_err(), "byte {at} changed");
        }
        for end in [0, HEADER, sealed.len() - 1, SEGMENT, 2 * SEGMENT] {
            if end < sealed.len() {
                assert!(
                    open(library, "a", sealed[..end].to_vec()).is_err(),
                    "cut at {end}"
                );
            }
        }
    }
    let mut swapped = vec![];
    seal(library, "a", &bytes(4 * MB), &mut swapped)?;
    let (left, right) = swapped[SEGMENT..3 * SEGMENT].split_at_mut(SEGMENT);
    left.swap_with_slice(right);
    assert!(open(library, "a", swapped).is_err(), "segments swapped");
    Ok(())
}

/// Bytes that don't repeat or compress.
fn bytes(size: usize) -> Vec<u8> {
    let mut out = vec![0; size];
    let mut x = 0x9E37_79B9_7F4A_7C15_u64;
    for piece in out.chunks_mut(8) {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        piece.copy_from_slice(&x.to_le_bytes()[..piece.len()]);
    }
    out
}

/// A one-page PDF with text and `size` bytes the page does not use.
fn pdf(size: usize) -> Vec<u8> {
    let line = "BT /F1 11 Tf 72 700 Td (A page made for a measurement.) Tj ET\n";
    let text: String = (0..45)
        .map(|n| line.replace("700", &(740 - n * 15).to_string()))
        .collect();
    let stream = |body: &[u8]| {
        [
            format!("<< /Length {} >>\nstream\n", body.len()).as_bytes(),
            body,
            b"\nendstream",
        ]
        .concat()
    };
    let objects = [
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>".to_vec(),
        stream(text.as_bytes()),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
        stream(&bytes(size)),
    ];
    let (mut out, mut table) = (b"%PDF-1.5\n".to_vec(), String::new());
    for (n, object) in objects.iter().enumerate() {
        table += &format!("{:010} 00000 n \n", out.len());
        out.extend(format!("{} 0 obj\n", n + 1).bytes());
        out.extend(object);
        out.extend(b"\nendobj\n");
    }
    let at = out.len();
    out.extend(format!("xref\n0 7\n0000000000 65535 f \n{table}trailer\n<< /Size 7 /Root 1 0 R >>\nstartxref\n{at}\n%%EOF\n").bytes());
    out
}

/// The middle, fastest and slowest of nine runs, after one that is not counted.
fn time<T>(mut work: impl FnMut() -> Res<T>) -> Res<[f64; 3]> {
    work()?;
    let mut runs = vec![];
    for _ in 0..9 {
        let start = Instant::now();
        let kept = work()?;
        runs.push(ms(start.elapsed()));
        drop(std::hint::black_box(kept));
    }
    runs.sort_by(f64::total_cmp);
    Ok([runs[4], runs[0], runs[8]])
}

fn ms(t: Duration) -> f64 {
    t.as_secs_f64() * 1000.0
}

fn show(what: &str, [middle, low, high]: [f64; 3]) {
    println!("  {what:<46} {middle:>9.2} ms  ({low:.2} to {high:.2})");
}

/// Moves one file the way the ADR describes: check, seal beside, read back,
/// rename, and only then delete the plain one.
fn move_one(library: &[u8; 32], from: &Path, to: &Path, sha256: &str) -> Res<()> {
    let plain = fs::read(from)?;
    if hex::encode(Sha256::digest(&plain)) != sha256 {
        return Err("the plain file is damaged".into());
    }
    let part = to.with_extension("part");
    let mut file = File::create(&part)?;
    seal(library, sha256, &plain, &mut file)?;
    file.sync_all()?;
    if read(library, sha256, &part)? != plain {
        return Err("the sealed file can't be read back".into());
    }
    fs::rename(&part, to)?;
    File::open(to.parent().ok_or("no folder")?)?.sync_all()?;
    fs::remove_file(from)?;
    Ok(())
}

fn moving(library: &[u8; 32], dir: &Path, count: usize, size: usize) -> Res<()> {
    let mut files = vec![];
    for n in 0..count {
        let mut plain = bytes(size);
        plain[..8].copy_from_slice(&n.to_le_bytes());
        let sha256 = hex::encode(Sha256::digest(&plain));
        let from = dir.join(format!("{n}.plain"));
        fs::write(&from, plain)?;
        files.push((from, dir.join(format!("{n}.sealed")), sha256));
    }
    let start = Instant::now();
    for (from, to, sha256) in &files {
        move_one(library, from, to, sha256)?;
    }
    let took = start.elapsed().as_secs_f64();
    let total = (count * size) as f64 / MB as f64;
    println!(
        "  {count} files of {:.1} MB: {took:.1} s, {:.0} MB/s, {:.1} ms a file",
        size as f64 / MB as f64,
        total / took,
        took * 1000.0 / count as f64
    );
    for (_, to, _) in files {
        fs::remove_file(to)?;
    }
    Ok(())
}

struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn main() -> Res<()> {
    if cfg!(debug_assertions) {
        return Err("Run this with --release. Debug numbers mean nothing.".into());
    }
    let key = StorageKey::generate();
    let library: [u8; 32] = Sha256::digest(format!("prototype:{}", key.as_str())).into();
    check(&library)?;
    println!("checks passed\n");

    let folder = Folder(std::env::temp_dir().join(format!("gzre-sealed-{}", std::process::id())));
    fs::create_dir(&folder.0)?;
    let at = |name: &str| folder.0.join(name);
    let sealer = Sealer::new(&key)?;

    for size in [MB / 10, MB, 10 * MB, 100 * MB, 500 * MB] {
        println!("{:.1} MB, in the disk cache", size as f64 / MB as f64);
        let content = bytes(size);
        let (plain, gcm, sql) = (at("plain"), at("gcm"), at("sql"));
        fs::write(&plain, &content)?;
        seal(&library, "x", &content, &mut File::create(&gcm)?)?;
        let _ = fs::remove_file(&sql);
        sealer.seal(File::open(&plain)?, &sql)?;
        assert!(read(&library, "x", &gcm)? == content);
        if size >= 10 * MB {
            let segment = size / MB / 2;
            let start = segment * (SEGMENT - TAG) - HEADER;
            let piece = read_segment(&library, "x", &gcm, segment)?;
            assert!(piece == content[start..start + SEGMENT - TAG]);
        }
        show("read plain (today)", time(|| Ok(fs::read(&plain)?))?);
        show("read AES-GCM segments", time(|| read(&library, "x", &gcm))?);
        show(
            "read SQLCipher file (as in backups)",
            time(|| {
                let mut out = Vec::with_capacity(size);
                sealer.open(&sql, &mut out)?;
                Ok(out)
            })?,
        );
        show(
            "read plain and compare SHA-256",
            time(|| Ok(Sha256::digest(fs::read(&plain)?)))?,
        );
        let new = at("new");
        show(
            "write plain, flushed to the disk",
            time(|| {
                let mut file = File::create(&new)?;
                file.write_all(&content)?;
                Ok(file.sync_all()?)
            })?,
        );
        show(
            "write AES-GCM segments, flushed",
            time(|| {
                let mut file = File::create(&new)?;
                seal(&library, "x", &content, &mut file)?;
                Ok(file.sync_all()?)
            })?,
        );
        if size >= 10 * MB {
            show(
                "read one segment from the middle",
                time(|| read_segment(&library, "x", &gcm, size / MB / 2))?,
            );
        }
        println!(
            "  on disk: plain {size}, AES-GCM {}, SQLCipher {} bytes\n",
            fs::metadata(&gcm)?.len(),
            fs::metadata(&sql)?.len()
        );
    }

    match PdfiumEngine::shared() {
        Err(e) => println!("PDF pages NOT RUN: {e}\n"),
        Ok(engine) => {
            for size in [MB, 100 * MB, 500 * MB] {
                println!("one page of a {} MB PDF, as page_image draws it", size / MB);
                let book = pdf(size);
                let (plain, gcm) = (at("plain"), at("gcm"));
                fs::write(&plain, &book)?;
                seal(&library, "x", &book, &mut File::create(&gcm)?)?;
                let draw = |bytes: Vec<u8>| -> Res<Vec<u8>> {
                    let page = rasterize_pdf_page(&engine, &bytes, 0, 1800)?;
                    let mut png = std::io::Cursor::new(vec![]);
                    page.write_to(&mut png, image::ImageFormat::Png)?;
                    Ok(png.into_inner())
                };
                assert!(draw(fs::read(&plain)?)? == draw(read(&library, "x", &gcm)?)?);
                show("plain file", time(|| draw(fs::read(&plain)?))?);
                show("AES-GCM file", time(|| draw(read(&library, "x", &gcm)?))?);
            }
            println!();
        }
    }

    println!("moving a library: check, seal, flush, read back, rename, delete");
    moving(&library, &folder.0, 200, 10 * MB)?;
    moving(&library, &folder.0, 1000, MB / 10)?;
    Ok(())
}
