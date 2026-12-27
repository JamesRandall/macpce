//! The machine described as JSON, for the debugger and for agents; and its video memory as pictures.

use crate::cart::Cart;
use crate::cdrom::{IDLE, PAUSED, PLAYING};
use crate::console::Console;
use crate::disc::{msf, Kind};
use crate::pads::{BUTTONS, MOUSE, MOUSE_BUTTONS, PORTS};
use crate::sound::{ADPCM, DISC, VOICES};
use crate::vdc::{self, map_size, Sprite, Vdc};
use crate::video::{self, rgb, Video};
use crate::{names, place};
use serde_json::{json, Value};

pub fn flags(p: u8) -> String {
    "nvtbdizc".chars().enumerate().map(|(i, c)| if p << i & 0x80 != 0 { c.to_ascii_uppercase() } else { c }).collect()
}

pub fn registers(c: &Console) -> Value {
    let z = &c.cpu;
    let r = |n: &str, v: u32, bits: u32| json!({"name": n, "value": v, "bits": bits});
    json!({
        "pc": c.pc(), "p": z.p, "flags": flags(z.p), "slow": c.board.slow(), "instructions": z.instructions, "interrupts": z.interrupts,
        "main": [r("A", z.a as u32, 8), r("X", z.x as u32, 8), r("Y", z.y as u32, 8), r("SP", z.s as u32, 8), r("PC", z.pc as u32, 16), r("P", z.p as u32, 8)],
        "banks": z.mpr.iter().enumerate().map(|(i, b)| { let mut v = r(&format!("MPR{i}"), *b as u32, 8); v["what"] = json!(bank(c, *b)); v }).collect::<Vec<_>>(),
    })
}

/// What's in a bank, in a word or two.
pub fn bank(c: &Console, b: u8) -> &'static str {
    use crate::board::Bank::*;
    match c.board.banks[b as usize] {
        Rom(_) if c.board.cart.disc.is_some() => "System Card",
        Rom(_) => "HuCard",
        Ram(_) => "RAM",
        Unit(_) => "CD RAM",
        Card(_) if c.board.cart.disc.is_some() => "Super RAM",
        Card(_) => "Card RAM",
        Arcade(_) => "Arcade Card",
        Save => "Backup RAM",
        Ports => "Hardware",
        Nothing => "Nothing",
    }
}

/// Which chip something's about: the second only if there's one.
fn chip<'a>(v: &'a Video, a: &Value) -> Result<&'a Vdc, String> {
    match a["chip"].as_u64().unwrap_or(0) {
        0 => Ok(&v.chips[0]),
        1 if v.sgx => Ok(&v.chips[1]),
        1 => Err("Only a SuperGrafx has a second video chip.".into()),
        _ => Err("It’s chip 0, or 1 on a SuperGrafx.".into()),
    }
}

fn one(v: &Vdc, i: usize) -> Value {
    let r = &v.regs;
    let status = v.peek_status();
    let (w, h) = map_size(r[vdc::MWR]);
    json!({
        "name": (["VDC", "VDC 2"][i]), "background": r[vdc::CR] & 0x80 != 0, "sprites": r[vdc::CR] & 0x40 != 0, "burst": v.burst, "scroll": [v.scroll_x, v.scroll_y], "map": [w, h], "spriteTable": r[vdc::DVSSR],
        "display": {"start": [(r[vdc::HSR] >> 8 & 0x7F) + 1, (r[vdc::VPR] >> 8) + 2], "size": [((r[vdc::HDR] & 0x7F) + 1) * 8, (r[vdc::VDW] & 0x1FF) + 1]}, "part": [format!("{:?}", v.across), format!("{:?}", v.down)], "raster": v.raster + 0x40,
        "access": {"background": r[vdc::MWR] & 3, "sprites": r[vdc::MWR] >> 2 & 3}, "hidden": v.hidden,
        "status": {"collision": status & vdc::COLLISION != 0, "overflow": status & vdc::OVERFLOW != 0, "raster": status & vdc::RASTER != 0, "spritesCopied": status & vdc::SPRITES_DONE != 0, "copied": status & vdc::COPY_DONE != 0, "vblank": status & vdc::VBLANK != 0, "busy": status & vdc::BUSY != 0},
        "interrupts": {"collision": r[vdc::CR] & 1 != 0, "overflow": r[vdc::CR] & 2 != 0, "raster": r[vdc::CR] & 4 != 0, "vblank": r[vdc::CR] & 8 != 0, "spritesCopied": r[vdc::DCR] & 1 != 0, "copied": r[vdc::DCR] & 2 != 0, "rasterLine": r[vdc::RCR], "asking": v.irq},
        "dma": {"copying": v.copying(), "from": r[vdc::SOUR], "to": r[vdc::DESR], "length": r[vdc::LENR], "sprites": if r[vdc::DCR] & 0x10 != 0 { "every frame" } else if v.satb_due { "at the next vblank" } else { "off" }},
        "registers": r.iter().enumerate().filter(|(i, _)| !names::VDC[*i].is_empty()).map(|(i, x)| json!({"register": i, "name": names::VDC[i], "value": x})).collect::<Vec<_>>(),
    })
}

fn time(lba: i32) -> String {
    let [m, s, f] = msf(lba);
    format!("{m:02}:{s:02}.{f:02}")
}

fn cd(c: &Console) -> Value {
    let b = &c.board;
    let d = &b.cd;
    let Some(disc) = &d.disc else { return Value::Null };
    let (p, s) = (&d.player, &d.speech);
    const COMMANDS: [(u8, &str); 8] = [(0x00, "Is it ready?"), (0x03, "What went wrong?"), (0x08, "Read"), (0xD8, "Play from"), (0xD9, "Play to"), (0xDA, "Pause"), (0xDD, "Where is it?"), (0xDE, "What’s on it?")];
    json!({
        "phase": d.phase.name(), "sector": d.sector, "left": d.to_read, "place": time(d.sector as i32), "reads": d.reads,
        "interrupts": {"enabled": d.enabled, "asking": d.active}, "locked": d.locked, "superCard": d.super_card,
        "history": d.history.iter().rev().take(16).map(|(at, c, n)| json!({"seconds": *at as f64 / crate::board::HZ as f64, "name": COMMANDS.iter().find(|x| x.0 == c[0]).map_or("Something else", |x| x.1), "hex": c[..(*n as usize).min(10)].iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(" ")})).collect::<Vec<_>>(),
        "audio": {"state": match p.state { PLAYING => "playing", PAUSED => "paused", IDLE => "idle", _ => "stopped" }, "from": p.from, "to": p.to, "sector": p.sector, "place": time(p.sector as i32), "track": disc.tracks[disc.track_at(p.sector as i32)].number},
        "adpcm": {"playing": s.playing, "address": s.address, "readFrom": s.read_at, "writeTo": s.write_at, "left": s.left, "control": s.control, "hz": 32_000.0 / (16 - (s.rate & 15) as u32) as f64, "dma": s.dma & 3 != 0},
        "fader": {"value": d.fader, "adpcm": d.faded(true, b.now), "audio": d.faded(false, b.now)},
        "arcade": d.arcade.as_ref().map_or(Value::Null, |a| json!({"value": a.value, "ports": a.ports.iter().map(|p| json!({"base": p.base, "offset": p.offset, "step": p.step, "control": p.control})).collect::<Vec<_>>()})),
    })
}

pub fn hardware(c: &Console) -> Value {
    let b = &c.board;
    let v = &b.video;
    let picture = json!({
        "supergrafx": v.sgx, "width": v.frame.width, "height": v.frame.height, "line": v.line, "lines": v.vce.lines(), "dot": v.dot(b.now), "frame": v.frame_number, "vblank": v.vblank(), "refresh": b.refresh_rate(),
        "dotClock": ([10.74, 7.16, 5.37][v.vce.dot() as usize - 2]), "grey": v.vce.grey(), "colourAddress": v.vce.address,
        "border": rgb(v.vce.colours[256]), "backdrop": rgb(v.vce.colours[0]),
    });
    let chips: Vec<Value> = v.chips[..1 + v.sgx as usize].iter().enumerate().map(|(i, x)| one(x, i)).collect();
    let pads: Vec<Value> = b.pads.ports.iter().map(|p| {
        let names: &[&str] = if p.kind == MOUSE { &MOUSE_BUTTONS } else { &BUTTONS };
        json!({"kind": PORTS[p.kind as usize & 3], "buttons": names.iter().enumerate().filter(|(i, _)| p.buttons >> i & 1 != 0).map(|x| *x.1).collect::<Vec<_>>()})
    }).collect();
    let p = &b.sound.psg;
    let muted = |i: usize| b.sound.muted >> i & 1 != 0;
    let mut voices: Vec<Value> = p.voices.iter().enumerate().map(|(i, x)| {
        let [l, r] = p.volumes(i);
        let kind = if x.is_direct() { "direct" } else if i >= 4 && x.is_noise() { "noise" } else { "wave" };
        json!({
            "voice": i, "name": VOICES[i], "kind": kind, "phase": if x.on() { "on" } else { "off" }, "level": if x.on() { l.max(r) * 1023 / 65280 } else { 0 }, "volume": [l * 127 / 65280, r * 127 / 65280], "hz": if x.is_direct() { 0.0 } else { p.hz(i, crate::board::HZ as f64) }, "output": x.out, "muted": muted(i),
            "period": x.period, "loudness": x.control & 31, "balance": [x.balance >> 4, x.balance & 15], "wave": x.wave, "noise": x.noise & 0x80 != 0, "bent": i == 0 && p.bending(),
        })
    }).collect();
    let d = &b.cd;
    for (i, kind, on, out, hz) in [(ADPCM, "adpcm", d.speech.playing, b.sound.speech, 32_000.0 / (16 - (d.speech.rate & 15) as u32) as f64), (DISC, "disc", d.disc.is_some() && d.player.state == PLAYING, (b.sound.disc.0 + b.sound.disc.1) / 2, 44_100.0)] {
        let loud = d.faded(i == ADPCM, b.now);
        voices.push(json!({"voice": i, "name": VOICES[i], "kind": kind, "phase": if on { "on" } else { "off" }, "level": if on { out.abs().min(32767) >> 5 } else { 0 }, "volume": [loud * 127 / 256, loud * 127 / 256], "hz": if on { hz } else { 0.0 }, "output": out, "muted": muted(i)}));
    }
    json!({
        "picture": picture, "chips": chips,
        "priority": if v.sgx { json!({"priority": v.vpc.priority, "windows": v.vpc.windows, "stSecond": v.vpc.st_second}) } else { Value::Null },
        "interrupts": {"disabled": b.disabled, "asking": b.asking(), "list": ([("IRQ2", "CD", 1), ("IRQ1", "Video", 2), ("TIMER", "Timer", 4)].map(|(n, w, bit)| json!({"name": n, "what": w, "asking": b.asking() & bit != 0, "disabled": b.disabled & bit != 0})))},
        "timer": {"on": b.timer_on, "count": b.timer_count, "reload": b.timer_reload, "hz": crate::board::HZ as f64 / 3072.0 / (b.timer_reload as f64 + 1.0)},
        "pads": pads, "tap": b.pads.tap(),
        "sound": {"voices": voices, "balance": [p.balance >> 4, p.balance & 15], "lfo": {"on": p.bending(), "rate": p.lfo, "depth": p.lfo_control & 3}},
        "cd": cd(c), "cardBank": if b.cart.board == crate::cart::Board::Banked { json!(b.high) } else { Value::Null },
    })
}

pub fn cart(c: &Cart) -> Value {
    let tracks = c.disc.as_ref().map_or(vec![], |d| d.tracks.iter().map(|t| json!({"number": t.number, "kind": if t.kind == Kind::Audio { "audio" } else { "data" }, "start": t.start, "length": time((t.end - t.start).max(0) - 150), "sectors": t.end - t.start})).collect());
    json!({
        "title": c.title, "kind": if c.disc.is_some() { "disc" } else { "card" }, "layout": c.board_name(), "size": c.disc.as_ref().map_or(c.rom.len(), |d| d.end().max(0) as usize * 2048), "romSize": c.rom.len(), "supergrafx": c.sgx, "american": c.reversed, "header": c.header,
        "crc": format!("{:08x}", c.crc), "id": format!("{:08x}", c.id), "tracks": tracks, "boots": c.disc.as_ref().is_none_or(|d| d.boots),
        "system": c.system.as_ref().map_or(Value::Null, |s| json!({"name": s.name, "ours": s.ours, "super": s.super_card, "crc": format!("{:08x}", s.crc)})),
        "ram": 2048, "battery": true,
    })
}

pub fn sprites(c: &Console, a: &Value) -> Result<Value, String> {
    let v = chip(&c.board.video, a)?;
    let (w, h) = (((v.regs[vdc::HDR] & 0x7F) + 1) as i16 * 8, (v.regs[vdc::VDW] & 0x1FF) as i16 + 1);
    Ok((0..64).map(|n| {
        let s = Sprite::of(&v.sprites[n * 4..n * 4 + 4]);
        json!({
            "number": n, "x": s.x, "y": s.y, "width": s.width, "height": s.height, "pattern": s.pattern, "address": s.pattern as u32 * 64, "palette": s.palette, "front": s.front, "flipX": s.flip_x, "flipY": s.flip_y,
            "visible": s.x > -(s.width as i16) && s.x < w && s.y > -(s.height as i16) && s.y < h,
        })
    }).collect())
}

const CLEAR: u32 = 0;

/// Video memory as a picture: `tiles`, `patterns`, `map`, `sprites`, `sprite`, `palette` or `screen`. RGBA, clear where there's nothing.
pub fn picture(c: &Console, what: &str, a: &Value) -> Result<(usize, usize, Vec<u32>), String> {
    let video = &c.board.video;
    let v = chip(video, a)?;
    let number = |k: &str, or: u64| a[k].as_u64().unwrap_or(or) as usize;
    let word = |at: usize| v.vram.get(at).copied().unwrap_or(0);
    let colour = |i: usize| rgb(video.vce.colours[i & 511]);
    let put = |out: &mut [u32], w: usize, x: usize, y: usize, c: u32| if x < w { if let Some(o) = out.get_mut(y * w + x) { *o = c } };
    // A character of the background's, at a word address.
    let tile = |out: &mut [u32], w: usize, x: usize, y: usize, at: usize, palette: usize| {
        for dy in 0..8 {
            let (l, h) = (word(at + dy), word(at + dy + 8));
            for dx in 0..8 {
                let bit = 7 - dx;
                let k = (l >> bit & 1 | l >> bit >> 7 & 2 | (h >> bit & 1) << 2 | (h >> bit >> 8 & 1) << 3) as usize;
                if k != 0 {
                    put(out, w, x + dx, y + dy, colour(palette * 16 + k));
                }
            }
        }
    };
    // Sixteen by sixteen of a sprite.
    let pattern = |out: &mut [u32], w: usize, x: usize, y: usize, n: usize, palette: usize, (flip_x, flip_y): (bool, bool)| {
        for dy in 0..16 {
            let p: [u16; 4] = std::array::from_fn(|i| word(n * 64 + i * 16 + dy));
            for dx in 0..16 {
                let k = p.iter().enumerate().fold(0, |v, (i, p)| v | (p >> (15 - dx) & 1) << i) as usize;
                if k != 0 {
                    put(out, w, x + if flip_x { 15 - dx } else { dx }, y + if flip_y { 15 - dy } else { dy }, colour(256 + palette * 16 + k));
                }
            }
        }
    };
    let sprite = |out: &mut [u32], w: usize, n: usize, ox: usize, oy: usize| {
        let s = Sprite::of(&v.sprites[n * 4..n * 4 + 4]);
        let (across, down) = (s.width as usize / 16, s.height as usize / 16);
        for (y, x) in (0..down).flat_map(|y| (0..across).map(move |x| (y, x))) {
            let (px, py) = (if s.flip_x { across - 1 - x } else { x }, if s.flip_y { down - 1 - y } else { y });
            pattern(out, w, ox + x * 16, oy + y * 16, s.pattern as usize | py << 1 | px, s.palette as usize, (s.flip_x, s.flip_y));
        }
    };
    Ok(match what {
        "screen" => (video.frame.width, video.frame.height, video.frame.pixels.clone()),
        "palette" => (16, 32, (0..512).map(colour).collect()),
        "tiles" | "patterns" => {
            let size = if what == "tiles" { 8 } else { 16 };
            let (at, palette) = (number("address", 0), number("palette", 0) & 15);
            let columns = number("columns", 16).clamp(1, 64);
            let rows = number("rows", 32).clamp(1, 128);
            let w = columns * size;
            let mut out = vec![CLEAR; w * rows * size];
            for t in 0..columns * rows {
                let (x, y) = (t % columns * size, t / columns * size);
                if size == 8 { tile(&mut out, w, x, y, at + t * 16, palette) } else { pattern(&mut out, w, x, y, at / 64 + t, palette, (false, false)) }
            }
            (w, rows * size, out)
        }
        "map" => {
            let (cols, rows) = map_size(v.regs[vdc::MWR]);
            let (cols, rows) = (cols as usize, rows as usize);
            let mut out = vec![CLEAR; cols * 8 * rows * 8];
            for (y, x) in (0..rows).flat_map(|y| (0..cols).map(move |x| (y, x))) {
                let e = word(y * cols + x) as usize;
                tile(&mut out, cols * 8, x * 8, y * 8, (e & 0xFFF) * 16, e >> 12);
            }
            (cols * 8, rows * 8, out)
        }
        "sprite" => {
            let n = number("number", 0).min(63);
            let s = Sprite::of(&v.sprites[n * 4..n * 4 + 4]);
            let mut out = vec![CLEAR; s.width as usize * s.height as usize];
            sprite(&mut out, s.width as usize, n, 0, 0);
            (s.width as usize, s.height as usize, out)
        }
        // All of them, sixteen to a row, each in as much room as the largest takes.
        "sprites" => {
            let mut out = vec![CLEAR; 32 * 16 * 64 * 4];
            (0..64).for_each(|n| sprite(&mut out, 32 * 16, n, n % 16 * 32, n / 16 * 64));
            (32 * 16, 64 * 4, out)
        }
        _ => return Err(format!("There’s no picture of “{what}”: it’s screen, tiles, patterns, map, sprites, sprite or palette.")),
    })
}

/// What the picture log calls one of its registers.
pub fn logged(r: u16) -> String {
    match r {
        video::COLOUR => "Colour".into(),
        video::CONTROL => "Dot clock".into(),
        r if r >= video::PRIORITY => ["Priority", "Priority", "Window 1", "Window 1", "Window 2", "Window 2", "ST goes to", ""][(r - video::PRIORITY) as usize & 7].into(),
        r => {
            let n = match names::VDC[r as usize & 0x1F] { "VWR" => "Video memory", n => n };
            if r >= video::SECOND { format!("{n} (2)") } else { n.into() }
        }
    }
}

/// How the debugger writes an address.
pub fn written(a: u32) -> String {
    place::text(a)
}
