//! Disc images: CUE sheets with their BIN, ISO or WAV files, those files on
//! their own, and CHD.

use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub const SECTOR: usize = 2352;
pub type Sector = [u8; SECTOR];
const SYNC: [u8; 12] = [0, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 0];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Audio,
    Data,
}

#[derive(Clone, Debug)]
pub struct Track {
    pub number: u8,
    pub kind: Kind,
    /// Where its gap (index 0) and the track proper (index 1) begin, and where it ends, in sectors from 00:02:00.
    pub gap: i32,
    pub start: i32,
    pub end: i32,
    source: usize,
    /// Where in the source the sector at `gap_in_file` is.
    offset: u64,
    /// The first sector that's in the file: a PREGAP isn’t.
    first: i32,
    stride: usize,
    form: Form,
}

/// What each of the file's sectors has.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Form {
    Raw,
    /// Audio with its bytes the other way round, as CHD has it.
    Swapped,
    /// 2048 bytes of data.
    Cooked,
    /// Mode 2 without sync and header.
    Headless,
}

enum Source {
    File(File),
    Memory(Vec<u8>),
    Chd(Box<Mutex<ChdFile>>),
}

struct ChdFile {
    chd: chd::Chd<BufReader<File>>,
    hunk: Vec<u8>,
    compressed: Vec<u8>,
    loaded: Option<u32>,
}

impl Source {
    fn read(&self, at: u64, out: &mut [u8]) -> bool {
        match self {
            Source::File(f) => {
                #[cfg(unix)]
                {
                    std::os::unix::fs::FileExt::read_exact_at(f, out, at).is_ok()
                }
                #[cfg(not(unix))]
                {
                    let mut f = f;
                    f.seek(SeekFrom::Start(at)).is_ok() && f.read_exact(out).is_ok()
                }
            }
            Source::Memory(m) => match m.get(at as usize..at as usize + out.len()) {
                Some(s) => {
                    out.copy_from_slice(s);
                    true
                }
                None => false,
            },
            Source::Chd(c) => {
                let mut c = c.lock().unwrap();
                let size = c.hunk.len() as u64;
                let hunk = (at / size) as u32;
                if c.loaded != Some(hunk) {
                    let ChdFile { chd, hunk: buffer, compressed, loaded } = &mut *c;
                    *loaded = None;
                    let ok = chd.hunk(hunk).and_then(|mut h| h.read_hunk_in(compressed, buffer)).is_ok();
                    if !ok {
                        return false;
                    }
                    *loaded = Some(hunk);
                }
                let o = (at % size) as usize;
                match c.hunk.get(o..o + out.len()) {
                    Some(s) => {
                        out.copy_from_slice(s);
                        true
                    }
                    None => false,
                }
            }
        }
    }
}

pub struct Disc {
    pub tracks: Vec<Track>,
    sources: Vec<Source>,
    pub path: Option<PathBuf>,
    /// What the disc says it's called, where its programs start.
    pub title: String,
    /// It has a program that a System Card would start.
    pub boots: bool,
    /// A number that's different for every disc.
    pub id: u32,
}

pub fn bcd(v: u8) -> u8 {
    v / 10 << 4 | v % 10
}
pub fn unbcd(v: u8) -> u8 {
    (v >> 4) * 10 + (v & 15)
}
/// Minutes, seconds and frames of an absolute time.
pub fn msf(lba: i32) -> [u8; 3] {
    let f = (lba + 150).max(0);
    [(f / 4500).min(99) as u8, (f / 75 % 60) as u8, (f % 75) as u8]
}

impl Disc {
    pub fn open(path: &Path) -> Result<Disc, String> {
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
        let mut disc = match ext.as_str() {
            "cue" => Self::cue(path)?,
            "chd" => Self::chd(path)?,
            // A CloneCD sheet: its picture of the disc is beside it.
            "ccd" => Self::flat(&path.with_extension("img"))?,
            "iso" if !path.with_extension("cue").exists() && beside(path).is_some() => Self::sheet(path, &beside(path).unwrap())?,
            _ => {
                let cue = path.with_extension("cue");
                if (ext == "bin" || ext == "iso") && cue.exists() { Self::cue(&cue).or_else(|_| Self::flat(path))? } else { Self::flat(path)? }
            }
        };
        disc.path = Some(path.to_path_buf());
        disc.identify();
        Ok(disc)
    }

    /// A disc of one data track, from memory (2048- or 2352-byte sectors).
    pub fn from_bytes(data: Vec<u8>) -> Result<Disc, String> {
        let (len, raw) = (data.len(), data.starts_with(&SYNC));
        let mut d = Self::single(Source::Memory(data), len as u64, raw)?;
        d.identify();
        Ok(d)
    }

    fn new(tracks: Vec<Track>, sources: Vec<Source>) -> Disc {
        Disc { tracks, sources, path: None, title: String::new(), boots: false, id: 0 }
    }

    fn single(source: Source, len: u64, raw: bool) -> Result<Disc, String> {
        let stride = if raw { SECTOR } else { 2048 };
        if len < stride as u64 * 16 {
            return Err("It’s too small to be a disc image.".into());
        }
        let t = Track {
            number: 1, kind: Kind::Data, gap: -150, start: 0, end: (len / stride as u64) as i32, source: 0, offset: 0,
            first: 0, stride, form: if raw { Form::Raw } else { Form::Cooked },
        };
        Ok(Self::new(vec![t], vec![source]))
    }

    fn flat(path: &Path) -> Result<Disc, String> {
        let mut f = open(path)?;
        let len = f.metadata().map_err(|e| e.to_string())?.len();
        let mut head = [0u8; 12];
        let _ = f.read_exact(&mut head);
        let raw = head == SYNC;
        if !raw && len % 2048 != 0 {
            return Err(format!("{} isn’t a disc image MacPCE knows.", name(path)));
        }
        Self::single(Source::File(f), len, raw)
    }

    fn cue(path: &Path) -> Result<Disc, String> {
        let bytes = std::fs::read(path).map_err(|e| format!("Can’t read {}: {e}", name(path)))?;
        Self::sheet(path, &String::from_utf8_lossy(&bytes))
    }
    fn sheet(path: &Path, text: &str) -> Result<Disc, String> {
        let folder = path.parent().unwrap_or(Path::new("."));
        let mut sources = Vec::new();
        let mut lens: Vec<u64> = Vec::new();
        let mut bases = Vec::new();
        struct Raw {
            number: u8,
            kind: Kind,
            stride: usize,
            form: Form,
            source: usize,
            pregap: i32,
            index: [Option<i32>; 2],
        }
        let mut raw: Vec<Raw> = Vec::new();
        for line in text.lines() {
            let line = line.trim().trim_start_matches('\u{feff}');
            let (word, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
            match word.to_uppercase().as_str() {
                "FILE" => {
                    let rest = rest.trim();
                    let file = if let Some(q) = rest.strip_prefix('"') {
                        q.split('"').next().unwrap_or("")
                    } else {
                        rest.rsplit_once(char::is_whitespace).map_or(rest, |p| p.0)
                    };
                    let p = find(folder, file).ok_or(format!("{} needs {file}, which isn’t beside it.", name(path)))?;
                    let mut f = open(&p)?;
                    let len = f.metadata().map_err(|e| e.to_string())?.len();
                    let (base, len) = if rest.to_uppercase().ends_with("WAVE") { wave_data(&mut f, len)? } else { (0, len) };
                    sources.push(Source::File(f));
                    lens.push(len);
                    bases.push(base);
                }
                "TRACK" => {
                    let mut w = rest.split_whitespace();
                    let number = w.next().and_then(|n| n.parse().ok()).ok_or("The cue sheet has a track without a number.")?;
                    let mode = w.next().unwrap_or("").to_uppercase();
                    let (kind, stride, form) = match mode.as_str() {
                        "AUDIO" => (Kind::Audio, 2352, Form::Raw),
                        "MODE1/2048" | "MODE2/2048" => (Kind::Data, 2048, Form::Cooked),
                        "MODE2/2336" => (Kind::Data, 2336, Form::Headless),
                        "MODE1/2352" | "MODE2/2352" => (Kind::Data, 2352, Form::Raw),
                        m => return Err(format!("The cue sheet has a track of a kind MacPCE doesn’t know ({m}).")),
                    };
                    let source = sources.len().checked_sub(1).ok_or("The cue sheet has a track before any file.")?;
                    raw.push(Raw { number, kind, stride, form, source, pregap: 0, index: [None; 2] });
                }
                "PREGAP" => {
                    if let (Some(t), Some(n)) = (raw.last_mut(), parse_msf(rest)) {
                        t.pregap = n;
                    }
                }
                "INDEX" => {
                    let mut w = rest.split_whitespace();
                    let n: usize = w.next().and_then(|n| n.parse().ok()).unwrap_or(99);
                    if let (Some(t), Some(at), 0..=1) = (raw.last_mut(), w.next().and_then(parse_msf), n) {
                        t.index[n] = Some(at);
                    }
                }
                _ => {}
            }
        }
        if raw.is_empty() {
            return Err(format!("{} has no tracks.", name(path)));
        }
        // Lay them out, a file after another.
        let mut tracks: Vec<Track> = Vec::new();
        let mut at = 0;
        for i in 0..raw.len() {
            let r = &raw[i];
            let start = r.index[1].ok_or("The cue sheet has a track without an INDEX 01.")?;
            let from = r.index[0].unwrap_or(start);
            let begins_file = i == 0 || raw[i - 1].source != r.source;
            let to = match raw.get(i + 1) {
                Some(n) if n.source == r.source => n.index[0].or(n.index[1]).unwrap_or(start),
                _ => (lens[r.source] / r.stride as u64) as i32,
            };
            let from = if begins_file { 0.min(from) } else { from };
            if to < start {
                return Err(format!("{}’s tracks are out of order, or its files are too short.", name(path)));
            }
            let gap = if i == 0 { -150 } else { at };
            let first = at + r.pregap;
            tracks.push(Track {
                number: r.number, kind: r.kind, gap, start: first + start - from, end: first + to - from, source: r.source,
                offset: bases[r.source] + from as u64 * r.stride as u64, first, stride: r.stride, form: r.form,
            });
            at = first + to - from;
        }
        Ok(Self::new(tracks, sources))
    }

    fn chd(path: &Path) -> Result<Disc, String> {
        let bad = |e: chd::Error| format!("Can’t read {}: {e}", name(path));
        let mut chd = chd::Chd::open(BufReader::new(open(path)?), None).map_err(bad)?;
        let hunk = chd.get_hunksized_buffer();
        let refs: Vec<_> = chd.metadata_refs().collect();
        let mut tracks = Vec::new();
        let (mut lba, mut frame) = (0i32, 0u64);
        for r in refs {
            let Ok(m) = r.read(chd.inner()) else { continue };
            let tag = m.metatag.to_be_bytes();
            if &tag != b"CHT2" && &tag != b"CHTR" {
                continue;
            }
            let text = String::from_utf8_lossy(&m.value).into_owned();
            let field = |k: &str| {
                text.split([' ', '\0']).find_map(|w| w.strip_prefix(k).and_then(|w| w.strip_prefix(':'))).unwrap_or("").to_string()
            };
            let number = |k: &str| field(k).parse::<i32>().unwrap_or(0);
            let (frames, pregap) = (number("FRAMES"), number("PREGAP"));
            let (kind, form) = match field("TYPE").as_str() {
                "AUDIO" => (Kind::Audio, Form::Swapped),
                "MODE1_RAW" | "MODE2_RAW" => (Kind::Data, Form::Raw),
                "MODE1" | "MODE2_FORM1" => (Kind::Data, Form::Cooked),
                "MODE2" | "MODE2_FORM_MIX" => (Kind::Data, Form::Headless),
                t => return Err(format!("{} has a track of a kind MacPCE doesn’t know ({t}).", name(path))),
            };
            // (PGTYPE begins with V when the gap is in the file.)
            let held = field("PGTYPE").starts_with('V');
            let first_track = tracks.is_empty();
            let missing = if held || first_track { 0 } else { pregap };
            let first = lba + missing;
            tracks.push(Track {
                number: number("TRACK") as u8, kind, gap: if first_track { -150 } else { lba },
                start: first + if held { pregap } else { 0 }, end: first + frames, source: 0, offset: frame * 2448, first,
                stride: 2448, form,
            });
            lba = first + frames;
            frame += (frames as u64).div_ceil(4) * 4;
        }
        if tracks.is_empty() {
            return Err(format!("{} isn’t of a CD.", name(path)));
        }
        let c = ChdFile { chd, hunk, compressed: Vec::new(), loaded: None };
        Ok(Self::new(tracks, vec![Source::Chd(Box::new(Mutex::new(c)))]))
    }

    // MARK: Reading

    /// Where the lead-out begins.
    pub fn end(&self) -> i32 {
        self.tracks.last().unwrap().end
    }

    /// The track (its index in `tracks`) at a sector.
    pub fn track_at(&self, lba: i32) -> usize {
        self.tracks.iter().rposition(|t| lba >= t.gap).unwrap_or(0)
    }

    /// A whole raw sector. Gaps that aren't in the image are silence.
    pub fn read(&self, lba: i32, out: &mut Sector) -> bool {
        out.fill(0);
        if lba >= self.end() {
            return false;
        }
        let t = &self.tracks[self.track_at(lba)];
        if lba >= t.first {
            let at = t.offset + (lba - t.first) as u64 * t.stride as u64;
            let ok = match t.form {
                Form::Raw => self.sources[t.source].read(at, out),
                Form::Swapped => {
                    let ok = self.sources[t.source].read(at, out);
                    out.chunks_exact_mut(2).for_each(|p| p.swap(0, 1));
                    ok
                }
                Form::Cooked => {
                    header(lba, out);
                    out[15] = 1;
                    self.sources[t.source].read(at, &mut out[16..2064])
                }
                Form::Headless => {
                    header(lba, out);
                    self.sources[t.source].read(at, &mut out[16..])
                }
            };
            return ok;
        }
        if t.kind == Kind::Data {
            header(lba, out);
        }
        true
    }

    /// The 2048 data bytes of a sector.
    pub fn data(&self, lba: i32) -> Option<[u8; 2048]> {
        let mut s = [0; SECTOR];
        if lba < 0 || !self.read(lba, &mut s) || s[..12] != SYNC {
            return None;
        }
        let from = if s[15] == 1 { 16 } else { 24 };
        s[from..from + 2048].try_into().ok()
    }

    /// Subchannel Q's position data: track, index, time in the track, a zero, and time on the disc, in BCD.
    pub fn subq(&self, lba: i32) -> [u8; 10] {
        let control = |k| if k == Kind::Data { 0x41 } else { 0x01 };
        let abs = msf(lba).map(bcd);
        if lba >= self.end() {
            let r = msf(lba - self.end() - 150).map(bcd);
            return [control(self.tracks.last().unwrap().kind), 0xAA, 1, r[0], r[1], r[2], 0, abs[0], abs[1], abs[2]];
        }
        let t = &self.tracks[self.track_at(lba)];
        let index = (lba >= t.start) as u8;
        // In the gap, time runs down to the start.
        let r = msf((lba - t.start).abs() - 150).map(bcd);
        [control(t.kind), bcd(t.number), index, r[0], r[1], r[2], 0, abs[0], abs[1], abs[2]]
    }

    pub fn is_audio(&self, lba: i32) -> bool {
        self.tracks[self.track_at(lba)].kind == Kind::Audio
    }

    /// The first track of data, which is where programs are.
    pub fn data_track(&self) -> Option<&Track> {
        self.tracks.iter().find(|t| t.kind == Kind::Data)
    }

    fn identify(&mut self) {
        let Some(at) = self.data_track().map(|t| t.start) else { return };
        // The second sector says what to load; its first 32 bytes are where, and then there's what it is.
        if let Some(d) = self.data(at + 1) {
            self.boots = d[0x20..].starts_with(b"PC Engine CD-ROM SYSTEM");
            if self.boots {
                self.title = d[0x6A..0x80].iter().map(|c| if (32..127).contains(c) { *c as char } else { ' ' }).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ");
            }
        }
        let mut h = 0x811C_9DC5u32;
        let mut add = |b: &[u8]| b.iter().for_each(|b| h = (h ^ *b as u32).wrapping_mul(0x0100_0193));
        self.tracks.iter().for_each(|t| add(&t.start.to_le_bytes()));
        (0..32).filter_map(|i| self.data(at + i)).for_each(|d| add(&d));
        self.id = h;
    }
}

fn header(lba: i32, out: &mut Sector) {
    out[..12].copy_from_slice(&SYNC);
    out[12..15].copy_from_slice(&msf(lba).map(bcd));
    out[15] = 2;
}

fn parse_msf(t: &str) -> Option<i32> {
    let mut p = t.trim().split(':').map(|n| n.parse::<i32>().ok());
    Some((p.next()?? * 60 + p.next()??) * 75 + p.next()??)
}

fn name(p: &Path) -> String {
    p.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

fn open(p: &Path) -> Result<File, String> {
    File::open(p).map_err(|e| format!("Can’t open {}: {e}", name(p)))
}

/// A file a cue sheet names, whatever case it's in, and wherever the sheet thinks it is.
fn find(folder: &Path, file: &str) -> Option<PathBuf> {
    let last = file.rsplit(['/', '\\']).next()?;
    let direct = folder.join(last);
    if direct.exists() {
        return Some(direct);
    }
    std::fs::read_dir(folder).ok()?.flatten().map(|e| e.path()).find(|p| name(p).eq_ignore_ascii_case(last))
}

/// Where a WAV file's samples begin, and how many bytes there are of them.
fn wave_data(f: &mut File, len: u64) -> Result<(u64, u64), String> {
    let mut at = 12;
    let mut head = [0; 8];
    let mut read = |at: u64, b: &mut [u8]| f.seek(SeekFrom::Start(at)).is_ok() && f.read_exact(b).is_ok();
    while read(at, &mut head) {
        let n = u32::from_le_bytes(head[4..].try_into().unwrap()) as u64;
        if &head[..4] == b"fmt " {
            let mut form = [0; 16];
            read(at + 8, &mut form);
            if form[..8] != [1, 0, 2, 0, 0x44, 0xAC, 0, 0] || form[14] != 16 {
                return Err("One of the disc’s WAV files isn’t as CDs are: 16-bit stereo at 44,100 Hz.".into());
            }
        }
        if &head[..4] == b"data" {
            return Ok((at + 8, n.min(len - at - 8)));
        }
        at += 8 + n + (n & 1);
    }
    Err("One of the disc’s WAV files has no sound in it.".into())
}

/// The tracks of a disc that's a file each, called the same but for their numbers: a cue sheet for them.
fn beside(path: &Path) -> Option<String> {
    let key = |p: &Path| {
        let stem = p.file_stem()?.to_str()?.to_lowercase();
        let end = stem.rfind(|c: char| c.is_ascii_digit())? + 1;
        let from = stem[..end].rfind(|c: char| !c.is_ascii_digit()).map_or(0, |i| i + stem[i..].chars().next().unwrap().len_utf8());
        Some((format!("{}#{}", &stem[..from], &stem[end..]), stem[from..end].parse::<u32>().ok()?))
    };
    let ours = key(path)?.0;
    let mut all: Vec<(u32, String, bool)> = std::fs::read_dir(path.parent()?).ok()?.flatten().filter_map(|e| {
        let p = e.path();
        let (k, n) = key(&p)?;
        let kind = p.extension()?.to_str()?.to_lowercase();
        (k == ours && (1..=99).contains(&n) && (kind == "iso" || kind == "wav")).then(|| (n, name(&p), kind == "iso"))
    }).collect();
    all.sort();
    if all.len() < 2 || all.windows(2).any(|w| w[1].0 != w[0].0 + 1) {
        return None;
    }
    // (The first is always sound, and there's always a gap before what comes after it.)
    let mut out = String::new();
    for (i, (_, file, data)) in all.iter().enumerate() {
        let gap = if i > 0 && *data != all[i - 1].2 { if *data { "PREGAP 00:03:00\n" } else { "PREGAP 00:02:00\n" } } else { "" };
        out += &format!("FILE \"{file}\" {}\nTRACK {:02} {}\n{gap}INDEX 01 00:00:00\n", if *data { "BINARY" } else { "WAVE" }, i + 1, if *data { "MODE1/2048" } else { "AUDIO" });
    }
    Some(out)
}
