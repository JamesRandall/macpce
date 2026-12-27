//! The HuC6280's instructions: what each is called and how it finds what it works on.

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode {
    Implied,
    Accumulator,
    Immediate,
    Zero,
    ZeroX,
    ZeroY,
    /// (zp)
    Indirect,
    /// (zp,X)
    IndirectX,
    /// (zp),Y
    IndirectY,
    Absolute,
    AbsoluteX,
    AbsoluteY,
    /// (abs), and (abs,X): only for JMP.
    Jump,
    JumpX,
    Relative,
    /// A bit of a zero page byte, and where to go: BBR and BBS.
    BitRelative,
    /// From, to and how many.
    Block,
    /// TST's: what to test with, and where.
    TestZero,
    TestZeroX,
    TestAbsolute,
    TestAbsoluteX,
}
use Mode::*;

impl Mode {
    /// Bytes after the opcode.
    pub fn size(self) -> u32 {
        match self {
            Implied | Accumulator => 0,
            Immediate | Zero | ZeroX | ZeroY | Indirect | IndirectX | IndirectY | Relative => 1,
            Absolute | AbsoluteX | AbsoluteY | Jump | JumpX | BitRelative | TestZero | TestZeroX => 2,
            TestAbsolute | TestAbsoluteX => 3,
            Block => 6,
        }
    }
}

const NAMES: &str = "\
brk ora sxy st0 tsb ora asl rmb0 php ora asl - tsb ora asl bbr0 bpl ora ora st1 trb ora asl rmb1 clc ora inc - trb ora asl bbr1 \
jsr and sax st2 bit and rol rmb2 plp and rol - bit and rol bbr2 bmi and and - bit and rol rmb3 sec and dec - bit and rol bbr3 \
rti eor say tma bsr eor lsr rmb4 pha eor lsr - jmp eor lsr bbr4 bvc eor eor tam csl eor lsr rmb5 cli eor phy - - eor lsr bbr5 \
rts adc cla - stz adc ror rmb6 pla adc ror - jmp adc ror bbr6 bvs adc adc tii stz adc ror rmb7 sei adc ply - jmp adc ror bbr7 \
bra sta clx tst sty sta stx smb0 dey bit txa - sty sta stx bbs0 bcc sta sta tst sty sta stx smb1 tya sta txs - stz sta stz bbs1 \
ldy lda ldx tst ldy lda ldx smb2 tay lda tax - ldy lda ldx bbs2 bcs lda lda tst ldy lda ldx smb3 clv lda tsx - ldy lda ldx bbs3 \
cpy cmp cly tdd cpy cmp dec smb4 iny cmp dex - cpy cmp dec bbs4 bne cmp cmp tin csh cmp dec smb5 cld cmp phx - - cmp dec bbs5 \
cpx sbc - tia cpx sbc inc smb6 inx sbc nop - cpx sbc inc bbs6 beq sbc sbc tai set sbc inc smb7 sed sbc plx - - sbc inc bbs7";

/// Its name; or nothing, for one that isn't an instruction. (They all do nothing.)
pub fn name(op: u8) -> &'static str {
    static T: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
    match T.get_or_init(|| NAMES.split(' ').collect())[op as usize] {
        "-" => "",
        n => n,
    }
}

pub const fn mode(op: u8) -> Mode {
    match op {
        0x44 | 0x80 => return Relative,
        0x00 | 0x03 | 0x13 | 0x23 | 0x43 | 0x53 | 0xA0 | 0xA2 | 0xC0 | 0xE0 => return Immediate,
        0x20 => return Absolute,
        0x14 | 0x64 => return Zero,
        0x1C | 0x9C => return Absolute,
        0x54 | 0xD4 | 0xF4 | 0x5C | 0xDC | 0xFC => return Implied,
        0x6C => return Jump,
        0x7C => return JumpX,
        0x73 | 0xC3 | 0xD3 | 0xE3 | 0xF3 => return Block,
        0x83 => return TestZero,
        0xA3 => return TestZeroX,
        0x93 => return TestAbsolute,
        0xB3 => return TestAbsoluteX,
        0x96 | 0xB6 => return ZeroY,
        0xBE => return AbsoluteY,
        0x0A | 0x1A | 0x2A | 0x3A | 0x4A | 0x6A => return Accumulator,
        _ => {}
    }
    let odd = op >> 4 & 1 != 0;
    match op & 15 {
        0 if odd => Relative,
        1 => if odd { IndirectY } else { IndirectX },
        2 if odd => Indirect,
        4..=6 => if odd { ZeroX } else { Zero },
        7 => Zero,
        9 => if odd { AbsoluteY } else { Immediate },
        12..=14 => if odd { AbsoluteX } else { Absolute },
        15 => BitRelative,
        _ => Implied,
    }
}
