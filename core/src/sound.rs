//! The six voices inside the HuC6280, and everything there is to hear mixed.

use crate::state::{State, Sync};
use crate::sync_fields;
use std::sync::OnceLock;

/// Samples a second, as heard.
pub const RATE: u64 = 48_000;
/// Master clocks in one of the sound's own, and in a block that's averaged into one sample of the mix.
const CLOCK: u64 = 6;
const BLOCK: u64 = 192;

pub const VOICES: [&str; 8] = ["PSG 1", "PSG 2", "PSG 3", "PSG 4", "PSG 5", "PSG 6", "ADPCM", "CD audio"];
pub const ADPCM: usize = 6;
pub const DISC: usize = 7;

#[derive(Clone, Default)]
pub struct Voice {
    pub period: u16,
    /// On, playing what it's given directly, and how loud: as it was written.
    pub control: u8,
    pub balance: u8,
    pub noise: u8,
    pub wave: [u8; 32],
    pub at: u8,
    pub direct: u8,
    timer: u32,
    noise_timer: u32,
    shift: u32,
    noise_high: bool,
    /// What it's putting out: -16 to 15.
    pub out: i32,
}
sync_fields!(Voice { period, control, balance, noise, wave, at, direct, timer, noise_timer, shift, noise_high, out });

impl Voice {
    pub fn on(&self) -> bool {
        self.control & 0x80 != 0
    }
    pub fn is_direct(&self) -> bool {
        self.control & 0x40 != 0
    }
    pub fn is_noise(&self) -> bool {
        self.noise & 0x80 != 0
    }
    fn noise_period(&self) -> u32 {
        match !self.noise & 31 { 0 => 32, n => n as u32 * 64 }
    }
    fn settle(&mut self) {
        self.out = if !self.on() {
            0
        } else if self.is_direct() {
            self.direct as i32 - 16
        } else if self.is_noise() {
            if self.noise_high { 15 } else { -16 }
        } else {
            self.wave[self.at as usize & 31] as i32 - 16
        };
    }
}

#[derive(Clone)]
pub struct Psg {
    pub voices: [Voice; 6],
    pub select: u8,
    pub balance: u8,
    pub lfo: u8,
    pub lfo_control: u8,
}
sync_fields!(Psg { voices, select, balance, lfo, lfo_control });

impl Default for Psg {
    fn default() -> Self {
        Psg { voices: std::array::from_fn(|_| Voice { shift: 1, noise_timer: 64, ..Default::default() }), select: 0, balance: 0, lfo: 0, lfo_control: 0 }
    }
}

/// How loud something that's been turned down so many times is: a decibel and a half each.
fn quieter(n: u32) -> i32 {
    static T: OnceLock<[i32; 30]> = OnceLock::new();
    if n >= 30 { 0 } else { T.get_or_init(|| std::array::from_fn(|i| (65280.0 * 10f64.powf(-1.5 * i as f64 / 20.0)).round() as i32))[n as usize] }
}

impl Psg {
    pub fn write(&mut self, a: u32, v: u8) {
        match a & 15 {
            0 => self.select = v & 7,
            1 => self.balance = v,
            8 => self.lfo = v,
            9 => self.lfo_control = v,
            r @ 2..=7 if self.select < 6 => {
                let i = self.select as usize;
                let period = self.period(i);
                let c = &mut self.voices[i];
                match r {
                    2 => c.period = c.period & 0xF00 | v as u16,
                    3 => c.period = c.period & 0xFF | (v as u16 & 15) << 8,
                    4 => {
                        if (c.control ^ v) & 0x80 != 0 {
                            c.timer = period;
                        }
                        c.control = v;
                        // (Setting it going directly is also how to start its wave from the beginning.)
                        if v & 0xC0 == 0x40 {
                            c.at = 0;
                        }
                    }
                    5 => c.balance = v,
                    6 if c.is_direct() => c.direct = v & 31,
                    6 => {
                        c.wave[c.at as usize & 31] = v & 31;
                        if !c.on() {
                            c.at = (c.at + 1) & 31;
                        }
                    }
                    7 if i >= 4 => c.noise = v,
                    _ => {}
                }
                c.settle();
            }
            _ => {}
        }
    }

    /// The second voice is bending the first.
    pub fn bending(&self) -> bool {
        self.lfo_control & 0x80 == 0 && self.lfo_control & 3 != 0
    }
    pub fn period(&self, i: usize) -> u32 {
        let mut n = self.voices[i].period as i32;
        if i == 0 && self.bending() {
            n = n + (self.voices[1].out << ((self.lfo_control & 3) - 1) * 2) & 0xFFF;
        }
        let n = if n == 0 { 0x1000 } else { n as u32 };
        if i == 1 && self.bending() { n * if self.lfo == 0 { 0x100 } else { self.lfo as u32 } } else { n }
    }

    /// Goes on so many of its clocks, and gives what was heard on each side, added up over them.
    fn run(&mut self, clocks: u32, muted: u16, heard: &mut [i64; 2]) {
        for i in 0..6 {
            let mut sum = 0i64;
            if i >= 4 {
                self.noise(i, clocks, &mut sum);
            }
            let c = &self.voices[i];
            if c.on() && !c.is_direct() && !(i >= 4 && c.is_noise()) {
                let mut left = clocks;
                while self.voices[i].timer <= left {
                    let n = self.voices[i].timer;
                    sum += self.voices[i].out as i64 * n as i64;
                    left -= n;
                    self.voices[i].timer = self.period(i);
                    let c = &mut self.voices[i];
                    c.at = (c.at + 1) & 31;
                    c.out = c.wave[c.at as usize] as i32 - 16;
                }
                let c = &mut self.voices[i];
                c.timer -= left;
                sum += c.out as i64 * left as i64;
            } else if c.on() && c.is_direct() {
                sum = c.out as i64 * clocks as i64;
            }
            if sum != 0 && muted >> i & 1 == 0 {
                let [l, r] = self.volumes(i);
                heard[0] += sum * l as i64;
                heard[1] += sum * r as i64;
            }
        }
    }
    /// (It goes on whether it's wanted or not.)
    fn noise(&mut self, i: usize, clocks: u32, sum: &mut i64) {
        let c = &mut self.voices[i];
        let heard = c.on() && !c.is_direct() && c.is_noise();
        let mut left = clocks;
        while c.noise_timer <= left {
            if heard {
                *sum += c.out as i64 * c.noise_timer as i64;
            }
            left -= c.noise_timer;
            c.noise_timer = c.noise_period();
            let s = c.shift;
            c.noise_high = s & 1 != 0;
            c.shift = s >> 1 | ((s ^ s >> 1 ^ s >> 11 ^ s >> 12 ^ s >> 17) & 1) << 17;
            if heard {
                c.settle();
            }
        }
        c.noise_timer -= left;
        if heard {
            *sum += c.out as i64 * left as i64;
        }
    }
    /// How loud a voice is on the left and the right.
    pub fn volumes(&self, i: usize) -> [i32; 2] {
        let c = &self.voices[i];
        let down = 31 - (c.control & 31) as u32;
        [4, 0].map(|side| quieter(down + 2 * (30 - (self.balance >> side & 15) as u32 - (c.balance >> side & 15) as u32)))
    }
    pub fn hz(&self, i: usize, master: f64) -> f64 {
        let c = &self.voices[i];
        let clock = master / CLOCK as f64;
        if i >= 4 && c.is_noise() { clock / c.noise_period() as f64 } else { clock / 32.0 / self.period(i) as f64 }
    }
}

const TAPS: usize = 48;
const PHASES: usize = 128;
type Filter = [[i32; TAPS]; PHASES];

/// A short filter for each place between two samples, to go from the mix's rate to ours without what's too high for it folding back.
fn filter() -> &'static Filter {
    static F: OnceLock<Box<Filter>> = OnceLock::new();
    F.get_or_init(|| {
        let mut f = Box::new([[0; TAPS]; PHASES]);
        for (p, row) in f.iter_mut().enumerate() {
            let one = |i: usize| {
                let x = i as f64 - (TAPS / 2 - 1) as f64 - p as f64 / PHASES as f64;
                let cut = 0.38;
                let s = if x.abs() < 1e-9 { cut } else { (std::f64::consts::PI * x * cut).sin() / (std::f64::consts::PI * x) };
                let w = std::f64::consts::PI * x / (TAPS as f64 / 2.0);
                s * (0.42 + 0.5 * w.cos() + 0.08 * (2.0 * w).cos())
            };
            let total: f64 = (0..TAPS).map(one).sum();
            for (i, v) in row.iter_mut().enumerate() {
                *v = (one(i) / total * 32768.0).round() as i32;
            }
        }
        f
    })
}

#[derive(Clone)]
pub struct Sound {
    pub psg: Psg,
    hz: u64,
    now: u64,
    /// What's been heard of this block so far.
    psg_sum: [i64; 2],
    rest_sum: [i64; 2],
    /// What the CD-ROM's putting out now: the speech chip's, and the disc's on the left and right.
    pub speech: i32,
    pub disc: (i32, i32),
    recent: [(i32, i32); TAPS],
    at: u8,
    between: u64,
    /// What's left after taking out how far from the middle it all sits.
    held: (i64, i64),

    // Not the machine's.
    pub muted: u16,
    /// Stereo, at `RATE`.
    pub output: Vec<i16>,
}

impl Sound {
    pub fn new(hz: u64) -> Sound {
        Sound { psg: Psg::default(), hz, now: 0, psg_sum: [0; 2], rest_sum: [0; 2], speech: 0, disc: (0, 0), recent: [(0, 0); TAPS], at: 0, between: 0, held: (0, 0), muted: 0, output: vec![] }
    }

    /// Plays everything up to a moment.
    pub fn run(&mut self, now: u64) {
        while self.now < now {
            let end = (self.now / BLOCK + 1) * BLOCK;
            let to = end.min(now);
            let clocks = (to / CLOCK - self.now / CLOCK) as u32;
            if clocks > 0 {
                self.psg.run(clocks, self.muted, &mut self.psg_sum);
            }
            if self.speech != 0 || self.disc != (0, 0) {
                let on = |i: usize| (self.muted >> i & 1 == 0) as i64;
                let n = (to - self.now) as i64;
                let speech = self.speech as i64 * on(ADPCM);
                self.rest_sum[0] += (speech + self.disc.0 as i64 * on(DISC)) * n;
                self.rest_sum[1] += (speech + self.disc.1 as i64 * on(DISC)) * n;
            }
            self.now = to;
            if to == end {
                self.block();
            }
        }
    }

    fn block(&mut self) {
        let one = |i: usize| (self.psg_sum[i] / (BLOCK / CLOCK) as i64 >> 8) as i32 + (self.rest_sum[i] / BLOCK as i64) as i32;
        self.recent[self.at as usize] = (one(0), one(1));
        (self.psg_sum, self.rest_sum) = ([0; 2], [0; 2]);
        self.at = (self.at + 1) % TAPS as u8;
        self.between += RATE * BLOCK;
        if self.between >= self.hz {
            self.between -= self.hz;
            self.put();
        }
    }

    fn put(&mut self) {
        // (How long ago it was, as part of a sample: so how far on from the one before last.)
        let late = (self.between * PHASES as u64 / (RATE * BLOCK)) as usize;
        let row = &filter()[PHASES - 1 - late.min(PHASES - 1)];
        let (mut l, mut r) = (0i64, 0i64);
        for (i, k) in row.iter().enumerate() {
            let (a, b) = self.recent[(self.at as usize + i) % TAPS];
            l += a as i64 * *k as i64;
            r += b as i64 * *k as i64;
        }
        let level = |v: i64, held: &mut i64| {
            // The output has a capacitor in the way, which lets only changes through.
            *held += (v - *held) >> 11;
            ((v - *held) >> 15).clamp(-32768, 32767) as i16
        };
        let out = [level(l, &mut self.held.0), level(r, &mut self.held.1)];
        if self.output.len() < RATE as usize * 8 {
            self.output.extend(out);
        }
    }

    pub fn write(&mut self, now: u64, a: u32, v: u8) {
        self.run(now);
        self.psg.write(a, v);
    }
    pub fn set_speech(&mut self, now: u64, v: i32) {
        if v != self.speech {
            self.run(now);
            self.speech = v;
        }
    }
    pub fn set_disc(&mut self, now: u64, v: (i32, i32)) {
        if v != self.disc {
            self.run(now);
            self.disc = v;
        }
    }
}

impl Sync for Sound {
    fn sync(&mut self, s: &mut State) {
        self.psg.sync(s);
        self.now.sync(s);
        self.psg_sum.sync(s);
        self.rest_sum.sync(s);
        self.speech.sync(s);
        self.disc.sync(s);
        self.recent.sync(s);
        self.at.sync(s);
        self.between.sync(s);
        self.held.sync(s);
        if s.loading() && (self.at as usize >= TAPS || self.psg.voices.iter().any(|v| v.at > 31 || v.noise_timer == 0)) {
            s.fail();
            self.at = 0;
            self.psg = Psg::default();
        }
    }
}
