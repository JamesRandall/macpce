//! An assembler for the HuC6280: enough for patching a program as it runs,
//! and for writing whole ones. It's in the manner of PCEAS, which is what
//! most people who write for this machine know: `<` for the zero page,
//! `[pointer],y`, banks and pages, and macros with `\1`.
//!
//! What it makes of a source file is a HuCard. `Start`, `Irq1` (the video
//! chip), `Irq2` (the CD, and BRK), `Timer` and `Nmi` are where the processor
//! goes for each, unless the program puts something of its own at $FFF6.

use crate::expr::{self, Scope};
use crate::isa::{self, Mode};
use crate::place;
use std::collections::HashMap;
use std::path::Path;

pub struct Line {
    pub address: u32,
    pub bytes: Vec<u8>,
    pub source: String,
    pub file: usize,
    pub line: u32,
}

#[derive(Default)]
pub struct Program {
    pub lines: Vec<Line>,
    /// Name, value, and whether it's somewhere rather than a number.
    pub labels: Vec<(String, u32, bool)>,
    pub files: Vec<String>,
    pub title: String,
    /// It's for the SuperGrafx.
    pub sgx: bool,
}

/// Inside here an address is its sixteen bits, with its bank above them: so arithmetic, and taking the low and high bytes, come out as they should.
fn inner(v: u32) -> u32 {
    if v >> 24 == 1 { (place::bank(v) as u32) << 16 | place::logical(v) as u32 } else { v }
}
fn outer(v: u32) -> u32 {
    place::new((v >> 16) as u8, v as u16)
}

struct Names<'a> {
    labels: &'a HashMap<String, (u32, bool)>,
    outside: &'a dyn Scope,
    at: u32,
    scope: &'a str,
    index: Option<u32>,
    /// The first name asked for.
    first: std::cell::RefCell<Option<String>>,
    /// The first time through, names that aren't known yet are let by.
    lenient: bool,
}
impl Scope for Names<'_> {
    fn name(&self, n: &str) -> Option<i64> {
        if n == "pc" {
            return Some(self.at as i64);
        }
        if let ("i", Some(i)) = (n, self.index) {
            return Some(i as i64);
        }
        // (Just as it's written; or if there's nothing that is, never mind its capitals.)
        let l = key(self.scope, n);
        let found = self.labels.get_key_value(&l).or_else(|| self.labels.iter().filter(|x| x.0.eq_ignore_ascii_case(&l)).min_by_key(|x| x.0));
        if self.first.borrow().is_none() {
            self.first.replace(Some(found.map_or(l, |f| f.0.clone())));
        }
        if let Some(v) = found {
            return Some(v.1.0 as i64);
        }
        // (Not registers: `a` and `x` are never what's meant.)
        if n.len() > 2 {
            if let Some(v) = self.outside.name(n) {
                return Some(inner(v as u32) as i64);
            }
        }
        if let Some(v) = crate::names::address(n) {
            return Some(inner(v) as i64);
        }
        // (Somewhere further on, in the same bank.)
        self.lenient.then_some((self.at & 0xFF_0000 | 0xFFFF) as i64)
    }
    fn read(&self, a: u32, n: u32) -> u32 {
        self.outside.read(if a > 0xFFFF { outer(a) } else { a }, n)
    }
    fn part(&self, f: &str, v: i64) -> Option<i64> {
        let v = inner(v as u32) as i64;
        Some(match f { "low" => v & 0xFF, "high" => v >> 8 & 0xFF, "page" => v >> 13 & 7, _ => v >> 16 & 0xFF })
    }
}
/// A name as it's kept: ones that start with a dot belong to the last that didn't.
fn key(scope: &str, n: &str) -> String {
    if n.starts_with(['.', '@']) { format!("{scope}.{}", &n[1..]) } else { n.into() }
}

#[derive(Clone, Copy, PartialEq)]
enum Section { Code, Data, Zero, Memory }

/// A line of source, and where it's from.
#[derive(Clone)]
struct Source {
    file: usize,
    line: u32,
    text: String,
    /// What was in the file it brings in; or why it can't be.
    data: Option<Result<Vec<u8>, String>>,
}

struct Pass<'a> {
    out: Program,
    labels: HashMap<String, (u32, bool)>,
    order: Vec<String>,
    outside: &'a dyn Scope,
    section: Section,
    /// The bank the code's going in, and the data.
    banks: [u8; 2],
    /// How far it's got in each: the ROM's banks, then the zero page and the rest of memory.
    at: HashMap<u8, u32>,
    zero: u32,
    memory: u32,
    /// How far what it's running at is from where it's put.
    shift: u32,
    patch: bool,
    lenient: bool,
    scope: String,
    rows: Vec<(bool, Vec<u8>)>,
    /// Which of a table's being worked out.
    index: Option<u32>,
    first: Option<String>,
    places: std::collections::HashSet<String>,
    macros: HashMap<String, Vec<Source>>,
    expansions: u32,
    counter: u32,
}

/// Splits at commas that aren't inside anything.
fn split(s: &str) -> Vec<&str> {
    let (mut out, mut depth, mut quote, mut from) = (vec![], 0, None, 0);
    for (i, c) in s.char_indices() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '"') => quote = Some(c),
            (None, '\'') if s[i + 1..].contains('\'') => quote = Some(c),
            (None, '(' | '[' | '{') => depth += 1,
            (None, ')' | ']' | '}') => depth -= 1,
            (None, ',') if depth == 0 => {
                out.push(s[from..i].trim());
                from = i + 1;
            }
            _ => {}
        }
    }
    if !s[from..].trim().is_empty() || !out.is_empty() {
        out.push(s[from..].trim());
    }
    out
}
fn uncomment(l: &str) -> &str {
    let mut quote = None;
    for (i, c) in l.char_indices() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '"') => quote = Some(c),
            (None, '\'') if l[i + 1..].contains('\'') => quote = Some(c),
            (None, ';') => return &l[..i],
            _ => {}
        }
    }
    // (A line with a star first is a comment too.)
    if l.starts_with('*') { "" } else { l }
}
fn inside(s: &str, open: char, close: char) -> Option<&str> {
    s.strip_prefix(open)?.strip_suffix(close).map(str::trim).filter(|x| {
        // (Not "(a) + (b)".)
        let mut depth = 0;
        x.chars().all(|c| { if c == open { depth += 1 } else if c == close { depth -= 1 } depth >= 0 })
    })
}

const DIRECTIVES: &str = " org bank page code data zp bss phase dephase title sgx db dw dl byte word ds fill fillto tabb tabw align rgb defpal sine sinew notes tile sprite list nolist mlist nomlist opt fail incbin include macro endm rept endr if ifdef ifndef else endif ";
fn is_directive(w: &str) -> bool {
    !w.is_empty() && DIRECTIVES.contains(&format!(" {} ", w.trim_start_matches('.')))
}
fn is_instruction(w: &str) -> bool {
    let w = w.split('.').next().unwrap_or(w);
    !w.is_empty() && (0..=255).any(|o| isa::name(o) == w) || ALIASES.iter().any(|a| a.0 == w) || matches!(w, "bbr" | "bbs" | "rmb" | "smb")
}
const ALIASES: [(&str, &str); 4] = [("blt", "bcc"), ("bge", "bcs"), ("ina", "inc"), ("dea", "dec")];

impl Pass<'_> {
    /// Where the next thing goes.
    fn here(&self) -> u32 {
        match self.section {
            Section::Zero => self.zero,
            Section::Memory => self.memory,
            _ => {
                let b = self.banks[(self.section == Section::Data) as usize];
                (b as u32) << 16 | self.at.get(&b).copied().unwrap_or(if b == 0 { 0xE000 } else { 0x4000 })
            }
        }
    }
    fn go(&mut self, to: u32) {
        match self.section {
            Section::Zero => self.zero = 0xF8_0000 | to & 0xFFFF,
            Section::Memory => self.memory = 0xF8_0000 | to & 0xFFFF,
            s => {
                let b = &mut self.banks[(s == Section::Data) as usize];
                if to > 0xFFFF {
                    *b = (to >> 16) as u8;
                }
                self.at.insert(*b, to & 0x1_FFFF & if to > 0xFFFF { 0xFFFF } else { 0x1_FFFF });
            }
        }
    }

    fn eval(&mut self, e: &str) -> Result<i64, String> {
        let e = e.trim();
        // <, > and ^ are the low and high bytes, and the bank.
        for (c, by) in [('<', 0), ('>', 8), ('^', 16)] {
            if let Some(r) = e.strip_prefix(c) {
                return Ok(self.eval(r)? >> by & 0xFF);
            }
        }
        let n = Names { labels: &self.labels, outside: self.outside, at: self.here().wrapping_add(self.shift), scope: &self.scope, index: self.index, first: Default::default(), lenient: self.lenient };
        let v = expr::eval(e, &n);
        self.first = n.first.take();
        v.map(|v| if v > 0 { inner(v as u32) as i64 } else { v })
    }
    /// Somewhere in memory: so what it's called by is the name of a place.
    fn place(&mut self, e: &str) -> Result<i64, String> {
        let v = self.eval(e)?;
        if let Some(n) = self.first.take() {
            self.places.insert(n);
        }
        Ok(v)
    }
    fn byte(&self, v: i64) -> Result<u8, String> {
        // (Sums come out as 32 bits, whatever their sign.)
        let v = if v > i32::MAX as i64 { v as u32 as i32 as i64 } else { v };
        if self.lenient || (-128..256).contains(&v) { Ok(v as u8) } else { Err(format!("{v} doesn’t fit in a byte.")) }
    }
    /// An address, and whether it's for the zero page: which it is if it says so, or it's the name of something that is.
    fn operand(&mut self, e: &str) -> Result<(i64, bool), String> {
        if let Some(r) = e.trim().strip_prefix('<') {
            return Ok((self.zero_page(r)?, true));
        }
        let v = self.place(e)?;
        Ok((v, v & 0xFF_FF00 == 0xF8_2000))
    }
    fn zero_page(&mut self, e: &str) -> Result<i64, String> {
        let v = self.place(e.trim().trim_start_matches('<'))?;
        if !self.lenient && !(0..0x100).contains(&v) && v & 0xFF00 != 0x2000 {
            return Err(format!("${:04X} isn’t in the zero page, which is from $2000 to $20FF.", v & 0xFFFF));
        }
        Ok(v & 0xFF)
    }

    fn label(&mut self, n: &str, v: u32, place: bool, again: bool) -> Result<(), String> {
        let l = n.to_lowercase();
        if !l.starts_with(|c: char| c.is_ascii_alphabetic() || "_.@".contains(c)) || !l[1..].chars().all(|c| c.is_ascii_alphanumeric() || c == '_') || l.len() < 2 && l.starts_with(['.', '@']) {
            return Err(format!("“{n}” won’t do as a name."));
        }
        let local = l.starts_with(['.', '@']);
        let key = key(&self.scope, n);
        if !local && place {
            self.scope = n.into();
        }
        let name = if local { key.clone() } else { n.to_string() };
        if self.order.contains(&name) {
            if !again {
                return Err(format!("“{n}” is there twice."));
            }
        } else {
            self.order.push(name);
        }
        self.labels.insert(key, (v, place));
        Ok(())
    }

    /// Puts some bytes where it's got to.
    fn put(&mut self, bytes: Vec<u8>, l: &Source, source: &str, data: bool) -> Result<(), String> {
        let from = self.here();
        if matches!(self.section, Section::Zero | Section::Memory) {
            if bytes.iter().any(|b| *b != 0) {
                return Err("That’s memory, which has nothing in it when a program starts: put it in .code or .data.".into());
            }
            let to = (from & 0xFFFF) + bytes.len() as u32;
            if to > if self.section == Section::Zero { 0x2100 } else { 0x4000 } {
                return Err("There’s no more room in memory.".into());
            }
            self.go(from + bytes.len() as u32);
            return Ok(());
        }
        let mut done = 0;
        while done < bytes.len() {
            let from = self.here();
            // (The next bank's after it in the next 8K, for things that are bigger than one.)
            let room = 0x2000 - (from as usize & 0x1FFF);
            if from & 0xFFFF == 0 && from >> 16 == 0 && !self.patch || done > 0 && from & 0x1FFF != 0 {
                return Err("It’s gone past $FFFF.".into());
            }
            if bytes.len() - done > room && (!data || self.patch) {
                return Err("It’s gone past the end of the bank.".into());
            }
            let n = room.min(bytes.len() - done);
            self.out.lines.push(Line { address: outer(from), bytes: bytes[done..done + n].to_vec(), source: if done == 0 { source.trim().into() } else { String::new() }, file: l.file, line: l.line });
            done += n;
            let to = (from & 0xFFFF) + n as u32;
            if n == room && !self.patch && done < bytes.len() {
                if to > 0xFFFF {
                    return Err("It’s gone past $FFFF.".into());
                }
                self.go((from & 0xFF_0000) + 0x1_0000 | to);
            } else {
                let b = (from >> 16) as u8;
                self.at.insert(b, to);
            }
        }
        Ok(())
    }

    /// Goes through some lines, leaving out what it's told to.
    fn run(&mut self, lines: &[Source], depth: u32) -> Result<(), String> {
        if depth > 40 {
            return Err(self.wrong(&lines[0], "A macro uses itself.".into()));
        }
        // Whether each “if” it's in is being taken.
        let mut taken: Vec<bool> = vec![];
        let mut n = 0;
        while n < lines.len() {
            let l = &lines[n];
            n += 1;
            let text = uncomment(&l.text);
            let t = text.trim();
            let (word, rest) = t.split_once(char::is_whitespace).unwrap_or((t, ""));
            let w = word.to_lowercase();
            let w = w.trim_start_matches('.');
            let live = taken.iter().all(|t| *t);
            match w {
                "if" | "ifdef" | "ifndef" => {
                    let yes = live && match w {
                        "if" => self.eval(rest).map_err(|e| self.wrong(l, e))? != 0,
                        _ => {
                            let k = key(&self.scope, rest.trim());
                            // (What's been said by now, not what will be.)
                            self.order.iter().any(|o| o.eq_ignore_ascii_case(&k)) == (w == "ifdef")
                        }
                    };
                    taken.push(yes);
                    continue;
                }
                "else" => {
                    let t = taken.last_mut().ok_or_else(|| "There’s no “if” for this “else”.".to_string()).map_err(|e| self.wrong(l, e))?;
                    *t = !*t;
                    continue;
                }
                "endif" => {
                    taken.pop().ok_or_else(|| self.wrong(l, "There’s no “if” for this “endif”.".into()))?;
                    continue;
                }
                _ => {}
            }
            // A macro, whichever way round it's said; or something to do over and over.
            let named = rest.trim().to_lowercase();
            let named = named.trim_start_matches('.');
            if w == "macro" || w == "rept" || named == "macro" || named.starts_with("macro ") {
                let from = n;
                let mut nested = 0;
                while let Some(l) = lines.get(n) {
                    let t = uncomment(&l.text).trim().to_lowercase();
                    let mut words = t.split_whitespace().map(|w| w.trim_start_matches('.'));
                    let (a, b) = (words.next().unwrap_or(""), words.next().unwrap_or(""));
                    if a == "macro" || a == "rept" || b == "macro" {
                        nested += 1;
                    } else if a == "endm" || a == "endr" {
                        if nested == 0 {
                            break;
                        }
                        nested -= 1;
                    }
                    n += 1;
                }
                if n == lines.len() {
                    return Err(self.wrong(l, "This never ends: there’s an “endm” missing.".into()));
                }
                let body = lines[from..n].to_vec();
                n += 1;
                if !live {
                    continue;
                }
                if w == "rept" {
                    let times = self.eval(rest).map_err(|e| self.wrong(l, e))?.clamp(0, 0x1_0000);
                    let again = self.index;
                    for i in 0..times {
                        let copy: Vec<Source> = body.iter().map(|b| Source { text: b.text.replace("\\@", &i.to_string()), ..b.clone() }).collect();
                        self.run(&copy, depth + 1)?;
                    }
                    self.index = again;
                } else {
                    let name = if w == "macro" { rest.trim() } else { word.trim_end_matches(':') };
                    self.macros.insert(name.to_lowercase(), body);
                }
                continue;
            }
            if live {
                self.line(l, text, depth).map_err(|e| self.wrong(l, e))?;
            }
        }
        if !taken.is_empty() {
            return Err(self.wrong(lines.last().unwrap(), "There’s an “endif” missing.".into()));
        }
        Ok(())
    }

    /// Says where something's wrong, once.
    fn wrong(&self, l: &Source, e: String) -> String {
        if e.starts_with("Line ") || e.contains(", line ") || self.patch && l.line == 1 {
            return e;
        }
        match l.file {
            0 => format!("Line {}: {e}", l.line),
            f => format!("{}, line {}: {e}", self.out.files[f].rsplit('/').next().unwrap(), l.line),
        }
    }

    fn line(&mut self, l: &Source, text: &str, depth: u32) -> Result<(), String> {
        let mut rest = text.trim();
        if rest.is_empty() {
            return Ok(());
        }
        let first = rest.split_whitespace().next().unwrap().to_lowercase();
        if !matches!(first.trim_start_matches('.'), "tile" | "sprite") && !self.rows.is_empty() {
            let b = self.pictures()?;
            self.put(b, &Source { line: 0, ..l.clone() }, "", true)?;
        }
        // A name: with a colon, or a sign to say what it is, or just there at the start of the line.
        let word = rest.split([' ', '\t', ':', '=']).next().unwrap_or("");
        let after = rest[word.len()..].trim_start();
        let low = word.to_lowercase();
        let next = after.to_lowercase();
        let next = next.trim_start_matches('.');
        let says = |w: &str| next.strip_prefix(w).is_some_and(|r| r.starts_with(char::is_whitespace));
        if !word.is_empty() && after.starts_with(':') {
            self.label(word, self.here().wrapping_add(self.shift), true, false)?;
            rest = after[1..].trim_start_matches(':').trim();
        } else if !word.is_empty() && (after.starts_with('=') && !after.starts_with("==") || says("equ") || says("set") && low != "set") {
            let x = if after.starts_with('=') { &after[1..] } else { after.split_once(char::is_whitespace).unwrap().1 };
            // (An address with its bank is a place.)
            let v = self.eval(x)?;
            let place = x.trim().trim_start_matches('$').split_once(':').is_some_and(|x| x.0.len() == 2);
            return self.label(word, v as u32, place, says("set"));
        } else if says("rs") {
            let n = self.eval(after.split_once(char::is_whitespace).unwrap().1)?;
            let v = self.counter;
            self.counter += n as u32;
            return self.label(word, v, false, false);
        } else if !text.starts_with(char::is_whitespace) && !is_directive(&low) && !is_instruction(&low) && !self.macros.contains_key(&low) && low != "rsset" {
            self.label(word, self.here().wrapping_add(self.shift), true, false)?;
            rest = after;
        }
        if rest.is_empty() {
            return Ok(());
        }
        let (word, args) = rest.split_once(char::is_whitespace).map_or((rest, ""), |(a, b)| (a, b.trim()));
        let w = word.to_lowercase();
        if let Some(body) = self.macros.get(&w).cloned() {
            let args = split(args);
            self.expansions += 1;
            let id = self.expansions;
            let lines: Vec<Source> = body.iter().map(|b| {
                let mut t = b.text.replace("\\@", &format!("{id:05}")).replace("\\#", &args.len().to_string());
                for i in 0..9 {
                    t = t.replace(&format!("\\{}", i + 1), args.get(i).map_or("", |a| inside(a, '{', '}').unwrap_or(a)));
                }
                // (It's this line that a debugger should stop at.)
                Source { file: l.file, line: l.line, text: t, data: b.data.clone() }
            }).collect();
            return if lines.is_empty() { Ok(()) } else { self.run(&lines, depth + 1) };
        }
        let w = w.trim_start_matches('.');
        if is_directive(w) || w == "rsset" {
            let b = self.directive(w, args, l)?;
            return if b.is_empty() { Ok(()) } else { self.put(b, l, rest, true) };
        }
        let b = self.instruction(w, args)?;
        self.put(b, l, rest, false)
    }

    fn directive(&mut self, w: &str, rest: &str, l: &Source) -> Result<Vec<u8>, String> {
        let args = split(rest);
        let one = || -> Result<&str, String> { if args.len() == 1 { Ok(args[0]) } else { Err(format!("“{w}” needs one thing after it.")) } };
        Ok(match w {
            "code" => { self.section = Section::Code; vec![] }
            "data" => { self.section = Section::Data; vec![] }
            "zp" => { self.section = Section::Zero; vec![] }
            "bss" => { self.section = Section::Memory; vec![] }
            "org" => {
                let v = self.eval(one()?)? as u32;
                let v = match self.section { Section::Zero if v < 0x100 => v | 0x2000, _ => v };
                self.go(v);
                self.shift = 0;
                vec![]
            }
            "bank" => {
                let n = self.eval(args.first().ok_or("Which bank?")?)?;
                if !(0..128).contains(&n) {
                    return Err("Banks go from 0 to 127.".into());
                }
                if matches!(self.section, Section::Zero | Section::Memory) {
                    self.section = Section::Code;
                }
                self.banks[(self.section == Section::Data) as usize] = n as u8;
                self.shift = 0;
                vec![]
            }
            "page" => {
                let n = self.eval(one()?)? as u32 & 7;
                let to = self.here() & 0xFF_1FFF | n << 13;
                self.go(if to > 0xFFFF { to } else { to | 0x100_0000 });
                vec![]
            }
            // Code that'll be moved somewhere else before it runs.
            "phase" => {
                self.shift = (self.eval(one()?)? as u32).wrapping_sub(self.here());
                vec![]
            }
            "dephase" => { self.shift = 0; vec![] }
            "title" => { self.out.title = rest.trim_matches('"').into(); vec![] }
            "sgx" => { self.out.sgx = true; vec![] }
            "list" | "nolist" | "mlist" | "nomlist" | "opt" => vec![],
            "fail" => return Err(if rest.is_empty() { "It says to stop here.".into() } else { rest.trim_matches('"').into() }),
            "include" | "incbin" => {
                let all = match &l.data {
                    Some(Ok(d)) => d.clone(),
                    Some(Err(e)) => return Err(e.clone()),
                    None => return Err("Only a file can bring in another.".into()),
                };
                let from = args.get(1).map_or(Ok(0), |a| self.eval(a))?.max(0) as usize;
                let n = args.get(2).map_or(Ok(i64::MAX), |a| self.eval(a))?.max(0) as usize;
                all.into_iter().skip(from).take(n).collect()
            }
            "rsset" => { self.counter = self.eval(one()?)? as u32; vec![] }
            "db" | "dw" | "dl" | "byte" | "word" => {
                let n = match w { "db" | "byte" => 1, "dl" => 3, _ => 2 };
                let mut out = vec![];
                for a in args {
                    if n == 1 && a.len() >= 2 && a.starts_with('"') && a.ends_with('"') {
                        out.extend(a[1..a.len() - 1].bytes());
                        continue;
                    }
                    let v = self.eval(a)?;
                    if n == 1 {
                        self.byte(v)?;
                    }
                    out.extend(&v.to_le_bytes()[..n]);
                }
                out
            }
            "ds" | "fill" => {
                let n = self.eval(args.first().ok_or("How many?")?)?;
                if !(0..=0x10_0000).contains(&n) {
                    return Err("That’s too many.".into());
                }
                let v = args.get(1).map_or(Ok(0), |a| self.eval(a))?;
                if matches!(self.section, Section::Zero | Section::Memory) {
                    self.put(vec![0; n as usize], l, "", true)?;
                    return Ok(vec![]);
                }
                vec![v as u8; n as usize]
            }
            // Up to an address.
            "fillto" => {
                let n = (self.eval(args.first().ok_or("Where to?")?)? as u32 & 0xFFFF).wrapping_sub(self.here() & 0xFFFF);
                let v = args.get(1).map_or(Ok(0), |a| self.eval(a))?;
                if n > 0xFFFF {
                    if self.lenient {
                        return Ok(vec![]);
                    }
                    return Err("It’s already past there.".into());
                }
                vec![v as u8; n as usize]
            }
            // tabw COUNT, SOMETHING: that many, of an expression with `i` in it.
            "tabb" | "tabw" => {
                if args.len() != 2 {
                    return Err("It needs how many, and what, with “i” in it.".into());
                }
                let n = self.eval(args[0])?.clamp(0, 8192) as u32;
                let mut out = vec![];
                for i in 0..n {
                    self.index = Some(i);
                    let v = self.eval(args[1]);
                    self.index = None;
                    out.extend(&v?.to_le_bytes()[..if w == "tabb" { 1 } else { 2 }]);
                }
                out
            }
            "align" => {
                let n = self.eval(one()?)?.clamp(1, 0x2000) as u32;
                vec![0; ((n - self.here().wrapping_add(self.shift) % n) % n) as usize]
            }
            // $RRGGBB, as nearly as nine bits will do.
            "rgb" => self.colours(&args, |v| (v >> 21 & 7) << 3 | (v >> 13 & 7) << 6 | v >> 5 & 7)?,
            // $RGB, each from 0 to 7.
            "defpal" => self.colours(&args, |v| (v >> 8 & 7) << 3 | (v >> 4 & 7) << 6 | v & 7)?,
            // sine COUNT, SIZE [, MIDDLE]: once round, as bytes; or as words.
            "sine" | "sinew" => {
                if args.len() < 2 {
                    return Err("It needs how many, and how big.".into());
                }
                let (n, size) = (self.eval(args[0])?.clamp(1, 4096), self.eval(args[1])? as f64);
                let middle = args.get(2).map_or(Ok(0), |a| self.eval(a))?;
                (0..n).flat_map(|i| {
                    let v = (((i as f64 / n as f64) * std::f64::consts::TAU).sin() * size).round() as i64 + middle;
                    v.to_le_bytes()[..if w == "sine" { 1 } else { 2 }].to_vec()
                }).collect()
            }
            // notes FIRST, COUNT: what to put in the sound chip's frequency for each, where 69 is the A above middle C.
            "notes" => {
                if args.len() != 2 {
                    return Err("It needs the first note, and how many.".into());
                }
                let (first, n) = (self.eval(args[0])?, self.eval(args[1])?.clamp(0, 128));
                (0..n).flat_map(|i| {
                    let hz = 440.0 * ((first + i - 69) as f64 / 12.0).exp2();
                    ((3_579_545.0 / 32.0 / hz).round().clamp(1.0, 4095.0) as u16).to_le_bytes()
                }).collect()
            }
            // Rows of pixels, a digit each: collected until there's something else.
            "tile" | "sprite" => {
                let wide = if w == "tile" { 8 } else { 16 };
                let row: Vec<u8> = rest.trim_matches('"').chars().map(|c| if c == '.' { Some(0) } else { c.to_digit(16).map(|d| d as u8) }).collect::<Option<_>>().ok_or("Pixels are digits, letters to F after 9, or dots.")?;
                if row.is_empty() || row.len() % wide != 0 {
                    return Err(format!("A row’s {wide} pixels, or a multiple of it."));
                }
                self.rows.push((wide == 16, row));
                vec![]
            }
            _ => return Err(format!("There’s nothing for “{w}” to end.")),
        })
    }
    fn colours(&mut self, args: &[&str], f: fn(i64) -> i64) -> Result<Vec<u8>, String> {
        let mut out = vec![];
        for a in args {
            out.extend((f(self.eval(a)?) as u16).to_le_bytes());
        }
        Ok(out)
    }

    /// The rows so far, as characters or sprites.
    fn pictures(&mut self) -> Result<Vec<u8>, String> {
        let rows = std::mem::take(&mut self.rows);
        let Some((sprites, first)) = rows.first() else { return Ok(vec![]) };
        let (wide, size) = (first.len(), if *sprites { 16 } else { 8 });
        if rows.len() % size != 0 || rows.iter().any(|r| r.1.len() != wide || r.0 != *sprites) {
            return Err(format!("The rows of pixels before this aren’t in {}, or aren’t all as long.", if *sprites { "sixteens" } else { "eights" }));
        }
        let mut out = vec![];
        for block in rows.chunks(size) {
            for t in 0..wide / size {
                let plane = |r: &[u8], p: u32| r[t * size..(t + 1) * size].iter().fold(0u16, |v, c| v << 1 | (c >> p & 1) as u16);
                if *sprites {
                    (0..4).for_each(|p| block.iter().for_each(|r| out.extend(plane(&r.1, p).to_le_bytes())));
                } else {
                    [0, 2].iter().for_each(|p| block.iter().for_each(|r| out.extend([plane(&r.1, *p) as u8, plane(&r.1, p + 1) as u8])));
                }
            }
        }
        Ok(out)
    }

    fn instruction(&mut self, w: &str, args: &str) -> Result<Vec<u8>, String> {
        // `lda.l` and `lda.h` are for the two halves of a word.
        let (name, half) = match w.rsplit_once('.') { Some((n, "l")) => (n, Some(0)), Some((n, "h")) => (n, Some(1)), _ => (w, None) };
        let name = ALIASES.iter().find(|a| a.0 == name).map_or(name, |a| a.1);
        let a = args.trim();
        // tam2 is tam #2.
        if let Some(n) = name.strip_prefix("tam").or(name.strip_prefix("tma")).and_then(|n| n.parse::<u8>().ok()).filter(|n| *n < 8 && a.is_empty()) {
            return Ok(vec![if name.starts_with("tam") { 0x53 } else { 0x43 }, 1 << n]);
        }
        let mut parts = split(a);
        // And bbr #2,... is bbr2 ...
        let joined;
        let name = match parts.first().and_then(|p| p.strip_prefix('#')) {
            Some(bit) if matches!(name, "bbr" | "bbs" | "rmb" | "smb") => {
                joined = format!("{name}{}", self.eval(bit)?);
                parts.remove(0);
                &joined
            }
            _ => name,
        };
        let ops: Vec<(u8, Mode)> = (0..=255u8).filter(|o| !name.is_empty() && isa::name(*o) == name).map(|o| (o, isa::mode(o))).collect();
        if ops.is_empty() {
            return Err(format!("There’s no “{name}” instruction."));
        }
        let find = |m: Mode| ops.iter().find(|o| o.1 == m).map(|o| o.0);
        let wrong = || format!("“{name}” can’t be used like that.");
        let low = |v: i64| v as u8;
        let word = |op: u8, v: i64| vec![op, v as u8, (v >> 8) as u8];
        let lower: Vec<String> = parts.iter().map(|p| p.to_lowercase()).collect();
        let lower: Vec<&str> = lower.iter().map(String::as_str).collect();

        if let Some(op) = find(Mode::Accumulator).filter(|_| lower.is_empty() || lower == ["a"]) {
            return Ok(vec![op]);
        }
        if parts.is_empty() {
            return find(Mode::Implied).or((name == "brk").then_some(0)).map(|o| vec![o]).ok_or(format!("“{name}” needs something after it."));
        }
        if let Some(op) = find(Mode::Block) {
            let [from, to, n] = parts[..] else { return Err("It needs where from, where to, and how many.".into()) };
            let mut out = vec![op];
            for (e, place) in [(from, true), (to, true), (n, false)] {
                let v = if place { self.place(e)? } else { self.eval(e)? };
                out.extend(&v.to_le_bytes()[..2]);
            }
            return Ok(out);
        }
        if let Some(v) = parts[0].strip_prefix('#') {
            if name == "tst" {
                let with = self.eval(v)?;
                let with = self.byte(with)?;
                let (a, zero) = self.operand(parts.get(1).ok_or_else(wrong)?)?;
                let x = match lower[2..] { [] => false, ["x"] => true, _ => return Err(wrong()) };
                return Ok(match (zero, x) {
                    (true, false) => vec![0x83, with, low(a)],
                    (true, true) => vec![0xA3, with, low(a)],
                    (_, x) => vec![if x { 0xB3 } else { 0x93 }, with, a as u8, (a >> 8) as u8],
                });
            }
            let op = find(Mode::Immediate).filter(|_| parts.len() == 1).ok_or_else(wrong)?;
            let value = self.eval(v)?;
            if matches!(op, 0x43 | 0x53) && !v.trim().starts_with('%') {
                return if (0..8).contains(&value) { Ok(vec![op, 1 << value]) } else { Err("It’s which eighth of the 64K, from 0 to 7: or a bit for each, after a “%”.".into()) };
            }
            let value = match half { Some(h) => value >> (h * 8) & 0xFF, None => value };
            return Ok(vec![op, self.byte(value)?]);
        }
        let here = self.here().wrapping_add(self.shift);
        let far = |s: &Self, to: i64, size: u32| {
            let off = (to as u32).wrapping_sub(here + size) as u16 as i16;
            if s.lenient || (-128..128).contains(&off) { Ok(off as u8) } else { Err(format!("It’s too far to branch: {off} bytes.")) }
        };
        if let Some(op) = find(Mode::BitRelative) {
            let [z, to] = parts[..] else { return Err(wrong()) };
            let (z, to) = (self.zero_page(z)?, self.place(to)?);
            return Ok(vec![op, low(z), far(self, to, 3)?]);
        }
        if let Some(op) = find(Mode::Relative) {
            let [to] = parts[..] else { return Err(wrong()) };
            let to = self.place(to)?;
            return Ok(vec![op, far(self, to, 2)?]);
        }
        // In brackets, of either sort. (Plain ones might only be arithmetic, if nothing comes after.)
        let square = inside(parts[0], '[', ']');
        if let Some(i) = square.or(inside(parts[0], '(', ')')) {
            let inner = split(i);
            let index = inner.get(1).map(|s| s.to_lowercase());
            let mode = match (index.as_deref(), &lower[1..]) {
                (None, []) if find(Mode::Jump).is_some() => Mode::Jump,
                (Some("x"), []) if find(Mode::JumpX).is_some() => Mode::JumpX,
                (None, []) => Mode::Indirect,
                (Some("x"), []) => Mode::IndirectX,
                (None, ["y"]) => Mode::IndirectY,
                _ => return Err(wrong()),
            };
            match (find(mode), mode) {
                (Some(op), Mode::Jump | Mode::JumpX) => {
                    let v = self.place(inner[0])?;
                    return Ok(word(op, v));
                }
                (Some(op), _) => {
                    let v = self.zero_page(inner[0])?;
                    return Ok(vec![op, low(v)]);
                }
                _ => return Err(wrong()),
            }
        }
        let (v, zero) = self.operand(parts[0])?;
        let v = v + half.unwrap_or(0);
        let (short, long) = match lower[1..] { [] => (Mode::Zero, Mode::Absolute), ["x"] => (Mode::ZeroX, Mode::AbsoluteX), ["y"] => (Mode::ZeroY, Mode::AbsoluteY), _ => return Err(wrong()) };
        match (find(short), find(long)) {
            (Some(op), _) if zero => Ok(vec![op, low(v)]),
            (_, Some(op)) => Ok(word(op, if zero { 0x2000 | v & 0xFF } else { v })),
            // (rmb and smb only do the zero page.)
            (Some(op), None) if (0..0x100).contains(&v) || self.lenient => Ok(vec![op, low(v)]),
            (Some(_), None) => Err(format!("“{name}” only does that in the zero page.")),
            _ => Err(wrong()),
        }
    }
}

/// Reads a file's lines, and those of whatever it includes.
fn gather(p: &Path, files: &mut Vec<String>, out: &mut Vec<Source>, depth: u32) -> Result<(), String> {
    let name = |p: &Path| p.file_name().unwrap_or_default().to_string_lossy().into_owned();
    if depth > 8 {
        return Err(format!("“{}” includes itself.", name(p)));
    }
    let b = std::fs::read(p).map_err(|e| format!("“{}” can’t be read: {e}.", name(p)))?;
    let file = files.len();
    files.push(p.to_string_lossy().into());
    for (i, l) in String::from_utf8_lossy(&b).lines().enumerate() {
        let t = uncomment(l).trim();
        let mut words = t.splitn(3, char::is_whitespace);
        // (There might be a name before it.)
        let (mut word, mut rest) = t.split_once(char::is_whitespace).unwrap_or((t, ""));
        if let (Some(_), Some(w), r) = (words.next(), words.next(), words.next()) {
            if matches!(w.trim_start_matches('.').to_lowercase().as_str(), "incbin") {
                (word, rest) = (w, r.unwrap_or(""));
            }
        }
        if let Some((a, b)) = rest.trim_start().split_once(char::is_whitespace).filter(|x| x.0.trim_start_matches('.').eq_ignore_ascii_case("incbin")) {
            (word, rest) = (a, b);
        }
        let other = p.parent().unwrap_or(Path::new("")).join(split(rest).first().unwrap_or(&"").trim_matches(['"', '<', '>']));
        let mut s = Source { file, line: i as u32 + 1, text: l.into(), data: None };
        match word.trim_start_matches('.').to_lowercase().as_str() {
            "include" if other.exists() => {
                gather(&other, files, out, depth + 1)?;
                continue;
            }
            "include" | "incbin" => s.data = Some(std::fs::read(&other).map_err(|e| format!("“{}” can’t be read: {e}.", name(&other)))),
            _ => {}
        }
        out.push(s);
    }
    Ok(())
}

/// Assembles a whole program.
pub fn assemble_file(p: &Path, outside: &dyn Scope) -> Result<Program, String> {
    let (mut files, mut lines) = (vec![], vec![]);
    gather(p, &mut files, &mut lines, 0)?;
    passes(&lines, files, place::new(0, 0xE000), false, outside)
}

/// Assembles some source, from an address. `patch` is that it's a few instructions and not a program.
pub fn assemble(source: &str, file: &str, at: u32, patch: bool, outside: &dyn Scope) -> Result<Program, String> {
    let lines: Vec<Source> = source.lines().enumerate().map(|(i, l)| Source { file: 0, line: i as u32 + 1, text: l.into(), data: None }).collect();
    passes(&lines, vec![file.into()], at, patch, outside)
}

fn passes(source: &[Source], files: Vec<String>, at: u32, patch: bool, outside: &dyn Scope) -> Result<Program, String> {
    let mut labels = HashMap::new();
    let mut last = 0;
    let start = inner(at);
    for n in 0..12 {
        let before = labels.clone();
        let mut s = Pass {
            out: Program { files: files.clone(), ..Program::default() }, labels, order: vec![], outside, section: Section::Code, banks: [(start >> 16) as u8; 2], at: HashMap::from([((start >> 16) as u8, start & 0xFFFF)]), zero: 0xF8_2000, memory: 0xF8_2200, shift: 0,
            patch, lenient: n == 0, scope: String::new(), rows: vec![], index: None, first: None, places: Default::default(), macros: HashMap::new(), expansions: 0, counter: 0,
        };
        s.run(source, 0)?;
        if !s.rows.is_empty() {
            let b = s.pictures()?;
            s.put(b, &Source { file: 0, line: 0, text: String::new(), data: None }, "", true)?;
        }
        let end = s.out.lines.iter().map(|l| l.bytes.len()).sum::<usize>();
        let settled = n > 0 && s.labels == before && end == last;
        last = end;
        labels = s.labels;
        if settled {
            s.out.labels = s.order.iter().map(|o| {
                let (v, place) = labels[o];
                // (A number that's used as an address in memory is one.)
                let used = s.places.contains(o) && (0x2000..0x4000).contains(&v);
                (o.clone(), if place { outer(v) } else if used { outer(0xF8_0000 | v) } else { v }, place || used)
            }).collect();
            return Ok(s.out);
        }
    }
    Err("It never settles: something’s size depends on where it is, and where it is on its size.".into())
}

impl Program {
    pub fn label(&self, n: &str) -> Option<u32> {
        self.labels.iter().find(|l| l.0 == n).or_else(|| self.labels.iter().find(|l| l.0.eq_ignore_ascii_case(n))).map(|l| l.1)
    }

    /// Makes a HuCard of it.
    pub fn rom(&self) -> Result<Vec<u8>, String> {
        let mut rom = vec![0xFFu8; 0x2000];
        let mut used = vec![false; 0x2000];
        for l in &self.lines {
            for (i, b) in l.bytes.iter().enumerate() {
                let at = (l.address & 0x1F_FFFF) as usize + i;
                if at >= 0x10_0000 {
                    return Err(format!("Line {}: a HuCard has 128 banks at most.", l.line));
                }
                if at >= rom.len() {
                    let n = (at + 1).next_multiple_of(0x2000).next_power_of_two();
                    rom.resize(n, 0xFF);
                    used.resize(n, false);
                }
                if std::mem::replace(&mut used[at], true) {
                    return Err(format!("Line {}: something’s already at {}.", l.line, place::text(l.address + i as u32)));
                }
                rom[at] = *b;
            }
        }
        if !used[0x1FFE] {
            let start = self.label("Start").ok_or("There’s no “Start” in it, to say where it begins.")?;
            // What to do about interrupts nobody's said anything about: nothing.
            if !used[0x1FF5] {
                rom[0x1FF5] = 0x40;
            }
            for (at, name) in [(0x1FF6, "Irq2"), (0x1FF8, "Irq1"), (0x1FFA, "Timer"), (0x1FFC, "Nmi"), (0x1FFE, "Start")] {
                let to = self.label(name).unwrap_or(if name == "Start" { start } else { place::new(0, 0xFFF5) });
                if place::bank(to) != 0 && place::logical(to) >= 0xE000 || name == "Start" && place::logical(to) < 0xE000 {
                    return Err(format!("“{name}” is at {}: it has to be in bank 0, from $E000, which is all that’s there when it’s needed.", place::text(to)));
                }
                if !used[at] {
                    rom[at..at + 2].copy_from_slice(&place::logical(to).to_le_bytes());
                }
            }
        }
        Ok(rom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::disasm;
    use crate::expr::Nothing;

    #[test]
    fn everything_there_and_back() {
        // Every instruction, taken apart and put together again.
        let map = [0xFF, 0xF8, 2, 3, 4, 5, 6, 0];
        let at = place::new(5, 0xA000);
        let mut done = 0;
        for op in 0..=255u8 {
            for second in [0x34u8, 0x10, 0x80] {
                let bytes = [op, second, 0x92, 0x7F, 0x12, 0x34, 0x01];
                let i = disasm::disassemble(at, &map, &|a| bytes[(a as usize & 0x1FFF).min(6)], &|_| None);
                let r = assemble(&i.text, "", at, true, &Nothing).unwrap_or_else(|e| panic!("{op:02X} {}: {e}", i.text));
                let whole = if isa::name(op).is_empty() { &i.bytes[..1] } else { &i.bytes[..] };
                assert_eq!(r.lines[0].bytes, whole, "{op:02X} {}", i.text);
                done += 1;
            }
        }
        assert_eq!(done, 768);
    }

    fn bytes(s: &str) -> Vec<u8> {
        assemble(s, "t.asm", place::new(0, 0xE000), false, &Nothing).unwrap_or_else(|e| panic!("{e}")).lines.iter().flat_map(|l| l.bytes.clone()).collect()
    }

    #[test]
    fn as_pceas_has_it() {
        for (s, b) in [
            (" lda <$12", vec![0xA5, 0x12]), (" lda $12", vec![0xAD, 0x12, 0]), (" lda [$12],y", vec![0xB1, 0x12]), (" lda ($12)", vec![0xB2, 0x12]), (" lda [<$12,x]", vec![0xA1, 0x12]), (" jmp [$1234]", vec![0x6C, 0x34, 0x12]), (" jmp [$1234,x]", vec![0x7C, 0x34, 0x12]),
            (" tam #2", vec![0x53, 4]), (" tam #%101", vec![0x53, 5]), (" tma7", vec![0x43, 0x80]), (" st0 #5", vec![3, 5]), (" tst #1,<2,x", vec![0xA3, 1, 2]), (" tst #1,$2000", vec![0x93, 1, 0, 0x20]), (" bbs3 <4,*", vec![0xBF, 4, 0xFD]), (" smb #1,<2", vec![0x97, 2]), (" rmb0 <2", vec![0x07, 2]),
            (" tii $4000,VDC_DL,32", vec![0x73, 0, 0x40, 2, 0, 32, 0]), (" lda.h #$1234", vec![0xA9, 0x12]), (" sta.h VCE_CTA", vec![0x8D, 3, 4]), (" lda #low($1234)", vec![0xA9, 0x34]), (" lda #bank(03:4000)", vec![0xA9, 3]), (" lda #^Far\n .bank 5\nFar: nop", vec![0xA9, 5, 0xEA]),
            (" brk", vec![0]), (" inc a\n dec\n csh\n set\n sxy", vec![0x1A, 0x3A, 0xD4, 0xF4, 2]), (" stz <1\n stz $1,x", vec![0x64, 1, 0x9E, 1, 0]), (" ldx <1,y\n ldx 1,y", vec![0xB6, 1, 0xBE, 1, 0]), (" defpal $700,$070,$007\n rgb $FFFFFF", vec![0x38, 0, 0xC0, 1, 7, 0, 0xFF, 1]),
        ] {
            assert_eq!(bytes(s), b, "{s}");
        }
        for bad in ["lda", "frob $12", "lda ($12", "bra $9000", "ldx #$123", "lda nowhere", "lda <$1234", "tam #8", "smb1 $2200", ".if 1", ".endif", ".zp\n db 1", "x: nop\nx: nop"] {
            assert!(assemble(bad, "", place::new(0, 0xE000), true, &Nothing).is_err(), "{bad}");
        }
    }

    #[test]
    fn macros_and_choices() {
        assert_eq!(bytes("load .macro\n lda #\\1\n sta \\2\n .endm\n load 1,<2\n load $10,$2200"), [0xA9, 1, 0x85, 2, 0xA9, 0x10, 0x8D, 0, 0x22]);
        assert_eq!(bytes(" .macro wait\nw\\@: dex\n bne w\\@\n .endm\n wait\n wait"), [0xCA, 0xD0, 0xFD, 0xCA, 0xD0, 0xFD]);
        assert_eq!(bytes("A2 = 1\n .if A2\n .ifdef B2\n db 1\n .else\n db 2\n .endif\n .else\n db 3\n .endif\n .rept 3\n db 9\n .endr"), [2, 9, 9, 9]);
        assert_eq!(bytes(" .rsset 4\none .rs 2\ntwo .rs 1\n db one,two"), [4, 6]);
        assert_eq!(bytes("n2 = 1\nn3 .set 1\n db n3\nn3 .set 2\n db n3"), [1, 2]);
        assert_eq!(bytes(" tabb 4, i * i\n notes 69, 1\n db \"Hi\",0"), [0, 1, 4, 9, 254, 0, b'H', b'i', 0]);
    }

    #[test]
    fn a_program() {
        let s = "
        .title \"TEST\"
        .zp
ptr     .ds 2
left:   .ds 1
        .bss
room:   .ds 16
        .code
Count = 3
Start:  csh
        lda #bank(Table)
        tam #page(Table)
        lda #<Table
        sta ptr
        lda #>Table
        sta <ptr+1
        ldy #Count
.loop   lda [ptr],y
        sta room,y
        dey
        bpl .loop
        jsr Far
        bra Start
        .bank 1
Table:  dw Count, Start
        .tile \"01230123\"
        .tile \"........\"
        .tile \"........\"
        .tile \"........\"
        .tile \"........\"
        .tile \"........\"
        .tile \"........\"
        .tile \"4444CCCC\"
Far:    rts";
        let p = assemble(s, "t.asm", place::new(0, 0xE000), false, &Nothing).unwrap();
        assert_eq!((p.label("Far"), p.label("ptr"), p.label("room"), p.label("Start.loop")), (Some(place::new(1, 0x4024)), Some(place::new(0xF8, 0x2000)), Some(place::new(0xF8, 0x2200)), Some(place::new(0, 0xE00F))));
        let r = p.rom().unwrap();
        assert_eq!(r.len(), 0x4000);
        assert_eq!(r[..0x1E], [0xD4, 0xA9, 1, 0x53, 4, 0xA9, 0, 0x85, 0, 0xA9, 0x40, 0x85, 1, 0xA0, 3, 0xB1, 0, 0x99, 0, 0x22, 0x88, 0x10, 0xF8, 0x20, 0x24, 0x40, 0x80, 0xE4, 0xFF, 0xFF]);
        assert_eq!(r[0x2000..0x2008], [3, 0, 0, 0xE0, 0x55, 0x33, 0, 0]);
        assert_eq!((r[0x2004 + 30], r[0x2004 + 31], &r[0x1FF5..0x2000]), (0xFF, 0x0F, &[0x40, 0xF5, 0xFF, 0xF5, 0xFF, 0xF5, 0xFF, 0xF5, 0xFF, 0, 0xE0][..]));
        assert!(crate::cart::Cart::new(&r, "t.pce").is_ok());
        // Something bigger than a bank goes on into the next.
        let p = assemble("Start: nop\n .data\n .bank 1\nBig: .ds $2100,7\nEnd: db 1", "", place::new(0, 0xE000), false, &Nothing).unwrap();
        assert_eq!(p.label("End"), Some(place::new(2, 0x6100)));
        assert_eq!((p.rom().unwrap()[0x40FF], p.rom().unwrap()[0x4100]), (7, 1));
    }
}
