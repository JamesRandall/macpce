//! What's plugged into the port at the front: pads with two buttons or six,
//! the mouse, and a tap that makes it five ports.

use crate::sync_fields;

/// In the order of the bits in `Port::buttons`.
pub const BUTTONS: [&str; 12] = ["up", "right", "down", "left", "i", "ii", "select", "run", "iii", "iv", "v", "vi"];
/// `Port::kind`s.
pub const PORTS: [&str; 4] = ["none", "pad", "mouse", "pad6"];
pub const PAD: u8 = 1;
pub const MOUSE: u8 = 2;
pub const PAD6: u8 = 3;
/// A mouse's buttons, in `Port::buttons`.
pub const MOUSE_BUTTONS: [&str; 4] = ["left", "right", "select", "run"];

/// How long a mouse waits before it takes a scan to be the first of four again: about a millisecond.
const FORGET: u64 = 25_000;

#[derive(Clone, Default)]
pub struct Port {
    pub kind: u8,
    pub buttons: u16,
    /// How far a mouse has moved that nobody's asked about yet.
    pub dx: i16,
    pub dy: i16,
    /// How many times it's been asked, and when it last was.
    step: u8,
    at: u64,
    moved: (i8, i8),
}
sync_fields!(Port { kind, buttons, dx, dy, step, at, moved });

impl Port {
    pub fn new(kind: u8) -> Port {
        Port { kind, ..Default::default() }
    }
    pub fn plug(&mut self, kind: u8) {
        *self = Port::new(kind);
    }

    /// It's being asked again from the start.
    fn asked(&mut self, now: u64) {
        self.step = if self.kind == MOUSE && now > self.at + FORGET { 0 } else { (self.step + 1) & 3 };
        self.at = now;
        if self.kind == MOUSE && self.step == 0 {
            // (Left and up are what it counts as more.)
            let take = |d: &mut i16| {
                let n = (*d).clamp(-127, 127);
                *d -= n;
                -n as i8
            };
            self.moved = (take(&mut self.dx), take(&mut self.dy));
        }
    }

    /// Four lines, which are low for what's held: directions or buttons.
    fn lines(&self, directions: bool) -> u8 {
        let b = self.buttons;
        let v = match (self.kind, directions) {
            (PAD6, true) if self.step & 1 != 0 => 0xF,
            (PAD6, false) if self.step & 1 != 0 => b >> 8,
            (PAD | PAD6, true) => b,
            (PAD | PAD6, false) => b >> 4,
            (MOUSE, false) => b,
            (MOUSE, true) => return [self.moved.0 as u8 >> 4, self.moved.0 as u8, self.moved.1 as u8 >> 4, self.moved.1 as u8][self.step as usize & 3] & 15,
            _ => 0,
        };
        !v as u8 & 15
    }
}

/// The one port there is.
#[derive(Clone)]
pub struct Pads {
    pub ports: [Port; 5],
    select: bool,
    clear: bool,
    which: u8,
}
sync_fields!(Pads { ports, select, clear, which });

impl Default for Pads {
    fn default() -> Pads {
        Pads { ports: std::array::from_fn(|i| Port::new((i == 0) as u8)), select: false, clear: false, which: 0 }
    }
}

impl Pads {
    /// There's a tap if there's anything to go in it.
    pub fn tap(&self) -> bool {
        self.ports[1..].iter().any(|p| p.kind != 0)
    }

    pub fn write(&mut self, now: u64, v: u8) {
        let (select, clear) = (v & 1 != 0, v & 2 != 0);
        let (rose, cleared) = (select && !self.select, clear && !self.clear);
        (self.select, self.clear) = (select, clear);
        if self.tap() {
            if cleared && select {
                self.which = 0;
                self.ports[0].asked(now);
            } else if rose && !clear && self.which < 5 {
                self.which += 1;
                if let Some(p) = self.ports.get_mut(self.which as usize) {
                    p.asked(now);
                }
            }
        } else {
            self.which = 0;
            if rose {
                self.ports[0].asked(now);
            }
        }
    }

    pub fn read(&self) -> u8 {
        if self.clear {
            return 0;
        }
        // (After the last of its ports the tap says everything's held, which is how to tell it's there.)
        self.ports.get(self.which as usize).map_or(0, |p| p.lines(self.select))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The way programs do: directions in the high half, held ones as 1.
    fn scan(p: &mut Pads, now: u64, n: usize) -> Vec<u8> {
        p.write(now, 1);
        p.write(now, 3);
        (0..n).map(|_| {
            p.write(now, 1);
            let d = p.read();
            p.write(now, 0);
            !(d << 4 | p.read())
        }).collect()
    }

    #[test]
    fn five_pads() {
        let mut p = Pads::default();
        p.ports[0].buttons = 0x81;
        assert_eq!(scan(&mut p, 0, 1), [0x18]);
        for i in 0..5 {
            p.ports[i] = Port::new(PAD);
            p.ports[i].buttons = 1 << i;
        }
        for t in 1..3 {
            assert_eq!(scan(&mut p, t, 6), [0x10, 0x20, 0x40, 0x80, 0x01, 0xFF]);
        }
        p.ports[3].plug(0);
        assert_eq!(scan(&mut p, 5, 5), [0x10, 0x20, 0x40, 0, 0x01]);
    }

    #[test]
    fn six_buttons() {
        for tap in [false, true] {
            let mut p = Pads::default();
            p.ports[0] = Port::new(PAD6);
            p.ports[1].kind = tap as u8;
            p.ports[0].buttons = 0x912;
            let mut got = [scan(&mut p, 0, 1)[0], scan(&mut p, 1, 1)[0]];
            // Every other time it holds all four directions, which nobody can, and the rest of its buttons.
            got.sort();
            assert_eq!(got, [0x21, 0xF9]);
let again = [scan(&mut p, 2, 1)[0], scan(&mut p, 3, 1)[0]];
            assert!(again == [0x21, 0xF9] || again == [0xF9, 0x21]);
        }
    }

    #[test]
    fn mouse() {
        let mut p = Pads::default();
        p.ports[0] = Port::new(MOUSE);
        (p.ports[0].dx, p.ports[0].dy, p.ports[0].buttons) = (-0x25, 3, 1);
        let t = 1_000_000;
        let got: Vec<u8> = (0..4).map(|i| scan(&mut p, t + i * 1000, 1)[0]).collect();
        // Left's more to it, and so is up.
        assert_eq!(got.iter().map(|v| !v >> 4 & 15).collect::<Vec<_>>(), [2, 5, 0xF, 0xD]);
        assert!(got.iter().all(|v| v & 15 == 1));
        // And that's all it's moved.
        assert_eq!(scan(&mut p, t * 2, 1)[0] >> 4, 15);
    }
}
