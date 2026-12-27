//! Names for addresses: programs' own, symbol files', the hardware's, and where source lines are.

use crate::{names, place};
use std::collections::{BTreeMap, HashMap};
use std::path::Path;

#[derive(Default)]
pub struct Symbols {
    /// By where they really are: see `fold`. The last named wins.
    by_address: BTreeMap<u32, (String, u32)>,
    by_name: HashMap<String, u32>,
    pub files: Vec<String>,
    /// Address, file, line, and the address as it was given; in order. Line 0 ends some code.
    lines: Vec<(u32, u32, u32, u32)>,
    /// Whether there's 32K of memory: so its banks aren't all the one.
    pub big: bool,
}

impl Symbols {
    pub fn new(big: bool) -> Symbols {
        Symbols { big, ..Symbols::default() }
    }
    /// One address for the places that are the same place.
    fn fold(&self, a: u32) -> u32 {
        let a = a & 0x1F_FFFF;
        match a >> 13 {
            0xF9..=0xFB if !self.big => 0xF8 << 13 | a & 0x1FFF,
            _ => a,
        }
    }

    pub fn len(&self) -> usize {
        self.by_name.len()
    }
    pub fn is_empty(&self) -> bool {
        self.by_name.is_empty()
    }
    pub fn clear(&mut self) {
        *self = Symbols { big: self.big, ..Symbols::default() };
    }
    pub fn add(&mut self, name: &str, address: u32) {
        self.by_name.insert(name.to_lowercase(), address);
        self.by_address.insert(self.fold(address), (name.into(), address));
    }
    pub fn address(&self, name: &str) -> Option<u32> {
        // (A C compiler's names have an underscore before them.)
        let l = name.to_lowercase();
        self.by_name.get(&l).or_else(|| self.by_name.get(&format!("_{l}"))).copied().or_else(|| names::address(name))
    }
    pub fn exact(&self, a: u32) -> Option<&str> {
        self.by_address.get(&self.fold(a)).map(|s| s.0.as_str())
    }
    /// A name of its own, or the hardware's.
    pub fn label(&self, a: u32) -> Option<String> {
        self.exact(a).map(String::from).or_else(|| names::hardware(a))
    }
    /// The symbol an address is in, where that is, and how far in.
    pub fn at(&self, a: u32) -> Option<(&str, u32, u32)> {
        let a = self.fold(a);
        let (from, n) = self.by_address.range(a & 0x1F_E000..=a).next_back()?;
        // (Memory's names are for small things.)
        let most = if a >= 0x80 << 13 { 0x100 } else { 0x1000 };
        (a - from < most).then_some((n.0.as_str(), n.1, a - from))
    }
    /// "main", "main+$14".
    pub fn describe(&self, a: u32) -> Option<String> {
        names::hardware(a).or_else(|| self.at(a).map(|(s, _, off)| if off == 0 { s.into() } else { format!("{s}+${off:X}") }))
    }
    pub fn name(&self, a: u32) -> String {
        self.describe(a).unwrap_or_else(|| place::text(a))
    }

    pub fn search(&self, text: &str, max: usize) -> Vec<(String, u32)> {
        let t = text.to_lowercase();
        let mut v: Vec<(String, u32)> = self.by_address.values().cloned().chain(names::all()).filter(|s| s.0.to_lowercase().contains(&t)).collect();
        v.sort_by_key(|s| (s.0.to_lowercase() != t, !s.0.to_lowercase().starts_with(&t), s.1));
        v.truncate(max);
        v
    }

    pub fn line(&self, a: u32) -> Option<(&str, u32)> {
        let a = self.fold(a);
        let i = self.lines.partition_point(|l| l.0 <= a);
        let l = self.lines[..i].last()?;
        (l.2 != 0).then(|| (self.files[l.1 as usize].as_str(), l.2))
    }
    /// The first address of a line, or the next with any code.
    pub fn line_address(&self, file: &str, line: u32) -> Option<(u32, u32)> {
        let tail = |p: &str| p.rsplit(['/', '\\']).next().unwrap_or(p).to_lowercase();
        let exact: Vec<u32> = (0..self.files.len() as u32).filter(|&i| self.files[i as usize] == file).collect();
        let files = if exact.is_empty() { (0..self.files.len() as u32).filter(|&i| tail(&self.files[i as usize]) == tail(file)).collect() } else { exact };
        self.lines.iter().filter(|l| files.contains(&l.1) && l.2 >= line && l.2 < line + 20).min_by_key(|l| (l.2, l.0)).map(|l| (l.3, l.2))
    }

    /// Lines of source: where each is, how long, its file, and its number.
    fn take_lines(&mut self, mut v: Vec<(u32, u32, u32, u32)>) {
        v.sort_by_key(|l| (self.fold(l.0), l.1, l.2, l.3));
        let mut end = None;
        for (whole, length, file, line) in v {
            let at = self.fold(whole);
            if let Some(e) = end.filter(|e| *e < at) {
                self.lines.push((e, 0, 0, 0));
            }
            self.lines.push((at, file, line, whole));
            end = Some(at + length);
        }
        if let Some(e) = end {
            self.lines.push((e, 0, 0, 0));
        }
        self.lines.sort_by_key(|l| (l.0, l.2 != 0));
    }

    /// Takes in what's known of a program that's been assembled here.
    pub fn take(&mut self, p: &crate::asm::Program) {
        // (A constant has a value but isn't the name of a place. If they're called the same but for capitals, it's the place that's wanted.)
        p.labels.iter().filter(|l| !l.2).for_each(|(n, a, _)| { self.by_name.insert(n.to_lowercase(), *a); });
        p.labels.iter().filter(|l| l.2).for_each(|(n, a, _)| self.add(n, *a));
        let base = self.files.len() as u32;
        self.files.extend(p.files.iter().cloned());
        self.take_lines(p.lines.iter().filter(|l| l.line > 0).map(|l| (l.address, l.bytes.len() as u32, base + l.file as u32, l.line)).collect());
    }

    /// Reads a symbol file: PCEAS's, ca65's debugging information, or a name and an address to a line however it's put.
    /// Says how many names and lines there were.
    pub fn load(&mut self, path: &Path) -> Result<(usize, usize), String> {
        let b = std::fs::read(path).map_err(|e| e.to_string())?;
        let t = String::from_utf8_lossy(&b);
        let before = (self.len(), self.lines.len());
        if t.starts_with("version\tmajor=") || t.starts_with("version major=") {
            self.debug_file(&t);
        } else {
            self.plain(&t);
        }
        if (self.len(), self.lines.len()) == before && before.0 == 0 {
            return Err("There are no symbols in it.".into());
        }
        Ok((self.len() - before.0, self.lines.len() - before.1))
    }

    fn plain(&mut self, t: &str) {
        let base = self.files.len() as u32;
        let (mut section, mut files, mut lines) = (String::new(), HashMap::new(), vec![]);
        let hex = |s: &str| u32::from_str_radix(s, 16).ok();
        for l in t.lines() {
            let l = l.split(';').next().unwrap().trim();
            if l.starts_with('[') && l.ends_with(']') {
                section = l.trim_matches(['[', ']']).to_lowercase();
                continue;
            }
            let w: Vec<&str> = l.split_whitespace().collect();
            match section.as_str() {
                "source-files" => {
                    if let Some((Some(n), name)) = l.split_once(' ').map(|(n, name)| (hex(n), name)) {
                        files.insert(n, base + files.len() as u32);
                        self.files.push(name.trim().trim_matches('"').into());
                    }
                }
                // Where, how much of it with what it is above that, and the file and line.
                "bank-to-source" => {
                    let read = || {
                        let (f, n) = w.get(2)?.split_once(':')?;
                        Some((place::parse(w[0])?, hex(w[1])? & 0x3FFF_FFFF, *files.get(&hex(f)?)?, hex(n.split(':').next()?)?))
                    };
                    lines.extend(read());
                }
                // Where, how big, where it's from, and what it's called.
                "symbols" if w.len() == 4 => {
                    if let Some(a) = place::parse(w[0]) {
                        self.add(w[3], a);
                    }
                }
                "" | "labels" | "symbols" | "definitions" => {
                    if let Some((n, a)) = parse(l) {
                        if section == "definitions" || a & place::PLACE == 0 { self.by_name.insert(n.to_lowercase(), a); } else { self.add(&n, a) }
                    }
                }
                _ => {}
            }
        }
        self.take_lines(lines);
    }

    /// What ld65 writes with --dbgfile: a line for each thing, of numbers that refer to each other.
    fn debug_file(&mut self, t: &str) {
        type Row<'a> = HashMap<&'a str, &'a str>;
        let mut all: HashMap<&str, Vec<Row>> = HashMap::new();
        for l in t.lines() {
            let Some((kind, rest)) = l.split_once(['\t', ' ']) else { continue };
            let (mut row, mut quoted, mut from) = (Row::new(), false, 0);
            for (i, c) in rest.char_indices().chain([(rest.len(), ',')]) {
                match c {
                    '"' => quoted = !quoted,
                    ',' if !quoted => {
                        if let Some((k, v)) = rest[from..i].split_once('=') {
                            row.insert(k, v.trim_matches('"'));
                        }
                        from = i + 1;
                    }
                    _ => {}
                }
            }
            all.entry(kind).or_default().push(row);
        }
        let number = |r: &Row, k: &str| r.get(k).and_then(|v| match v.strip_prefix("0x") { Some(h) => u32::from_str_radix(h, 16).ok(), None => v.parse().ok() });
        let table = |k: &str| all.get(k).map_or(&[][..], |v| &v[..]);
        // (What's in the ROM is known by how far into the file it is; and the rest's in memory.)
        let segments: HashMap<u32, (u32, Option<u32>)> = table("seg").iter().filter_map(|r| Some((number(r, "id")?, (number(r, "start")?, number(r, "ooffs"))))).collect();
        let at = |seg: u32, off: u32| {
            let (start, file) = segments.get(&seg)?;
            let a = (start + off) as u16;
            Some(match file {
                Some(f) => place::at(f + off, a >> 13),
                None => place::new(0xF8, a),
            })
        };
        let spans: HashMap<u32, (u32, u32)> = table("span").iter().filter_map(|r| Some((number(r, "id")?, (at(number(r, "seg")?, number(r, "start")?)?, number(r, "size")?)))).collect();
        let mut files = HashMap::new();
        for r in table("file") {
            if let (Some(id), Some(n)) = (number(r, "id"), r.get("name")) {
                files.insert(id, self.files.len() as u32);
                self.files.push(n.to_string());
            }
        }
        for r in table("sym") {
            if let (Some(n), Some(v)) = (r.get("name"), number(r, "val")) {
                let place = number(r, "seg").and_then(|s| at(s, v.wrapping_sub(segments.get(&s)?.0)));
                match place {
                    Some(p) if r.get("type") == Some(&"lab") => self.add(n, p),
                    _ => { self.by_name.insert(n.to_lowercase(), v); }
                }
            }
        }
        let mut lines = vec![];
        for r in table("line") {
            // (Type 1 is C, whose lines are the ones wanted; the assembly it became has the same places.)
            let (Some(f), Some(n)) = (number(r, "file").and_then(|f| files.get(&f)), number(r, "line")) else { continue };
            for s in r.get("span").unwrap_or(&"").split('+').filter_map(|s| spans.get(&s.parse().ok()?)) {
                if s.1 > 0 {
                    lines.push((s.0, s.1, *f, n));
                }
            }
        }
        self.take_lines(lines);
    }
}

/// A line with a name and an address, whichever way round.
fn parse(l: &str) -> Option<(String, u32)> {
    let w: Vec<&str> = l.split([' ', '\t', '=', ',']).filter(|w| !w.is_empty()).collect();
    let hex = |h: &str| u32::from_str_radix(h, 16).ok();
    let named = |w: &str| {
        let n = w.trim_end_matches(':');
        (n.starts_with(|c: char| c.is_ascii_alphabetic() || "_@.!".contains(c)) && n.len() > 1 && !n.eq_ignore_ascii_case("equ")).then(|| n.to_string())
    };
    // "  00\tE000\tname", or with a dash for a bank if it's only a number.
    if let [b, a, n, ..] = w[..] {
        if a.len() == 4 && (b == "-" || b.len() == 2) && !b.contains('$') {
            if let (Some(a), Some(n)) = (hex(a), named(n)) {
                return if b == "-" { Some((n, a)) } else { Some((n, place::new(hex(b)? as u8, a as u16))) };
            }
        }
    }
    // "00:E000", "$E000", "0xE000"
    let marked = |w: &str| place::parse(w).or_else(|| hex(w.strip_prefix('$').or(w.strip_prefix("0x"))?.trim_end_matches(':')));
    let bare = |w: &str| if (4..=8).contains(&w.len()) { hex(w) } else { None };
    let i = w.iter().position(|w| marked(w).is_some()).or_else(|| w.iter().position(|w| bare(w).is_some() && w.starts_with(|c: char| c.is_ascii_digit()))).or_else(|| w.iter().rposition(|w| bare(w).is_some()))?;
    let a = marked(w[i]).or_else(|| bare(w[i]))?;
    let n = w.iter().enumerate().filter(|(k, _)| *k != i).find_map(|(_, w)| named(w))?;
    Some((n, a))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_of_symbols() {
        let p = place::new;
        for (l, n, a) in [("00:E000 Start", "Start", p(0, 0xE000)), ("  F8\t2010\tplayer_x\t", "player_x", p(0xF8, 0x2010)), ("   -\t0100\tMAP", "MAP", 0x100), ("$01:4000 main", "main", p(1, 0x4000)), ("main = $C080", "main", 0xC080), ("0000E010 loop", "loop", 0xE010), ("Reset E0FF", "Reset", 0xE0FF)] {
            assert_eq!(parse(l), Some((n.into(), a)), "{l}");
        }
        assert_eq!(parse("nothing here"), None);
        assert_eq!(parse("Bank\tAddr\tLabel"), None);
    }

    #[test]
    fn files_of_symbols() {
        let d = std::env::temp_dir().join(format!("macpce-symbols-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let write = |n: &str, t: &str| { std::fs::write(d.join(n), t).unwrap(); d.join(n) };
        let mut s = Symbols::default();
        let p = write("a.sym", "; Generated by PCEAS\n[information]\nversion 1\n[source-files]\n0001 \"game.asm\"\n[definitions]\n00000040 LINES\n[symbols]\n00:E000 80000000 0001:0000000A:00 reset\nF8:2005 00000002 0001:00000003:00 score\n[bank-to-source]\n00:E000 80000002 0001:0000000A:00\n00:E002 80000003 0001:0000000B:00\n");
        assert_eq!(s.load(&p).unwrap().0, 3);
        let at = |a| place::new(0, a);
        // (Bank 0's the same whichever page it's in.)
        assert_eq!((s.line(place::new(0, 0x4001)), s.line(at(0xE009)), s.line_address("game.asm", 11)), (Some(("game.asm", 10)), None, Some((at(0xE002), 11))));
        assert_eq!((s.describe(at(0xE012)).as_deref(), s.address("lines"), s.exact(place::new(0xF9, 0x2005))), (Some("reset+$12"), Some(0x40), Some("score")));
        s.clear();
        let p = write("b.dbg", "version\tmajor=2,minor=0\nfile\tid=0,name=\"main.s\",size=10,mtime=0x0,mod=0\nline\tid=0,file=0,line=7,span=1\nseg\tid=0,name=\"CODE\",start=0x00C000,size=0x0010,addrsize=absolute,type=ro,oname=\"a.pce\",ooffs=16384\nspan\tid=1,seg=0,start=4,size=3\nsym\tid=0,name=\"main\",addrsize=absolute,size=1,scope=0,def=0,ref=1,val=0xC004,seg=0,type=lab\n");
        s.load(&p).unwrap();
        assert_eq!((s.address("main"), s.line(place::new(2, 0xC005)), s.line(place::new(2, 0xC007))), (Some(place::new(2, 0xC004)), Some(("main.s", 7)), None));
        std::fs::remove_dir_all(&d).unwrap();
    }
}
