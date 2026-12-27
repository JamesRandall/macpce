//! Everything the processor's plugged into: what's in each of the 256 banks
//! it can see, and how long it all takes. Time's counted in clocks of the
//! crystal everything's divided down from.

use crate::cart::{Board as Card, Cart};
use crate::cdrom::CdRom;
use crate::cpu::{self, IRQ1, IRQ2, TIMER};
use crate::pads::Pads;
use crate::sound::Sound;
use crate::state::{State, Sync};
use crate::video::Video;
use std::sync::Arc;

pub use crate::cdrom::HZ;
pub const LINE: u64 = crate::vdc::LINE as u64;
/// Master clocks in one of the processor's, fast and slow.
const FAST: u64 = 3;
const SLOW: u64 = 12;
/// And in one of the timer's.
const TICK: u64 = 3 * 1024;
const NEVER: u64 = u64::MAX;

/// Where things are, in the 21 bits that come out of the MMU.
pub const RAM: u32 = 0xF8 << 13;
pub const SAVE: u32 = 0xF7 << 13;
pub const PORTS: u32 = 0xFF << 13;
pub const TOP: u32 = 1 << 21;

/// A stretch of memory the debugger's interested in.
pub struct Watch {
    pub id: u32,
    pub from: u32,
    pub length: u32,
    pub read: bool,
    pub write: bool,
}
/// Something that touched it.
pub struct Seen {
    pub id: u32,
    pub address: u32,
    pub was: u8,
    pub value: u8,
    pub write: bool,
}

/// What a bank has in it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Bank {
    Nothing,
    /// Which 8K of the ROM.
    Rom(u16),
    Ram(u8),
    /// The CD-ROM² unit's memory; and the System Card's, or Populous's.
    Unit(u8),
    Card(u8),
    /// A way into the Arcade Card's.
    Arcade(u8),
    Save,
    Ports,
}

pub struct Board {
    pub cart: Arc<Cart>,
    pub ram: Vec<u8>,
    /// What games are saved in, in the CD-ROM² unit or a thing to go in its place.
    pub save: Vec<u8>,
    pub unit: Vec<u8>,
    pub card: Vec<u8>,
    pub banks: [Bank; 256],
    /// The first bank with the same in it as each.
    first: [u8; 256],
    /// Which part of a card with banks is there.
    pub high: u8,

    pub video: Video,
    pub sound: Sound,
    pub cd: CdRom,
    pub pads: Pads,

    pub now: u64,
    event: u64,
    speed: u64,
    /// What was last on the bus of the chip that has the ports.
    port: u8,

    // The interrupt controller and the timer
    pub disabled: u8,
    lines: u8,
    noticed: u8,
    timer_irq: bool,
    pub timer_on: bool,
    pub timer_reload: u8,
    pub timer_count: u8,
    tick: u64,
    pub overseas: bool,

    // Not the machine's.
    pub watches: Vec<Watch>,
    pub seen: Vec<Seen>,
}

/// As a program finds it the first time: there's nothing saved, but it's ready for something to be.
pub fn blank_save() -> Vec<u8> {
    let mut s = vec![0; 0x800];
    s[..8].copy_from_slice(b"HUBM\x00\x88\x10\x80");
    s
}

impl Board {
    pub fn new(cart: Arc<Cart>, overseas: bool, sgx: bool, arcade: bool) -> Board {
        let disc = cart.disc.is_some();
        let super_card = cart.system.as_ref().is_some_and(|s| s.super_card);
        let mut b = Board {
            ram: vec![0; if sgx { 0x8000 } else { 0x2000 }], save: blank_save(), unit: vec![0; if disc { 0x1_0000 } else { 0 }],
            card: vec![0; if super_card { 0x3_0000 } else if cart.board == Card::Memory { 0x8000 } else { 0 }], banks: [Bank::Nothing; 256], first: [0; 256], high: 0,
            video: Video::new(sgx), sound: Sound::new(HZ), cd: CdRom::new(cart.disc.clone(), super_card, arcade && disc && super_card), pads: Pads::default(),
            now: 0, event: 0, speed: SLOW, port: 0, disabled: 0, lines: 0, noticed: 0, timer_irq: false, timer_on: false, timer_reload: 0, timer_count: 0, tick: NEVER, overseas, watches: vec![], seen: vec![], cart,
        };
        b.map();
        b
    }

    /// Works out what's in every bank.
    fn map(&mut self) {
        let rom = self.cart.banks(self.high);
        let disc = self.cart.disc.is_some();
        for i in 0..256usize {
            self.banks[i] = match i {
                0x40..=0x43 if self.cd.arcade.is_some() => Bank::Arcade(i as u8 & 3),
                0x40..=0x5F if self.cart.board == Card::Memory => Bank::Card(i as u8 & 3),
                0x68..=0x7F if disc && !self.card.is_empty() => Bank::Card(i as u8 - 0x68),
                0..=0x7F => Bank::Rom(rom[i]),
                0x80..=0x87 if disc => Bank::Unit(i as u8 & 7),
                0xF7 => Bank::Save,
                0xF8..=0xFB => Bank::Ram(if self.video.sgx { i as u8 & 3 } else { 0 }),
                0xFF => Bank::Ports,
                _ => Bank::Nothing,
            };
        }
        for i in 0..256 {
            self.first[i] = if self.banks[i] == Bank::Nothing { i } else { self.banks.iter().position(|b| *b == self.banks[i]).unwrap() } as u8;
        }
    }

    pub fn refresh_rate(&self) -> f64 {
        HZ as f64 / LINE as f64 / self.video.vce.lines() as f64
    }

    // MARK: Time

    #[inline(always)]
    fn pass(&mut self, clocks: u64) {
        self.now += clocks;
        if self.now >= self.event {
            self.catch_up();
        }
        self.noticed = self.lines;
    }
    /// Something's due.
    fn catch_up(&mut self) {
        if self.now >= self.video.event {
            self.video.run(self.now);
        }
        while self.now >= self.tick {
            self.tick += TICK;
            if self.timer_count == 0 {
                self.timer_count = self.timer_reload;
                self.timer_irq = true;
            } else {
                self.timer_count -= 1;
            }
        }
        if self.now >= self.cd.event {
            self.cd.run(self.now, &mut self.sound);
        }
        self.look();
    }
    /// Sees who's asking for an interrupt, and when something's next due.
    fn look(&mut self) {
        self.event = self.video.event.min(self.tick).min(self.cd.event);
        self.lines = (self.video.irq as u8 * IRQ1 | self.cd.irq() as u8 * IRQ2 | self.timer_irq as u8 * TIMER) & !self.disabled;
    }
    /// Everything that's asking, whether or not it's being listened to.
    pub fn asking(&self) -> u8 {
        self.video.irq as u8 * IRQ1 | self.cd.irq() as u8 * IRQ2 | self.timer_irq as u8 * TIMER
    }
    pub fn slow(&self) -> bool {
        self.speed == SLOW
    }
    /// Brings everything up to now.
    pub fn settle(&mut self) {
        self.video.run(self.now);
        self.cd.run(self.now, &mut self.sound);
        self.sound.run(self.now);
        self.look();
    }

    /// Waits for the video chip to be done with the last thing it was asked.
    #[inline(always)]
    fn wait_for_video(&mut self, a: u32, write: bool) {
        while self.video.must_wait(a, write) {
            self.now += FAST;
            self.video.run(self.now);
        }
    }

    // MARK: Memory

    #[inline(always)]
    fn load(&mut self, a: u32) -> u8 {
        let i = a as usize & 0x1FFF;
        match self.banks[(a >> 13) as usize & 255] {
            Bank::Rom(b) => self.cart.rom[(b as usize) << 13 | i],
            Bank::Ram(b) => self.ram[(b as usize) << 13 | i],
            Bank::Unit(b) => self.unit[(b as usize) << 13 | i],
            Bank::Card(b) => self.card[(b as usize) << 13 | i],
            Bank::Save => if i < 0x800 && !self.cd.locked { self.save[i] } else { 0xFF },
            Bank::Arcade(p) => self.cd.arcade_read(p as usize),
            Bank::Ports => self.read_port(a),
            Bank::Nothing => 0xFF,
        }
    }
    #[inline(always)]
    fn store(&mut self, a: u32, v: u8) {
        let i = a as usize & 0x1FFF;
        match self.banks[(a >> 13) as usize & 255] {
            Bank::Ram(b) => self.ram[(b as usize) << 13 | i] = v,
            Bank::Unit(b) => self.unit[(b as usize) << 13 | i] = v,
            Bank::Card(b) => self.card[(b as usize) << 13 | i] = v,
            Bank::Save => {
                if i < 0x800 && !self.cd.locked {
                    self.save[i] = v;
                }
            }
            Bank::Arcade(p) => self.cd.arcade_write(p as usize, v),
            Bank::Ports => self.write_port(a, v),
            Bank::Rom(_) => {
                if self.cart.board == Card::Banked && a >> 13 == 0 && i & 0x1FF0 == 0x1FF0 {
                    // (What's written doesn't matter: only where.)
                    self.high = i as u8 & 15;
                    self.map();
                }
            }
            Bank::Nothing => {}
        }
    }

    fn read_port(&mut self, a: u32) -> u8 {
        match a >> 10 & 7 {
            0 => {
                // (The video chips are slow enough that it always waits one for them.)
                self.pass_more();
                self.video.run(self.now);
                self.wait_for_video(a, false);
                let v = self.video.read(a);
                self.look();
                v
            }
            1 => {
                self.pass_more();
                self.video.run(self.now);
                self.video.read_colour(a)
            }
            6 => {
                self.cd.run(self.now, &mut self.sound);
                let v = self.cd.read(self.now, a);
                self.look();
                v
            }
            7 => 0xFF,
            _ => {
                self.port = self.peek_port(a);
                self.port
            }
        }
    }
    fn pass_more(&mut self) {
        // (It's made up its mind about interrupts by now.)
        let noticed = self.noticed;
        self.pass(self.speed);
        self.noticed = noticed;
    }

    fn write_port(&mut self, a: u32, v: u8) {
        match a >> 10 & 7 {
            0 => {
                self.video.run(self.now);
                self.wait_for_video(a, true);
                self.video.write(a, v);
                self.look();
                self.pass(self.speed);
            }
            1 => {
                self.video.run(self.now);
                self.video.write_colour(a, v);
                self.look();
                self.pass(self.speed);
            }
            2 => {
                self.sound.write(self.now, a, v);
                self.port = v;
            }
            3 => {
                if a & 1 == 0 {
                    self.timer_reload = v & 0x7F;
                } else if self.timer_on != (v & 1 != 0) {
                    self.timer_on = v & 1 != 0;
                    self.timer_count = self.timer_reload;
                    self.tick = if self.timer_on { self.now + TICK } else { NEVER };
                    self.look();
                }
                self.port = v;
            }
            4 => {
                self.pads.write(self.now, v);
                self.port = v;
            }
            5 => {
                match a & 3 {
                    2 => self.disabled = v & 7,
                    3 => self.timer_irq = false,
                    _ => {}
                }
                self.port = v;
                self.look();
            }
            6 => {
                self.cd.run(self.now, &mut self.sound);
                self.cd.write(self.now, a, v);
                self.look();
            }
            _ => {}
        }
    }

    /// The ports that can be looked at without anything noticing.
    fn peek_port(&self, a: u32) -> u8 {
        match a >> 10 & 7 {
            0 => self.video.peek(a),
            1 => self.video.peek_colour(a),
            // (The sound can't be read: there's just whatever was last there.)
            2 => self.port,
            3 => {
                // (For a moment as it goes round it's not what it'll be next.)
                let n = if self.timer_on && self.timer_count == 0 && self.tick.saturating_sub(self.now) <= 15 { 0x7F } else { self.timer_count };
                self.port & 0x80 | n
            }
            4 => self.pads.read() | 0x30 | if self.overseas { 0 } else { 0x40 },
            5 => match a & 3 {
                2 => self.port & 0xF8 | self.disabled,
                3 => self.port & 0xF8 | self.asking(),
                _ => self.port,
            },
            6 => self.cd.peek(self.now, a),
            _ => 0xFF,
        }
    }

    // MARK: For debuggers

    /// The one address that everything repeated is known by.
    pub fn canonical(&self, a: u32) -> u32 {
        let a = a & (TOP - 1);
        let i = a & 0x1FFF;
        if a >= PORTS {
            return PORTS | match i >> 10 {
                0 => i & if self.video.sgx { 0x1F } else { 3 },
                1 => 0x400 | i & 7,
                2 => 0x800 | i & 15,
                3 => 0xC00 | i & 1,
                4 => 0x1000,
                5 => 0x1400 | i & 3,
                6 => 0x1800 | i & 0x3FF,
                _ => i,
            };
        }
        (self.first[(a >> 13) as usize] as u32) << 13 | i
    }
    pub fn is_memory(&self, a: u32) -> bool {
        match self.banks[(a >> 13) as usize & 255] {
            Bank::Nothing | Bank::Ports | Bank::Arcade(_) => false,
            Bank::Save => a & 0x1FFF < 0x800,
            _ => true,
        }
    }
    pub fn is_rom(&self, a: u32) -> bool {
        matches!(self.banks[(a >> 13) as usize & 255], Bank::Rom(_))
    }

    /// What's at an address, without anything noticing.
    pub fn peek8(&self, a: u32) -> u8 {
        let i = a as usize & 0x1FFF;
        match self.banks[(a >> 13) as usize & 255] {
            Bank::Rom(b) => self.cart.rom[(b as usize) << 13 | i],
            Bank::Ram(b) => self.ram[(b as usize) << 13 | i],
            Bank::Unit(b) => self.unit[(b as usize) << 13 | i],
            Bank::Card(b) => self.card[(b as usize) << 13 | i],
            // (Locked or not: whoever's looking wants to know what's in it.)
            Bank::Save => self.save.get(i).copied().unwrap_or(0xFF),
            Bank::Arcade(p) => self.cd.arcade.as_ref().map_or(0xFF, |c| c.peek(0x200 | (p as u32) << 4)),
            Bank::Ports => self.peek_port(a),
            Bank::Nothing => 0xFF,
        }
    }
    /// Puts a byte in memory, or in the ROM for as long as it's in.
    pub fn poke8(&mut self, a: u32, v: u8) -> bool {
        let i = a as usize & 0x1FFF;
        match self.banks[(a >> 13) as usize & 255] {
            Bank::Rom(b) => Arc::make_mut(&mut self.cart).rom[(b as usize) << 13 | i] = v,
            Bank::Save if i < 0x800 => self.save[i] = v,
            Bank::Save | Bank::Nothing => return false,
            Bank::Ports => self.write_port(a, v),
            _ => self.store(a, v),
        }
        true
    }

    /// Tells the debugger about an access to something it's watching. Writes come here before they happen.
    #[cold]
    fn watch(&mut self, a: u32, v: u8, write: bool) {
        let a = self.canonical(a);
        for n in 0..self.watches.len() {
            let w = &self.watches[n];
            if (if write { w.write } else { w.read }) && a.wrapping_sub(w.from) < w.length {
                self.seen.push(Seen { id: w.id, address: a, was: self.peek8(a), value: v, write });
            }
        }
    }
}

impl cpu::Bus for Board {
    #[inline(always)]
    fn read(&mut self, a: u32) -> u8 {
        self.pass(self.speed);
        let v = self.load(a);
        if !self.watches.is_empty() {
            self.watch(a, v, false);
        }
        v
    }
    #[inline(always)]
    fn write(&mut self, a: u32, v: u8) {
        self.pass(self.speed);
        if !self.watches.is_empty() {
            self.watch(a, v, true);
        }
        self.store(a, v);
    }
    #[inline(always)]
    fn idle(&mut self) {
        self.pass(self.speed);
    }
    #[inline(always)]
    fn fetch(&mut self, a: u32) -> u8 {
        self.pass(self.speed);
        self.load(a)
    }
    fn video(&mut self, register: u8, v: u8) {
        let a = PORTS | self.video.st(register);
        cpu::Bus::write(self, a, v);
    }
    fn slow(&mut self, slow: bool) {
        self.speed = if slow { SLOW } else { FAST };
    }
    #[inline(always)]
    fn interrupts(&self) -> u8 {
        self.noticed
    }
    fn timer(&self) -> bool {
        self.timer_irq
    }
}

impl Sync for Board {
    fn sync(&mut self, s: &mut State) {
        s.bytes(&mut self.ram);
        s.bytes(&mut self.save);
        s.bytes(&mut self.unit);
        s.bytes(&mut self.card);
        self.high.sync(s);
        self.now.sync(s);
        self.event.sync(s);
        self.speed.sync(s);
        self.port.sync(s);
        self.disabled.sync(s);
        self.lines.sync(s);
        self.noticed.sync(s);
        self.timer_irq.sync(s);
        self.timer_on.sync(s);
        self.timer_reload.sync(s);
        self.timer_count.sync(s);
        self.tick.sync(s);
        self.pads.sync(s);
        self.video.sync(s);
        self.sound.sync(s);
        self.cd.sync(s);
        if s.loading() {
            if self.speed != SLOW && self.speed != FAST {
                s.fail();
                self.speed = FAST;
            }
            self.map();
        }
    }
}
