//! A PC Engine: no windows, clocks or threads. The same things done to it at
//! the same times always have the same results.

#![allow(clippy::precedence)]

pub mod asm;
pub mod board;
pub mod cart;
pub mod cdrom;
pub mod console;
pub mod cpu;
pub mod debug;
pub mod disasm;
pub mod disc;
pub mod expr;
pub mod inspect;
pub mod isa;
pub mod names;
pub mod pads;
pub mod place;
pub mod png;
pub mod rewind;
pub mod session;
pub mod sound;
pub mod state;
pub mod symbols;
pub mod system;
pub mod vdc;
pub mod video;

pub use console::{Console, Setup, Stop};
