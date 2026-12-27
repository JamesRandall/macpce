//! The CD-ROM² unit: the drive on the end of its SCSI bus, 64K of memory and
//! a chip for speech, the disc's own sound, the fader and the Arcade Card.
//!
//! Nothing here runs all the time: everything that's going to happen has a
//! moment it'll happen at, in master clocks, and `event` is the soonest.

use crate::disc::{bcd, msf, unbcd, Disc, Kind, SECTOR};
use crate::sound::Sound;
use crate::state::{State, Sync};
use crate::sync_fields;
use std::collections::VecDeque;
use std::sync::Arc;

pub const HZ: u64 = 21_477_270;
const NEVER: u64 = u64::MAX;

// Signals, where the status register has them
pub const IO: u8 = 0x08;
pub const CD: u8 = 0x10;
pub const MSG: u8 = 0x20;
pub const REQ: u8 = 0x40;
pub const BSY: u8 = 0x80;

// What can ask for an interrupt
const HALF: u8 = 0x04;
const END: u8 = 0x08;
const STATUS: u8 = 0x20;
const DATA: u8 = 0x40;

/// A sector at the speed the disc's read, and one sample of its sound.
const READ: u64 = HZ / 75;
/// The drive's answers take about this long.
const SOON: u64 = 3000;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
#[repr(u8)]
pub enum Phase {
    #[default]
    Free,
    Command,
    Data,
    Status,
    Message,
    Busy,
}
const PHASES: [Phase; 6] = [Phase::Free, Phase::Command, Phase::Data, Phase::Status, Phase::Message, Phase::Busy];
impl Phase {
    pub fn name(self) -> &'static str {
        match self {
            Phase::Free => "Free",
            Phase::Command => "Command",
            Phase::Data => "Data",
            Phase::Status => "Status",
            Phase::Message => "Message",
            Phase::Busy => "Busy",
        }
    }
}
impl Sync for Phase {
    fn sync(&mut self, s: &mut State) {
        let mut v = *self as u8;
        v.sync(s);
        match PHASES.get(v as usize) {
            Some(p) => *self = *p,
            None => s.fail(),
        }
    }
}

/// What the drive's going to do next.
const NOTHING: u8 = 0;
const TO_COMMAND: u8 = 1;
const ASK: u8 = 2;
const TO_DATA: u8 = 3;
const GOOD: u8 = 4;

/// How the disc's sound's doing, as the drive says it.
pub const PLAYING: u8 = 0;
pub const IDLE: u8 = 1;
pub const PAUSED: u8 = 2;
pub const STOPPED: u8 = 3;

/// The disc's sound.
#[derive(Clone)]
pub struct Player {
    pub state: u8,
    pub from: u32,
    pub to: u32,
    /// What to do when it gets there: 1 is to go round again, 2 to say so, and 3 to stop.
    then: u8,
    pub sector: u32,
    pub sample: u32,
    /// When it's found where to start.
    ready: u64,
    next: u64,
    part: u64,
    pub now: (i16, i16),
}
sync_fields!(Player { state, from, to, then, sector, sample, ready, next, part, now });

/// The MSM5205, and the memory and counters that keep it fed.
#[derive(Clone)]
pub struct Speech {
    pub ram: Vec<u8>,
    pub address: u16,
    pub read_at: u16,
    pub write_at: u16,
    pub left: u32,
    pub control: u8,
    pub rate: u8,
    pub dma: u8,
    ended: bool,
    half: bool,
    pub playing: bool,
    asked: bool,
    low: bool,
    read_buffer: u8,
    write_buffer: u8,
    reading: u64,
    writing: u64,
    taking: u64,
    next: u64,
    pub level: i32,
    step: i32,
}
sync_fields!(Speech { address, read_at, write_at, left, control, rate, dma, ended, half, playing, asked, low, read_buffer, write_buffer, reading, writing, taking, next, level, step });

impl Speech {
    /// Clocks for each sample.
    pub fn every(&self) -> u64 {
        HZ * (16 - (self.rate as u64 & 15)) / 32_000
    }
}

/// One of the Arcade Card's four ways into its memory.
#[derive(Clone, Copy, Default)]
pub struct Port {
    pub base: u32,
    pub offset: u16,
    pub step: u16,
    pub control: u8,
}
sync_fields!(Port { base, offset, step, control });
impl Port {
    fn moved(&self) -> u32 {
        self.base.wrapping_add(self.offset as u32).wrapping_add(if self.control & 8 != 0 { 0xFF_0000 } else { 0 }) & 0xFF_FFFF
    }
    /// Where it's looking, and on to the next.
    fn at(&self) -> usize {
        (if self.control & 2 != 0 { self.moved() } else { self.base }) as usize & 0x1F_FFFF
    }
    fn on(&mut self) {
        if self.control & 1 != 0 {
            if self.control & 0x10 != 0 { self.base = self.base.wrapping_add(self.step as u32) & 0xFF_FFFF } else { self.offset = self.offset.wrapping_add(self.step) }
        }
    }
}

#[derive(Clone)]
pub struct Arcade {
    pub ram: Vec<u8>,
    pub ports: [Port; 4],
    pub value: u32,
    shift: u8,
    rotate: u8,
}
sync_fields!(Arcade { ports, value, shift, rotate });

pub struct CdRom {
    pub disc: Option<Arc<Disc>>,
    pub phase: Phase,
    pub signals: u8,
    ack: bool,
    out: u8,
    port: u8,
    command: Vec<u8>,
    data: VecDeque<u8>,
    done: bool,
    sense: u8,
    pub sector: u32,
    pub to_read: u32,
    sector_at: u64,
    next: u8,
    next_at: u64,
    ack_until: u64,

    pub enabled: u8,
    pub active: u8,
    reset: u8,
    pub locked: bool,
    right: bool,
    latch: i16,
    latch_until: u64,
    pub fader: u8,
    fade_from: u64,

    pub player: Player,
    pub speech: Speech,
    pub arcade: Option<Box<Arcade>>,
    /// The System Card has the Super CD-ROM²'s memory on it.
    pub super_card: bool,

    pub event: u64,
    /// The sector being played, which is only what's on the disc.
    playing: (i64, Box<[u8; SECTOR]>),
    /// The last commands it was given, for looking at.
    pub history: VecDeque<(u64, [u8; 10], u8)>,
    /// Nothing goes in here when it's being gone over again.
    pub reads: u64,
}

impl CdRom {
    pub fn new(disc: Option<Arc<Disc>>, super_card: bool, arcade: bool) -> CdRom {
        CdRom {
            disc, phase: Phase::Free, signals: 0, ack: false, out: 0, port: 0, command: vec![], data: VecDeque::new(), done: false, sense: 0, sector: 0, to_read: 0, sector_at: NEVER, next: NOTHING, next_at: NEVER, ack_until: NEVER,
            enabled: 0, active: 0, reset: 0, locked: true, right: false, latch: 0, latch_until: 0, fader: 0, fade_from: 0,
            player: Player { state: IDLE, from: 0, to: 0, then: 3, sector: 0, sample: 0, ready: NEVER, next: NEVER, part: 0, now: (0, 0) },
            speech: Speech { ram: vec![0; 0x1_0000], address: 0, read_at: 0, write_at: 0, left: 0, control: 0, rate: 0, dma: 0, ended: false, half: false, playing: false, asked: false, low: false, read_buffer: 0, write_buffer: 0, reading: NEVER, writing: NEVER, taking: NEVER, next: NEVER, level: 0, step: 0 },
            arcade: arcade.then(|| Box::new(Arcade { ram: vec![0; 0x20_0000], ports: Default::default(), value: 0, shift: 0, rotate: 0 })), super_card, event: NEVER, playing: (-1, Box::new([0; SECTOR])), history: VecDeque::new(), reads: 0,
        }
    }

    pub fn irq(&self) -> bool {
        self.enabled & self.active & 0x7C != 0
    }

    // MARK: Time

    fn look_ahead(&mut self) {
        let s = &self.speech;
        self.event = [self.sector_at, self.next_at, self.ack_until, self.player.ready, self.player.next, s.reading, s.writing, s.taking, s.next].into_iter().min().unwrap();
    }

    pub fn run(&mut self, now: u64, sound: &mut Sound) {
        while self.event <= now {
            let at = self.event;
            if self.ack_until <= at {
                self.ack_until = NEVER;
                self.set_ack(false, at);
            }
            if self.next_at <= at {
                self.next_at = NEVER;
                match std::mem::replace(&mut self.next, NOTHING) {
                    TO_COMMAND => self.enter(Phase::Command),
                    ASK => self.signal(REQ),
                    TO_DATA => {
                        self.enter(Phase::Data);
                        self.settle(at);
                    }
                    GOOD => self.status(0, 1),
                    _ => {}
                }
            }
            if self.sector_at <= at {
                self.read_sector(at);
            }
            if self.player.ready <= at {
                self.player.ready = NEVER;
                self.status(0, 1);
                self.start_playing(at);
            }
            if self.player.next <= at {
                self.play(at, sound);
            }
            if self.speech.reading <= at {
                self.speech_read();
            }
            if self.speech.writing <= at {
                self.speech_write();
            }
            if self.speech.taking <= at {
                self.take(at);
            }
            if self.speech.next <= at {
                self.speak(at, sound);
            }
            self.watch(at);
            self.look_ahead();
        }
    }

    // MARK: The drive

    fn signal(&mut self, on: u8) {
        self.signals |= on;
        self.interrupts();
    }
    fn interrupts(&mut self) {
        self.active &= !(STATUS | DATA);
        if self.signals & (REQ | IO | BSY) == REQ | IO | BSY && self.reset & 2 == 0 {
            self.active |= if self.signals & CD != 0 { STATUS } else { DATA };
        }
    }
    fn enter(&mut self, p: Phase) {
        if self.phase == p {
            return;
        }
        self.phase = p;
        (self.next, self.next_at) = (NOTHING, NEVER);
        self.signals = match p {
            Phase::Free => 0,
            Phase::Command => {
                self.sector_at = NEVER;
                BSY | CD | REQ
            }
            Phase::Data => BSY | IO,
            Phase::Status => BSY | CD | IO | REQ,
            Phase::Message => BSY | CD | IO | MSG | REQ,
            Phase::Busy => BSY,
        };
        self.interrupts();
    }
    fn later(&mut self, now: u64, what: u8, clocks: u64) {
        if self.next != what || self.next_at == NEVER {
            (self.next, self.next_at) = (what, now + clocks);
        }
    }
    fn status(&mut self, status: u8, length: usize) {
        self.data = std::iter::repeat_n(0, length).collect();
        self.done = false;
        self.out = status;
        self.enter(Phase::Status);
    }

    /// It can't: and it'll say why if it's asked.
    fn refuse(&mut self, why: u8) {
        self.sense = why;
        self.status(1, 1);
    }

    fn set_ack(&mut self, on: bool, now: u64) {
        if self.ack != on {
            self.ack = on;
            self.settle(now);
        }
    }
    /// One side's changed what it's saying: so what does the other say?
    fn settle(&mut self, now: u64) {
        if self.reset & 2 != 0 {
            return;
        }
        loop {
            let was = (self.phase, self.signals);
            match (self.signals & REQ != 0, self.ack) {
                (true, true) => match self.phase {
                    Phase::Command => {
                        self.signals &= !REQ;
                        self.command.push(self.port);
                    }
                    Phase::Data | Phase::Status => self.signals &= !REQ,
                    Phase::Message => {
                        self.signals &= !REQ;
                        self.done = true;
                    }
                    _ => {}
                },
                (false, false) => match self.phase {
                    Phase::Command => self.obey(now),
                    Phase::Data => match self.data.pop_front() {
                        Some(b) => {
                            self.out = b;
                            self.signals |= REQ;
                        }
                        None if self.to_read == 0 => self.later(now, GOOD, SOON),
                        None => {}
                    },
                    Phase::Status => {
                        if let Some(b) = self.data.pop_front() {
                            self.out = b;
                            if self.data.is_empty() { self.enter(Phase::Message) } else { self.signals |= REQ }
                        }
                    }
                    Phase::Message if std::mem::take(&mut self.done) => self.enter(Phase::Free),
                    _ => {}
                },
                _ => {}
            }
            self.interrupts();
            if (self.phase, self.signals) == was || self.phase == Phase::Busy {
                break;
            }
        }
    }

    fn select(&mut self, now: u64) {
        if self.reset & 2 != 0 {
            return;
        }
        (self.next, self.next_at) = (NOTHING, NEVER);
        self.command.clear();
        if self.phase == Phase::Data {
            // It was in the middle of something: that has to be got out of the way first.
            self.status(0, 8);
            self.later(now, TO_COMMAND, 900_000);
        } else {
            self.later(now, TO_COMMAND, 75_000);
        }
    }

    fn clear(&mut self) {
        self.signals &= BSY;
        self.phase = Phase::Free;
        self.signals = 0;
        (self.port, self.out, self.to_read, self.sector_at) = (0, 0, 0, NEVER);
        (self.next, self.next_at, self.ack_until, self.ack) = (NOTHING, NEVER, NEVER, false);
        self.command.clear();
        self.data.clear();
        (self.player.state, self.player.ready) = (STOPPED, NEVER);
        self.interrupts();
    }

    fn end(&self) -> u32 {
        self.disc.as_ref().map_or(0, |d| d.end().max(0) as u32)
    }
    fn here(&self) -> u32 {
        if self.player.state == IDLE { self.sector } else { self.player.sector }
    }

    /// There's a whole command, or there needs to be more of one.
    fn obey(&mut self, now: u64) {
        let Some(&op) = self.command.first() else { return };
        let size = match op { 0x00 | 0x08 => 6, 0xD8 | 0xD9 | 0xDA | 0xDD | 0xDE => 10, 0x03 => 6, _ => 0 };
        if self.command.len() < size {
            return self.later(now, ASK, SOON);
        }
        let mut c = [0; 10];
        c.iter_mut().zip(&self.command).for_each(|(a, b)| *a = *b);
        self.command.clear();
        if self.history.len() >= 32 {
            self.history.pop_front();
        }
        self.history.push_back((now, c, size.max(1) as u8));
        let answer = |s: &mut CdRom, b: &[u8]| {
            s.data = b.iter().copied().collect();
            s.to_read = 0;
            s.later(now, TO_DATA, SOON * 3);
        };
        match op {
            // Are you there? (It takes the real drive far longer to say so.)
            0x00 if self.disc.is_none() => self.refuse(0x0B),
            0x00 => self.later(now, GOOD, 450_000),
            0x03 => {
                let e = std::mem::take(&mut self.sense);
                answer(self, &[0x70, 0, 0, 0, 0, 0, 0, 2, 0, e]);
            }
            0x08 => {
                let from = (c[1] as u32 & 31) << 16 | (c[2] as u32) << 8 | c[3] as u32;
                if c[4] == 0 || from >= self.end() {
                    return if c[4] == 0 { self.status(0, 1) } else { self.refuse(0x21) };
                }
                self.sector_at = now + seek(self.here(), from) + READ;
                (self.sector, self.to_read) = (from, c[4] as u32);
                self.data.clear();
                // (The bus says it's a transfer straight away, long before there's anything to transfer.)
                self.enter(Phase::Data);
                self.player.state = IDLE;
            }
            0xD8 => {
                let from = self.place(&c);
                if from >= self.end() {
                    return self.refuse(0x21);
                }
                let wait = seek(self.here(), from);
                let p = &mut self.player;
                (p.from, p.sector, p.sample, p.then) = (from, from, 0, 3);
                p.state = if c[1] == 0 { PAUSED } else { PLAYING };
                p.ready = now + wait;
                p.next = NEVER;
                p.to = self.disc.as_ref().map_or(0, |d| d.tracks[d.track_at(from as i32)].end - 1) as u32;
                self.enter(Phase::Busy);
            }
            0xD9 => {
                let to = self.place(&c).min(self.end().saturating_sub(1));
                if c[1] == 0 {
                    self.player.state = STOPPED;
                } else {
                    (self.player.to, self.player.then, self.player.state) = (to, c[1], PLAYING);
                    self.start_playing(now);
                }
                if matches!(c[1], 1 | 2) { self.enter(Phase::Busy) } else { self.status(0, 1) }
            }
            0xDA => {
                self.player.state = PAUSED;
                self.status(0, 1);
            }
            0xDD => {
                let at = self.here() as i32;
                let q = self.disc.as_ref().map_or([0; 10], |d| d.subq(at));
                let state = self.player.state;
                answer(self, &[state, q[0], q[1], q[2], q[3], q[4], q[5], q[7], q[8], q[9]]);
            }
            0xDE => {
                let Some(d) = self.disc.clone() else { return self.refuse(0x0B) };
                let time = |lba: i32| msf(lba).map(bcd);
                match c[1] {
                    0 => answer(self, &[bcd(d.tracks[0].number), bcd(d.tracks.last().unwrap().number), 0, 0]),
                    1 => {
                        let [m, s, f] = time(d.end());
                        answer(self, &[m, s, f, 0]);
                    }
                    2 => {
                        let n = unbcd(c[2]).max(1);
                        match d.tracks.iter().find(|t| t.number == n) {
                            Some(t) => {
                                let [m, s, f] = time(t.start);
                                answer(self, &[m, s, f, if t.kind == Kind::Data { 4 } else { 0 }]);
                            }
                            None => {
                                let [m, s, f] = time(d.end());
                                answer(self, &[m, s, f, 0]);
                            }
                        }
                    }
                    _ => self.refuse(0x22),
                }
            }
            _ => self.refuse(0x20),
        }
    }
    /// Somewhere on the disc, in any of the three ways a command can say it.
    fn place(&self, c: &[u8; 10]) -> u32 {
        let v = match c[9] & 0xC0 {
            0x00 => ((c[3] as i32) << 16) | (c[4] as i32) << 8 | c[5] as i32,
            0x40 => (unbcd(c[2]) as i32 * 60 + unbcd(c[3]) as i32) * 75 + unbcd(c[4]) as i32 - 150,
            _ => {
                let n = unbcd(c[2]);
                self.disc.as_ref().and_then(|d| d.tracks.iter().find(|t| t.number == n).map(|t| t.start)).unwrap_or(self.end() as i32)
            }
        };
        v.max(0) as u32
    }

    fn read_sector(&mut self, now: u64) {
        self.sector_at = NEVER;
        if !self.data.is_empty() {
            // Nobody's taken the last one: it's gone past, and has to be waited for.
            self.sector_at = now + HZ * 290 / 1000;
            return;
        }
        let d = self.disc.as_ref().and_then(|d| d.data(self.sector as i32)).unwrap_or([0; 2048]);
        self.data = d.into();
        self.reads += 1;
        self.sector = (self.sector + 1) & 0x1F_FFFF;
        self.to_read -= 1;
        if self.to_read > 0 {
            self.sector_at = now + READ;
        }
        self.settle(now);
    }

    // MARK: The disc's sound

    fn start_playing(&mut self, now: u64) {
        if self.player.state == PLAYING && self.player.ready == NEVER && self.player.next == NEVER {
            self.player.next = now + HZ / 44_100;
        }
    }
    fn play(&mut self, now: u64, sound: &mut Sound) {
        let p = &mut self.player;
        if p.state != PLAYING {
            p.next = NEVER;
            p.now = (0, 0);
            return sound.set_disc(now, (0, 0));
        }
        if self.playing.0 != p.sector as i64 {
            let heard = self.disc.as_ref().is_some_and(|d| d.is_audio(p.sector as i32) && d.read(p.sector as i32, &mut self.playing.1));
            if !heard {
                self.playing.1.fill(0);
            }
            self.playing.0 = p.sector as i64;
        }
        let i = p.sample as usize * 4;
        let b = &self.playing.1;
        p.now = (i16::from_le_bytes([b[i], b[i + 1]]), i16::from_le_bytes([b[i + 2], b[i + 3]]));
        p.part += HZ;
        p.next = now + p.part / 44_100;
        p.part %= 44_100;
        p.sample += 1;
        let mut finished = false;
        if p.sample == 588 {
            p.sample = 0;
            p.sector += 1;
            if p.sector > p.to {
                match p.then {
                    1 => p.sector = p.from,
                    _ => {
                        finished = p.then == 2;
                        p.state = STOPPED;
                        p.sector = p.to;
                    }
                }
            }
        }
        let level = self.faded(false, now);
        let (l, r) = self.player.now;
        sound.set_disc(now, ((l as i32 * level) >> 8, (r as i32 * level) >> 8));
        if finished {
            self.status(0, 1);
        }
    }

    /// How loud the fader's letting one of them be, out of 256.
    pub fn faded(&self, speech: bool, now: u64) -> i32 {
        if self.fader & 8 == 0 || (self.fader & 2 != 0) != speech {
            return 256;
        }
        let all = if self.fader & 4 != 0 { HZ * 5 / 2 } else { HZ * 6 };
        256 - (now.saturating_sub(self.fade_from).min(all) * 256 / all) as i32
    }

    // MARK: Speech

    /// Its memory's shared out in turns: when the next for reading or writing is.
    fn turn(now: u64, read: bool) -> u64 {
        let i = now / 18;
        let wait = match (i & 3, read) { (0, true) => 3, (1, true) => 2, (2, true) => 1, (3, true) => 4, (2, false) => 3, (3, false) => 2, _ => 1 };
        (i + wait) * 18
    }
    fn set_half(&mut self, on: bool) {
        if self.speech.half != on {
            self.speech.half = on;
            self.active = if on { self.active | HALF } else { self.active & !HALF };
        }
    }
    fn set_ended(&mut self, on: bool) {
        if self.speech.ended != on {
            self.speech.ended = on;
            self.active = if on { self.active | END } else { self.active & !END };
        }
    }
    fn speech_read(&mut self) {
        let s = &mut self.speech;
        s.reading = NEVER;
        s.read_buffer = s.ram[s.read_at as usize];
        s.read_at = s.read_at.wrapping_add(1);
        if s.control & 0x10 == 0 {
            if s.left > 0 {
                s.left -= 1;
                let half = s.left < 0x8000;
                self.set_half(half);
            } else {
                self.set_ended(true);
                self.set_half(false);
            }
        }
    }
    fn speech_write(&mut self) {
        let s = &mut self.speech;
        s.writing = NEVER;
        s.ram[s.write_at as usize] = s.write_buffer;
        s.write_at = s.write_at.wrapping_add(1);
        let left = s.left;
        if s.control & 0x10 == 0 {
            s.left = (s.left + 1) & 0x1_FFFF;
        }
        if left == 0 {
            self.set_ended(true);
        }
        self.set_half(left < 0x8000);
    }
    /// Takes a byte straight from the drive.
    fn take(&mut self, now: u64) {
        if self.speech.writing != NEVER {
            self.speech.taking = now + 3;
            return;
        }
        self.speech.taking = NEVER;
        self.speech.writing = Self::turn(now, false);
        self.speech.write_buffer = self.out;
        self.acknowledge(now);
        if self.data.is_empty() {
            self.speech.dma &= !1;
        }
    }
    /// Whether there's a byte for it to take.
    fn watch(&mut self, now: u64) {
        if self.speech.dma & 3 != 0 && self.speech.taking == NEVER && !self.ack && self.signals & (REQ | IO | CD) == REQ | IO {
            self.speech.taking = now + 60;
        }
    }
    fn acknowledge(&mut self, now: u64) {
        self.set_ack(true, now);
        self.ack_until = now + 21;
    }

    fn speech_flags(&mut self, now: u64) {
        if self.speech.control & 0x10 != 0 {
            self.speech.left = self.speech.address as u32;
            self.set_ended(false);
        }
        if self.speech.control & 0x80 != 0 {
            let s = &mut self.speech;
            (s.asked, s.reading, s.writing, s.read_at, s.write_at, s.address, s.left, s.low, s.level, s.step) = (false, NEVER, NEVER, 0, 0, 0, 0, false, 0, 0);
            self.set_ended(false);
            self.set_half(false);
        }
        let s = &mut self.speech;
        if s.next == NEVER && (s.playing || s.asked) {
            s.next = now + s.every();
        }
    }

    fn speak(&mut self, now: u64, sound: &mut Sound) {
        let s = &mut self.speech;
        s.next = now + s.every();
        if s.control & 0x80 != 0 || s.control & 0x40 != 0 && s.left == 0 || s.control & 0x20 == 0 || !s.playing && !s.asked {
            (s.asked, s.playing) = (false, false);
            (s.level, s.next) = (0, NEVER);
            return sound.set_speech(now, 0);
        }
        if std::mem::take(&mut s.asked) {
            s.playing = true;
            (s.level, s.step) = (0, 0);
        }
        let b = s.ram[s.read_at as usize];
        s.low = !s.low;
        let v = if s.low {
            b >> 4
        } else {
            s.read_at = s.read_at.wrapping_add(1);
            s.left = s.left.wrapping_sub(1) & 0x1_FFFF;
            b & 15
        } as i32;
        // (Forty-nine sizes of step, each a tenth bigger than the last.)
        let size = STEPS[s.step as usize];
        let by = size / 8 + (v & 1) * (size / 4) + (v >> 1 & 1) * (size / 2) + (v >> 2 & 1) * size;
        // (It's twelve bits, and goes round if it's too much for them.)
        s.level = (s.level + 2048 + if v & 8 != 0 { -by } else { by } & 0xFFF) - 2048;
        s.step = (s.step + [-1, -1, -1, -1, 2, 4, 6, 8][v as usize & 7]).clamp(0, 48);
        let (left, level) = (s.left, s.level);
        self.set_half(left <= 0x8000);
        if left == 0 {
            self.set_ended(true);
        }
        sound.set_speech(now, (level * 10 * self.faded(true, now)) >> 8);
    }

    // MARK: The processor's side

    pub fn read(&mut self, now: u64, a: u32) -> u8 {
        let v = self.peek(now, a);
        match a & 0x3FF {
            3 => self.locked = true,
            8 if self.signals & (REQ | IO | CD) == REQ | IO => self.acknowledge(now),
            10 => self.speech.reading = Self::turn(now, true),
            0x200..=0x27F => {
                if let Some(c) = &mut self.arcade {
                    if a & 15 < 2 {
                        c.ports[(a >> 4 & 3) as usize].on();
                    }
                }
            }
            _ => {}
        }
        self.watch(now);
        self.look_ahead();
        v
    }

    fn bus(&self) -> u8 {
        if matches!(self.phase, Phase::Data | Phase::Status | Phase::Message) { self.out } else { self.port }
    }

    pub fn peek(&self, _: u64, a: u32) -> u8 {
        let s = &self.speech;
        match a & 0x3FF {
            0 => self.signals,
            1 | 8 => self.bus(),
            2 => self.enabled | (self.ack as u8) << 7,
            3 => self.active | if self.right { 0 } else { 2 },
            4 => self.reset,
            5 => self.latch as u8,
            6 => (self.latch >> 8) as u8,
            7 => 0,
            10 => s.read_buffer,
            11 => s.dma,
            12 => s.ended as u8 | ((s.writing != NEVER) as u8) << 2 | (s.playing as u8) << 3 | ((s.reading != NEVER) as u8) << 7,
            13 => s.control,
            14 => s.rate,
            15 => self.fader,
            // How a program knows there's a Super System Card.
            i @ 0xC0..=0xC3 if self.super_card => [0, 0xAA, 0x55, 3][i as usize & 3],
            i @ 0x200..=0x2FF => self.arcade.as_ref().map_or(0xFF, |c| c.peek(i)),
            _ => 0xFF,
        }
    }

    pub fn write(&mut self, now: u64, a: u32, v: u8) {
        match a & 0x3FF {
            0 => self.select(now),
            1 => self.port = v,
            2 => {
                self.enabled = v & 0x7F;
                self.set_ack(v & 0x80 != 0, now);
            }
            4 => {
                self.reset = v & 15;
                if v & 2 != 0 {
                    self.clear();
                    self.enabled &= 0x8F;
                }
            }
            5 if now >= self.latch_until => {
                self.right = !self.right;
                self.latch = if self.right { self.player.now.1 } else { self.player.now.0 };
                self.latch_until = now + 700;
            }
            7 => self.locked = v & 0x80 == 0,
            8 => self.speech.address = self.speech.address & 0xFF00 | v as u16,
            9 => self.speech.address = self.speech.address & 0xFF | (v as u16) << 8,
            10 => {
                self.speech.writing = Self::turn(now, false);
                self.speech.write_buffer = v;
            }
            11 => self.speech.dma = if self.data.is_empty() { v & !1 } else { v },
            13 => {
                let s = &mut self.speech;
                let new = v & !s.control;
                if new & 2 != 0 {
                    s.write_at = s.address.wrapping_sub(!v as u16 & 1);
                }
                if new & 8 != 0 {
                    s.read_at = s.address.wrapping_sub(!v as u16 >> 2 & 1);
                }
                if !s.playing && v & 0x20 != 0 {
                    s.asked = true;
                }
                s.control = v;
            }
            14 => self.speech.rate = v,
            15 => {
                self.fader = v;
                self.fade_from = now;
            }
            i @ 0x200..=0x2FF => {
                if let Some(c) = &mut self.arcade {
                    c.write(i, v);
                }
            }
            _ => {}
        }
        self.speech_flags(now);
        self.watch(now);
        self.look_ahead();
    }

    pub fn arcade_read(&mut self, i: usize) -> u8 {
        self.arcade.as_mut().map_or(0xFF, |c| {
            let v = c.ram[c.ports[i & 3].at()];
            c.ports[i & 3].on();
            v
        })
    }
    pub fn arcade_write(&mut self, i: usize, v: u8) {
        if let Some(c) = &mut self.arcade {
            let at = c.ports[i & 3].at();
            c.ram[at] = v;
            c.ports[i & 3].on();
        }
    }
}

const STEPS: [i32; 49] = [
    16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66, 73, 80, 88, 97, 107, 118, 130, 143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408, 449, 494, 544, 598, 658, 724, 796, 876, 963, 1060, 1166, 1282, 1411, 1552,
];

impl Arcade {
    pub fn peek(&self, a: u32) -> u8 {
        if a < 0x280 {
            let p = &self.ports[(a >> 4 & 3) as usize];
            return match a & 15 {
                0 | 1 => self.ram[p.at()],
                i @ 2..=4 => p.base.to_le_bytes()[i as usize - 2],
                i @ 5..=6 => p.offset.to_le_bytes()[i as usize - 5],
                i @ 7..=8 => p.step.to_le_bytes()[i as usize - 7],
                9 => p.control,
                10 => 0,
                _ => 0xFF,
            };
        }
        match a & 0xFF {
            i @ 0xE0..=0xE3 => self.value.to_le_bytes()[i as usize & 3],
            0xE4 => self.shift,
            0xE5 => self.rotate,
            0xFE => 0x10,
            0xFF => 0x51,
            _ => 0xFF,
        }
    }
    fn write(&mut self, a: u32, v: u8) {
        let byte = |w: u32, i: u32, v: u8| w & !(0xFF << (i * 8)) | (v as u32) << (i * 8);
        if a < 0x280 {
            let p = &mut self.ports[(a >> 4 & 3) as usize];
            let when = p.control >> 5 & 3;
            let mut moves = false;
            match a & 15 {
                0 | 1 => {
                    let at = p.at();
                    p.on();
                    self.ram[at] = v;
                    return;
                }
                i @ 2..=4 => p.base = byte(p.base, i - 2, v),
                i @ 5..=6 => {
                    p.offset = byte(p.offset as u32, i - 5, v) as u16;
                    moves = when as u32 == i - 4;
                }
                i @ 7..=8 => p.step = byte(p.step as u32, i - 7, v) as u16,
                9 => p.control = v & 0x7F,
                10 => moves = when == 3,
                _ => {}
            }
            if moves {
                p.base = p.moved();
            }
            return;
        }
        let left = |v: u8| if v & 8 != 0 { -((!v & 7) as i32 + 1) } else { (v & 7) as i32 };
        match a & 0xFF {
            i @ 0xE0..=0xE3 => self.value = byte(self.value, i & 3, v),
            0xE4 => {
                self.shift = v;
                let n = left(v);
                self.value = if n < 0 { self.value >> -n } else { self.value << n };
            }
            0xE5 => {
                self.rotate = v;
                self.value = self.value.rotate_left(left(v).rem_euclid(32) as u32);
            }
            _ => {}
        }
    }
}

/// About how long the drive takes to get from one sector to another. The
/// disc's a spiral 1.6 µm apart from 25 mm out, read at 1.3 m a second; and
/// the times for so many turns of it are from what Dave Shadoff measured
/// (github.com/pce-devel/PCECD_seek).
fn seek(from: u32, to: u32) -> u64 {
    let turn = |lba: u32| ((625.0 + lba as f64 * 17.333 * 0.0016 / std::f64::consts::PI).sqrt() - 25.0) / 0.0016;
    let sectors = from.abs_diff(to);
    let turns = (turn(from) - turn(to)).abs();
    let radius = 25.0 + turn(to) * 0.0016;
    let half_turn = std::f64::consts::PI * radius / 1.3;
    let ms = if sectors < 2 {
        150.0
    } else if sectors < 5 {
        150.0 + half_turn
    } else if turns <= 80.0 {
        300.0 + half_turn
    } else if turns <= 644.0 {
        366.0 + half_turn + (turns - 161.0).max(0.0) * 0.208
    } else {
        800.0 + (turns - 644.0) * 0.0854
    };
    (ms * HZ as f64 / 1000.0) as u64
}

impl Sync for CdRom {
    fn sync(&mut self, s: &mut State) {
        macro_rules! all { ($($f:ident),* $(,)?) => { $( self.$f.sync(s); )* } }
        all!(phase, signals, ack, out, port, done, sense, sector, to_read, sector_at, next, next_at, ack_until, enabled, active, reset, locked, right, latch, latch_until, fader, fade_from, player, speech, event);
        s.vec(&mut self.command, 16);
        s.deque(&mut self.data, 4096);
        s.bytes(&mut self.speech.ram);
        if let Some(c) = &mut self.arcade {
            c.sync(s);
            s.bytes(&mut c.ram);
        }
        if s.loading() && (self.player.sample >= 588 || !(0..49).contains(&self.speech.step)) {
            s.fail();
            (self.player.sample, self.speech.step) = (0, 0);
        }
    }
}
