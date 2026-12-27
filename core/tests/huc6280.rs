//! The processor, an instruction at a time, against SingleStepTests' HuC6280
//! set (https://github.com/SingleStepTests/huc6280, MIT): what's left in the
//! registers and memory, and what's on the bus in every cycle.
//!
//!     PCE_CPU_TESTS=…/huc6280/v1 cargo test --profile quick --test huc6280 -- --nocapture

use pce_core::cpu::{Bus, Cpu};

/// All the memory there could be, and nothing else.
struct Flat {
    memory: Vec<u8>,
    cycles: Vec<(u8, u32, u8)>,
}
const READ: u8 = 1;
const WRITE: u8 = 2;

impl Bus for Flat {
    fn read(&mut self, a: u32) -> u8 {
        let v = self.memory[a as usize];
        self.cycles.push((READ, a, v));
        v
    }
    fn write(&mut self, a: u32, v: u8) {
        self.memory[a as usize] = v;
        self.cycles.push((WRITE, a, v));
    }
    fn idle(&mut self) {
        self.cycles.push((0, 0, 0));
    }
    fn video(&mut self, register: u8, v: u8) {
        // (They leave this out: it doesn't come off the bus they watch.)
        self.cycles.push((0, register as u32, v));
    }
    fn slow(&mut self, _: bool) {}
    fn interrupts(&self) -> u8 {
        0
    }
    fn timer(&self) -> bool {
        false
    }
}

struct Reader<'a>(&'a [u8]);
impl Reader<'_> {
    fn u8(&mut self) -> u8 {
        let v = self.0[0];
        self.0 = &self.0[1..];
        v
    }
    fn u32(&mut self) -> u32 {
        let (v, rest) = self.0.split_at(4);
        self.0 = rest;
        u32::from_le_bytes(v.try_into().unwrap())
    }
    fn state(&mut self) -> (Cpu, Vec<(u32, u8)>) {
        self.u32();
        let mut c = Cpu { a: self.u8(), x: self.u8(), y: self.u8(), s: self.u8(), p: self.u8(), ..Cpu::default() };
        c.pc = self.u8() as u16 | (self.u8() as u16) << 8;
        c.mpr = std::array::from_fn(|_| self.u8());
        let n = self.u32();
        (c, (0..n).map(|_| (self.u32(), self.u8())).collect())
    }
}
fn registers(c: &Cpu) -> (u8, u8, u8, u8, u8, u16, [u8; 8]) {
    (c.a, c.x, c.y, c.s, c.p, c.pc, c.mpr)
}

/// How many passed, how many there were, and what was wrong with the first that didn't.
fn file(b: &[u8], bus: &mut Flat) -> (usize, usize, Option<String>) {
    let mut r = Reader(b);
    let total = r.u32() as usize;
    let (mut passed, mut why) = (0, None);
    // What TMA gives when it's asked for nothing is left over from the case before.
    let mut last = 0;
    for _ in 0..total {
        r.u32();
        let name = String::from_utf8_lossy(&r.0[..50]).trim_end_matches(['\0', ' ']).to_string();
        r.0 = &r.0[50..];
        r.u32();
        let (mut c, before) = r.state();
        let (want, after) = r.state();
        let (count, recorded) = (r.u32() as usize, r.u32() as usize);
        let cycles: Vec<u32> = (0..recorded).map(|_| r.u32()).collect();
        for (a, v) in &before {
            bus.memory[*a as usize] = *v;
        }
        bus.cycles.clear();
        c.mpr_last = last;
        c.step(bus);
        last = c.mpr_last;
        // A block move of more than they had room for: they've left out some of what was in memory,
        // so only what it did as far as they go can be told, and how long it all was.
        let long = recorded < count;
        let mut wrong = vec![];
        if if long { (c.s, c.p, c.pc) != (want.s, want.p, want.pc) } else { registers(&c) != registers(&want) } {
            wrong.push(format!("registers {:X?}, not {:X?}", registers(&c), registers(&want)));
        }
        if let Some((a, v)) = after.iter().find(|(a, v)| !long && bus.memory[*a as usize] != *v) {
            wrong.push(format!("${a:06X} is {:02X}, not {v:02X}", bus.memory[*a as usize]));
        }
        if bus.cycles.len() != count {
            wrong.push(format!("{} cycles, not {count}", bus.cycles.len()));
        }
        for (i, (w, g)) in cycles.iter().zip(&bus.cycles).enumerate() {
            // (A read that's thrown away may as well not be one.)
            let want = if w & 4 != 0 { 0 } else { (w & 3) as u8 };
            if want != g.0 || want != 0 && (w >> 3 & 0x1F_FFFF, (w >> 24) as u8) != (g.1, g.2) {
                wrong.push(format!("cycle {i} is {g:X?}, not {:X?}", (w & 7, w >> 3 & 0x1F_FFFF, w >> 24)));
                break;
            }
        }
        if wrong.is_empty() {
            passed += 1;
        } else if why.is_none() {
            why = Some(format!("{name}: {}", wrong.join("; ")));
        }
        for (a, _) in before.iter().chain(&after) {
            bus.memory[*a as usize] = 0;
        }
        for (kind, a, _) in &bus.cycles {
            if *kind == WRITE {
                bus.memory[*a as usize & 0x1F_FFFF] = 0;
            }
        }
    }
    (passed, total, why)
}

#[test]
fn single_step() {
    let Ok(dir) = std::env::var("PCE_CPU_TESTS") else {
        println!("PCE_CPU_TESTS isn’t set: skipped");
        return;
    };
    let next = std::sync::atomic::AtomicUsize::new(0);
    let results = std::sync::Mutex::new(vec![]);
    std::thread::scope(|s| {
        for _ in 0..3 {
            s.spawn(|| {
                let mut bus = Flat { memory: vec![0; 0x20_0000], cycles: vec![] };
                loop {
                    let op = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if op > 255 {
                        break;
                    }
                    let b = std::fs::read(format!("{dir}/{op:02x}.json.bin")).unwrap();
                    results.lock().unwrap().push((op, file(&b, &mut bus)));
                }
            });
        }
    });
    let mut r = results.into_inner().unwrap();
    r.sort_by_key(|r| r.0);
    for (op, (passed, total, why)) in &r {
        if passed != total {
            println!("{op:02X}: {passed} of {total}. {}", why.clone().unwrap_or_default());
        }
    }
    let (passed, total) = r.iter().fold((0, 0), |s, r| (s.0 + r.1.0, s.1 + r.1.1));
    println!("HuC6280: {passed} of {total} passed, in {} files", r.len());
    assert_eq!(passed, total);
}
