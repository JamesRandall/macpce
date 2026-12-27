//! The HuC6280's instructions, as text: the way PCEAS has them, with `<` for the zero page.

use crate::cpu::{Cpu, T};
use crate::isa::{mode, name, Mode};
use crate::place;

pub struct Instruction {
    pub bytes: Vec<u8>,
    pub text: String,
    /// Where it goes to, if it's a jump, branch or call that says.
    pub target: Option<u32>,
    pub is_call: bool,
}
impl Instruction {
    pub fn length(&self) -> u32 {
        self.bytes.len() as u32
    }
}

/// What's in each eighth of what the processor sees.
pub type Map = [u8; 8];

/// Something's place, when that's what's where.
pub fn seen(map: &Map, a: u16) -> u32 {
    place::new(map[a as usize >> 13], a)
}
/// The map there must be for code to be somewhere: as it is, but with that in.
pub fn mapped(map: &Map, at: u32) -> Map {
    let mut m = *map;
    if at & place::PLACE != 0 {
        m[(place::logical(at) >> 13) as usize] = place::bank(at);
    }
    m
}

/// Whether an instruction stops what's after it from being reached.
pub fn ends(op: u8) -> bool {
    matches!(op, 0x40 | 0x60 | 0x4C | 0x6C | 0x7C | 0x80)
}

/// `label` names places.
pub fn disassemble(at: u32, map: &Map, read: &dyn Fn(u32) -> u8, label: &dyn Fn(u32) -> Option<String>) -> Instruction {
    let map = mapped(map, at);
    let pc = place::logical(at);
    let op = read(seen(&map, pc));
    let mode = mode(op);
    let n = mode.size() as u16;
    let bytes: Vec<u8> = (0..=n).map(|i| read(seen(&map, pc.wrapping_add(i)))).collect();
    let word = |i: usize| u16::from_le_bytes([bytes[i], bytes[i + 1]]);
    let name = name(op);
    let mut target = None;
    let abs = |a: u16| label(seen(&map, a)).unwrap_or(format!("${a:04X}"));
    let zero = |v: u8| label(seen(&map, 0x2000 | v as u16)).map_or(format!("<${v:02X}"), |l| format!("<{l}"));
    let mut branch = |i: usize| {
        let to = pc.wrapping_add(n + 1).wrapping_add(bytes[i] as i8 as u16);
        target = Some(seen(&map, to));
        abs(to)
    };
    let args = match mode {
        _ if name.is_empty() => String::new(),
        Mode::Implied | Mode::Accumulator => String::new(),
        // (Which of the eight, when it's just one.)
        Mode::Immediate if matches!(op, 0x43 | 0x53) => if bytes[1].count_ones() == 1 { format!("#{}", bytes[1].trailing_zeros()) } else { format!("#%{:08b}", bytes[1]) },
        Mode::Immediate => format!("#${:02X}", bytes[1]),
        Mode::Zero => zero(bytes[1]),
        Mode::ZeroX => format!("{},x", zero(bytes[1])),
        Mode::ZeroY => format!("{},y", zero(bytes[1])),
        Mode::Indirect => format!("[{}]", zero(bytes[1])),
        Mode::IndirectX => format!("[{},x]", zero(bytes[1])),
        Mode::IndirectY => format!("[{}],y", zero(bytes[1])),
        Mode::Absolute => {
            let a = abs(word(1));
            if matches!(op, 0x20 | 0x4C) {
                target = Some(seen(&map, word(1)));
            }
            a
        }
        Mode::AbsoluteX => format!("{},x", abs(word(1))),
        Mode::AbsoluteY => format!("{},y", abs(word(1))),
        Mode::Jump => format!("[{}]", abs(word(1))),
        Mode::JumpX => format!("[{},x]", abs(word(1))),
        Mode::Relative => branch(1),
        Mode::BitRelative => format!("{},{}", zero(bytes[1]), branch(2)),
        Mode::Block => format!("{},{},${:04X}", abs(word(1)), abs(word(3)), word(5)),
        Mode::TestZero => format!("#${:02X},{}", bytes[1], zero(bytes[2])),
        Mode::TestZeroX => format!("#${:02X},{},x", bytes[1], zero(bytes[2])),
        Mode::TestAbsolute => format!("#${:02X},{}", bytes[1], abs(word(2))),
        Mode::TestAbsoluteX => format!("#${:02X},{},x", bytes[1], abs(word(2))),
    };
    let text = if name.is_empty() { format!("db    ${op:02X}") } else if args.is_empty() { name.into() } else { format!("{name:<5} {args}") };
    Instruction { bytes, text, target, is_call: matches!(op, 0x20 | 0x44) }
}

/// Where the instruction that's about to run gets what it works on; or none, for ones that don't. (A block's is where it's from.)
pub fn address(c: &Cpu, read: &dyn Fn(u32) -> u8) -> Option<u32> {
    let at = |a: u16| place::at(c.physical(a), a >> 13);
    let b = |i: u16| read(at(c.pc.wrapping_add(i)));
    let word = |i: u16| u16::from_le_bytes([b(i), b(i + 1)]);
    let zero = |v: u8| 0x2000 | v as u16;
    let pointer = |v: u8| u16::from_le_bytes([read(at(zero(v))), read(at(zero(v.wrapping_add(1))))]);
    let op = b(0);
    if name(op).is_empty() {
        return None;
    }
    let a = match mode(op) {
        Mode::Zero | Mode::BitRelative => zero(b(1)),
        Mode::ZeroX => zero(b(1).wrapping_add(c.x)),
        Mode::ZeroY => zero(b(1).wrapping_add(c.y)),
        Mode::Indirect => pointer(b(1)),
        Mode::IndirectX => pointer(b(1).wrapping_add(c.x)),
        Mode::IndirectY => pointer(b(1)).wrapping_add(c.y as u16),
        Mode::Absolute if !matches!(op, 0x20 | 0x4C) => word(1),
        Mode::AbsoluteX => word(1).wrapping_add(c.x as u16),
        Mode::AbsoluteY => word(1).wrapping_add(c.y as u16),
        Mode::Block => word(1),
        Mode::TestZero => zero(b(2)),
        Mode::TestZeroX => zero(b(2).wrapping_add(c.x)),
        Mode::TestAbsolute => word(2),
        Mode::TestAbsoluteX => word(2).wrapping_add(c.x as u16),
        // (With T set it's somewhere X says that's added to.)
        _ if c.p & T != 0 => zero(c.x),
        _ => return None,
    };
    Some(at(a))
}
