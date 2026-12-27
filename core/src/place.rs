//! Addresses, as everything that looks at the machine writes them.
//!
//! The processor's are sixteen bits, and which of the 256 banks of 8K each
//! eighth of them's in changes all the time. So a place says both: `03:4120`
//! is $4120 when bank 3 is there. As a number that's the 21 bits that come
//! out of the MMU, which are what tells one place from another, then the
//! three bits the MMU was given, and then a 1 to say that's what it is. Any
//! number that fits in sixteen bits is wherever the processor sees there now.

pub const PLACE: u32 = 1 << 24;

pub fn at(physical: u32, page: u16) -> u32 {
    PLACE | (page as u32 & 7) << 21 | physical & 0x1F_FFFF
}
/// From a bank and a sixteen-bit address in it.
pub fn new(bank: u8, a: u16) -> u32 {
    at((bank as u32) << 13 | a as u32 & 0x1FFF, a >> 13)
}
pub fn bank(a: u32) -> u8 {
    (a >> 13) as u8
}
/// The sixteen bits the processor has for it.
pub fn logical(a: u32) -> u16 {
    if a & PLACE == 0 { a as u16 } else { ((a >> 21 & 7) << 13 | a & 0x1FFF) as u16 }
}
pub fn text(a: u32) -> String {
    if a & PLACE == 0 && a < 0x1_0000 { format!("${a:04X}") } else { format!("{:02X}:{:04X}", bank(a), logical(a)) }
}
/// `03:4120`; dollar signs are allowed.
pub fn parse(s: &str) -> Option<u32> {
    let (b, a) = s.trim().split_once(':')?;
    let hex = |s: &str, max: usize| {
        let s = s.trim().trim_start_matches('$');
        (!s.is_empty() && s.len() <= max).then(|| u32::from_str_radix(s, 16).ok()).flatten()
    };
    Some(new(hex(b, 2)? as u8, hex(a, 4)? as u16))
}
