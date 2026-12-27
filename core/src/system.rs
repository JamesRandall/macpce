//! Our own System Card, for discs that come without needing a real one: see
//! resources/card/Card.asm.

use std::sync::OnceLock;

pub const SOURCE: &str = concat!(include_str!("../../resources/card/Card.asm"), include_str!("../../resources/programs/lib/font.inc"));

pub fn rom() -> &'static [u8] {
    static ROM: OnceLock<Vec<u8>> = OnceLock::new();
    ROM.get_or_init(|| {
        let p = crate::asm::assemble(SOURCE, "Card.asm", crate::place::new(0, 0xE000), false, &crate::expr::Nothing).expect("our own System Card");
        let mut r = p.rom().unwrap();
        r.resize(0x4_0000, 0xFF);
        r
    })
}

#[cfg(test)]
#[test]
fn it_assembles() {
    assert_eq!(rom()[0], 0x4C);
    assert_eq!(rom()[0x1FF4..0x1FF6], [3, 0x80]);
}
