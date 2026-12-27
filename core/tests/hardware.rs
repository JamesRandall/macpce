//! Timing, against what John Brandwood measured on real consoles (the notes
//! are in the HuC toolkit, `examples/asm/elmer/doc/pcengine-notes.txt`).
//! Some of it's measured with the same programs: set PCE_HARDWARE to that
//! `elmer` folder. (They're under the Boost licence.)

use pce_core::vdc::{Beam, Vdc, LINE};
use pce_core::{cart::Cart, Console, Setup, Stop};
use std::path::Path;
use std::sync::Arc;

fn boot(name: &str) -> Option<Console> {
    let Ok(dir) = std::env::var("PCE_HARDWARE") else {
        println!("PCE_HARDWARE isn’t set: skipped");
        return None;
    };
    let c = Cart::open(&Path::new(&dir).join(name), None).unwrap();
    let mut c = Console::new(Arc::new(c), Setup::default());
    frames(&mut c, 120);
    Some(c)
}
fn frames(c: &mut Console, n: u32) {
    for _ in 0..n {
        while c.run(u64::MAX) != Stop::Frame {}
        c.settle();
        c.board.sound.output.clear();
    }
}
fn press(c: &mut Console, button: &str) {
    c.board.pads.ports[0].buttons = pce_core::console::buttons(&[button]).unwrap();
    frames(c, 3);
    c.board.pads.ports[0].buttons = 0;
    frames(c, 3);
}
/// What's written on the screen: these programs put ASCII straight after their sprites.
fn text(c: &Console) -> Vec<String> {
    (0..32).map(|y| (0..64).map(|x| (c.board.video.chips[0].vram[y * 64 + x] & 0xFFF).wrapping_sub(0x80) as u8 as char).map(|c| if (' '..='~').contains(&c) { c } else { ' ' }).collect()).collect()
}
fn numbers(c: &Console) -> Vec<i32> {
    text(c).iter().filter_map(|l| l.split_once('=').filter(|x| x.0.contains("end") || x.0.contains("VBLANK") || x.0.contains("SATB and"))).filter_map(|x| x.1.trim().split(' ').next()?.parse().ok()).collect()
}

#[test]
fn dma() {
    let Some(mut c) = boot("rom-bare-dmatest/dmatest.pce") else { return };
    // Cycles from a raster interrupt to: vblank, sprites copied, and copies of 128, 256 and 512 words, then sprites and 256.
    let wanted = [
        ("256 across, 222 down", [1010, 2398, 1702, 2396, 3782, 3790]), ("256 across, 224 down", [1920, 3308, 2612, 3306, 4692, 4700]), ("352 across, 222 down", [1002, 2042, 1522, 2042, 3080, 3084]),
        ("352 across, 224 down", [1912, 2952, 2432, 2952, 3990, 3994]), ("512 across, 222 down", [1016, 1700, 1358, 1700, 2386, 2390]), ("512 across, 224 down", [1926, 2610, 2268, 2610, 3296, 3300]),
    ];
    let mut seen = vec![];
    for i in 0..36 {
        frames(&mut c, 30);
        let t = text(&c);
        let mode = t.iter().filter(|l| l.contains("resolution") || l.contains("line display")).map(|l| l.trim().to_string()).collect::<Vec<_>>().join(", ");
        if !seen.iter().any(|s: &(String, Vec<i32>)| s.0 == mode) {
            seen.push((mode, numbers(&c)));
        }
        press(&mut c, if i % 3 == 2 { "right" } else { "up" });
    }
    let (mut close, mut total, mut worst) = (0, 0, 0);
    for (name, w) in &wanted {
        let (wide, tall) = (&name[..3], &name[12..15]);
        let (mode, got) = seen.iter().find(|s| s.0.contains(&format!("resolution {wide}")) && s.0.contains(&format!("{tall} line"))).unwrap_or_else(|| panic!("no {name} in {seen:?}"));
        println!("{name}: {got:?}, and on a console {w:?} ({mode})");
        assert_eq!(got.len(), 6);
        for (g, w) in got.iter().zip(w) {
            total += 1;
            close += ((g - w).abs() <= 6) as u32;
            worst = worst.max((g - w).abs());
        }
    }
    println!("DMA: {close} of {total} within 6 cycles of a console; the furthest is {worst} out");
    assert_eq!(close, total);
}

fn set(v: &mut Vdc, r: u8, w: u16, b: &Beam) {
    v.write(0, r, b);
    v.write(2, w as u8, b);
    v.write(3, (w >> 8) as u8, b);
}

/// How long after the raster interrupt it's too late to change the scrolling, or turn off the sprites, for the next line.
#[test]
fn latches() {
    let colours = [0; 512];
    let mut right = 0;
    // Clocks in a dot, HSR, HDR; and in the processor's cycles, when writes to BYR and CR, and then BXR, sometimes get there in time and sometimes don't.
    let table = [(4, 0x0202, 0x041F, 87, 89), (3, 0x0302, 0x062B, 82, 84), (2, 0x0B02, 0x043F, 99, 100)];
    for (dot, hsr, hdr, y, x) in table {
        let mut line = 0;
        let mut b = Beam { dot, lines: 263, line, base: 0, colours: &colours, grey: 0 };
        let mut v = Vdc::default();
        for (r, w) in [(5, 0xC4), (6, 0x40 + 127), (10, hsr), (11, hdr), (12, 0x0F02), (13, 223), (14, 3)] {
            set(&mut v, r, w, &b);
        }
        let (mut raised, mut got) = (0, [0; 2]);
        for n in 0..263 * 3 {
            for h in 1..=LINE {
                let (asked, sy, sx) = (v.irq, v.scroll_y, v.scroll_x);
                v.advance(h, &b);
                let now = b.base + h as u64;
                if v.irq && !asked && n > 263 {
                    raised = now;
                    let (x, y) = (v.regs[7] ^ 0x55, v.regs[8] ^ 0x55);
                    set(&mut v, 7, x, &b);
                    set(&mut v, 8, y, &b);
                }
                if raised != 0 && got[1] == 0 && v.scroll_x != sx {
                    got[1] = (now - raised) as i32;
                }
                if raised != 0 && got[0] == 0 && v.scroll_y != sy {
                    got[0] = (now - raised) as i32;
                }
            }
            v.read(0, &b);
            v.end_line(&b);
            line = (line + 1) % 263;
            b = Beam { line, base: b.base + LINE as u64, ..b };
            v.begin_line(&b);
        }
        let got = got.map(|g| g / 3);
        println!("{dot} clocks: BYR's too late after {} cycles and BXR after {}, and on a console {y} and {x}", got[0], got[1]);
        right += ((got[0] - y).abs() <= 2) as usize + ((got[1] - x).abs() <= 2) as usize;
    }
    println!("Latches: {right} of 6 within 2 cycles of a console");
    assert_eq!(right, 6);
}

/// How many of the 64 sprites it has time to look at on each line, and how many of the 16 it has time to fetch.
#[test]
fn sprites_on_a_line() {
    // Clocks in a dot, MWR, HDS and HDW, and how many were looked at and shown on a console.
    let table: [(u32, u16, u16, u16, usize, usize); 38] = [
        (4, 0x00, 2, 0x1C, 59, 16), (4, 0x00, 2, 0x1D, 61, 16), (4, 0x00, 2, 0x1E, 63, 16), (4, 0x00, 2, 0x1F, 64, 16), (4, 0x00, 2, 0x20, 64, 14), (4, 0x00, 2, 0x21, 64, 12),
        (3, 0x00, 7, 0x1C, 59, 16), (3, 0x00, 7, 0x1D, 61, 16), (3, 0x00, 7, 0x1E, 63, 16), (3, 0x00, 7, 0x1F, 64, 16), (3, 0x00, 6, 0x25, 64, 16), (3, 0x00, 3, 0x2B, 64, 16), (3, 0x00, 3, 0x2C, 64, 16),
        (3, 0x00, 3, 0x2D, 64, 16), (3, 0x00, 3, 0x2E, 64, 14), (3, 0x00, 3, 0x2F, 64, 12),
        (3, 0x0A, 7, 0x1C, 58, 16), (3, 0x0A, 7, 0x1D, 60, 16), (3, 0x0A, 7, 0x1E, 62, 16), (3, 0x0A, 7, 0x1F, 64, 16), (3, 0x0A, 6, 0x25, 64, 16), (3, 0x0A, 5, 0x26, 64, 15), (3, 0x0A, 5, 0x27, 64, 14),
        (3, 0x0A, 4, 0x28, 64, 13), (3, 0x0A, 4, 0x29, 64, 12), (3, 0x0A, 3, 0x2A, 64, 11), (3, 0x0A, 3, 0x2B, 64, 10),
        (2, 0x0A, 0x17, 0x1C, 58, 16), (2, 0x0A, 0x17, 0x1D, 60, 16), (2, 0x0A, 0x17, 0x1E, 62, 16), (2, 0x0A, 0x17, 0x1F, 64, 16), (2, 0x0A, 0x0B, 0x3B, 64, 16), (2, 0x0A, 0x0B, 0x3F, 64, 16),
        (2, 0x0A, 0x0B, 0x40, 64, 16), (2, 0x0A, 0x0B, 0x41, 64, 16), (2, 0x0A, 0x0B, 0x42, 64, 16), (2, 0x0A, 0x0B, 0x43, 64, 15), (2, 0x0A, 0x0B, 0x44, 64, 14),
    ];
    let mut wrong = vec![];
    for (dot, mwr, hds, hdw, looked, shown) in table {
        // Each count's how many dots of a line are sprite, with everything they're made of filled in.
        let count = |from: usize, many: usize| {
            let mut v = Vdc::default();
            v.vram[0x4000..0x4040].fill(0xFFFF);
            (0..many).for_each(|n| {
                let i = (from + n) * 4;
                v.sprites[i..i + 4].copy_from_slice(&[64 + 20, 32 + n as u16 * 8, 0x200, 0x80]);
            });
            let mut colours = [0; 512];
            colours[256..].fill(7);
            let chars = 1365 / dot / 8;
            let mut line = 0;
            let mut b = Beam { dot, lines: 263, line, base: 0, colours: &colours, grey: 0 };
            for (r, w) in [(5, 0xC0), (9, mwr), (10, hds << 8 | 2), (11, ((chars as u16).saturating_sub(3 + hds + hdw + 3)) << 8 | hdw), (12, 0x0F02), (13, 200), (14, 3)] {
                set(&mut v, r, w, &b);
            }
            let mut most = 0;
            for _ in 0..263 * 3 {
                v.advance(LINE, &b);
                v.end_line(&b);
                most = most.max(v.pixels.iter().filter(|p| **p & pce_core::vdc::SPRITE != 0).count());
                line = (line + 1) % 263;
                b = Beam { dot, lines: 263, line, base: b.base + LINE as u64, colours: &colours, grey: 0 };
                v.begin_line(&b);
            }
            // (Eight dots apart, and sixteen wide.)
            if most == 0 { 0 } else { (most - 8) / 8 }
        };
let got = ((48..64).take_while(|i| count(*i, 1) == 1).last().map_or(0, |i| i + 1), count(0, 16));
        if got != (looked, shown) {
            wrong.push(format!("{dot} clocks, MWR {mwr:02X}, HDS {hds:02X}, HDW {hdw:02X}: {got:?}, not {:?}", (looked, shown)));
        }
    }
    println!("Sprites on a line: {} of {} as they are on a console", table.len() - wrong.len(), table.len());
    wrong.iter().for_each(|w| println!("  {w}"));
    assert!(wrong.is_empty());
}
