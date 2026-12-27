//! The HuC6280: a 65C02 with an MMU, block moves and two speeds. Every cycle
//! it takes is one call to the bus, in the order the chip makes them.

use crate::sync_fields;

pub const C: u8 = 1;
pub const Z: u8 = 2;
pub const I: u8 = 4;
pub const D: u8 = 8;
pub const B: u8 = 0x10;
/// The next instruction works on zero page instead of the accumulator.
pub const T: u8 = 0x20;
pub const V: u8 = 0x40;
pub const N: u8 = 0x80;

/// Interrupts, as the interrupt controller has them.
pub const IRQ2: u8 = 1;
pub const IRQ1: u8 = 2;
pub const TIMER: u8 = 4;

/// Where zero page and the stack are.
const ZERO: u16 = 0x2000;
const STACK: u16 = 0x2100;

/// What it's plugged into. Addresses are the 21 bits that come out of the
/// MMU, and everything takes one cycle.
pub trait Bus {
    fn read(&mut self, a: u32) -> u8;
    fn write(&mut self, a: u32, v: u8);
    fn idle(&mut self);
    /// The next byte of an instruction.
    fn fetch(&mut self, a: u32) -> u8 {
        self.read(a)
    }
    /// ST0, ST1 and ST2, which have a way to the video chip of their own.
    fn video(&mut self, register: u8, v: u8);
    fn slow(&mut self, slow: bool);
    /// The interrupts there were as the last cycle began.
    fn interrupts(&self) -> u8;
    /// Whether the timer's still asking.
    fn timer(&self) -> bool;
}

#[derive(Clone, Default)]
pub struct Cpu {
    pub a: u8,
    pub x: u8,
    pub y: u8,
    pub s: u8,
    pub p: u8,
    pub pc: u16,
    pub mpr: [u8; 8],
    /// What TMA gives if it's asked for none of them.
    pub mpr_last: u8,
    /// An interrupt that'll be taken before the next instruction.
    pub take: u8,

    // For the debugger.
    pub instructions: u64,
    pub interrupts: u64,
    /// What the last interrupt was, or 0 for a BRK.
    pub last: u8,
}
sync_fields!(Cpu { a, x, y, s, p, pc, mpr, mpr_last, take, instructions, interrupts, last });

impl Cpu {
    /// As it is when it's switched on. (Only the last bank's certain.)
    pub fn reset(&mut self, bus: &mut impl Bus) {
        self.p = I;
        self.take = 0;
        self.mpr[7] = 0;
        bus.slow(true);
        self.pc = self.word(bus, 0xFFFE);
    }

    /// Where an address is once it's been through the MMU.
    #[inline(always)]
    pub fn physical(&self, a: u16) -> u32 {
        (self.mpr[(a >> 13) as usize] as u32) << 13 | (a & 0x1FFF) as u32
    }

    #[inline(always)]
    fn read(&mut self, bus: &mut impl Bus, a: u16) -> u8 {
        bus.read(self.physical(a))
    }
    #[inline(always)]
    fn write(&mut self, bus: &mut impl Bus, a: u16, v: u8) {
        bus.write(self.physical(a), v)
    }
    fn word(&mut self, bus: &mut impl Bus, a: u16) -> u16 {
        let l = self.read(bus, a);
        l as u16 | (self.read(bus, a.wrapping_add(1)) as u16) << 8
    }
    #[inline(always)]
    fn next(&mut self, bus: &mut impl Bus) -> u8 {
        let v = bus.fetch(self.physical(self.pc));
        self.pc = self.pc.wrapping_add(1);
        v
    }
    #[inline(always)]
    fn next_word(&mut self, bus: &mut impl Bus) -> u16 {
        let l = self.next(bus);
        l as u16 | (self.next(bus) as u16) << 8
    }
    fn push(&mut self, bus: &mut impl Bus, v: u8) {
        self.write(bus, STACK | self.s as u16, v);
        self.s = self.s.wrapping_sub(1);
    }
    fn pop(&mut self, bus: &mut impl Bus) -> u8 {
        self.s = self.s.wrapping_add(1);
        self.read(bus, STACK | self.s as u16)
    }

    #[inline(always)]
    fn flag(&mut self, f: u8, on: bool) {
        self.p = if on { self.p | f } else { self.p & !f };
    }
    #[inline(always)]
    fn nz(&mut self, v: u8) -> u8 {
        self.p = self.p & !(N | Z) | v & N | ((v == 0) as u8) << 1;
        v
    }
    /// The top two bits as they are, and whether it's nothing.
    fn nvz(&mut self, v: u8, zero: u8) {
        self.p = self.p & !(N | V | Z) | v & (N | V) | ((zero == 0) as u8) << 1;
    }

    fn pointer(&mut self, bus: &mut impl Bus, at: u8) -> u16 {
        bus.idle();
        let l = self.read(bus, ZERO | at as u16);
        let h = self.read(bus, ZERO | at.wrapping_add(1) as u16);
        bus.idle();
        l as u16 | (h as u16) << 8
    }
    fn zero(&mut self, bus: &mut impl Bus, by: u8) -> u16 {
        let a = self.next(bus).wrapping_add(by);
        bus.idle();
        ZERO | a as u16
    }
    fn absolute(&mut self, bus: &mut impl Bus, by: u8) -> u16 {
        let a = self.next_word(bus).wrapping_add(by as u16);
        bus.idle();
        a
    }

    /// Where most instructions work, by the low five bits of what they are.
    #[inline(always)]
    fn place(&mut self, bus: &mut impl Bus, op: u8) -> u16 {
        match op & 0x1F {
            0x01 => {
                let z = self.next(bus).wrapping_add(self.x);
                self.pointer(bus, z)
            }
            0x11 => {
                let z = self.next(bus);
                self.pointer(bus, z).wrapping_add(self.y as u16)
            }
            0x12 => {
                let z = self.next(bus);
                self.pointer(bus, z)
            }
            0x04..=0x07 | 0x17 => self.zero(bus, 0),
            0x14..=0x16 => self.zero(bus, self.x),
            0x0C..=0x0E => self.absolute(bus, 0),
            0x19 => self.absolute(bus, self.y),
            _ => self.absolute(bus, self.x),
        }
    }
    #[inline(always)]
    fn value(&mut self, bus: &mut impl Bus, op: u8) -> u8 {
        if op & 0x1F == 9 {
            return self.next(bus);
        }
        let a = self.place(bus, op);
        self.read(bus, a)
    }

    /// Adds, to whichever `m` is; and gives what comes of it.
    fn add(&mut self, m: u8, v: u8, take: bool) -> u8 {
        let carry = (self.p & C) as u16;
        let (m, w) = (m as u16, v as u16);
        let r = if self.p & D != 0 {
            if take {
                let w = v as i32 ^ 0xFF;
                let (m, borrow) = (m as i32, 1 - carry as i32);
                let mut l = (m & 15) - (w & 15) - borrow;
                let mut h = (m >> 4) - (w >> 4);
                if l < 0 {
                    l -= 6;
                    h -= 1;
                }
                let on = h >= 0;
                if !on {
                    h -= 6;
                }
                (h << 4) as u16 & 0xF0 | l as u16 & 15 | (on as u16) << 8
            } else {
                let mut l = (m & 15) + (w & 15) + carry;
                if l > 9 {
                    l += 6;
                }
                let mut h = (m >> 4) + (w >> 4) + (l > 15) as u16;
                if h > 9 {
                    h += 6;
                }
                h << 4 & 0xF0 | l & 15 | ((h > 15) as u16) << 8
            }
        } else {
            let r = m + w + carry;
            self.flag(V, !(m ^ w) & (m ^ r) & 0x80 != 0);
            r
        };
        self.flag(C, r > 0xFF);
        self.nz(r as u8)
    }
    fn compare(&mut self, r: u8, v: u8) {
        self.flag(C, r >= v);
        self.nz(r.wrapping_sub(v));
    }
    /// ASL, ROL, LSR and ROR, by the top three bits of what they are.
    fn shift(&mut self, op: u8, v: u8) -> u8 {
        let c = self.p & C;
        let (r, out) = match op >> 5 {
            0 => (v << 1, v >> 7),
            1 => (v << 1 | c, v >> 7),
            2 => (v >> 1, v & 1),
            _ => (v >> 1 | c << 7, v & 1),
        };
        self.p = self.p & !C | out;
        self.nz(r)
    }
    /// Changes a byte of memory.
    #[inline(always)]
    fn change(&mut self, bus: &mut impl Bus, a: u16, f: impl FnOnce(&mut Self, u8) -> u8) {
        let v = self.read(bus, a);
        bus.idle();
        let v = f(self, v);
        self.write(bus, a, v);
    }
    #[inline(always)]
    fn branch(&mut self, bus: &mut impl Bus, on: bool) {
        let by = self.next(bus) as i8;
        if on {
            bus.idle();
            bus.idle();
            self.pc = self.pc.wrapping_add(by as u16);
        }
    }

    fn block(&mut self, bus: &mut impl Bus, op: u8) {
        bus.idle();
        bus.idle();
        for v in [self.y, self.a, self.x] {
            self.push(bus, v);
        }
        let (from, to, count) = (self.next_word(bus), self.next_word(bus), self.next_word(bus));
        bus.idle();
        for i in 0..if count == 0 { 0x1_0000 } else { count as u32 } {
            let (along, other) = (i as u16, i as u16 & 1);
            let (from, to) = match op {
                0x73 => (from.wrapping_add(along), to.wrapping_add(along)),
                0xC3 => (from.wrapping_sub(along), to.wrapping_sub(along)),
                0xD3 => (from.wrapping_add(along), to),
                0xE3 => (from.wrapping_add(along), to.wrapping_add(other)),
                _ => (from.wrapping_add(other), to.wrapping_add(along)),
            };
            bus.idle();
            let v = self.read(bus, from);
            bus.idle();
            self.write(bus, to, v);
            bus.idle();
            bus.idle();
        }
        bus.idle();
        self.x = self.pop(bus);
        self.a = self.pop(bus);
        self.y = self.pop(bus);
    }

    fn vector(&mut self, bus: &mut impl Bus, at: u16, p: u8) {
        for v in [(self.pc >> 8) as u8, self.pc as u8, p] {
            self.push(bus, v);
        }
        self.p = self.p & !(D | T) | I;
        self.pc = self.word(bus, at);
        bus.idle();
        self.interrupts += 1;
    }

    /// One instruction; or an interrupt, if there's one waiting.
    #[inline(always)]
    pub fn step(&mut self, bus: &mut impl Bus) {
        if self.take != 0 {
            let which = std::mem::take(&mut self.take);
            bus.idle();
            bus.idle();
            self.last = which;
            let at = match which { TIMER => 0xFFFA, IRQ1 => 0xFFF8, _ => 0xFFF6 };
            return self.vector(bus, at, self.p & !B);
        }
        self.instructions += 1;
        let masked = self.run(bus) & I != 0;
        let now = bus.interrupts();
        if now != 0 && !masked {
            self.take = if now & TIMER != 0 && bus.timer() { TIMER } else { now & IRQ1 | if now & IRQ1 == 0 { now & IRQ2 } else { 0 } };
        }
    }

    /// Gives the flags as they were when it was last able to notice an interrupt.
    #[inline(always)]
    fn run(&mut self, bus: &mut impl Bus) -> u8 {
        let zero_page = self.p & T != 0;
        self.p &= !T;
        let op = self.next(bus);
        match op {
            // Loading and storing
            0xA9 | 0xA5 | 0xB5 | 0xA1 | 0xB1 | 0xB2 | 0xAD | 0xBD | 0xB9 => {
                let v = self.value(bus, op);
                self.a = self.nz(v);
            }
            0xA0 | 0xA2 | 0xC0 | 0xE0 => {
                let v = self.next(bus);
                match op {
                    0xA0 => self.y = self.nz(v),
                    0xA2 => self.x = self.nz(v),
                    0xC0 => self.compare(self.y, v),
                    _ => self.compare(self.x, v),
                }
            }
            0xA4 | 0xB4 | 0xAC | 0xBC => {
                let v = self.value(bus, op);
                self.y = self.nz(v);
            }
            0xA6 | 0xAE => {
                let v = self.value(bus, op);
                self.x = self.nz(v);
            }
            0xB6 | 0xBE => {
                let a = if op == 0xB6 { self.zero(bus, self.y) } else { self.absolute(bus, self.y) };
                let v = self.read(bus, a);
                self.x = self.nz(v);
            }
            0x85 | 0x95 | 0x81 | 0x91 | 0x92 | 0x8D | 0x9D | 0x99 => {
                let a = self.place(bus, op);
                self.write(bus, a, self.a);
            }
            0x84 | 0x94 | 0x8C => {
                let a = self.place(bus, op);
                self.write(bus, a, self.y);
            }
            0x86 | 0x8E => {
                let a = self.place(bus, op);
                self.write(bus, a, self.x);
            }
            0x96 => {
                let a = self.zero(bus, self.y);
                self.write(bus, a, self.x);
            }
            0x64 | 0x74 | 0x9C | 0x9E => {
                let a = if op == 0x9C { self.absolute(bus, 0) } else { self.place(bus, op) };
                self.write(bus, a, 0);
            }

            // Sums
            _ if op & 3 == 1 && op < 0x80 || op & 0x1F == 0x12 && op < 0x80 => {
                let v = self.value(bus, op);
                let m = if zero_page {
                    let m = self.read(bus, ZERO | self.x as u16);
                    bus.idle();
                    m
                } else {
                    self.a
                };
                let r = match op >> 5 {
                    0 => self.nz(m | v),
                    1 => self.nz(m & v),
                    2 => self.nz(m ^ v),
                    _ => {
                        if self.p & D != 0 {
                            bus.idle();
                        }
                        self.add(m, v, false)
                    }
                };
                if zero_page { self.write(bus, ZERO | self.x as u16, r) } else { self.a = r }
            }
            0xE9 | 0xE5 | 0xF5 | 0xE1 | 0xF1 | 0xF2 | 0xED | 0xFD | 0xF9 => {
                let v = self.value(bus, op);
                if self.p & D != 0 {
                    bus.idle();
                }
                self.a = self.add(self.a, !v, true);
            }
            0xC9 | 0xC5 | 0xD5 | 0xC1 | 0xD1 | 0xD2 | 0xCD | 0xDD | 0xD9 => {
                let v = self.value(bus, op);
                self.compare(self.a, v);
            }
            0xC4 | 0xCC => {
                let v = self.value(bus, op);
                self.compare(self.y, v);
            }
            0xE4 | 0xEC => {
                let v = self.value(bus, op);
                self.compare(self.x, v);
            }
            0x89 | 0x24 | 0x34 | 0x2C | 0x3C => {
                let v = self.value(bus, op);
                self.nvz(v, v & self.a);
            }
            0x04 | 0x0C | 0x14 | 0x1C => {
                let a = if op & 8 == 0 { self.zero(bus, 0) } else { self.absolute(bus, 0) };
                self.change(bus, a, |c, v| {
                    let r = if op & 0x10 == 0 { v | c.a } else { v & !c.a };
                    c.nvz(v, v & c.a);
                    r
                });
            }
            0x83 | 0x93 | 0xA3 | 0xB3 => {
                let test = self.next(bus);
                let by = if op & 0x20 != 0 { self.x } else { 0 };
                let a = if op & 0x10 == 0 { self.zero(bus, by) } else { self.absolute(bus, by) };
                bus.idle();
                let v = self.read(bus, a);
                bus.idle();
                self.nvz(v, v & test);
            }
            0x06 | 0x16 | 0x0E | 0x1E | 0x26 | 0x36 | 0x2E | 0x3E | 0x46 | 0x56 | 0x4E | 0x5E | 0x66 | 0x76 | 0x6E | 0x7E => {
                let a = self.place(bus, op);
                self.change(bus, a, |c, v| c.shift(op, v));
            }
            0xC6 | 0xD6 | 0xCE | 0xDE => {
                let a = self.place(bus, op);
                self.change(bus, a, |c, v| c.nz(v.wrapping_sub(1)));
            }
            0xE6 | 0xF6 | 0xEE | 0xFE => {
                let a = self.place(bus, op);
                self.change(bus, a, |c, v| c.nz(v.wrapping_add(1)));
            }
            // RMB and SMB
            _ if op & 15 == 7 => {
                let a = self.zero(bus, 0);
                let v = self.read(bus, a);
                bus.idle();
                bus.idle();
                let bit = 1 << (op >> 4 & 7);
                self.write(bus, a, if op & 0x80 != 0 { v | bit } else { v & !bit });
            }

            // Going elsewhere
            0x10 => self.branch(bus, self.p & N == 0),
            0x30 => self.branch(bus, self.p & N != 0),
            0x50 => self.branch(bus, self.p & V == 0),
            0x70 => self.branch(bus, self.p & V != 0),
            0x90 => self.branch(bus, self.p & C == 0),
            0xB0 => self.branch(bus, self.p & C != 0),
            0xD0 => self.branch(bus, self.p & Z == 0),
            0xF0 => self.branch(bus, self.p & Z != 0),
            0x80 => self.branch(bus, true),
            // BBR and BBS
            _ if op & 15 == 15 => {
                let z = self.next(bus);
                bus.idle();
                let by = self.next(bus) as i8;
                bus.idle();
                let v = self.read(bus, ZERO | z as u16);
                if v >> (op >> 4 & 7) & 1 == op >> 7 {
                    bus.idle();
                    bus.idle();
                    self.pc = self.pc.wrapping_add(by as u16);
                }
            }
            0x4C => self.pc = self.absolute(bus, 0),
            0x6C | 0x7C => {
                let a = self.absolute(bus, if op == 0x7C { self.x } else { 0 });
                self.pc = self.word(bus, a);
                bus.idle();
            }
            0x20 => {
                let l = self.next(bus);
                bus.idle();
                self.push(bus, (self.pc >> 8) as u8);
                self.push(bus, self.pc as u8);
                let h = self.next(bus);
                bus.idle();
                self.pc = l as u16 | (h as u16) << 8;
            }
            0x44 => {
                let by = self.next(bus) as i8;
                bus.idle();
                let back = self.pc.wrapping_sub(1);
                self.push(bus, (back >> 8) as u8);
                self.push(bus, back as u8);
                for _ in 0..3 {
                    bus.idle();
                }
                self.pc = self.pc.wrapping_add(by as u16);
            }
            0x60 => {
                bus.idle();
                bus.idle();
                let l = self.pop(bus);
                let h = self.pop(bus);
                bus.idle();
                bus.idle();
                self.pc = (l as u16 | (h as u16) << 8).wrapping_add(1);
            }
            0x40 => {
                bus.idle();
                bus.idle();
                self.p = self.pop(bus) & !B;
                let l = self.pop(bus);
                self.pc = l as u16 | (self.pop(bus) as u16) << 8;
                bus.idle();
            }
            0x00 => {
                self.next(bus);
                self.last = 0;
                self.vector(bus, 0xFFF6, self.p | B);
            }

            // The stack
            0x48 | 0x5A | 0xDA | 0x08 => {
                bus.idle();
                self.push(bus, match op { 0x48 => self.a, 0x5A => self.y, 0xDA => self.x, _ => self.p | B });
            }
            0x68 | 0x7A | 0xFA | 0x28 => {
                bus.idle();
                bus.idle();
                let was = self.p;
                let v = self.pop(bus);
                match op {
                    0x68 => self.a = self.nz(v),
                    0x7A => self.y = self.nz(v),
                    0xFA => self.x = self.nz(v),
                    _ => {
                        self.p = v & !B;
                        return was;
                    }
                }
            }

            // The MMU, the video chip and moving blocks
            0x43 => {
                let which = self.next(bus);
                bus.idle();
                bus.idle();
                if which != 0 {
                    self.mpr_last = (0..8).filter(|i| which >> i & 1 != 0).fold(0, |v, i| v | self.mpr[i]);
                }
                self.a = self.mpr_last;
            }
            0x53 => {
                let which = self.next(bus);
                for _ in 0..3 {
                    bus.idle();
                }
                if which != 0 {
                    self.mpr_last = self.a;
                    (0..8).filter(|i| which >> i & 1 != 0).for_each(|i| self.mpr[i] = self.a);
                }
            }
            0x03 | 0x13 | 0x23 => {
                let v = self.next(bus);
                bus.idle();
                bus.video(match op { 0x03 => 0, 0x13 => 2, _ => 3 }, v);
            }
            0x73 | 0xC3 | 0xD3 | 0xE3 | 0xF3 => self.block(bus, op),

            // Everything that's one byte long
            _ => {
                bus.idle();
                let was = self.p;
                match op {
                    0x0A | 0x2A | 0x4A | 0x6A => self.a = self.shift(op, self.a),
                    0x1A => self.a = self.nz(self.a.wrapping_add(1)),
                    0x3A => self.a = self.nz(self.a.wrapping_sub(1)),
                    0xE8 => self.x = self.nz(self.x.wrapping_add(1)),
                    0xCA => self.x = self.nz(self.x.wrapping_sub(1)),
                    0xC8 => self.y = self.nz(self.y.wrapping_add(1)),
                    0x88 => self.y = self.nz(self.y.wrapping_sub(1)),
                    0xAA => self.x = self.nz(self.a),
                    0xA8 => self.y = self.nz(self.a),
                    0xBA => self.x = self.nz(self.s),
                    0x8A => self.a = self.nz(self.x),
                    0x98 => self.a = self.nz(self.y),
                    0x9A => self.s = self.x,
                    0x62 => self.a = 0,
                    0x82 => self.x = 0,
                    0xC2 => self.y = 0,
                    0x02 | 0x22 | 0x42 => {
                        bus.idle();
                        match op {
                            0x02 => std::mem::swap(&mut self.x, &mut self.y),
                            0x22 => std::mem::swap(&mut self.a, &mut self.x),
                            _ => std::mem::swap(&mut self.a, &mut self.y),
                        }
                    }
                    0x54 | 0xD4 => {
                        // (The last of its cycles is at the new speed.)
                        bus.slow(op == 0x54);
                        bus.idle();
                    }
                    0x18 => self.p &= !C,
                    0x38 => self.p |= C,
                    0xB8 => self.p &= !V,
                    0xD8 => self.p &= !D,
                    0xF8 => self.p |= D,
                    0xF4 => self.p |= T,
                    0x58 => self.p &= !I,
                    0x78 => self.p |= I,
                    _ => {}
                }
                return was;
            }
        }
        self.p
    }
}
