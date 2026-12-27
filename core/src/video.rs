//! The HuC6260, which has the colours and beats time for the picture, and the
//! SuperGrafx's HuC6202, which puts two VDCs' pictures together.

use crate::state::{State, Sync};
use crate::sync_fields;
use crate::vdc::{self, words, Beam, Vdc, BOTTOM, CLEAR, DOTS, GREY, LINE, SPRITE, TOP};

/// How much of each line there is to see, in master clocks: as many dots as fit in it.
const SEEN: u32 = 1080;
/// Where that starts, for dots of 2, 3 and 4 clocks. (The wider the dots, the later a program starts its picture.)
const LEFT: [u32; 3] = [212, 204, 164];
pub const ROWS: usize = (BOTTOM - TOP) as usize;

pub struct Frame {
    pub width: usize,
    pub height: usize,
    /// RGBA, from the top left.
    pub pixels: Vec<u32>,
}

#[derive(Clone)]
pub struct Vce {
    pub control: u8,
    pub address: u16,
    /// Three bits each of green, red and blue, from the top.
    pub colours: [u16; 512],
}
sync_fields!(Vce { control, address, colours });

impl Vce {
    /// Master clocks in a dot.
    #[inline(always)]
    pub fn dot(&self) -> u32 {
        [4, 3, 2, 2][(self.control & 3) as usize]
    }
    pub fn lines(&self) -> u16 {
        if self.control & 4 != 0 { 263 } else { 262 }
    }
    pub fn grey(&self) -> bool {
        self.control & 0x80 != 0
    }
}

/// The SuperGrafx's priority controller.
#[derive(Clone)]
pub struct Vpc {
    /// Which chips are seen, and in what order: for both windows, just the second, just the first and neither.
    pub priority: [u8; 2],
    pub windows: [u16; 2],
    /// ST0, ST1 and ST2 go to the second chip.
    pub st_second: bool,
}
sync_fields!(Vpc { priority, windows, st_second });

/// A write to one of the chips, for the picture log: registers from `COLOUR` are the HuC6260's, and with `SECOND` the second VDC's.
#[derive(Clone, Copy)]
pub struct Change {
    pub line: u16,
    pub dot: u16,
    pub register: u16,
    pub address: u16,
    pub value: u16,
}
pub const SECOND: u16 = 0x20;
pub const COLOUR: u16 = 0x40;
pub const CONTROL: u16 = 0x41;
pub const PRIORITY: u16 = 0x48;
const MOST: usize = 20_000;

pub struct Video {
    pub chips: [Vdc; 2],
    /// There are two VDCs.
    pub sgx: bool,
    pub vce: Vce,
    pub vpc: Vpc,
    pub line: u16,
    pub line_start: u64,
    pub now: u64,
    /// When it next might want an interrupt: it has to be run by then.
    pub event: u64,
    pub irq: bool,
    pub frame_number: u64,
    pub frame_ready: bool,
    mixed: usize,
    mixing: Box<[u16; DOTS]>,

    // What's seen, rather than what does the seeing.
    rows: Vec<u16>,
    dots: [u8; ROWS],
    pub frame: Frame,
    pub log_changes: bool,
    changes: Vec<Change>,
    pub last_changes: Vec<Change>,
}

macro_rules! beam {
    ($v:expr) => {
        Beam { dot: $v.vce.dot(), lines: $v.vce.lines(), line: $v.line, base: $v.line_start, colours: &$v.vce.colours, grey: if $v.vce.grey() { GREY } else { 0 } }
    };
}

/// A colour as the television shows it.
pub fn rgb(c: u16) -> u32 {
    let level = |v: u16| (v as u32 & 7) * 255 / 7;
    let (g, r, b) = (level(c >> 6), level(c >> 3), level(c));
    if c & GREY != 0 {
        let y = (r * 77 + g * 150 + b * 29) >> 8;
        return 0xFF00_0000 | y * 0x01_0101;
    }
    0xFF00_0000 | b << 16 | g << 8 | r
}
fn rgbs() -> &'static [u32; 1024] {
    static T: std::sync::OnceLock<[u32; 1024]> = std::sync::OnceLock::new();
    T.get_or_init(|| std::array::from_fn(|i| rgb(i as u16)))
}

impl Video {
    pub fn new(sgx: bool) -> Video {
        let mut v = Video {
            chips: [Vdc::default(), Vdc::default()], sgx, vce: Vce { control: 0, address: 0, colours: [0; 512] }, vpc: Vpc { priority: [0x11, 0x11], windows: [0; 2], st_second: false },
            line: 0, line_start: 0, now: 0, event: 0, irq: false, frame_number: 0, frame_ready: false, mixed: 0, mixing: vec![0; DOTS].into_boxed_slice().try_into().unwrap(),
            rows: vec![0; DOTS * ROWS], dots: [4; ROWS], frame: Frame { width: 0, height: 0, pixels: vec![] }, log_changes: false, changes: vec![], last_changes: vec![],
        };
        v.show();
        v
    }

    // MARK: Time

    /// Brings it up to a moment.
    pub fn run(&mut self, now: u64) {
        self.now = self.now.max(now);
        loop {
            let to = (self.now - self.line_start).min(LINE as u64) as u32;
            let b = beam!(self);
            self.chips[0].advance(to, &b);
            if self.sgx {
                self.chips[1].advance(to, &b);
            }
            if to < LINE {
                break;
            }
            self.end_line();
        }
        self.look_ahead();
    }
    /// Works out when to be woken, and whether it's asking for an interrupt.
    fn look_ahead(&mut self) {
        let b = beam!(self);
        let mut wake = self.chips[0].wake(&b);
        self.irq = self.chips[0].irq;
        if self.sgx {
            wake = wake.min(self.chips[1].wake(&b));
            self.irq |= self.chips[1].irq;
        }
        self.event = self.line_start + (self.chips[0].h + wake) as u64;
    }

    fn end_line(&mut self) {
        let b = beam!(self);
        self.chips[0].end_line(&b);
        if self.sgx {
            self.chips[1].end_line(&b);
        }
        if (TOP..BOTTOM).contains(&self.line) {
            self.mix(DOTS);
            let row = (self.line - TOP) as usize;
            self.dots[row] = self.vce.dot() as u8;
            self.rows[row * DOTS..][..DOTS].copy_from_slice(if self.sgx { &self.mixing[..] } else { &self.chips[0].pixels[..] });
        }
        self.mixed = 0;
        self.line_start += LINE as u64;
        self.line += 1;
        if self.line == BOTTOM {
            self.frame_number += 1;
            self.frame_ready = true;
            self.show();
            self.last_changes = std::mem::take(&mut self.changes);
        } else if self.line >= self.vce.lines() {
            self.line = 0;
        }
        let b = beam!(self);
        self.chips[0].begin_line(&b);
        if self.sgx {
            self.chips[1].begin_line(&b);
        }
    }

    // MARK: The picture

    /// Something's about to change what's drawn from here on.
    fn draw(&mut self) {
        let b = beam!(self);
        self.chips[0].draw(&b);
        if self.sgx {
            self.chips[1].draw(&b);
            self.mix((self.chips[0].h / self.vce.dot()) as usize);
        }
    }

    /// Puts the two chips' dots together, as far as they've got.
    fn mix(&mut self, to: usize) {
        if !self.sgx {
            return;
        }
        let to = to.min(DOTS);
        let edges = self.vpc.windows.map(|w| (w as usize).saturating_sub(16));
        for i in self.mixed..to {
            let (a, b) = (self.chips[0].pixels[i], self.chips[1].pixels[i]);
            // (A nibble for each of being in both windows, only the second, only the first, and neither.)
            let how = match (i < edges[0], i < edges[1]) {
                (true, true) => self.vpc.priority[0] & 15,
                (false, true) => self.vpc.priority[0] >> 4,
                (true, false) => self.vpc.priority[1] & 15,
                (false, false) => self.vpc.priority[1] >> 4,
            };
            self.mixing[i] = match how & 3 {
                0 => self.vce.colours[0] | CLEAR,
                1 => a,
                2 => b,
                _ => {
                    let behind = a & CLEAR != 0 || match how >> 2 {
                        // The second's sprites are in front of the first's background;
                        1 => b & SPRITE != 0 && a & SPRITE == 0,
                        // or the first's sprites are behind the second's background.
                        2 => a & SPRITE != 0 && b & (SPRITE | CLEAR) == 0,
                        _ => false,
                    };
                    if behind { b } else { a }
                }
            };
        }
        self.mixed = self.mixed.max(to);
    }

    /// Makes the picture of whatever's been drawn.
    fn show(&mut self) {
        let colours = rgbs();
        // (Lines can have dots of different sizes: then it's as fine as it needs to be for them all.)
        let same = self.dots.iter().all(|d| *d == self.dots[0]);
        let each = if same { self.dots[0] as u32 } else { 1 };
        let width = (SEEN / each) as usize;
        self.frame.width = width;
        self.frame.height = ROWS;
        self.frame.pixels.resize(width * ROWS, 0);
        for (y, out) in self.frame.pixels.chunks_exact_mut(width).enumerate() {
            let dot = self.dots[y] as u32;
            let from = (LEFT[dot as usize - 2] / dot) as usize;
            let row = &self.rows[y * DOTS + from..];
            let times = (dot / each) as usize;
            if times == 1 {
                out.iter_mut().zip(row).for_each(|(o, c)| *o = colours[(c & 0x3FF) as usize]);
            } else {
                out.chunks_mut(times).zip(row).for_each(|(o, c)| o.fill(colours[(c & 0x3FF) as usize]));
            }
        }
    }
    /// The picture as it is this moment, with what's left of the last one under it.
    pub fn compose(&mut self) {
        if (TOP..BOTTOM).contains(&self.line) {
            self.draw();
            let row = (self.line - TOP) as usize;
            let n = self.chips[0].dot_now().min(DOTS);
            self.dots[row] = self.vce.dot() as u8;
            let from = if self.sgx { &self.mixing } else { &self.chips[0].pixels };
            self.rows[row * DOTS..][..n].copy_from_slice(&from[..n]);
        }
        self.show();
    }
    pub fn vblank(&self) -> bool {
        self.chips[0].down != vdc::Part::Display
    }
    /// How far along the line the beam is, in dots.
    pub fn dot(&self, now: u64) -> u16 {
        ((now.saturating_sub(self.line_start)).min(LINE as u64 - 1) as u32 / self.vce.dot()) as u16
    }

    /// Where on the last picture a dot of a line was: outside it, for ones that aren't seen.
    pub fn on_picture(&self, line: u16, dot: u16) -> (i32, i32) {
        let each = self.vce.dot();
        ((dot as i32 * each as i32 - LEFT[each as usize - 2] as i32) * self.frame.width as i32 / SEEN as i32, line as i32 - TOP as i32)
    }

    fn log(&mut self, register: u16, address: u16, value: u16) {
        if self.log_changes && self.changes.len() < MOST {
            self.changes.push(Change { line: self.line, dot: self.dot(self.now), register, address, value });
        }
    }

    // MARK: The processor's side

    /// Which VDC, and which of its registers; or one of the priority controller's.
    fn which(&self, a: u32) -> Option<usize> {
        if !self.sgx {
            return Some(0);
        }
        match a & 0x1F {
            0..=7 => Some(0),
            0x10..=0x17 => Some(1),
            _ => None,
        }
    }
    /// It has to wait before it can use this.
    pub fn must_wait(&self, a: u32, write: bool) -> bool {
        self.which(a).is_some_and(|c| self.chips[c].must_wait(a, write))
    }
    pub fn read(&mut self, a: u32) -> u8 {
        let b = beam!(self);
        let v = match self.which(a) {
            Some(c) => self.chips[c].read(a, &b),
            None => return self.peek(a),
        };
        self.look_ahead();
        v
    }
    pub fn peek(&self, a: u32) -> u8 {
        if let Some(c) = self.which(a) {
            return self.chips[c].peek(a);
        }
        match a & 0x1F {
            i @ (8 | 9) => self.vpc.priority[i as usize - 8],
            i @ 10..=13 => self.vpc.windows[i as usize / 2 - 5].to_le_bytes()[i as usize & 1],
            14 | 15 => 0,
            _ => 0xFF,
        }
    }
    pub fn write(&mut self, a: u32, v: u8) {
        self.draw();
        if let Some(c) = self.which(a) {
            let b = beam!(self);
            if let Some((r, w)) = self.chips[c].write(a, v, &b) {
                let at = if r as usize == vdc::VWR { self.chips[c].regs[vdc::MAWR] } else { 0 };
                self.log(r as u16 + c as u16 * SECOND, at, w);
            }
        } else {
            match a & 0x1F {
                i @ (8 | 9) => self.vpc.priority[i as usize - 8] = v,
                i @ 10..=13 => {
                    let w = &mut self.vpc.windows[i as usize / 2 - 5];
                    *w = if i & 1 == 0 { *w & 0x300 | v as u16 } else { *w & 0xFF | (v as u16 & 3) << 8 };
                }
                14 => self.vpc.st_second = v & 1 != 0,
                _ => return,
            }
            self.log(PRIORITY + (a as u16 & 0x1F) - 8, 0, v as u16);
        }
        self.look_ahead();
    }
    /// Where ST0 to ST2 go.
    pub fn st(&self, register: u8) -> u32 {
        register as u32 | if self.sgx && self.vpc.st_second { 0x10 } else { 0 }
    }

    pub fn read_colour(&mut self, a: u32) -> u8 {
        let v = self.peek_colour(a);
        if a & 7 == 5 {
            self.vce.address = (self.vce.address + 1) & 0x1FF;
        }
        v
    }
    pub fn peek_colour(&self, a: u32) -> u8 {
        let c = self.vce.colours[self.vce.address as usize];
        match a & 7 {
            4 => c as u8,
            5 => 0xFE | (c >> 8) as u8,
            _ => 0xFF,
        }
    }
    pub fn write_colour(&mut self, a: u32, v: u8) {
        self.draw();
        let i = self.vce.address;
        match a & 7 {
            0 => {
                self.vce.control = v;
                self.log(CONTROL, 0, v as u16);
                self.look_ahead();
            }
            2 => self.vce.address = i & 0x100 | v as u16,
            3 => self.vce.address = i & 0xFF | (v as u16 & 1) << 8,
            4 => {
                self.set_colour(i as usize, self.vce.colours[i as usize] & 0x100 | v as u16);
                self.log(COLOUR, i, self.vce.colours[i as usize]);
            }
            5 => {
                self.set_colour(i as usize, self.vce.colours[i as usize] & 0xFF | (v as u16 & 1) << 8);
                self.log(COLOUR, i, self.vce.colours[i as usize]);
                self.vce.address = (i + 1) & 0x1FF;
            }
            _ => {}
        }
    }
    pub fn set_colour(&mut self, i: usize, c: u16) {
        self.vce.colours[i & 511] = c & 0x1FF;
    }
}

impl Sync for Video {
    fn sync(&mut self, s: &mut State) {
        self.chips[0].sync(s);
        if self.sgx {
            self.chips[1].sync(s);
            words(s, &mut self.mixing[..]);
        }
        self.vce.sync(s);
        self.vpc.sync(s);
        self.line.sync(s);
        self.line_start.sync(s);
        self.now.sync(s);
        self.event.sync(s);
        self.irq.sync(s);
        self.frame_number.sync(s);
        self.frame_ready.sync(s);
        self.mixed.sync(s);
        if s.loading() && (self.line >= 263 || self.vce.address > 511 || self.vce.colours.iter().any(|c| *c > 511)) {
            s.fail();
            self.line = 0;
            self.vce.address = 0;
        }
    }
}
