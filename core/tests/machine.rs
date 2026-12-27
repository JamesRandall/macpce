//! The whole machine, run from the programs that come with it and from small ones made here.

use pce_core::cart::{self, Cart};
use pce_core::expr::Nothing;
use pce_core::session::Session;
use pce_core::video::rgb;
use pce_core::console::{buttons, Model, Region};
use pce_core::{asm, place, Console, Setup, Stop};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Arc;

fn program(n: &str) -> String {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../resources/programs").join(n).to_string_lossy().into()
}
fn session(n: &str) -> Session {
    Session::new(&json!({"path": program(n)})).unwrap()
}
fn ask(s: &mut Session, name: &str, a: Value) -> Value {
    s.command(name, &a).unwrap_or_else(|e| panic!("{name}: {e}"))
}
fn frames(s: &mut Session, n: u64) {
    let end = s.console.board.video.frame_number + n;
    while s.console.board.video.frame_number < end {
        s.run(10_000_000);
    }
}
fn value(s: &mut Session, e: &str) -> u64 {
    ask(s, "evaluate", json!({"expression": e}))["value"].as_u64().unwrap()
}
/// Runs until the debugger stops it, and says why.
#[track_caller]
fn until(s: &mut Session) -> Value {
    for _ in 0..600 {
        if s.run(10_000_000) == Stop::Debugger {
            return ask(s, "stop_reason", Value::Null);
        }
    }
    panic!("it never stopped");
}

/// What the small programs all start with: the machine set up, with nothing showing, and macros to write to it.
const SETUP: &str = "
vreg .macro
 st0 #\\1
 st1 #LOW(\\2)
 st2 #HIGH(\\2)
 .endm
vram .macro
 vreg 0, \\1
 st0 #2
 .endm
word .macro
 st1 #LOW(\\1)
 st2 #HIGH(\\1)
 .endm
colour .macro
 lda #LOW(\\1)
 sta $402
 lda #HIGH(\\1)
 sta $403
 lda #LOW(\\2)
 sta $404
 lda #HIGH(\\2)
 sta $405
 .endm
 .bank 0
 .org $FFF6
 .dw irq2, irq1, timer, start, start
 .org $E000
irq2: rti
timer: rti
irq1: pha
 lda $0
 sta <$80
 ora <$81
 sta <$81
 inc <$82
 pla
 rti
start: sei
 csh
 cld
 ldx #$FF
 txs
 txa
 tam #0
 lda #$F8
 tam #1
 stz $2000
 tii $2000, $2001, $1FFF
 lda #5
 sta $1402
 vreg 5, 0
 vreg 7, 0
 vreg 8, 0
 vreg 9, $10
 vreg 10, $0202
 vreg 11, $031F
 vreg 12, $0F02
 vreg 13, 239
 vreg 14, 3
 vreg 15, $10
 vreg $13, $7F00
 vram 0
 ldx #$80
 cly
wipe: st1 #0
 st2 #0
 dey
 bne wipe
 dex
 bne wipe
";
fn rom(source: &str) -> Vec<u8> {
    asm::assemble(&format!("{SETUP}{source}\ndone: bra done\n"), "test.asm", 0, false, &Nothing).unwrap_or_else(|e| panic!("{e}")).rom().unwrap()
}
fn small(source: &str) -> Console {
    with(rom(source), Setup::default())
}
fn with(rom: Vec<u8>, setup: Setup) -> Console {
    Console::new(Arc::new(Cart::new(&rom, "test.pce").unwrap()), setup)
}
fn go(c: &mut Console, frames: u32) {
    for _ in 0..frames {
        while c.run(u64::MAX) != Stop::Frame {}
    }
    c.settle();
}
/// Somewhere in the console's memory
fn ram(c: &Console, at: usize) -> u8 {
    c.board.ram[at]
}
/// A dot of the 256 across and 240 down. (There's a little of the border each side.)
fn dot(c: &Console, x: usize, y: usize) -> u32 {
    let f = &c.board.video.frame;
    f.pixels[(y + 3) * f.width + x + (f.width - 256) / 2]
}
const RED: u16 = 7 << 3;
const GREEN: u16 = 7 << 6;
const BLUE: u16 = 7;
/// Character 256 is all of colour 1, and sprite pattern $100 (at $4000) is too. Colours 1 of the first background and
/// sprite palettes are red and green, and sprites' second is blue.
fn shapes() -> String {
    format!(
        " vram $1000\n .rept 8\n word $00FF\n .endr\n .rept 8\n word 0\n .endr\n vram $4000\n .rept 16\n word $FFFF\n .endr\n .rept 48\n word 0\n .endr\n vram $4040\n .rept 4\n .rept 16\n word $FFFF\n .endr\n .rept 48\n word 0\n .endr\n .endr\n colour 1, {RED}\n colour 257, {GREEN}\n colour 273, {BLUE}\n"
    )
}
/// Sprites: across, down, shape, and what kind; and then they're copied, and everything's on.
fn sprites(list: &[(u16, u16, u16, u16)]) -> String {
    let all: String = list.iter().map(|(x, y, shape, kind)| format!(" word {}\n word {}\n word {}\n word {}\n", y + 64, x + 32, shape << 1, kind)).collect();
    format!("{} vram $7F00\n{all} vreg $13, $7F00\n vreg 5, $CF\n cli\n", shapes())
}

// MARK: The programs

#[test]
fn the_same_every_time() {
    for n in ["Hello.asm", "Lake.asm", "Firefly.asm"] {
        let run = || {
            let mut s = session(n);
            for f in 0..240u16 {
                s.input(0, 1, if f > 60 { 0x80 | 0x11 << (f / 20 % 2) } else { 0 }, 0, 0);
                frames(&mut s, 1);
            }
            assert!(!s.crashed() && s.console.board.sound.output.iter().any(|v| v.abs() > 500), "{n}");
            assert!(s.console.board.video.frame.pixels.iter().any(|p| *p != s.console.board.video.frame.pixels[0]), "{n} has a picture");
            (s.console.save_state(), s.console.board.video.frame.pixels.clone(), std::mem::take(&mut s.console.board.sound.output))
        };
        assert!(run() == run(), "{n}");
    }
}

#[test]
fn states_go_back_to_where_they_were() {
    let mut s = session("Firefly.asm");
    frames(&mut s, 40);
    s.run(100_000);
    let state = s.console.save_state();
    s.input(0, 1, 0x80, 0, 0);
    frames(&mut s, 30);
    let (after, picture) = (s.console.save_state(), s.console.board.video.frame.pixels.clone());
    s.load_state(&state).unwrap();
    s.input(0, 1, 0x80, 0, 0);
    frames(&mut s, 30);
    assert!(s.console.save_state() == after && s.console.board.video.frame.pixels == picture);
    // Ones that are no good are turned down, and nothing's changed.
    let mut bad = after.clone();
    bad.truncate(5000);
    assert!(s.load_state(&bad).is_err() && s.console.save_state() == after);
    assert!(s.load_state(b"nonsense").is_err());
    let other = session("Hello.asm").console.save_state();
    assert!(s.load_state(&other).unwrap_err().contains("different game"));
    let mut sgx = Session::new(&json!({"path": program("Firefly.asm"), "console": "supergrafx"})).unwrap();
    assert!(sgx.load_state(&after).unwrap_err().contains("different console"));
}

/// States that have been damaged in any way at all do no harm: they're turned down, or they run.
#[test]
fn damaged_states() {
    let mut s = session("Firefly.asm");
    frames(&mut s, 30);
    let good = s.console.save_state();
    let mut seed = 12345u64;
    let mut chance = |n: usize| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as usize % n
    };
    for _ in 0..150 {
        let mut b = good.clone();
        for _ in 0..1 + chance(8) {
            let at = 17 + chance(b.len() - 17);
            b[at] = chance(256) as u8;
        }
        if s.load_state(&b).is_ok() {
            (0..3).for_each(|_| { s.run(300_000); });
            for n in ["status", "hardware", "registers", "sprites", "call_stack"] {
                let _ = s.command(n, &Value::Null);
            }
        }
    }
    s.load_state(&good).unwrap();
    assert!(s.console.save_state() == good);
}

#[test]
fn going_back() {
    let mut s = session("Firefly.asm");
    for f in 0..240u16 {
        s.input(0, 1, if f == 20 { 0x80 } else { 0x10 | 1 << (f / 30 % 2) * 2 }, 0, 0);
        frames(&mut s, 1);
    }
    let (now, state, picture) = (s.console.board.now, s.console.save_state(), s.console.board.video.frame.pixels.clone());
    let line = ask(&mut s, "timeline", Value::Null);
    assert!(line["snapshots"].as_array().unwrap().len() >= 7);
    ask(&mut s, "rewind", json!({"seconds": 2}));
    assert!(s.console.seconds() < now as f64 / pce_core::board::HZ as f64 - 1.9);
    // And forward again: exactly, what was held and all.
    ask(&mut s, "go_to", json!({"at": now}));
    assert!(s.console.board.now == now && s.console.save_state() == state, "it's all as it was");
    assert!(s.console.board.video.frame.pixels == picture, "and so's the picture");

    // An instruction at a time.
    let ran = |s: &Session| s.console.cpu.instructions + s.console.cpu.interrupts;
    let before = ran(&s);
    ask(&mut s, "step", json!({"kind": "into", "count": 25}));
    until(&mut s);
    assert_eq!(ran(&s), before + 25);
    let regs = |s: &Session| (s.console.cpu.pc, s.console.cpu.a, s.console.cpu.x, s.console.cpu.y, s.console.board.now);
    let there = regs(&s);
    ask(&mut s, "step", json!({"kind": "into"}));
    until(&mut s);
    ask(&mut s, "back", Value::Null);
    assert_eq!(regs(&s), there);

    // Back to when something was last written.
    ask(&mut s, "add_breakpoint", json!({"kind": "write", "address": "Held"}));
    let r = ask(&mut s, "reverse_continue", Value::Null);
    assert!(r["reason"]["text"].as_str().unwrap().contains("to Held"), "{r}");
    assert!(s.console.board.now < there.4);
}

/// What's changed from outside is part of the past too.
#[test]
fn going_back_over_a_change() {
    let mut s = session("Firefly.asm");
    frames(&mut s, 60);
    ask(&mut s, "assemble", json!({"address": "$3E00", "source": " cla\nloop: inc a\n bra loop", "write": true}));
    ask(&mut s, "set_register", json!({"name": "p", "value": 4}));
    ask(&mut s, "set_register", json!({"name": "pc", "value": "$3E00"}));
    ask(&mut s, "step", json!({"kind": "into", "count": 20}));
    until(&mut s);
    assert_eq!((s.console.cpu.pc, s.console.cpu.a), (0x3E02, 10));
    ask(&mut s, "back", json!({"count": 2}));
    assert_eq!((s.console.cpu.pc, s.console.cpu.a), (0x3E02, 9));
    ask(&mut s, "back", json!({"count": 18}));
    assert_eq!(s.console.cpu.pc, 0x3E00);
}

#[test]
fn breakpoints() {
    let mut s = session("Firefly.asm");
    // Its symbols and lines are known, from having been assembled.
    let b = ask(&mut s, "add_breakpoint", json!({"address": "Fly"}));
    assert!(b["file"].as_str().unwrap().ends_with("Firefly.asm") && b["place"] == "Fly", "{b}");
    let r = until(&mut s);
    assert_eq!((r["breakpoint"].clone(), r["text"].clone()), (b["id"].clone(), json!("Reached Fly")));
    let calls = ask(&mut s, "call_stack", Value::Null);
    let names: Vec<&str> = calls.as_array().unwrap().iter().map(|c| c["name"].as_str().unwrap()).collect();
    assert_eq!(names[0], "Fly");
    assert!(names[1].starts_with("Loop"), "{names:?}");
    let clear = json!({"all": true});
    ask(&mut s, "delete_breakpoint", clear.clone());

    // Memory, from the processor; and the video chip's own.
    ask(&mut s, "add_breakpoint", json!({"kind": "write", "address": "Frame", "condition": "b[Frame] > 3"}));
    assert!(until(&mut s)["text"].as_str().unwrap().contains(" wrote $"));
    ask(&mut s, "delete_breakpoint", clear.clone());
    ask(&mut s, "add_breakpoint", json!({"kind": "read", "address": "FlyX"}));
    assert!(until(&mut s)["text"].as_str().unwrap().contains("read $"));
    ask(&mut s, "delete_breakpoint", clear.clone());
    // The same place by another address: where it is in all the memory there is.
    let by_bank = s.symbols.address("FlyX").unwrap() & 0x1FFF | 0xF9 << 13 | place::PLACE;
    ask(&mut s, "add_breakpoint", json!({"kind": "access", "address": by_bank}));
    let t = until(&mut s)["text"].as_str().unwrap().to_string();
    assert!(t.contains("FlyX"), "{t}");
    ask(&mut s, "delete_breakpoint", clear.clone());

    // A log point doesn't stop it; ignoring lets it pass; a line of the picture; an interrupt.
    ask(&mut s, "add_breakpoint", json!({"address": "Fly", "log": "at {b[FlyX]} {a:x}"}));
    ask(&mut s, "add_breakpoint", json!({"address": "Fly", "ignore": 3}));
    let from = s.console.board.video.frame_number;
    until(&mut s);
    assert!((3..=4).contains(&(s.console.board.video.frame_number - from)));
    assert_eq!(ask(&mut s, "log", Value::Null)["lines"].as_array().unwrap().len(), 4);
    ask(&mut s, "delete_breakpoint", clear.clone());
    ask(&mut s, "add_breakpoint", json!({"kind": "scanline", "address": 100}));
    until(&mut s);
    assert_eq!(s.console.board.video.line, 100);
    ask(&mut s, "delete_breakpoint", clear.clone());
    ask(&mut s, "add_breakpoint", json!({"kind": "interrupt", "source": "irq1"}));
    let r = until(&mut s);
    assert_eq!(s.symbols.describe(s.console.pc()).unwrap(), "Irq1", "{r}");
    ask(&mut s, "delete_breakpoint", clear);
    for bad in [json!({"address": "nowhere"}), json!({"address": "Main", "condition": "a +"}), json!({"kind": "odd"})] {
        assert!(s.command("add_breakpoint", &bad).is_err(), "{bad}");
    }
    // Something gone wrong: it's running where there's nothing.
    ask(&mut s, "add_breakpoint", json!({"kind": "crash"}));
    ask(&mut s, "assemble", json!({"address": "$3E00", "source": " lda #$70\n tam #6\n jmp $C000", "write": true}));
    ask(&mut s, "set_register", json!({"name": "pc", "value": "$3E00"}));
    let r = until(&mut s);
    assert!(r["text"].as_str().unwrap().starts_with("BRK at"), "{r}");
}

#[test]
fn stepping() {
    let mut s = session("Firefly.asm");
    ask(&mut s, "add_breakpoint", json!({"address": "Loop"}));
    until(&mut s);
    ask(&mut s, "delete_breakpoint", json!({"all": true}));
    let source = std::fs::read_to_string(program("Firefly.asm")).unwrap();
    let call = source.lines().position(|l| l.contains("jsr Words")).unwrap() as u64 + 1;
    let mut step = |k: &str| {
        ask(&mut s, "step", json!({"kind": k}));
        until(&mut s);
        let v = ask(&mut s, "status", Value::Null);
        let pc = v["pc"].as_u64().unwrap();
        (v["place"].as_str().unwrap_or("").to_string(), ask(&mut s, "source_line", json!({"address": pc}))["line"].as_u64().unwrap_or(0), s.console.cpu.s)
    };
    // Over a call, and into and out of one.
    let mut at = step("over");
    let sp = at.2;
    while at.1 != call {
        at = step("line_over");
        assert_eq!(at.2, sp);
    }
    let (p, ..) = step("into");
    assert_eq!(p, "Words");
    let (p, l, s2) = step("out");
    assert!(p.starts_with("Loop+") && l == call + 1 && s2 == sp, "{p} {l}");
    ask(&mut s, "step", json!({"kind": "scanline", "line": 30}));
    until(&mut s);
    assert_eq!(s.console.board.video.line, 30);
    let f = s.console.board.video.frame_number;
    ask(&mut s, "step", json!({"kind": "frame"}));
    until(&mut s);
    assert_eq!(s.console.board.video.frame_number, f + 1);
    ask(&mut s, "step", json!({"kind": "to", "address": "Fly"}));
    until(&mut s);
    assert_eq!(s.symbols.describe(s.console.pc()).unwrap(), "Fly");
}

#[test]
fn looking_and_changing() {
    let mut s = session("Lake.asm");
    frames(&mut s, 60);
    let v = ask(&mut s, "disassemble", json!({"address": "Main", "count": 4, "before": 2}));
    let v = v.as_array().unwrap();
    assert!(v.len() == 4 && v[2]["symbol"] == "Main", "{v:?}");
    for n in ["registers", "hardware", "sprites", "status", "cartridge", "trace", "profile", "picture_log", "memories", "breakpoints", "timeline"] {
        ask(&mut s, n, Value::Null);
    }
    let h = ask(&mut s, "hardware", Value::Null);
    assert_eq!((h["chips"].as_array().unwrap().len(), h["sound"]["voices"].as_array().unwrap().len()), (1, 8));
    ask(&mut s, "options", json!({"logPicture": true, "mutedVoices": 0xFF, "hiddenLayers": 1}));
    frames(&mut s, 60);
    s.console.board.sound.output.clear();
    frames(&mut s, 5);
    assert!(s.console.board.sound.output.iter().all(|v| v.abs() < 8), "it's silent");
    assert!(ask(&mut s, "picture_log", Value::Null)["changes"].as_array().unwrap().iter().any(|c| c["name"] == "Colour" && c["line"].as_u64().unwrap() > 40));
    // All of its memories.
    for (space, at) in [("vram", 0x100u32), ("palette", 0x3F0), ("sprites", 8), ("ram", 0x1E00), ("cpu", 0x3E40), ("rom", 0xF000), ("sram", 0x100)] {
        ask(&mut s, "poke", json!({"space": space, "address": at, "hex": "4601"}));
        assert_eq!(ask(&mut s, "peek", json!({"space": space, "address": at, "length": 2}))["hex"].as_str().unwrap().replace(' ', ""), "4601", "{space}");
    }
    assert!(s.command("poke", &json!({"space": "palette", "address": 1023, "hex": "1234"})).is_err());
    let f = ask(&mut s, "search", json!({"hex": "4601"}));
    assert!(!f["addresses"].as_array().unwrap().is_empty());
    // A patch, and running it.
    ask(&mut s, "assemble", json!({"address": "$3E00", "source": " lda #$12\nloop: bra loop", "write": true}));
    assert_eq!(value(&mut s, "w[$3E00]"), 0x12A9);
    ask(&mut s, "set_register", json!({"name": "x", "value": 0x42}));
    assert_eq!(s.console.cpu.x, 0x42);
    // Profiling and tracing.
    ask(&mut s, "profile", json!({"on": true}));
    ask(&mut s, "trace", json!({"on": true}));
    frames(&mut s, 5);
    assert!(ask(&mut s, "profile", json!({"on": false}))["functions"].as_array().unwrap().iter().any(|f| f["name"].as_str().unwrap().starts_with("Raster")));
    assert_eq!(ask(&mut s, "trace", json!({"on": false, "count": 10}))["lines"].as_array().unwrap().len(), 10);
    for what in ["screen", "tiles", "map", "palette", "sprites", "sprite"] {
        let p = pce_core::inspect::picture(&s.console, what, &Value::Null).unwrap();
        assert!(p.0 > 0 && p.2.len() == p.0 * p.1, "{what}");
    }
    assert!(s.command("nonsense", &Value::Null).is_err());
}

// MARK: HuCards

#[test]
fn what_backup_memory_keeps() {
    let mut s = session("Firefly.asm");
    frames(&mut s, 60);
    // Nothing's been saved, so there's nothing to keep.
    assert_eq!(&s.console.board.save[..4], b"HUBM");
    ask(&mut s, "poke", json!({"address": "Score", "hex": "504300"}));
    let keep = s.symbols.address("KeepBest").unwrap();
    let keep = (keep >> 21 & 7) << 13 | keep & 0x1FFF;
    ask(&mut s, "assemble", json!({"address": "$3E00", "source": format!(" jsr ${keep:04X}\nloop: bra loop"), "write": true}));
    ask(&mut s, "set_register", json!({"name": "pc", "value": "$3E00"}));
    frames(&mut s, 5);
    let saved = s.console.board.save.clone();
    assert!(saved.windows(10).any(|w| w == b"FIREFLY   "));
    // It's as System Cards have it: everything after the sum, and the sum, comes to nothing.
    let n = saved[16] as usize | (saved[17] as usize) << 8;
    let sum = saved[20..16 + n].iter().fold(saved[18] as u16 | (saved[19] as u16) << 8, |s, v| s.wrapping_add(*v as u16));
    assert_eq!((n, sum), (19, 0));
    // Turning it off doesn't lose it.
    ask(&mut s, "power_cycle", Value::Null);
    frames(&mut s, 60);
    assert_eq!((value(&mut s, "b[Best]"), value(&mut s, "b[Best+1]")), (0x50, 0x43));
    // And another console can have it.
    let mut t = session("Firefly.asm");
    assert!(t.load_ram(&saved));
    ask(&mut t, "power_cycle", Value::Null);
    frames(&mut t, 60);
    assert_eq!(value(&mut t, "b[Best+1]"), 0x43);
}

#[test]
fn backup_memory_is_locked_until_it_is_asked_for() {
    let c = small(" lda #$F7\n tam #2\n lda #$55\n sta $4100\n lda #$80\n sta $1807\n lda #$66\n sta $4101\n lda $4101\n sta <$10\n lda $1803\n lda #$77\n sta $4102\n lda $4101\n sta <$11");
    let mut c = c;
    go(&mut c, 14);
    assert_eq!((ram(&c, 0x10), ram(&c, 0x11)), (0x66, 0xFF));
    assert_eq!((c.board.save[0x100], c.board.save[0x101], c.board.save[0x102]), (0, 0x66, 0));
}

/// Consoles from different places have one bit of the pad's port different.
#[test]
fn regions() {
    let program = " lda $1000\n sta <$10";
    for (region, bit) in [(Region::America, 0), (Region::Auto, 0), (Region::Japan, 0x40)] {
        let mut c = with(rom(program), Setup { region, ..Setup::default() });
        go(&mut c, 14);
        assert_eq!(ram(&c, 0x10) & 0x40, bit, "{region:?}");
    }
}

#[test]
fn street_fighter_banks() {
    // Two and a half megabytes: each 8K has its number at the start.
    let mut r = vec![0u8; 0x140 << 13];
    let code = rom(" lda #$40\n tam #2\n sta $1FF0\n lda $4000\n sta <$10\n lda $4001\n sta <$11\n lda #0\n tam #3\n sta $7FF2\n lda $4000\n sta <$12\n lda $4001\n sta <$13\n lda #$3F\n tam #4\n lda $8000\n sta <$14");
    for b in 0..0x140usize {
        (r[b << 13], r[(b << 13) + 1]) = (b as u8, (b >> 8) as u8);
    }
    let keep = [r[0], r[1]];
    r[..code.len()].copy_from_slice(&code);
    let _ = keep;
    let mut c = with(r, Setup::default());
    go(&mut c, 14);
    // As it starts, and with the third bank in.
    assert_eq!((ram(&c, 0x10), ram(&c, 0x11), ram(&c, 0x12), ram(&c, 0x13), ram(&c, 0x14)), (0x40, 0, 0xC0, 0, 0x3F));
}

#[test]
fn populous_has_memory() {
    let mut cart = Cart::new(&rom(" lda #$40\n tam #2\n lda #$A7\n sta $4123\n lda $4123\n sta <$10\n lda #$43\n tam #2\n lda #$33\n sta $5FFF\n lda $5FFF\n sta <$11"), "p.pce").unwrap();
    cart.board = cart::Board::Memory;
    let mut c = Console::new(Arc::new(cart), Setup::default());
    go(&mut c, 14);
    assert_eq!((ram(&c, 0x10), ram(&c, 0x11)), (0xA7, 0x33));
    let state = c.save_state();
    go(&mut c, 2);
    c.load_state(&state).unwrap();
    assert_eq!(c.save_state(), state);
}

/// Whatever's opened, however odd, it's either turned down or run.
#[test]
fn nonsense_does_no_harm() {
    let good = rom(" bra start");
    let mut seed = 99u64;
    let mut chance = |n: usize| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as usize % n
    };
    for i in 0..60 {
        let mut b: Vec<u8> = (0..[8192, 16384, 24576, 1 << 17, 5000, 0x60000][i % 6]).map(|_| chance(256) as u8).collect();
        if i % 2 == 0 {
            let n = b.len().min(good.len());
            b[..n].copy_from_slice(&good[..n]);
            (0..400).for_each(|_| { let at = chance(n.saturating_sub(16)); b[at] = chance(256) as u8; });
        } else if b.len() >= 8192 {
            (b[8190], b[8191]) = (chance(256) as u8, 0xE0 | chance(32) as u8);
        }
        if let Ok(cart) = Cart::new(&b, "x.pce") {
            let model = [Model::Plain, Model::SuperGrafx][i / 2 % 2];
            let mut c = Console::new(Arc::new(cart), Setup { model, ..Setup::default() });
            c.run(3_000_000);
            (0..4).for_each(|_| { c.run(c.board.now + 700_000); });
            c.compose();
        }
    }
}

// MARK: Pads

#[test]
fn pads() {
    // Reads all five, twice over, and what's in each half.
    let program = " cly\nagain: lda #1\n sta $1000\n lda #3\n sta $1000\n clx\neach: lda #1\n sta $1000\n nop\n nop\n lda $1000\n sta $2010,y\n iny\n lda #0\n sta $1000\n nop\n nop\n lda $1000\n sta $2010,y\n iny\n inx\n cpx #5\n bne each\n cpy #20\n bne again";
    let read = |kinds: [u8; 5], held: [&[&str]; 5]| {
        let mut c = small(program);
        for i in 0..5 {
            c.board.pads.ports[i].plug(kinds[i]);
            c.board.pads.ports[i].buttons = buttons(held[i]).unwrap();
        }
        go(&mut c, 14);
        (0..20).map(|i| ram(&c, 0x10 + i) & 15).collect::<Vec<_>>()
    };
    // Directions are up, right, down, left; then I, II, Select, Run: and none of them's a one if it's held.
    let v = read([1, 1, 1, 1, 1], [&["up"], &["left", "i"], &["run"], &[], &["down", "ii", "select"]]);
    assert_eq!(v[..10], [14, 15, 7, 14, 15, 7, 15, 15, 11, 9]);
    assert_eq!(v[10..], v[..10]);
    // A six-button one says it's one, every other time, by holding every direction at once.
    let v = read([3, 1, 1, 1, 1], [&["up", "iii", "vi"], &[], &[], &[], &[]]);
    let (plain, extra) = if v[0] == 0 { (&v[10..12], &v[..2]) } else { (&v[..2], &v[10..12]) };
    assert_eq!((plain, extra), (&[14, 15][..], &[0, 6][..]));
}

#[test]
fn mouse() {
    // Four reads after one long wait: across, in two halves, and down.
    let program = " cly\neach: lda #1\n sta $1000\n lda #3\n sta $1000\n lda #1\n sta $1000\n nop\n lda $1000\n sta $2010,y\n lda #0\n sta $1000\n nop\n nop\n lda $1000\n sta $2020,y\n iny\n cpy #4\n bne each";
    let mut c = small(program);
    c.board.pads.ports[0].plug(2);
    (c.board.pads.ports[0].dx, c.board.pads.ports[0].dy) = (0x25, -3);
    c.board.pads.ports[0].buttons = 1;
    go(&mut c, 14);
    let v: Vec<u8> = (0..4).map(|i| ram(&c, 0x10 + i) & 15).collect();
    // (It says how far it's gone back, so right is less than nothing.)
    assert_eq!(((v[0] << 4 | v[1]) as i8, (v[2] << 4 | v[3]) as i8), (-0x25, 3));
    assert_eq!(ram(&c, 0x20) & 15, 14);
}

// MARK: The picture

#[test]
fn background_and_sprites() {
    // A character at the top left, and one 2 along and 1 down; a sprite in front of it, one behind, and one flipped off the edge.
    let map = " vram 0\n word $100\n vram 66\n word $100\n vram 0\n word $100\n";
    let c = |list: &[(u16, u16, u16, u16)]| {
        let mut c = small(&format!("{map}{}", sprites(list)));
        go(&mut c, 14);
        c
    };
    let v = c(&[(4, 0, 0x100, 0x80), (20, 4, 0x100, 0x01)]);
    assert_eq!((dot(&v, 0, 0), dot(&v, 8, 0), dot(&v, 4, 0)), (rgb(RED), rgb(GREEN), rgb(GREEN)));
    // The other's behind: it only shows where the background's see-through.
    assert_eq!((dot(&v, 20, 4), dot(&v, 20, 8), dot(&v, 24, 8), dot(&v, 35, 19), dot(&v, 36, 8), dot(&v, 0, 60)), (rgb(BLUE), rgb(RED), rgb(BLUE), rgb(BLUE), rgb(0), rgb(0)));
    // The first in the list's in front of the others, even if it's then behind the background.
    let v = c(&[(16, 8, 0x100, 0x01), (16, 8, 0x100, 0x80)]);
    assert_eq!((dot(&v, 18, 10), dot(&v, 26, 10)), (rgb(RED), rgb(BLUE)));
}

#[test]
fn sprite_sizes() {
    for (kind, w, h) in [(0x0080u16, 16, 16), (0x0180, 32, 16), (0x1080, 16, 32), (0x1180, 32, 32), (0x3080, 16, 64), (0x3180, 32, 64)] {
        // (All of the patterns from $5000 are filled in, whichever ones it uses.)
        let mut c = small(&format!("{} vram $5000\n ldy #8\nfill: ldx #16\nrow: word $FFFF\n dex\n bne row\n ldx #48\nrest: word 0\n dex\n bne rest\n dey\n bne fill\n", sprites(&[(50, 50, 0x140, kind)])));
        go(&mut c, 16);
        let wide = (0..256).filter(|x| dot(&c, *x, 52) == rgb(GREEN)).count();
        let tall = (0..230).filter(|y| dot(&c, 52, *y) == rgb(GREEN)).count();
        assert_eq!((wide, tall), (w, h), "{kind:04X}");
    }
}

/// Sixteen on a line, a wide one counting as two; and something's said if there are more.
#[test]
fn too_many_sprites() {
    let mut many: Vec<_> = (0..17).map(|i| (i * 15, 100, 0x100, 0x80)).collect();
    let mut c = small(&sprites(&many));
    go(&mut c, 14);
    assert_eq!((dot(&c, 235, 105), dot(&c, 250, 105)), (rgb(GREEN), rgb(0)));
    assert_eq!(ram(&c, 0x81) & 2, 2, "there were too many");
    many.pop();
    let mut c = small(&sprites(&many));
    go(&mut c, 14);
    assert_eq!(ram(&c, 0x81) & 3, 1, "there weren't: but the first one's touching another");
    // Only the first one counts for that, and not where it's see-through.
    let mut c = small(&sprites(&[(0, 0, 0x100, 0x80), (100, 100, 0x100, 0x80), (100, 100, 0x100, 0x80)]));
    go(&mut c, 14);
    assert_eq!(ram(&c, 0x81) & 1, 0);
}

#[test]
fn colours_and_widths() {
    // Greyscale, and the three speeds there are dots at.
    let mut c = small(&format!("{} vram 0\n word $100\n vreg 5, $CF\n cli\n lda #$80\n sta $400", shapes()));
    go(&mut c, 14);
    let p = dot(&c, 2, 2);
    let (r, g, b) = (p & 0xFF, p >> 8 & 0xFF, p >> 16 & 0xFF);
    assert!(r == g && g == b && r > 20 && r < 120, "red’s a dark grey: {p:08X}");
    for (speed, hsr, hdr, wide) in [(0, 0x0202, 0x041F, 256), (1, 0x0403, 0x032B, 352), (2, 0x0B05, 0x033F, 512)] {
        let mut c = small(&format!(" lda #{speed}\n sta $400\n vreg 10, {hsr}\n vreg 11, {hdr}\n vreg 5, $CF\n colour 0, {BLUE}\n colour 256, {RED}\n cli"));
        go(&mut c, 14);
        let f = &c.board.video.frame;
        let row = &f.pixels[120 * f.width..121 * f.width];
        println!("{speed}: {} of {}, from {:?}", row.iter().filter(|p| **p == rgb(BLUE)).count(), f.width, row.iter().position(|p| *p == rgb(BLUE)));
        assert_eq!(row.iter().filter(|p| **p == rgb(BLUE)).count(), wide, "at speed {speed}");
    }
    let mut c = small(" lda #4\n sta $400");
    go(&mut c, 14);
    assert_eq!(c.board.video.vce.lines(), 263);
}

#[test]
fn interrupts() {
    // One in each frame at the end of the picture, and one on a line that's asked for.
    let mut c = small(" vreg 5, $CC\n vreg 6, 64+100\n cli");
    go(&mut c, 14);
    let n = ram(&c, 0x82);
    go(&mut c, 10);
    assert_eq!(ram(&c, 0x82).wrapping_sub(n), 20);
    assert_eq!(ram(&c, 0x81), 0x24);
    // The timer: its count, times 1024 of the processor's fast cycles.
    let mut c = with(
        asm::assemble(&format!("{}\n stz $1402\n lda #9\n sta $C00\n lda #1\n sta $C01\n cli\ndone: bra done\n", SETUP.replace("timer: rti", "timer: inc <$90\n sta $1403\n rti")), "t.asm", 0, false, &Nothing).unwrap().rom().unwrap(),
        Setup::default(),
    );
    go(&mut c, 14);
    let (n, from) = (ram(&c, 0x90), c.board.now);
    go(&mut c, 15);
    let every = (c.board.now - from) as f64 / ram(&c, 0x90).wrapping_sub(n) as f64 / 3.0;
    assert!((every - 10240.0).abs() < 300.0, "every {every} cycles");
}

#[test]
fn video_memory_copies() {
    // Sixteen words, forwards; and four, backwards.
    let mut c = small(" vram $1000\n clx\nfill: stx $2\n sax\n sta $3\n sax\n inx\n cpx #16\n bne fill\n vreg 15, $10\n vreg 16, $1000\n vreg 17, $2000\n vreg 18, 15\n vreg 5, $08\n cli\n lda <$82\nwait: cmp <$82\n beq wait\n lda <$82\nwait2: cmp <$82\n beq wait2\n vreg 15, $1C\n vreg 16, $1003\n vreg 17, $3003\n vreg 18, 3\n");
    go(&mut c, 20);
    let v = &c.board.video.chips[0].vram;
    assert_eq!(v[0x1000..0x1010], v[0x2000..0x2010]);
    assert_eq!((v[0x2010], &v[0x3000..0x3004]), (0, &v[0x1000..0x1004]));
    assert!(v[0x100F] != 0);
}

#[test]
fn supergrafx() {
    // Both chips have a red character at the top left, the second's a column along as well: and the second's red is its own blue. (They share the colours: so it uses another palette.)
    let second = " lda #$10\n sta $E\n vram $1000\n .rept 8\n word $FF\n .endr\n .rept 8\n word 0\n .endr\n vram 0\n word $1100\n word $1100\n vreg 5, $80\n";
    let setup2 = " lda #1\n sta $E\n vreg 7, 0\n vreg 8, 0\n vreg 9, $10\n vreg 10, $0202\n vreg 11, $031F\n vreg 12, $0F02\n vreg 13, 239\n vreg 14, 3\n";
    let program = format!("{} vram 0\n word $100\n vreg 5, $C0\n colour 17, {BLUE}\n{setup2}{}", shapes(), second.replace("#$10", "#1"));
    let seen = |priority: &str| {
        let mut c = with(rom(&format!("{program}{priority}")), Setup { model: Model::SuperGrafx, ..Setup::default() });
        go(&mut c, 14);
        assert!(c.board.video.sgx);
        [dot(&c, 2, 2), dot(&c, 10, 2), dot(&c, 20, 2)]
    };
    assert_eq!(seen(" lda #$33\n sta $8\n sta $9"), [rgb(RED), rgb(BLUE), rgb(0)], "both of them");
    assert_eq!(seen(" lda #$11\n sta $8\n sta $9"), [rgb(RED), rgb(0), rgb(0)], "the first");
    assert_eq!(seen(" lda #$22\n sta $8\n sta $9"), [rgb(BLUE), rgb(BLUE), rgb(0)], "the second");
    // A plain one has only one chip, wherever it's written to.
    let c = small(" nop");
    assert!(!c.board.video.sgx);
}

// MARK: Sound

/// How often it goes from below to above, and how loud each side is.
fn heard(c: &mut Console, n: u32) -> (f64, [f64; 2]) {
    c.board.sound.output.clear();
    go(c, n);
    let o = std::mem::take(&mut c.board.sound.output);
    let side = |i: usize| o.iter().skip(i).step_by(2).map(|v| *v as f64).collect::<Vec<_>>();
    let l = side(0);
    let loud = |v: Vec<f64>| (v.iter().map(|x| x * x).sum::<f64>() / v.len() as f64).sqrt();
    let r = loud(side(1));
    let middle = l.iter().sum::<f64>() / l.len() as f64;
    (l.windows(2).filter(|w| w[0] <= middle && w[1] > middle).count() as f64 * 48000.0 / l.len() as f64, [loud(l), r])
}
/// A square wave in a voice.
fn voice(n: u32, period: u32, control: u32, balance: u32) -> String {
    format!(" lda #{n}\n sta $800\n stz $804\n clx\n.w{n}: txa\n and #16\n beq .z{n}\n lda #31\n.z{n}: sta $806\n inx\n cpx #32\n bne .w{n}\n lda #LOW({period})\n sta $802\n lda #HIGH({period})\n sta $803\n lda #{balance}\n sta $805\n lda #{control}\n sta $804\n")
}
const LOUD: &str = " lda #$FF\n sta $801\n";

#[test]
fn tones() {
    for period in [254u32, 508, 1000] {
        let mut c = small(&format!("{LOUD}{}", voice(0, period, 0x9F, 0xFF)));
        go(&mut c, 14);
        let (hz, side) = heard(&mut c, 30);
        let want = 3_579_545.0 / 32.0 / period as f64;
        assert!((hz - want).abs() < 2.5, "{period}: {hz} and it ought to be {want}");
        assert!(side[0] > 500.0 && (side[0] - side[1]).abs() < 1.0);
    }
    // Volume's in steps of a decibel and a half, twice that for the balance; and each side has its own.
    let loud = |control, balance| {
        let mut c = small(&format!("{LOUD}{}", voice(3, 300, control, balance)));
        go(&mut c, 14);
        heard(&mut c, 20).1
    };
    let full = loud(0x9F, 0xFF);
    let quieter = loud(0x9F - 4, 0xFF);
    assert!((20.0 * (full[0] / quieter[0]).log10() - 6.0).abs() < 0.3, "{full:?} {quieter:?}");
    let left = loud(0x9F, 0xF0);
    assert!(left[0] > full[0] * 0.95 && left[1] < full[1] * 0.02, "{left:?}");
}

#[test]
fn noise_direct_and_silencing() {
    // Only the last two voices have noise.
    let noise = " lda #5\n sta $800\n lda #$FF\n sta $805\n lda #$9F\n sta $804\n lda #$94\n sta $807\n";
    let mut c = small(&format!("{LOUD}{noise}"));
    go(&mut c, 14);
    let (hz, side) = heard(&mut c, 20);
    assert!(side[0] > 500.0 && hz > 1000.0);
    c.board.sound.muted = 1 << 5;
    go(&mut c, 30);
    assert!(heard(&mut c, 10).1[0] < 8.0, "it's silenced");
    // Whatever's written, straight out.
    let direct = " lda #1\n sta $800\n lda #$FF\n sta $805\n lda #$DF\n sta $804\n.loop: lda #31\n sta $806\n ldx #0\n.a: dex\n bne .a\n stz $806\n.b: dex\n bne .b\n bra .loop\n";
    let mut c = small(&format!("{LOUD}{direct}"));
    go(&mut c, 14);
    let (hz, side) = heard(&mut c, 20);
    // (Each half's 256 times round four cycles, and a few more.)
    assert!((hz - 7_159_090.0 / (2.0 * 256.0 * 6.0)).abs() < 60.0 && side[0] > 500.0, "{hz}");
}

#[test]
fn one_voice_bends_another() {
    // The second voice's wave is added to the first's period: so one that's always high makes it lower.
    let bent = |control: u32| {
        let hold = " lda #1\n sta $800\n stz $804\n ldx #32\n.h: lda #31\n sta $806\n dex\n bne .h\n lda #1\n sta $802\n stz $803\n lda #$80\n sta $804\n";
        let mut c = small(&format!("{LOUD}{}{hold} lda #1\n sta $808\n lda #{control}\n sta $809\n", voice(0, 300, 0x9F, 0xFF)));
        go(&mut c, 14);
        heard(&mut c, 30).0
    };
    let plain = 3_579_545.0 / 32.0 / 300.0;
    assert!((bent(0) - plain).abs() < 2.5);
    for (c, by) in [(1, 15.0), (2, 60.0), (3, 240.0)] {
        let want = 3_579_545.0 / 32.0 / (300.0 + by);
        assert!((bent(c) - want).abs() < 3.0, "{c}: {} and it ought to be {want}", bent(c));
    }
}

// MARK: Discs

/// A disc with a second of sound, then a program that starts at $4000 with the System Card there, then two seconds of
/// sound: a tone. Everything goes in a folder of its own.
struct Made(PathBuf);
impl Drop for Made {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn disc(name: &str, source: &str) -> Made {
    let at = |source: &str, org: u32| asm::assemble(&format!(" .bank 0\n .org $E000\nStart: bra Start\n .bank 1\n .org ${org:X}\n{source}"), "disc.asm", 0, false, &Nothing).unwrap_or_else(|e| panic!("{e}")).rom().unwrap();
    let mut data = vec![0u8; 40 * 2048];
    let calls = "cd_read = $E009\n";
    let start = at(&format!("{calls} stz <$FC\n stz <$FD\n lda #2\n sta <$FE\n lda #4\n sta <$F8\n stz <$FA\n lda #$40\n sta <$FB\n lda #1\n sta <$FF\n jsr cd_read\n jmp $4000\n"), 0x4000);
    data[0x326..0x326 + 128].copy_from_slice(&start[0x2000..0x2080]);
    data[0x800 + 0x20..0x800 + 0x20 + 23].copy_from_slice(b"PC Engine CD-ROM SYSTEM");
    let main = at(source, 0x4000);
    data[0x1000..0x1000 + 0x2000].copy_from_slice(&main[0x2000..0x4000]);
    // Something to know each of the rest by
    for s in 10..40 {
        data[s * 2048..][..2048].iter_mut().enumerate().for_each(|(i, v)| *v = (s * 7 + i * 3) as u8);
    }
    let tone = |sectors: usize, loud: f64| (0..sectors * 588).flat_map(|i| {
        let v = ((i as f64 * 1000.0 * std::f64::consts::TAU / 44100.0).sin() * loud) as i16;
        [v.to_le_bytes(), v.to_le_bytes()].concat()
    }).collect::<Vec<u8>>();
    let dir = std::env::temp_dir().join(format!("macpce-test-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("1.bin"), tone(75, 0.0)).unwrap();
    std::fs::write(dir.join("2.iso"), &data).unwrap();
    std::fs::write(dir.join("3.bin"), tone(300, 12000.0)).unwrap();
    std::fs::write(dir.join("disc.cue"), "FILE \"1.bin\" BINARY\n TRACK 01 AUDIO\n  INDEX 01 00:00:00\nFILE \"2.iso\" BINARY\n TRACK 02 MODE1/2048\n  INDEX 01 00:00:00\nFILE \"3.bin\" BINARY\n TRACK 03 AUDIO\n  INDEX 01 00:00:00\n").unwrap();
    Made(dir)
}
fn insert(d: &Made) -> Console {
    Console::new(Arc::new(Cart::open(&d.0.join("disc.cue"), None).unwrap()), Setup::default())
}
/// Until the program says it's got to the end, by putting $A5 at $20.
fn finish(c: &mut Console) {
    for _ in 0..1500 {
        go(c, 1);
        c.board.sound.output.clear();
        if ram(c, 0x20) == 0xA5 {
            return;
        }
    }
    panic!("it never finished: it’s at {:04X}", c.cpu.pc);
}
const END: &str = "\n lda #$A5\n sta <$20\nend: bra end\n";

#[test]
fn our_system_card_starts_discs() {
    let d = disc("reads", &format!("
 lda #12
 sta <$FE
 stz <$FC
 stz <$FD
 stz <$F8
 lda #$08
 sta <$F9
 stz <$FA
 lda #$60
 sta <$FB
 stz <$FF
 jsr $E009      ; cd_read, of so many bytes
 sta <$10
 jsr $E05A      ; ex_getver
 stx <$11
 lda #200
 sta <$F8
 lda #123
 sta <$FA
 jsr $E0BD      ; ma_mul8u
 lda <$FC
 sta <$12
 lda <$FD
 sta <$13
 {END}"));
    let mut c = insert(&d);
    finish(&mut c);
    assert_eq!((ram(&c, 0x10), ram(&c, 0x11)), (0, 3));
    assert!(c.board.unit[0x2000..0x2800].iter().enumerate().all(|(i, v)| *v == (12 * 7 + i * 3) as u8), "the sector’s in memory");
    // A state from the middle of it goes on the same.
    let state = c.save_state();
    go(&mut c, 20);
    let after = c.save_state();
    c.load_state(&state).unwrap();
    go(&mut c, 20);
    assert!(c.save_state() == after);
}

/// The calls that work things out, against what they ought to say.
#[test]
fn system_card_sums() {
    let call = |n: usize| 0xE000 + n * 3;
    let ax = |v: u32| format!(" lda #{}\n sta <$F8\n lda #{}\n sta <$F9\n", v & 255, v >> 8 & 255);
    let bx = |v: u32| format!(" lda #{}\n sta <$FA\n lda #{}\n sta <$FB\n", v & 255, v >> 8 & 255);
    let keep = |from: usize, n: usize, to: usize| (0..n).map(|i| format!(" lda <${:X}\n sta <${:X}\n", from + i, to + i)).collect::<String>();
    let mut p = String::new();
    p += &format!("{}{} jsr {}\n{}", ax(200), bx(123), call(63), keep(0xFC, 2, 0x30));
    p += &format!("{}{} jsr {}\n{}", ax(0xFF & -7i32 as u32), bx(100), call(64), keep(0xFC, 2, 0x32));
    p += &format!("{}{} jsr {}\n{}", ax(54321), bx(43210), call(65), keep(0xFC, 4, 0x34));
    p += &format!("{}{} jsr {}\n{}", ax(54321), bx(123), call(67), keep(0xFC, 4, 0x38));
    p += &format!("{}{} jsr {}\n{}", ax(0xFFFF & -1000i32 as u32), bx(30), call(80 - 1), keep(0xFC, 4, 0x3C));
    p += &format!(" lda #47\n jsr {}\n sta <$40\n lda #$93\n jsr {}\n sta <$41\n", call(60), call(61));
    let d = disc("sums", &format!("{p}{END}"));
    let mut c = insert(&d);
    finish(&mut c);
    let w = |a: usize| ram(&c, a) as u32 | (ram(&c, a + 1) as u32) << 8;
    let l = |a: usize| w(a) | w(a + 2) << 16;
    assert_eq!((w(0x30), w(0x32) as i16, l(0x34)), (200 * 123, -700, 54321 * 43210));
    assert_eq!((w(0x38), w(0x3A)), (54321 / 123, 54321 % 123));
    assert_eq!(l(0x3C) as i32, -30000);
    assert_eq!((ram(&c, 0x40), ram(&c, 0x41)), (0x47, 93));
}

/// Speech, the CD's sound and backup memory, all by the card's calls.
#[test]
fn system_card_sound_and_saving() {
    let call = |n: usize| 0xE000 + n * 3;
    let set = |at: usize, v: u32| format!(" lda #{}\n sta <${at:X}\n lda #{}\n sta <${:X}\n", v & 255, v >> 8 & 255, at + 1);
    let byte = |at: usize, v: u32| format!(" lda #{v}\n sta <${at:X}\n");
    let mut p = String::new();
    // Into the speech chip's memory from memory, and back again.
    p += &format!(" jsr {}\n", call(16));
    p += &format!(" clx\n.f: txa\n sta $3000,x\n inx\n bne .f\n{}{}{}{} jsr {}\n", set(0xF8, 256), set(0xFA, 0x3000), set(0xFC, 0x1000), byte(0xFF, 0), call(19));
    p += &format!("{}{}{}{} jsr {}\n", set(0xF8, 256), set(0xFA, 0x3100), set(0xFC, 0x1000), byte(0xFF, 0), call(18));
    // Backup memory: written and read. The name's two bytes of its own, then ten letters.
    p += &format!("{} jsr {}\n sta <$30\n", set(0xF8, 0x3000) + " jmp past\nname: .db 0, 0, \"TESTING   \"\nwords: .db \"PC Engine SUBSYSTEM CARD MEMORY\"\npast: ", call(24));
    let name = |n: &str| format!(" lda #LOW({n})\n sta <$F8\n lda #HIGH({n})\n sta <$F9\n");
    p += &format!("{} lda #LOW(words)\n sta <$FA\n lda #HIGH(words)\n sta <$FB\n{}{} jsr {}\n sta <$31\n", name("name"), set(0xFC, 20), set(0xFE, 0), call(27));
    p += &format!("{}{}{}{} jsr {}\n sta <$32\n", name("name"), set(0xFA, 0x3200), set(0xFC, 20), set(0xFE, 0), call(26));
    // And the disc plays its third track.
    p += &format!("{}{}{}{} jsr {}\n sta <$33\n", set(0xF8, 3), byte(0xFB, 0x80), set(0xFC, 0x24), byte(0xFF, 0), call(6));
    let d = disc("sound", &format!("{p}{END}"));
    let mut c = insert(&d);
    finish(&mut c);
    assert_eq!(c.board.ram[0x1000..0x1100], c.board.ram[0x1100..0x1200], "it came back as it went in");
    assert_eq!((ram(&c, 0x31), ram(&c, 0x32), ram(&c, 0x33)), (0, 0, 0));
    assert_eq!(&c.board.ram[0x1200..0x1214], b"PC Engine SUBSYSTEM ");
    let (hz, side) = heard(&mut c, 60);
    assert!((hz - 1000.0).abs() < 10.0 && side[0] > 1000.0, "track 3’s a tone: {hz} {side:?}");
    assert_eq!(c.board.cd.player.state, pce_core::cdrom::PLAYING);
    c.board.sound.muted = 1 << pce_core::sound::DISC;
    go(&mut c, 30);
    assert!(heard(&mut c, 10).1[0] < 8.0, "silenced");
}

#[test]
fn a_disc_of_nothing() {
    // One with only music on, and one that isn't for the PC Engine: both of them leave the card saying so.
    let d = disc("other", END);
    std::fs::write(d.0.join("2.iso"), vec![0u8; 40 * 2048]).unwrap();
    std::fs::write(d.0.join("music.cue"), "FILE \"3.bin\" BINARY\n TRACK 01 AUDIO\n  INDEX 01 00:00:00\n").unwrap();
    for n in ["disc.cue", "music.cue"] {
        let mut c = Console::new(Arc::new(Cart::open(&d.0.join(n), None).unwrap()), Setup::default());
        go(&mut c, 400);
        assert!(c.cpu.pc >= 0xE000 && c.board.video.frame.pixels.iter().any(|p| *p != c.board.video.frame.pixels[0]), "{n}");
        assert_ne!(ram(&c, 0x20), 0xA5);
    }
    assert!(Cart::open(&d.0.join("missing.cue"), None).is_err());
}

#[test]
fn arcade_card() {
    // Its memory through a port that steps along by itself, by one and by what it's told; and its shifting.
    let p = " stz $1A02\n stz $1A03\n stz $1A04\n lda #1\n sta $1A07\n stz $1A08\n lda #$11\n sta $1A09\n ldx #8\n.w: txa\n sta $1A00\n dex\n bne .w\n stz $1A02\n stz $1A03\n stz $1A04\n clx\n.r: lda $1A00\n sta $2030,x\n inx\n cpx #8\n bne .r\n lda $1AFE\n sta <$40\n lda $1AFF\n sta <$41\n lda #$34\n sta $1AE0\n stz $1AE1\n stz $1AE2\n stz $1AE3\n lda #4\n sta $1AE4\n lda $1AE0\n sta <$42\n lda $1AE1\n sta <$43\n";
    let d = disc("arcade", &format!("{p}{END}"));
    let mut c = insert(&d);
    finish(&mut c);
    assert_eq!((0..8).map(|i| ram(&c, 0x30 + i)).collect::<Vec<_>>(), [8, 7, 6, 5, 4, 3, 2, 1]);
    assert_eq!([0x40, 0x41, 0x42, 0x43].map(|a| ram(&c, a)), [0x10, 0x51, 0x40, 0x03]);
    let without = Console::new(Arc::new(Cart::open(&d.0.join("disc.cue"), None).unwrap()), Setup { arcade: false, ..Setup::default() });
    assert!(without.board.cd.arcade.is_none());
}
