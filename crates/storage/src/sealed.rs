//! The encrypted form of a book file, recording or picture in the library
//! folder (ADR 0018). One format number, then the layout that Google published
//! for Tink's AES-GCM-HKDF streaming encryption: each file has its own key,
//! made from the library's file key, a random salt and the file's stored name.
//! Each piece has its own seal, and its number and a mark on the last one are
//! part of it. So a changed, moved, missing or cut-off piece does not open.
//! `ring` does the encryption.

use std::io::{self, Read, Write};

use ring::aead::{AES_256_GCM, Aad, Algorithm, LessSafeKey, Nonce, UnboundKey};
use ring::hkdf::{self, HKDF_SHA256, Salt};
use ring::rand::{SecureRandom, SystemRandom};
use sha2::{Digest, Sha256};

use crate::store::valid_key;
use crate::{StorageKey, StorageResult};

const FORMAT: u8 = 1;
const TAG: usize = 16;
const PREFIX: usize = 7;

/// Tink's parameters. The app uses one set; its test files need others.
struct Layout {
    hash: hkdf::Algorithm,
    cipher: &'static Algorithm,
    /// Bytes of one piece on the disk, with its seal.
    piece: usize,
}

const fn ours() -> Layout {
    Layout {
        hash: HKDF_SHA256,
        cipher: &AES_256_GCM,
        piece: 1 << 20,
    }
}

fn bad(what: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, what)
}

/// What makes one file's pieces: its key, the start of every nonce, and the
/// number of the next piece.
struct Pieces {
    key: LessSafeKey,
    prefix: [u8; PREFIX],
    next: u32,
}

impl Pieces {
    /// `random` is the salt and the start of the nonces.
    fn new(layout: &Layout, library: &[u8], random: &[u8], name: &str) -> io::Result<Self> {
        let (salt, prefix) = random.split_at(random.len() - PREFIX);
        let secret = Salt::new(layout.hash, salt).extract(library);
        let info = [name.as_bytes()];
        let made = secret
            .expand(&info, layout.cipher)
            .map_err(|_| bad("no key for the file"))?;
        Ok(Self {
            key: LessSafeKey::new(UnboundKey::from(made)),
            prefix: prefix.try_into().map_err(io::Error::other)?,
            next: 0,
        })
    }

    /// Never gives the same nonce twice.
    fn nonce(&mut self, last: bool) -> io::Result<Nonce> {
        let mut n = [0; 12];
        n[..PREFIX].copy_from_slice(&self.prefix);
        n[PREFIX..11].copy_from_slice(&self.next.to_be_bytes());
        n[11] = last.into();
        self.next = self
            .next
            .checked_add(1)
            .ok_or_else(|| bad("the file is too large"))?;
        Ok(Nonce::assume_unique_for_key(n))
    }
}

/// Encrypts what is written to it. Only `finish` marks the last piece: without
/// it the file counts as cut off and does not open.
pub struct Sealing<W: Write> {
    to: W,
    pieces: Pieces,
    plain: Vec<u8>,
    /// Bytes that fit into the piece now being filled, and into later ones.
    room: usize,
    later: usize,
}

impl<W: Write> Sealing<W> {
    fn begin(
        layout: &Layout,
        library: &[u8],
        name: &str,
        random: &[u8],
        mut to: W,
    ) -> io::Result<Self> {
        let pieces = Pieces::new(layout, library, random, name)?;
        let header = 1 + random.len();
        to.write_all(&[u8::try_from(header).map_err(io::Error::other)?])?;
        to.write_all(random)?;
        let later = layout.piece - TAG;
        Ok(Self {
            to,
            pieces,
            plain: Vec::new(),
            // The header takes its place from the first piece.
            room: later - header,
            later,
        })
    }

    fn put_piece(&mut self, last: bool) -> io::Result<()> {
        // Taken out first: after an error nothing is sealed a second time.
        let mut piece = std::mem::take(&mut self.plain);
        let nonce = self.pieces.nonce(last)?;
        self.pieces
            .key
            .seal_in_place_append_tag(nonce, Aad::empty(), &mut piece)
            .map_err(|_| bad("the file could not be encrypted"))?;
        self.to.write_all(&piece)?;
        piece.clear();
        self.plain = piece;
        self.room = self.later;
        Ok(())
    }

    pub fn finish(mut self) -> io::Result<W> {
        self.put_piece(true)?;
        Ok(self.to)
    }
}

impl<W: Write> Write for Sealing<W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if bytes.is_empty() {
            return Ok(0);
        }
        // A full piece waits until more comes: it may be the last one.
        if self.plain.len() == self.room {
            self.put_piece(false)?;
        }
        let now = bytes.len().min(self.room - self.plain.len());
        self.plain.extend_from_slice(&bytes[..now]);
        Ok(now)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.to.flush()
    }
}

/// Decrypts what is read from it, piece by piece. Every byte it gives was
/// checked, but only the end of the file (`Ok(0)`) says that none is missing.
pub struct Opening<R: Read> {
    from: R,
    pieces: Pieces,
    /// Size on the disk of the next piece, and of later ones.
    size: usize,
    later: usize,
    /// A byte of the next piece: there is one.
    ahead: Vec<u8>,
    done: bool,
    plain: Vec<u8>,
    at: usize,
}

impl<R: Read> Opening<R> {
    fn begin(layout: &Layout, library: &[u8], name: &str, mut from: R) -> io::Result<Self> {
        let mut random = vec![0; layout.cipher.key_len() + PREFIX];
        let mut length = [0];
        from.read_exact(&mut length)?;
        if usize::from(length[0]) != 1 + random.len() {
            return Err(bad("this is not an encrypted file of the library"));
        }
        from.read_exact(&mut random)?;
        Ok(Self {
            from,
            pieces: Pieces::new(layout, library, &random, name)?,
            size: layout.piece - 1 - random.len(),
            later: layout.piece,
            ahead: vec![],
            done: false,
            plain: vec![],
            at: 0,
        })
    }

    /// Adds the next piece to `out`, decrypted in the place it was read into.
    /// False when there is none.
    fn piece(&mut self, out: &mut Vec<u8>) -> io::Result<bool> {
        if self.done {
            return Ok(false);
        }
        let start = out.len();
        out.append(&mut self.ahead);
        let want = self.size + 1 - (out.len() - start);
        (&mut self.from).take(want as u64).read_to_end(out)?;
        if out.len() - start > self.size {
            self.ahead.extend(out.pop());
        } else {
            self.done = true;
        }
        self.size = self.later;
        let nonce = self.pieces.nonce(self.done)?;
        let opened = self
            .pieces
            .key
            .open_in_place(nonce, Aad::empty(), &mut out[start..])
            .map(|plain| plain.len());
        match opened {
            Ok(length) => {
                out.truncate(start + length);
                Ok(true)
            }
            Err(_) => {
                out.truncate(start);
                self.done = true;
                Err(bad("the file was changed, or its key is another one"))
            }
        }
    }
}

impl<R: Read> Read for Opening<R> {
    fn read(&mut self, to: &mut [u8]) -> io::Result<usize> {
        while self.at == self.plain.len() {
            let mut plain = std::mem::take(&mut self.plain);
            plain.clear();
            self.at = 0;
            if !self.piece(&mut plain)? {
                return Ok(0);
            }
            self.plain = plain;
        }
        let now = to.len().min(self.plain.len() - self.at);
        to[..now].copy_from_slice(&self.plain[self.at..self.at + now]);
        self.at += now;
        Ok(now)
    }

    fn read_to_end(&mut self, out: &mut Vec<u8>) -> io::Result<usize> {
        let start = out.len();
        out.extend_from_slice(&self.plain[self.at..]);
        self.at = self.plain.len();
        while self.piece(out)? {}
        Ok(out.len() - start)
    }
}

/// The key of the library's files. It is made from the library's key, like the
/// one for backups, so no second secret can be lost.
pub struct FileKey {
    key: [u8; 32],
}

impl FileKey {
    pub fn new(key: &StorageKey) -> StorageResult<Self> {
        let key = valid_key(key)?;
        Ok(Self {
            key: Sha256::digest(format!("gzre library file key 1:{key}")).into(),
        })
    }

    /// The name a file is stored under. It depends on the key, so it does not
    /// show what the file is to someone who has the same file.
    pub fn name(&self, what: &str) -> String {
        hex::encode(Sha256::digest(format!(
            "gzre library file name 1:{}:{what}",
            hex::encode(self.key)
        )))
    }

    /// Encrypts what is written to the result into `to`. `name` is the stored
    /// name: under another one the file does not open.
    pub fn seal<W: Write>(&self, name: &str, mut to: W) -> io::Result<Sealing<W>> {
        let mut random = [0; 32 + PREFIX];
        SystemRandom::new()
            .fill(&mut random)
            .map_err(|_| io::Error::other("no random bytes"))?;
        to.write_all(&[FORMAT])?;
        Sealing::begin(&ours(), &self.key, name, &random, to)
    }

    pub fn open<R: Read>(&self, name: &str, mut from: R) -> io::Result<Opening<R>> {
        let mut format = [0];
        from.read_exact(&mut format)?;
        if format[0] != FORMAT {
            return Err(bad("this is not an encrypted file of the library"));
        }
        Opening::begin(&ours(), &self.key, name, from)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::aead::AES_128_GCM;
    use ring::hkdf::{HKDF_SHA1_FOR_LEGACY_USE_ONLY, HKDF_SHA512};

    fn hex(text: &str) -> Vec<u8> {
        ::hex::decode(text).unwrap()
    }

    /// Every test file Tink publishes for this layout: tink-cc, commit
    /// 46f5a956, tink/streamingaead/internal/testing/
    /// aes_gcm_hkdf_streaming_test_vectors.cc (Apache License 2.0). Each one
    /// opens, and sealing the same text with the same random bytes gives the
    /// same file.
    #[test]
    fn tinks_test_files_open_and_are_made_again() {
        let short = "6eb56cdc726dfbe5d57f2fcdc6e9345b";
        let long = "00112233445566778899aabbccddeeff6eb56cdc726dfbe5d57f2fcdc6e9345b";
        let sha1 = HKDF_SHA1_FOR_LEGACY_USE_ONLY;
        let empty_256 = "28fae780c70a82d1256c8303a1261ac6a98cf557b4e173967a62f3c149517ba5b2431da93b3c6e90f508b34dc14bfda59bab05681c6ad3fa";
        let files = [
            (
                (sha1, &AES_128_GCM, 64),
                short,
                "This is a fairly long plaintext. It is of the exact length to create three output blocks. ",
                "aad",
                "1893b3af5e14ab378d065addfc8484da642c0862877baea8\
                 db92d9c77406a406168478821c4298eab3e6d531277f4c1a051714faebcaefcbca7b7be05e9445ea\
                 a0bb2904153398a25084dd80ae0edcd1c3079fcea2cd3770630ee36f7539207b8ec9d754956d486b71cdf989f0ed6fba6779b63558be0a66e668df14e1603cd2\
                 af8944844078345286d0b292e772e7190775c51a0f83e40c0b75821027e7e538e111",
            ),
            (
                (sha1, &AES_128_GCM, 64),
                short,
                "",
                "",
                "18ec99b2c3884194023bd41bb9bff309205354c750fa0cb3c0d02609abf71f88eaeaa48d7deca27f",
            ),
            (
                (HKDF_SHA256, &AES_128_GCM, 64),
                short,
                "",
                "",
                "18be78bce0cab6fd38a9041eea8ab0ffc4cf17e3c00b661d3927f5f79069f41a210fedc40b25648c",
            ),
            (
                (HKDF_SHA512, &AES_128_GCM, 64),
                short,
                "",
                "",
                "18fec8139ccb406e0f140d7e2bcc41e1b899bc1b121574cc31d1c78ed2ca1cdf324665b8dce21095",
            ),
            (
                (sha1, &AES_128_GCM, 64),
                long,
                "",
                "",
                "180880e85a24207a7b72cefde26306ed09d7d76e58104b751d005a3ffd72dd6151f0d9c8ccf163f7",
            ),
            ((sha1, &AES_256_GCM, 64), long, "", "", empty_256),
            ((sha1, &AES_256_GCM, 128), long, "", "", empty_256),
            (
                (sha1, &AES_256_GCM, 120),
                long,
                "BLOCK 1.BLOCK 2.BLOCK 3.BLOCK 4.BLOCK 5.BLOCK 6.BLOCK 7.BLOCK 8.",
                "\0\x01\x02\x03",
                "28782994617714a80fa085e15051a16854522330d6d0f26c049b2192f09cdd98b2eb90c753bfff277a29e54fa4afb15d648c28477eb07f012535c767f5fdce24ffffae318480c1d37357d6d3c511159318afa09ef38aa3f5456fd7817c5c02dd6e1a7fef174c8bd24e38b5982ac105497c0101ac5581fe5b",
            ),
        ];
        for (n, ((hash, cipher, piece), key, text, name, file)) in files.into_iter().enumerate() {
            let layout = Layout {
                hash,
                cipher,
                piece,
            };
            let (key, file) = (hex(key), hex(file));
            let mut opened = vec![];
            Opening::begin(&layout, &key, name, &file[..])
                .unwrap()
                .read_to_end(&mut opened)
                .unwrap();
            assert_eq!(opened, text.as_bytes(), "file {n}");

            let random = &file[1..usize::from(file[0])];
            let mut again = Sealing::begin(&layout, &key, name, random, vec![]).unwrap();
            again.write_all(text.as_bytes()).unwrap();
            assert_eq!(again.finish().unwrap(), file, "file {n}");
        }
    }

    fn noise(size: usize) -> Vec<u8> {
        let mut x = 0x9E37_79B9_7F4A_7C15_u64;
        let mut out = vec![];
        while out.len() < size {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            out.extend(x.to_le_bytes());
        }
        out.truncate(size);
        out
    }

    fn seal(key: &FileKey, name: &str, plain: &[u8]) -> Vec<u8> {
        let mut to = key.seal(name, vec![]).unwrap();
        to.write_all(plain).unwrap();
        to.finish().unwrap()
    }

    fn open(key: &FileKey, name: &str, file: &[u8]) -> io::Result<Vec<u8>> {
        let mut whole = vec![];
        let all = key
            .open(name, file)
            .and_then(|mut f| f.read_to_end(&mut whole));
        // Reading in small steps must give the same.
        let mut steps = vec![];
        let mut step = [0; 70_001];
        let in_steps = key.open(name, file).and_then(|mut f| {
            loop {
                match f.read(&mut step)? {
                    0 => return Ok(()),
                    n => steps.extend_from_slice(&step[..n]),
                }
            }
        });
        assert_eq!(all.is_ok(), in_steps.is_ok());
        assert_eq!(whole, steps);
        all.map(|_| whole)
    }

    #[test]
    fn any_size_comes_back_and_nothing_changed_opens() {
        const PIECE: usize = 1 << 20;
        let key = FileKey::new(&StorageKey::generate()).unwrap();
        let other = FileKey::new(&StorageKey::generate()).unwrap();
        let first = PIECE - TAG - 40;
        let next = PIECE - TAG;
        for size in [
            0,
            1,
            first - 1,
            first,
            first + 1,
            first + next,
            first + next + 1,
        ] {
            let plain = noise(size);
            let file = seal(&key, "a", &plain);
            let pieces = 1 + size.saturating_sub(first).div_ceil(next);
            assert_eq!(file.len(), size + 57 + 16 * (pieces - 1), "{size} bytes");
            assert!(open(&key, "a", &file).unwrap() == plain, "{size} bytes");
            assert!(open(&key, "b", &file).is_err(), "another name");
            assert!(open(&other, "a", &file).is_err(), "another key");
            for at in [0, 1, 6, 36, 41, file.len() / 2, file.len() - 1] {
                let mut changed = file.clone();
                changed[at] ^= 1;
                assert!(open(&key, "a", &changed).is_err(), "byte {at} changed");
            }
            for end in [0, 1, 41, file.len() - 1, 1 + PIECE, 1 + 2 * PIECE] {
                if end < file.len() {
                    assert!(open(&key, "a", &file[..end]).is_err(), "cut at {end}");
                }
            }
            let longer = [&file[..], b"more"].concat();
            assert!(open(&key, "a", &longer).is_err(), "added to");
        }
        let mut file = seal(&key, "a", &noise(4 * PIECE));
        let (left, right) = file[1 + PIECE..1 + 3 * PIECE].split_at_mut(PIECE);
        left.swap_with_slice(right);
        assert!(open(&key, "a", &file).is_err(), "pieces swapped");

        // Not finished: every whole piece is there, and it still doesn't open.
        let mut to = key.seal("a", vec![]).unwrap();
        to.write_all(&noise(2 * PIECE)).unwrap();
        let left = std::mem::take(&mut to.to);
        assert!(left.len() > PIECE && open(&key, "a", &left).is_err());

        // The same file twice never gives the same bytes; its name stays.
        assert_ne!(seal(&key, "a", b"one"), seal(&key, "a", b"one"));
        assert_eq!(key.name("x"), key.name("x"));
        assert!(key.name("x") != key.name("y") && key.name("x") != other.name("x"));
    }
}
