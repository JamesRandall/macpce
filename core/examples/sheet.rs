//! What a lot of programs have on the screen, on one sheet: `sheet FRAMES OUT.png COLUMNS FILE…`.

use pce_core::{cart::Cart, png, Console, Setup, Stop};
use std::path::Path;
use std::sync::Arc;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (n, columns): (u64, usize) = (a[0].parse().unwrap(), a[2].parse().unwrap());
    let (w, h) = (544, 484);
    let mut out = vec![0xFF60_6060u32; 0];
    let rows = a[3..].len().div_ceil(columns);
    out.resize(columns * (w + 8) * rows * (h + 8), 0xFF60_6060);
    for (i, p) in a[3..].iter().enumerate() {
        let cart = match Cart::open(Path::new(p), None) {
            Ok(c) => c,
            Err(e) => {
                println!("{p}: {e}");
                continue;
            }
        };
        let mut c = Console::new(Arc::new(cart), Setup::default());
        for _ in 0..n {
            while c.run(u64::MAX) != Stop::Frame {}
            c.settle();
            c.board.sound.output.clear();
        }
        let f = &c.board.video.frame;
        for y in 0..h {
            for x in 0..w {
                out[(i / columns * (h + 8) + y) * columns * (w + 8) + i % columns * (w + 8) + x] = f.pixels[y * f.height / h * f.width + x * f.width / w];
            }
        }
    }
    std::fs::write(&a[1], png::encode(&out, columns * (w + 8), 1, 1)).unwrap();
}
