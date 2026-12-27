//! The HuC6270: 64K of its own memory, one background of characters, 64
//! sprites, and a programmable idea of where on the screen it all goes.
//!
//! It keeps time in master clocks along the line the HuC6260 says it's on.
//! Pictures are only drawn when something's about to change what's in them.

use crate::state::{State, Sync};
use crate::sync_fields;

/// Master clocks in a line: always the same, however wide the picture is.
pub const LINE: u32 = 1365;
/// The first line there's any picture on, and the one after the last.
pub const TOP: u16 = 14;
pub const BOTTOM: u16 = 256;
/// The most dots there can be on a line, and a few more.
pub const DOTS: usize = 684;

// What's in a line's dots, besides the nine bits of colour.
pub const GREY: u16 = 0x200;
pub const SPRITE: u16 = 0x4000;
pub const CLEAR: u16 = 0x8000;

// The status register
pub const COLLISION: u8 = 1;
pub const OVERFLOW: u8 = 2;
pub const RASTER: u8 = 4;
pub const SPRITES_DONE: u8 = 8;
pub const COPY_DONE: u8 = 0x10;
pub const VBLANK: u8 = 0x20;
pub const BUSY: u8 = 0x40;

// Registers
pub const MAWR: usize = 0;
pub const MARR: usize = 1;
pub const VWR: usize = 2;
pub const CR: usize = 5;
pub const RCR: usize = 6;
pub const BXR: usize = 7;
pub const BYR: usize = 8;
pub const MWR: usize = 9;
pub const HSR: usize = 10;
pub const HDR: usize = 11;
pub const VPR: usize = 12;
pub const VDW: usize = 13;
pub const VCR: usize = 14;
pub const DCR: usize = 15;
pub const SOUR: usize = 16;
pub const DESR: usize = 17;
pub const LENR: usize = 18;
pub const DVSSR: usize = 19;

/// Which bits of each register there are.
const MASKS: [u16; 20] = [0xFFFF, 0xFFFF, 0xFFFF, 0, 0, 0x1FFF, 0x3FF, 0x3FF, 0x1FF, 0xFF, 0x7F1F, 0x7F7F, 0xFF1F, 0x1FF, 0xFF, 0x1F, 0xFFFF, 0xFFFF, 0xFFFF, 0xFFFF];

/// The parts of a line and of a frame, which go round in the same order.
#[derive(Clone, Copy, PartialEq, Debug)]
#[repr(u8)]
pub enum Part {
    Start,
    Display,
    End,
    Sync,
}
const PARTS: [Part; 4] = [Part::Start, Part::Display, Part::End, Part::Sync];

/// Things that happen partway along a line.
#[derive(Clone, Copy, PartialEq, Debug)]
#[repr(u8)]
enum Event {
    None,
    LatchY,
    LatchX,
    Interrupts,
    Raster,
}
const EVENTS: [Event; 5] = [Event::None, Event::LatchY, Event::LatchX, Event::Interrupts, Event::Raster];

macro_rules! sync_enum {
    ($t:ty, $all:expr) => {
        impl Sync for $t {
            fn sync(&mut self, s: &mut State) {
                let mut v = *self as u8;
                v.sync(s);
                match $all.get(v as usize) {
                    Some(x) => *self = *x,
                    None => s.fail(),
                }
            }
        }
    };
}
sync_enum!(Part, PARTS);
sync_enum!(Event, EVENTS);

const NEVER: u32 = 0xFFFF;

/// Sixteen dots across of a sprite, on the line it's for.
#[derive(Clone, Copy, Default)]
struct Piece {
    index: u8,
    x: i16,
    address: u16,
    flip: bool,
    front: bool,
    high: bool,
    palette: u8,
}
sync_fields!(Piece { index, x, address, flip, front, high, palette });

/// What the VDC needs to know about the chip that's telling it the time.
pub struct Beam<'a> {
    /// Master clocks in a dot.
    pub dot: u32,
    pub lines: u16,
    pub line: u16,
    /// When this line began.
    pub base: u64,
    pub colours: &'a [u16; 512],
    pub grey: u16,
}

#[derive(Clone)]
pub struct Vdc {
    pub vram: Box<[u16; 0x8000]>,
    /// The sprites, as they were last copied from video memory.
    pub sprites: [u16; 256],
    /// The registers as they were last written.
    pub regs: [u16; 20],
    pub select: u8,
    pub status: u8,
    pub irq: bool,

    // The memory port
    read_buffer: u16,
    last_word: u16,
    /// 1 to read or 2 to write, as soon as there's a gap.
    pending: u8,
    delay: i32,
    y_written: bool,

    // Where it's got to
    pub h: u32,
    pub across: Part,
    across_left: u32,
    event: Event,
    event_left: u32,
    pub down: Part,
    down_left: u32,
    /// Lines since the top of the display: what the raster compare register's compared with.
    pub raster: u16,
    sync_at: u64,
    // The timing registers, as they were when they were last looked at.
    hsw: u8,
    hds: u8,
    hdw: u8,
    hde: u8,
    vsw: u8,
    vds: u8,
    vdw: u16,
    vcr: u8,
    mwr: u8,
    pub scroll_x: u16,
    pub scroll_y: u16,
    pub background: bool,
    pub sprites_on: bool,
    /// Neither was on as the frame began: so the memory's free all through it.
    pub burst: bool,
    latched_x: u32,
    latched_y: u32,
    count_down: bool,
    count_raster: bool,
    vblank_due: bool,
    vblank_done: bool,
    overflowed: bool,

    // Fetching and drawing
    sprites_from: u32,
    background_from: u32,
    background_to: u32,
    fetched: u32,
    look_from: u32,
    look_to: u32,
    looked: u32,
    look_row: u16,
    found: Vec<Piece>,
    /// This line's sprites: a palette and colour, and flags, for each dot.
    line_sprites: Box<[u16; 1024]>,
    line_has: bool,
    /// The dot where sprite 0 is first over another.
    hit: u32,
    tiles: Vec<(u8, u16, u16, u16)>,
    offset: u32,
    dot: usize,
    drawn: u32,
    pub pixels: Box<[u16; DOTS]>,

    // Moving memory
    dma_ok: bool,
    pub satb_due: bool,
    satb_left: u16,
    satb_clock: u32,
    copying: bool,
    copy_read: bool,
    copy_clock: u32,
    copy_word: u16,
    copy_wait: u32,

    // Not the machine's: layers not to draw. 1 is the background, 2 the sprites.
    pub hidden: u8,
}

fn boxed<const N: usize>() -> Box<[u16; N]> {
    vec![0u16; N].into_boxed_slice().try_into().unwrap()
}

impl Default for Vdc {
    fn default() -> Vdc {
        let mut regs = [0; 20];
        (regs[HDR], regs[VDW]) = (0x1F, 239);
        Vdc {
            vram: boxed(), sprites: [0; 256], regs, select: 0, status: 0, irq: false, read_buffer: 0, last_word: 0, pending: 0, delay: 0, y_written: false,
            h: 0, across: Part::Sync, across_left: 96, event: Event::None, event_left: NEVER, down: Part::Sync, down_left: 1, raster: 0, sync_at: 0,
            hsw: 0, hds: 0, hdw: 0x1F, hde: 0, vsw: 0, vds: 0, vdw: 239, vcr: 0, mwr: 0, scroll_x: 0, scroll_y: 0, background: false, sprites_on: false, burst: true, latched_x: NEVER, latched_y: NEVER,
            count_down: false, count_raster: false, vblank_due: false, vblank_done: false, overflowed: false, sprites_from: 0, background_from: NEVER, background_to: 0, fetched: 0, look_from: NEVER, look_to: 0, looked: 0, look_row: 0,
            found: Vec::with_capacity(16), line_sprites: boxed(), line_has: false, hit: NEVER, tiles: Vec::with_capacity(130), offset: 0, dot: 0, drawn: 0, pixels: boxed(),
            dma_ok: false, satb_due: false, satb_left: 0, satb_clock: 0, copying: false, copy_read: false, copy_clock: 0, copy_word: 0, copy_wait: 0, hidden: 0,
        }
    }
}

/// How many characters across and down the background's map is.
pub fn map_size(mwr: u16) -> (u16, u16) {
    ([32, 64, 128, 128][(mwr >> 4 & 3) as usize], if mwr & 0x40 != 0 { 64 } else { 32 })
}

/// A sprite, as its four words describe it.
pub struct Sprite {
    pub x: i16,
    pub y: i16,
    pub width: u16,
    pub height: u16,
    /// The first of its patterns, each 64 words.
    pub pattern: u16,
    pub palette: u8,
    pub front: bool,
    pub flip_x: bool,
    pub flip_y: bool,
    pub high: bool,
}
impl Sprite {
    #[inline(always)]
    pub fn of(w: &[u16]) -> Sprite {
        let f = w[3];
        let (width, height) = (if f & 0x100 != 0 { 32 } else { 16 }, [16, 32, 64, 64][(f >> 12 & 3) as usize]);
        let mut pattern = w[2] >> 1 & 0x3FF;
        pattern &= !(width as u16 / 32) & !(height as u16 / 16 - 1 << 1);
        Sprite { x: (w[1] & 0x3FF) as i16 - 32, y: (w[0] & 0x3FF) as i16 - 64, width, height, pattern, palette: f as u8 & 15, front: f & 0x80 != 0, flip_x: f & 0x800 != 0, flip_y: f & 0x8000 != 0, high: w[2] & 1 != 0 }
    }
}

impl Vdc {
    #[inline(always)]
    fn word(&mut self, a: u16) -> u16 {
        // (There's only half as much as there could be. What's read from the rest is whatever was read last.)
        if a < 0x8000 {
            self.last_word = self.vram[a as usize];
        }
        self.last_word
    }
    fn raise(&mut self, flag: u8) {
        self.status |= flag;
        self.irq = true;
    }

    // MARK: Time

    /// Goes on to a point along the line.
    pub fn advance(&mut self, to: u32, b: &Beam) {
        while self.h < to {
            let mut n = to - self.h;
            let busy = self.satb_left > 0 || self.copying;
            if busy || self.pending != 0 {
                n = n.min(3 - self.h % 3);
                if busy {
                    self.transfer(n, b);
                }
                if self.pending != 0 {
                    self.access(n as i32, b);
                }
            }
            n = n.min(self.across_left);
            if self.event != Event::None {
                n = n.min(self.event_left);
            }
            if self.hit != NEVER && self.across == Part::Display && self.sprites_on {
                self.collide(b);
                n = n.min(b.dot * 4);
            }
            self.h += n;
            self.across_left -= n;
            self.event_left = self.event_left.saturating_sub(n);
            if self.across_left == 0 {
                self.draw(b);
                self.enter(PARTS[(self.across as usize + 1) & 3], b);
            }
            if self.event != Event::None && self.event_left == 0 {
                self.happen(b);
            }
        }
    }

    /// The soonest that it could ask for an interrupt, in clocks from here.
    pub fn wake(&self, b: &Beam) -> u32 {
        let mut n = (LINE - self.h).min(self.across_left);
        if self.event != Event::None {
            n = n.min(self.event_left);
        }
        if self.satb_left > 0 {
            n = n.min((self.satb_left as u32 * 4 * b.dot).saturating_sub(self.satb_clock));
        } else if self.copying {
            n = n.min((self.regs[LENR] as u32 + 1).saturating_mul(4 * b.dot).saturating_sub(self.copy_clock + 2 * b.dot));
        }
        if self.hit != NEVER && self.across == Part::Display && self.sprites_on && self.regs[CR] & 1 != 0 {
            n = n.min(b.dot * 4);
        }
        n.max(3)
    }

    fn collide(&mut self, b: &Beam) {
        if self.offset + (self.h.saturating_sub(self.drawn)) / b.dot > self.hit {
            self.hit = NEVER;
            if self.regs[CR] & 1 != 0 {
                self.raise(COLLISION);
            }
        }
    }

    fn enter(&mut self, part: Part, b: &Beam) {
        self.across = part;
        let chars = |n: u8| (n as u32 + 1) * 8 * b.dot;
        match part {
            Part::Start => self.across_left = chars(self.hds),
            Part::Display => {
                (self.count_down, self.count_raster) = (true, true);
                self.event = Event::Raster;
                self.event_left = ((self.hdw as u32).saturating_sub(1) * 8 + 2) * b.dot;
                self.across_left = chars(self.hdw);
            }
            Part::End => {
                (self.background_from, self.look_from) = (NEVER, NEVER);
                self.sprites_from = self.h;
                self.across_left = chars(self.hde);
            }
            Part::Sync => {
                (self.background_from, self.look_from) = (NEVER, NEVER);
                self.across_left = chars(self.hsw);
                self.sync_at = b.base + self.h as u64;
                self.line_sync(b);
            }
        }
    }

    /// Works out when everything on the next line is to happen.
    fn line_sync(&mut self, b: &Beam) {
        let [low, high] = self.regs[HSR].to_le_bytes();
        (self.hsw, self.hds) = (low, high);
        let [low, high] = self.regs[HDR].to_le_bytes();
        (self.hdw, self.hde) = (low, high);
        (self.event, self.event_left) = (Event::None, NEVER);
        self.tiles.clear();
        self.offset = 0;
        let start = (self.h + self.across_left + (self.hds as u32 + 1) * 8 * b.dot) as i32;
        let dots = |n: i32| n * b.dot as i32;
        if start - dots(24) >= LINE as i32 {
            return;
        }
        let shown = self.down == Part::Display;
        if shown || self.raster == b.lines - 1 {
            let wide = dots((self.hdw as i32 + 1) * 8);
            let from = (start - dots(16)).max(0);
            self.look_from = from as u32;
            self.looked = 0;
            // (Consoles get through one every four dots: and one more if the memory's quick.)
            self.look_to = (from + wide + if self.mwr & 12 < 8 { dots(4) } else { 0 }).min(LINE as i32) as u32;
            if shown {
                self.background_from = from as u32;
                self.fetched = 0;
                self.background_to = (from + wide + dots(16)).min(LINE as i32) as u32;
            }
        }
        // (Any later, and some games' splits are a line out.)
        let (event, before) = if shown { (Event::LatchY, 34) } else { (Event::Interrupts, 25) };
        self.event = event;
        let wait = start - dots(before) - self.h as i32;
        if wait <= 0 {
            self.happen(b);
        } else {
            self.event_left = wait as u32;
        }
    }

    fn happen(&mut self, b: &Beam) {
        self.draw(b);
        match self.event {
            Event::None => {}
            Event::LatchY => {
                self.count_down = true;
                self.latched_y = self.h;
                self.latch_y();
                if !self.burst {
                    self.latch_control();
                }
                (self.event, self.event_left) = (Event::LatchX, 2 * b.dot);
            }
            Event::LatchX => {
                self.scroll_x = self.regs[BXR];
                self.latched_x = self.h;
                (self.event, self.event_left) = (Event::Interrupts, 6 * b.dot);
            }
            Event::Interrupts => {
                self.event = Event::None;
                if self.look_from >= LINE {
                    // (There wasn't time to look for any.)
                    self.found.clear();
                }
                if self.vblank_due {
                    self.vblank_due = false;
                    if self.regs[CR] & 8 != 0 {
                        self.raise(VBLANK);
                    }
                    // Whatever's to be copied begins now, while there's no picture.
                    self.dma_ok = true;
                    if self.satb_due || self.regs[DCR] & 0x10 != 0 {
                        self.satb_due = false;
                        (self.satb_left, self.satb_clock) = (256, 0);
                    }
                }
                if std::mem::take(&mut self.overflowed) && self.regs[CR] & 2 != 0 {
                    self.raise(OVERFLOW);
                }
            }
            Event::Raster => {
                self.event = Event::None;
                self.next_raster();
            }
        }
    }
    fn latch_control(&mut self) {
        (self.sprites_on, self.background) = (self.regs[CR] & 0x40 != 0, self.regs[CR] & 0x80 != 0);
    }
    fn latch_y(&mut self) {
        if self.raster == 0 {
            self.scroll_y = self.regs[BYR];
        } else {
            if std::mem::take(&mut self.y_written) {
                self.scroll_y = self.regs[BYR];
            }
            self.scroll_y = self.scroll_y.wrapping_add(1);
        }
    }

    fn next_raster(&mut self) {
        self.raster += 1;
        self.count_raster = false;
        self.next_down();
        if self.down == Part::End && self.raster == self.vdw + 1 {
            (self.vblank_due, self.vblank_done) = (true, true);
        }
        if self.regs[CR] & 4 != 0 && self.raster as i32 == self.regs[RCR] as i32 - 0x40 {
            self.raise(RASTER);
        }
    }
    fn next_down(&mut self) {
        self.count_down = false;
        self.down_left = self.down_left.saturating_sub(1);
        if self.down_left == 0 {
            self.enter_down(PARTS[(self.down as usize + 1) & 3]);
        }
    }
    fn enter_down(&mut self, part: Part) {
        self.down = part;
        self.down_left = match part {
            Part::Start => self.vds as u32 + 2,
            Part::Display => {
                self.dma_ok = false;
                self.raster = 0;
                self.vdw as u32 + 1
            }
            Part::End => self.vcr as u32,
            Part::Sync => {
                let [low, high] = self.regs[VPR].to_le_bytes();
                (self.vsw, self.vds) = (low, high);
                (self.vdw, self.vcr, self.mwr) = (self.regs[VDW], self.regs[VCR] as u8, self.regs[MWR] as u8);
                self.vsw as u32 + 1
            }
        };
        // (Nothing's no lines at all.)
        if self.down_left == 0 {
            self.down_left = 0x1_0000;
        }
    }

    /// The line's over: `b` is still the one that was. The other chip starts the next, wherever this one had got to.
    pub fn end_line(&mut self, b: &Beam) {
        self.draw(b);
        self.h = 0;
        (self.latched_x, self.latched_y) = (NEVER, NEVER);
    }
    /// And `b` is the one that's beginning.
    pub fn begin_line(&mut self, b: &Beam) {
        if b.line == 0 {
            self.vblank_done = false;
            self.burst = self.regs[CR] & 0xC0 == 0;
            self.latch_control();
        }
        if self.count_raster {
            self.next_raster();
        } else if self.count_down {
            self.next_down();
        }
        if self.across == Part::Display {
            self.sprites_from = 36 * b.dot;
        }
        if self.across != Part::Sync {
            self.across = Part::Sync;
            self.sync_at = b.base;
        }
        (self.background_from, self.look_from) = (NEVER, NEVER);
        self.across_left = b.dot * if b.dot == 3 { 32 } else { 24 };
        (self.dot, self.drawn) = (0, 0);
        self.line_sync(b);
        // The last three lines are the other chip's idea of when the frame ends.
        if b.line == b.lines - 3 {
            self.enter_down(Part::Sync);
        } else if b.line == b.lines - 2 && !self.vblank_done {
            self.vblank_due = true;
        }
    }

    // MARK: Moving memory

    fn transfer(&mut self, clocks: u32, b: &Beam) {
        // (Something takes a little of each line for itself. How much is as measured.)
        let blocked = self.across == Part::Sync && (b.base + self.h as u64).saturating_sub(self.sync_at) < [6, 20, 24][b.dot as usize - 2];
        if !self.dma_ok && !self.burst || blocked {
            return;
        }
        if self.satb_left > 0 {
            self.satb_clock += clocks;
            if self.satb_clock >= 4 * b.dot {
                self.satb_clock -= 4 * b.dot;
                let i = 256 - self.satb_left;
                self.sprites[i as usize] = self.word(self.regs[DVSSR].wrapping_add(i));
                self.satb_left -= 1;
                self.copy_wait = 5 * b.dot;
                if self.satb_left == 0 && self.regs[DCR] & 1 != 0 {
                    self.raise(SPRITES_DONE);
                }
            }
            return;
        }
        // (It doesn't go straight on from one to the other.)
        if self.copy_wait > 0 {
            self.copy_wait = self.copy_wait.saturating_sub(clocks);
            return;
        }
        self.copy_clock += clocks;
        while self.copy_clock >= 2 * b.dot {
            self.copy_clock -= 2 * b.dot;
            if std::mem::replace(&mut self.copy_read, false) {
                self.copy_word = self.word(self.regs[SOUR]);
                continue;
            }
            self.copy_read = true;
            if let Some(w) = self.vram.get_mut(self.regs[DESR] as usize) {
                *w = self.copy_word;
            }
            let by = |down: u16| if self.regs[DCR] & down != 0 { u16::MAX } else { 1 };
            let (from, to) = (by(4), by(8));
            self.regs[SOUR] = self.regs[SOUR].wrapping_add(from);
            self.regs[DESR] = self.regs[DESR].wrapping_add(to);
            self.regs[LENR] = self.regs[LENR].wrapping_sub(1);
            if self.regs[LENR] == 0xFFFF {
                (self.copying, self.copy_clock) = (false, 0);
                if self.regs[DCR] & 2 != 0 {
                    self.raise(COPY_DONE);
                }
                return;
            }
        }
    }
    pub fn copying(&self) -> bool {
        self.copying
    }

    /// Does what the processor asked, if this is a moment the memory isn't wanted for the picture.
    fn access(&mut self, clocks: i32, b: &Beam) {
        self.delay -= clocks;
        if self.delay > 0 {
            return;
        }
        let odd = self.h / b.dot & 1 != 0;
        let fetching = !self.burst && self.h >= self.background_from && self.h < self.background_to && (TOP..BOTTOM).contains(&b.line);
        let blocked = if self.down != Part::Display || self.burst || !fetching && (!self.sprites_on || self.found.is_empty()) {
            self.satb_left > 0 || self.copying || odd
        } else if fetching {
            let i = (self.h - self.background_from) / b.dot;
            match self.mwr & 3 {
                0 => i > 0 && (i - 1) & 1 != 0,
                3 => true,
                _ => i == 0 || !matches!((i - 1) & 7, 2 | 3),
            }
        } else if self.sprites_on {
            let gone = if self.h > self.background_to { self.h - self.background_to } else { LINE.saturating_sub(self.background_to) + self.h };
            let each = match self.mwr >> 2 & 3 { 2 => 8, 3 => 16, _ => 4 };
            gone / b.dot < self.found.len() as u32 * each || odd
        } else {
            false
        };
        if blocked || self.across == Part::Sync && b.base + (self.h as u64) - self.sync_at < 8 * b.dot as u64 {
            return;
        }
        let step = [1, 32, 64, 128][(self.regs[CR] >> 11 & 3) as usize];
        if self.pending == 1 {
            self.read_buffer = self.word(self.regs[MARR]);
            self.regs[MARR] = self.regs[MARR].wrapping_add(step);
        } else {
            self.draw(b);
            if let Some(w) = self.vram.get_mut(self.regs[MAWR] as usize) {
                *w = self.regs[VWR];
            }
            self.regs[MAWR] = self.regs[MAWR].wrapping_add(step);
        }
        self.pending = 0;
    }
    /// Something the processor asked for still hasn't been done.
    pub fn pending(&self) -> bool {
        self.pending != 0
    }
    /// Whether the processor has to wait before it can use a register.
    pub fn must_wait(&self, a: u32, write: bool) -> bool {
        if write { self.pending != 0 && a & 2 != 0 && self.select <= 2 } else { self.pending == 1 && a & 2 != 0 }
    }

    // MARK: The processor's side

    pub fn read(&mut self, a: u32, b: &Beam) -> u8 {
        match a & 3 {
            0 => {
                self.irq = false;
                let v = self.peek_status();
                self.status = 0;
                v
            }
            1 => 0,
            2 => self.read_buffer as u8,
            _ => {
                let v = (self.read_buffer >> 8) as u8;
                if self.select == 2 {
                    self.ask_read(b);
                }
                v
            }
        }
    }
    pub fn peek_status(&self) -> u8 {
        self.status | if self.pending != 0 { BUSY } else { 0 }
    }
    pub fn peek(&self, a: u32) -> u8 {
        match a & 3 {
            0 => self.peek_status(),
            1 => 0,
            a => self.read_buffer.to_le_bytes()[a as usize - 2],
        }
    }
    fn ask_read(&mut self, b: &Beam) {
        self.pending = 1;
        self.delay = if b.dot == 2 { 15 } else { 24 };
    }

    /// Whether something written now is just in time to count as having been there.
    fn just_in_time(&self, latched: u32, b: &Beam) -> bool {
        let start = latched / b.dot * b.dot;
        latched != NEVER && self.h > start && self.h < start + b.dot.div_ceil(2)
    }

    /// Writes a register. Gives what the whole of one holds after, for the log.
    pub fn write(&mut self, a: u32, v: u8, b: &Beam) -> Option<(u8, u16)> {
        let high = match a & 3 {
            0 => {
                self.select = v & 0x1F;
                return None;
            }
            1 => return None,
            a => a == 3,
        };
        let r = self.select as usize;
        let mask = *MASKS.get(r)?;
        if mask == 0 {
            return None;
        }
        let old = self.regs[r];
        self.regs[r] = if high { old & 0xFF | (v as u16) << 8 } else { old & 0xFF00 | v as u16 } & mask;
        match r {
            MARR if high => self.ask_read(b),
            VWR if high => {
                self.pending = 2;
                self.delay = [12, 18, 21][b.dot as usize - 2];
            }
            CR if !high && !self.burst && self.just_in_time(self.latched_y, b) => self.latch_control(),
            BXR if self.just_in_time(self.latched_x, b) => self.scroll_x = self.regs[BXR],
            BYR => {
                self.y_written = true;
                if self.just_in_time(self.latched_y, b) {
                    self.latch_y();
                }
            }
            LENR if high => (self.copying, self.copy_read, self.copy_clock, self.copy_wait) = (true, true, 0, 0),
            DVSSR if high => self.satb_due = true,
            _ => {}
        }
        Some((r as u8, self.regs[r]))
    }

    // MARK: The picture

    /// Finds the next line's sprites, as far as there's been time to.
    fn look(&mut self, b: &Beam) {
        if self.h < self.look_from || self.looked >= 64 || self.burst {
            return;
        }
        let end = ((self.look_to.min(self.h) - self.look_from.min(self.look_to)) / b.dot / 4).min(64);
        if self.looked >= end {
            return;
        }
        if self.looked == 0 {
            self.load_sprites(b);
            self.found.clear();
            self.look_row = (self.raster + 1) % b.lines;
        }
        let row = self.look_row as i16;
        for i in self.looked as usize..end as usize {
            let w = &self.sprites[i * 4..i * 4 + 4];
            let y = (w[0] & 0x3FF) as i16 - 64;
            if row < y || row >= y + 64 {
                continue;
            }
            let s = Sprite::of(w);
            if row >= y + s.height as i16 {
                continue;
            }
            let mut down = (row - y) as u16;
            if s.flip_y {
                down = s.height - 1 - down;
            }
            for part in 0..s.width / 16 {
                if self.found.len() >= 16 {
                    self.overflowed = true;
                    break;
                }
                let column = if s.flip_x { s.width / 16 - 1 - part } else { part };
                let pattern = s.pattern | (down >> 4) << 1 | column;
                self.found.push(Piece { index: i as u8, x: s.x + part as i16 * 16, address: pattern * 64 + (down & 15), flip: s.flip_x, front: s.front, high: s.high, palette: s.palette });
            }
        }
        self.looked = end;
    }

    /// Fetches the sprites found on the line before, as many as there was time for.
    fn load_sprites(&mut self, b: &Beam) {
        self.hit = NEVER;
        if std::mem::take(&mut self.line_has) {
            self.line_sprites.fill(0);
        }
        if self.found.is_empty() || self.burst || self.sprites_from >= self.background_from && self.sprites_from < self.background_to {
            return;
        }
        let clocks = if self.sprites_from > self.background_from { LINE - self.sprites_from + self.background_from } else { self.background_from.min(LINE) - self.sprites_from };
        let mode = self.mwr >> 2 & 3;
        let each = match mode { 2 => 8, 3 => 16, _ => 4 };
        // (When it's quick it's two at a time, or neither.)
        let time = clocks / b.dot / each;
        let n = self.found.len().min(if each == 4 { time & !1 } else { time } as usize);
        self.line_has = n > 0;
        let zero = n > 1 && self.found[..n].iter().any(|p| p.index == 0);
        for i in 0..n {
            let p = self.found[i];
            let a = p.address;
            let w = if mode == 1 {
                let a = a + if p.high { 32 } else { 0 };
                [self.word(a), self.word(a + 16), 0, 0]
            } else {
                [self.word(a), self.word(a + 16), self.word(a + 32), self.word(a + 48)]
            };
            let flags = 0x100 | (p.palette as u16) << 4 | if p.front { 0x200 } else { 0 } | if p.index == 0 { 0x400 } else { 0 };
            for x in 0..16 {
                let bit = if p.flip { x } else { 15 - x };
                let c = w[0] >> bit & 1 | (w[1] >> bit & 1) << 1 | (w[2] >> bit & 1) << 2 | (w[3] >> bit & 1) << 3;
                let at = p.x + x;
                if c == 0 || !(0..1024).contains(&at) {
                    continue;
                }
                let d = &mut self.line_sprites[at as usize];
                if *d == 0 {
                    *d = flags | c;
                } else if zero && p.index != 0 && *d & 0x400 != 0 {
                    self.hit = self.hit.min(at as u32);
                }
            }
        }
    }

    /// Fetches the background, as far as there's been time to.
    fn fetch(&mut self, b: &Beam) {
        if self.h < self.background_from || self.burst {
            return;
        }
        let end = (self.background_to.min(self.h) - self.background_from.min(self.background_to)) / b.dot;
        if self.fetched >= end {
            return;
        }
        let (wide, tall) = map_size(self.mwr as u16);
        let row = self.scroll_y & (tall * 8 - 1);
        let slow = self.mwr & 3 == 3;
        for i in self.fetched..end {
            match i & 7 {
                1 if !slow => self.entry(row, wide),
                3 if slow => self.entry(row, wide),
                5 if !slow => {
                    if let Some(a) = self.tiles.last().map(|t| t.1) {
                        let w = self.word(a + (row & 7));
                        self.tiles.last_mut().unwrap().2 = w;
                    }
                }
                7 => {
                    if let Some(a) = self.tiles.last().map(|t| t.1) {
                        if slow {
                            let w = self.word(a + (row & 7) + if self.mwr & 0x80 != 0 { 8 } else { 0 });
                            self.tiles.last_mut().unwrap().2 = w;
                        } else {
                            let w = self.word(a + (row & 7) + 8);
                            self.tiles.last_mut().unwrap().3 = w;
                        }
                    }
                }
                _ => {}
            }
        }
        self.fetched = end;
    }
    #[inline(always)]
    fn entry(&mut self, row: u16, wide: u16) {
        let column = (self.scroll_x >> 3).wrapping_add(self.tiles.len() as u16) & (wide - 1);
        let e = self.word((row >> 3) * wide + column);
        self.tiles.push(((e >> 12) as u8, (e & 0xFFF) << 4, 0, 0));
    }

    /// How many dots of the line have been drawn.
    pub fn dot_now(&self) -> usize {
        self.dot
    }

    /// Draws as far as the line's got to.
    pub fn draw(&mut self, b: &Beam) {
        if b.line < TOP || b.line >= BOTTOM {
            return;
        }
        self.look(b);
        self.fetch(b);
        let n = ((self.h - self.drawn) / b.dot) as usize;
        self.drawn = self.h / b.dot * b.dot;
        let from = self.dot;
        self.dot = (from + n).min(DOTS);
        let out = &mut self.pixels[from..self.dot];
        if self.across != Part::Display || self.tiles.is_empty() || !self.background && !self.sprites_on {
            // Round the outside it's the first of the sprites' colours; and if there's nothing on, the background's.
            let inside = self.across == Part::Display && !self.tiles.is_empty();
            out.fill(b.colours[if inside { 0 } else { 256 }] | b.grey | CLEAR);
            return;
        }
        let (background, sprites) = (self.background && self.hidden & 1 == 0, self.sprites_on && self.hidden & 2 == 0 && self.line_has);
        let blank = b.colours[0] | b.grey | CLEAR;
        let fine = (self.scroll_x & 7) as u32;
        for (i, o) in out.iter_mut().enumerate() {
            let x = self.offset + i as u32;
            let mut c = 0;
            if background {
                let at = x + fine;
                if let Some(t) = self.tiles.get((at >> 3) as usize) {
                    let bit = 7 - (at & 7);
                    let (l, h) = (t.2 >> bit, t.3 >> bit);
                    let v = l & 1 | l >> 7 & 2 | (h & 1) << 2 | h >> 5 & 8;
                    if v != 0 {
                        c = (t.0 as u16) << 4 | v;
                    }
                }
            }
            *o = if c != 0 { b.colours[c as usize] | b.grey } else { blank };
            if sprites {
                let s = self.line_sprites[x as usize & 1023];
                if s != 0 && (c == 0 || s & 0x200 != 0) {
                    *o = b.colours[(s & 0x1FF) as usize] | b.grey | SPRITE;
                }
            }
        }
        self.offset += n as u32;
    }
}

impl Sync for Vdc {
    fn sync(&mut self, s: &mut State) {
        macro_rules! all { ($($f:ident),* $(,)?) => { $( self.$f.sync(s); )* } }
        // (All of its memory at once: it's a lot of small pieces otherwise.)
        words(s, &mut self.vram[..]);
        all!(
            sprites, regs, select, status, irq, read_buffer, last_word, pending, delay, y_written, h, across, across_left, event, event_left, down, down_left, raster, sync_at, hsw, hds, hdw, hde, vsw, vds, vdw, vcr, mwr,
            scroll_x, scroll_y, background, sprites_on, burst, latched_x, latched_y, count_down, count_raster, vblank_due, vblank_done, overflowed, sprites_from, background_from, background_to, fetched, look_from, look_to, looked, look_row,
            line_has, hit, offset, dot, drawn, dma_ok, satb_due, satb_left, satb_clock, copying, copy_read, copy_clock, copy_word, copy_wait,
        );
        s.list(&mut self.found, 16);
        s.list(&mut self.tiles, 256);
        words(s, &mut self.line_sprites[..]);
        words(s, &mut self.pixels[..]);
        if s.loading() && (self.dot > DOTS || self.h > LINE || self.drawn > self.h || self.satb_left > 256) {
            s.fail();
            (self.dot, self.h, self.drawn, self.satb_left) = (0, 0, 0, 0);
        }
    }
}

/// Words, as bytes.
pub fn words(s: &mut State, w: &mut [u16]) {
    let mut b: Vec<u8> = if s.loading() { vec![0; w.len() * 2] } else { w.iter().flat_map(|w| w.to_le_bytes()).collect() };
    s.bytes(&mut b);
    if s.loading() {
        w.iter_mut().zip(b.chunks_exact(2)).for_each(|(w, b)| *w = u16::from_le_bytes([b[0], b[1]]));
    }
}
