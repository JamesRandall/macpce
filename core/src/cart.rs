//! What there is to run: HuCards, in whatever files of them come wrapped in,
//! and discs with the System Card that starts them.

use crate::disc::Disc;
use std::io::Read;
use std::path::Path;
use std::sync::Arc;

/// What else is on the card.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Board {
    Plain,
    /// Street Fighter II's: most of it's seen a half a megabyte at a time.
    Banked,
    /// Populous's has 32K of memory.
    Memory,
}

#[derive(Clone)]
pub struct Cart {
    /// The HuCard's ROM: or the System Card's, for a disc.
    pub rom: Vec<u8>,
    pub title: String,
    pub board: Board,
    /// It's for the SuperGrafx.
    pub sgx: bool,
    /// Its bits were the other way round, as they are on American cards.
    pub reversed: bool,
    /// It had 512 bytes in front from whatever copied it.
    pub header: bool,
    pub disc: Option<Arc<Disc>>,
    pub system: Option<System>,
    pub crc: u32,
    /// A number that's different for everything there is to run.
    pub id: u32,
}

const BANK: usize = 0x2000;
const BIGGEST: usize = 16 << 20;

/// The five games there were for the SuperGrafx, by their CRCs; and Populous.
const SUPERGRAFX: [u32; 5] = [0xB486_A8ED, 0x1F04_1166, 0x3B13_AF61, 0x4C21_26B0, 0x8C45_88E2];
const POPULOUS: u32 = 0x083C_956A;

pub fn crc(b: &[u8]) -> u32 {
    let mut c = flate2::Crc::new();
    c.update(b);
    c.sum()
}
fn name(p: &Path) -> String {
    p.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

impl Cart {
    /// `system` is the System Card for a disc.
    pub fn open(path: &Path, system: Option<System>) -> Result<Cart, String> {
        if is_disc(path) {
            return Ok(Cart::disc(Disc::open(path)?, system.unwrap_or_else(System::ours)));
        }
        let b = std::fs::read(path).map_err(|e| format!("“{}” can’t be read: {e}.", name(path)))?;
        let mut c = Cart::new(&b, &name(path))?;
        c.title = title(&name(path));
        Ok(c)
    }

    pub fn disc(d: Disc, system: System) -> Cart {
        let title = if d.title.is_empty() { d.path.as_deref().map_or("Disc".into(), |p| title(&name(p))) } else { d.title.clone() };
        Cart { rom: system.rom.clone(), title, board: Board::Plain, sgx: false, reversed: false, header: false, id: d.id, disc: Some(Arc::new(d)), crc: system.crc, system: Some(system) }
    }

    /// From a file's bytes: a ROM, or a ZIP or gzip with one in. What the file's called can say what it's for.
    pub fn new(b: &[u8], file: &str) -> Result<Cart, String> {
        let (b, inner) = unwrap(b)?;
        let header = b.len() % BANK == 512 && b.len() > 512;
        let mut rom = if header { b[512..].to_vec() } else { b.to_vec() };
        if rom.len() > BIGGEST {
            return Err("It’s too big to be a HuCard.".into());
        }
        if rom.len() < 512 {
            return Err("It’s too small to be a HuCard.".into());
        }
        // (The CRCs are of the whole of it, as it was.)
        let sum = crc(&rom);
        rom.resize(rom.len().next_multiple_of(BANK), 0xFF);
        // It starts from the end of the first 8K, which has to say to go somewhere in it.
        let start = |rom: &[u8], f: fn(u8) -> u8| f(rom[BANK - 1]) >= 0xE0 && (f(rom[BANK - 1]), f(rom[BANK - 2])) != (0xFF, 0xFF);
        let reversed = !start(&rom, |v| v) && start(&rom, u8::reverse_bits);
        if reversed {
            rom.iter_mut().for_each(|v| *v = v.reverse_bits());
        }
        if !start(&rom, |v| v) {
            return Err("It doesn’t look like a HuCard: there’s nothing in it to say where to start.".into());
        }
        let sgx = [file, &inner].iter().any(|n| n.to_lowercase().ends_with(".sgx")) || SUPERGRAFX.contains(&sum);
        let board = if sum == POPULOUS { Board::Memory } else if rom.len() > 0x80 * BANK { Board::Banked } else { Board::Plain };
        Ok(Cart { rom, title: String::new(), board, sgx, reversed, header, disc: None, system: None, crc: sum, id: sum })
    }

    /// Which 8K of the ROM's in each of the 128 banks there are for it.
    pub fn banks(&self, high: u8) -> [u16; 128] {
        let n = self.rom.len() / BANK;
        // How the bigger ones repeat, in 128Ks: they're two or three chips.
        let parts: [usize; 8] = match (self.board, n) {
            (Board::Banked, _) => std::array::from_fn(|i| if i < 4 { i } else { i + high as usize * 4 }),
            (_, 0x30) => [0, 1, 0, 1, 2, 2, 2, 2],
            (_, 0x40) => [0, 1, 2, 3, 2, 3, 2, 3],
            (_, 0x60) => [0, 1, 2, 3, 4, 5, 4, 5],
            _ => std::array::from_fn(|i| i),
        };
        // (Sizes that aren't a power of two repeat as if they'd been padded to one.)
        let round = n.next_power_of_two();
        std::array::from_fn(|i| {
            let b = (parts[i >> 4] * 16 + (i & 15)) % round;
            if b < n { b as u16 } else { b as u16 % n as u16 }
        })
    }

    pub fn board_name(&self) -> &'static str {
        match (self.board, &self.disc) {
            (_, Some(_)) => "CD-ROM²",
            (Board::Plain, _) => "HuCard",
            (Board::Banked, _) => "HuCard with banks",
            (Board::Memory, _) => "HuCard with 32K of memory",
        }
    }
}

/// A System Card: what's in the console when there's a disc in the drive.
#[derive(Clone)]
pub struct System {
    pub rom: Vec<u8>,
    pub name: String,
    pub crc: u32,
    /// It has another 192K of memory on it.
    pub super_card: bool,
    /// It's the one that comes with MacPCE.
    pub ours: bool,
}

/// The ones there were, by their CRCs, and whether they've the memory.
const SYSTEMS: [(u32, &str, bool); 7] = [
    (0x3F9F_95A4, "CD-ROM² System Card 1.0", false),
    (0x5252_0BC6, "CD-ROM² System Card 2.0", false),
    (0x283B_74E0, "CD-ROM² System Card 2.1", false),
    (0x6D9A_73EF, "Super CD-ROM² System Card 3.0", true),
    (0xFF2A_5EC3, "TurboGrafx-CD System Card 2.0", false),
    (0x2B5B_75FE, "TurboGrafx-CD Super System Card 3.0", true),
    (0x51A1_2D90, "Games Express CD Card", false),
];

impl System {
    /// The one that comes with MacPCE.
    pub fn ours() -> System {
        let rom = crate::system::rom().to_vec();
        System { crc: crc(&rom), name: "MacPCE System Card".into(), rom, super_card: true, ours: true }
    }

    pub fn open(path: &Path) -> Result<System, String> {
        let b = std::fs::read(path).map_err(|e| format!("“{}” can’t be read: {e}.", name(path)))?;
        let not = || format!("“{}” isn’t a System Card.", name(path));
        let c = Cart::new(&b, "").map_err(|_| not())?;
        let (called, super_card) = match SYSTEMS.iter().find(|s| s.0 == c.crc) {
            Some(s) => (s.1.to_string(), s.2),
            // One that isn't listed, such as one that's been patched: it still has to be a table of jumps to be of any use.
            None => {
                let table = c.rom.chunks(3).take(48).filter(|j| j[0] == 0x4C && j[2] >= 0xE0).count();
                if c.rom.len() < 0x4_0000 || c.rom.len() > 0x8_0000 || table < 40 {
                    return Err(not());
                }
                ("A System Card that isn’t on the list".into(), true)
            }
        };
        Ok(System { crc: c.crc, rom: c.rom, name: called, super_card, ours: false })
    }
}

/// What a file's called, without its extension.
fn title(n: &str) -> String {
    n.rsplit_once('.').map_or(n, |x| x.0).trim().to_string()
}
fn ends(n: &str, with: &[&str]) -> bool {
    let l = n.to_lowercase();
    with.iter().any(|e| l.ends_with(e))
}
/// Whether a file's name is one a ROM might have.
pub fn is_rom_name(n: &str) -> bool {
    ends(n, &[".pce", ".sgx", ".bin", ".rom"])
}
/// Whether a file's a disc: by its name, or for a BIN by what's in it.
pub fn is_disc(p: &Path) -> bool {
    let n = name(p);
    if ends(&n, &[".cue", ".chd", ".iso", ".img", ".ccd"]) {
        return true;
    }
    let mut head = [0; 12];
    ends(&n, &[".bin"]) && (p.with_extension("cue").exists() || std::fs::File::open(p).and_then(|mut f| f.read_exact(&mut head)).is_ok() && head == [0, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 0])
}

/// What was in a file, and what that was called.
fn unwrap(b: &[u8]) -> Result<(std::borrow::Cow<'_, [u8]>, String), String> {
    if b.starts_with(&[0x1F, 0x8B]) {
        let mut out = vec![];
        flate2::read::GzDecoder::new(b).take(BIGGEST as u64 + 1024).read_to_end(&mut out).map_err(|_| "It’s compressed, but damaged.")?;
        return Ok((out.into(), String::new()));
    }
    if b.starts_with(b"PK\x03\x04") {
        return unzip(b).map(|x| (x.0.into(), x.1));
    }
    if b.starts_with(b"7z\xBC\xAF") {
        return Err("It’s a 7-Zip archive: take the ROM out of it first.".into());
    }
    Ok((b.into(), String::new()))
}

/// The ROM in a ZIP: the first file that's called one, or else the biggest.
fn unzip(b: &[u8]) -> Result<(Vec<u8>, String), String> {
    let bad = || "The ZIP’s damaged.".to_string();
    let le = |at: usize, n: usize| b.get(at..at + n).map(|b| b.iter().rev().fold(0usize, |v, b| v << 8 | *b as usize)).ok_or_else(bad);
    let end = (0..=b.len().saturating_sub(22)).rev().take(70_000).find(|i| b[*i..].starts_with(b"PK\x05\x06")).ok_or_else(bad)?;
    let (n, mut at) = (le(end + 10, 2)?, le(end + 16, 4)?);
    let mut best: Option<(bool, usize, usize, usize, usize, String)> = None;
    for _ in 0..n {
        if b.get(at..at + 4) != Some(b"PK\x01\x02") {
            return Err(bad());
        }
        let (method, packed, size, name, local) = (le(at + 10, 2)?, le(at + 20, 4)?, le(at + 24, 4)?, le(at + 28, 2)?, le(at + 42, 4)?);
        let text = String::from_utf8_lossy(b.get(at + 46..at + 46 + name).ok_or_else(bad)?).to_string();
        at += 46 + name + le(at + 30, 2)? + le(at + 32, 2)?;
        if ends(&text, &[".cue", ".chd"]) {
            return Err("There’s a disc in the ZIP: take it out first.".into());
        }
        let is = is_rom_name(&text);
        if !text.ends_with('/') && best.as_ref().is_none_or(|x| (is, size) > (x.0, x.2)) {
            best = Some((is, packed, size, method, local, text));
        }
    }
    let (_, packed, size, method, local, text) = best.ok_or("There’s nothing in the ZIP.")?;
    let from = local + 30 + le(local + 26, 2)? + le(local + 28, 2)?;
    let d = b.get(from..from + packed).ok_or_else(bad)?;
    match method {
        0 => Ok((d.to_vec(), text)),
        8 => {
            let mut v = vec![];
            flate2::read::DeflateDecoder::new(d).take(size.min(BIGGEST + 1024) as u64).read_to_end(&mut v).map_err(|_| bad())?;
            Ok((v, text))
        }
        _ => Err("The ZIP’s compressed in a way that isn’t supported.".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rom(banks: usize) -> Vec<u8> {
        let mut r: Vec<u8> = (0..banks * BANK).map(|i| (i / BANK) as u8).collect();
        (r[BANK - 2], r[BANK - 1]) = (0x00, 0xE0);
        r
    }

    #[test]
    fn wrappings() {
        let plain = rom(16);
        let c = Cart::new(&plain, "x.pce").unwrap();
        assert!(!c.header && !c.reversed && !c.sgx);
        assert!(Cart::new(&plain, "x.SGX").unwrap().sgx);
        let headed: Vec<u8> = vec![0; 512].into_iter().chain(plain.clone()).collect();
        let h = Cart::new(&headed, "x.pce").unwrap();
        assert!(h.header && h.rom == plain && h.id == c.id);
        let turned: Vec<u8> = plain.iter().map(|v| v.reverse_bits()).collect();
        let t = Cart::new(&turned, "x.pce").unwrap();
        assert!(t.reversed && t.rom == plain);
        use std::io::Write;
        let mut z = flate2::write::GzEncoder::new(vec![], flate2::Compression::fast());
        z.write_all(&plain).unwrap();
        assert_eq!(Cart::new(&z.finish().unwrap(), "x.gz").unwrap().rom, plain);
        assert!(Cart::new(&[0; 8192], "x.pce").is_err());
        assert!(Cart::new(b"hello", "x.pce").is_err());
    }

    #[test]
    fn repeats() {
        let banks = |n: usize, high| Cart::new(&rom(n), "").unwrap().banks(high);
        let b = banks(0x20, 0);
        assert_eq!((b[0], b[0x1F], b[0x20], b[0x7F]), (0, 0x1F, 0, 0x1F));
        // 384K is 256K and 128K.
        let b = banks(0x30, 0);
        assert_eq!((b[0x1F], b[0x20], b[0x40], b[0x50], b[0x7F]), (0x1F, 0, 0x20, 0x20, 0x2F));
        let b = banks(0x40, 0);
        assert_eq!((b[0x3F], b[0x40], b[0x7F]), (0x3F, 0x20, 0x3F));
        let b = banks(0x60, 0);
        assert_eq!((b[0x40], b[0x60], b[0x7F]), (0x40, 0x40, 0x5F));
        // Street Fighter II's
        let b = banks(0x140, 3);
        assert_eq!((b[0x3F], b[0x40], b[0x7F]), (0x3F, 0x100, 0x13F));
        // And one that's no size in particular never points outside itself.
        for n in [1, 3, 5, 0x11, 0x50] {
            assert!(banks(n, 0).iter().all(|b| (*b as usize) < n));
        }
    }
}
