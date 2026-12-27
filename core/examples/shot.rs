//! Runs something for so many frames and saves what's on the screen:
//! `shot FILE FRAMES OUT.png [BUTTON@FRAME…]`. SYSTEM is a System Card to use.

use pce_core::{cart::{Cart, System}, console::buttons, png, Console, Setup, Stop};
use std::path::Path;
use std::sync::Arc;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let system = std::env::var("SYSTEM").ok().map(|p| System::open(Path::new(&p)).unwrap());
    let cart = Cart::open(Path::new(&a[0]), system).unwrap();
    let mut c = Console::new(Arc::new(cart), Setup::default());
    let held: Vec<(u64, u16)> = a[3..].iter().map(|x| x.split_once('@').map(|(b, f)| (f.parse().unwrap(), buttons(&[b]).unwrap())).unwrap()).collect();
    let started = std::time::Instant::now();
    let n: u64 = a[1].parse().unwrap();
    let mut audio = vec![];
    let mut loudest = 0;
    for f in 0..n {
        c.board.pads.ports[0].buttons = held.iter().filter(|h| (h.0..h.0 + 6).contains(&f)).fold(0, |v, h| v | h.1);
        while c.run(u64::MAX) != Stop::Frame {}
        c.settle();
        audio.clear();
        c.take_audio(&mut audio);
        loudest = loudest.max(audio.iter().map(|s| s.unsigned_abs()).max().unwrap_or(0));
    }
    let f = &c.board.video.frame;
    println!("{}x{}, pc {:04X}, loudest {loudest}, {:.0} frames a second", f.width, f.height, c.cpu.pc, n as f64 / started.elapsed().as_secs_f64());
    let across = (1080 / f.width).max(1);
    std::fs::write(&a[2], png::encode(&f.pixels, f.width, across, 4)).unwrap();
}
