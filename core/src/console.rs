//! The whole machine.

use crate::board::{Board, HZ, TOP};
use crate::cart::Cart;
use crate::cpu::Cpu;
use crate::pads::BUTTONS;
use crate::place;
use crate::state::{State, Sync};
use std::sync::Arc;

/// Why the machine stopped running.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Stop {
    /// It ran as long as it was asked to.
    Done,
    /// A frame finished.
    Frame,
    /// The debugger stopped it.
    Debugger,
}

/// Where the console was sold, which programs can tell.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Region {
    /// An American one, which is what suits everything: only American games look.
    #[default]
    Auto,
    America,
    Japan,
}
pub const REGIONS: [(&str, Region); 3] = [("auto", Region::Auto), ("america", Region::America), ("japan", Region::Japan)];
impl Region {
    pub fn name(self) -> &'static str {
        if self == Region::Japan { "japan" } else { "america" }
    }
}

/// Which console it is.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Model {
    /// Whichever the HuCard's for.
    #[default]
    Auto,
    Plain,
    SuperGrafx,
}
pub const MODELS: [(&str, Model); 3] = [("auto", Model::Auto), ("pcengine", Model::Plain), ("supergrafx", Model::SuperGrafx)];

/// How the console's set up.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Setup {
    pub region: Region,
    pub model: Model,
    /// There's an Arcade Card, if there's a disc and a System Card it goes with.
    pub arcade: bool,
}
impl Default for Setup {
    fn default() -> Setup {
        Setup { region: Region::Auto, model: Model::Auto, arcade: true }
    }
}

pub struct Console {
    pub cpu: Cpu,
    pub board: Board,
    pub setup: Setup,
}

const MAGIC: &[u8; 8] = b"MACPCE\x00\x01";
/// The magic, what it was running, and its System Card.
const HEAD: usize = 16;

impl Console {
    pub fn new(cart: Arc<Cart>, setup: Setup) -> Console {
        let mut c = Console { cpu: Cpu::default(), board: Self::board(&cart, setup), setup };
        c.cpu.reset(&mut c.board);
        c
    }
    fn board(cart: &Arc<Cart>, s: Setup) -> Board {
        let sgx = match s.model { Model::Auto => cart.sgx, m => m == Model::SuperGrafx };
        Board::new(cart.clone(), s.region != Region::Japan, sgx, s.arcade)
    }

    /// Off and on again. Saved games stay, and so do the controllers.
    pub fn power_cycle(&mut self) {
        let mut b = Self::board(&self.board.cart, self.setup);
        b.save = std::mem::take(&mut self.board.save);
        for (new, old) in b.pads.ports.iter_mut().zip(&self.board.pads.ports) {
            *new = crate::pads::Port::new(old.kind);
            new.buttons = old.buttons;
        }
        b.sound.muted = self.board.sound.muted;
        for (new, old) in b.video.chips.iter_mut().zip(&self.board.video.chips) {
            new.hidden = old.hidden;
        }
        b.video.log_changes = self.board.video.log_changes;
        self.board = b;
        self.cpu = Cpu::default();
        self.cpu.reset(&mut self.board);
    }

    /// What Run and Select together do, in most programs: but this always does. Memory keeps what it had.
    pub fn reset(&mut self) {
        let (ram, unit, card) = (std::mem::take(&mut self.board.ram), std::mem::take(&mut self.board.unit), std::mem::take(&mut self.board.card));
        self.power_cycle();
        (self.board.ram, self.board.unit, self.board.card) = (ram, unit, card);
    }

    pub fn seconds(&self) -> f64 {
        self.board.now as f64 / HZ as f64
    }

    // MARK: Running

    /// One instruction, or an interrupt.
    #[inline(always)]
    pub fn step(&mut self) {
        self.cpu.step(&mut self.board);
    }

    /// Runs until `target`, in clocks since it was switched on, or until a frame finishes.
    pub fn run(&mut self, target: u64) -> Stop {
        while self.board.now < target {
            self.step();
            if self.board.video.frame_ready {
                self.board.video.frame_ready = false;
                return Stop::Frame;
            }
        }
        Stop::Done
    }

    /// Brings everything up to now, so the sound's all there to be taken.
    pub fn settle(&mut self) {
        self.board.settle();
    }
    /// Makes the picture be as it is this moment, for when it's stopped partway down one.
    pub fn compose(&mut self) {
        self.board.settle();
        self.board.video.compose();
    }
    pub fn take_audio(&mut self, into: &mut Vec<i16>) {
        into.append(&mut self.board.sound.output);
    }

    // MARK: Addresses

    /// Where an address is, whichever way it's been written: see `place`.
    pub fn physical(&self, a: u32) -> u32 {
        if a & place::PLACE == 0 && a < 0x1_0000 { self.cpu.physical(a as u16) } else { a & (TOP - 1) }
    }
    /// Something the processor sees at an address now, by where it really is.
    pub fn place(&self, a: u16) -> u32 {
        place::at(self.cpu.physical(a), a >> 13)
    }
    /// Somewhere in memory, as the processor would find it if it can.
    pub fn locate(&self, a: u32) -> u32 {
        let bank = (a >> 13 & 0xFF) as u8;
        let page = (0..8).rev().find(|i| self.cpu.mpr[*i] == bank).unwrap_or(match bank { 0xFF => 0, 0xF7..=0xFB => 1, 0 => 7, _ => 2 });
        place::at(a, page as u16)
    }
    pub fn pc(&self) -> u32 {
        self.place(self.cpu.pc)
    }

    // MARK: Save states

    fn sync(&mut self, s: &mut State) {
        self.cpu.sync(s);
        self.board.sync(s);
    }
    /// Which System Card, or none.
    fn system(&self) -> u32 {
        self.board.cart.system.as_ref().map_or(0, |s| s.crc)
    }

    /// Everything but what's on the HuCard or the disc.
    pub fn save_state(&mut self) -> Vec<u8> {
        let mut s = State::saver();
        s.bytes(&mut MAGIC.clone());
        let mut ids = [self.board.cart.id, self.system()];
        ids.sync(&mut s);
        self.shape().sync(&mut s);
        self.sync(&mut s);
        s.finish()
    }
    /// What sort of console it is, which a state only fits if it was the same.
    fn shape(&self) -> u8 {
        self.board.video.sgx as u8 | (self.board.cd.arcade.is_some() as u8) << 1
    }

    /// Goes back to a saved state. If it can't, the machine's as it was.
    pub fn load_state(&mut self, data: &[u8]) -> Result<(), String> {
        let mut magic = [0u8; 8];
        let mut ids = [0u32; 2];
        let mut shape = 0u8;
        let mut s = State::loader(data);
        s.bytes(&mut magic);
        ids.sync(&mut s);
        shape.sync(&mut s);
        if &magic != MAGIC {
            return Err(if magic[..7] == MAGIC[..7] { "This state is from a different version of MacPCE.".into() } else { "This isn’t a MacPCE state.".into() });
        }
        if ids[0] != self.board.cart.id {
            return Err("This state was saved with a different game.".into());
        }
        if ids[1] != self.system() {
            return Err("This state was saved with a different System Card.".into());
        }
        if shape != self.shape() {
            return Err("This state was saved with a different console: one of them has a second video chip, or an Arcade Card, and the other hasn’t.".into());
        }
        let before = self.save_state();
        self.sync(&mut s);
        if !s.complete() {
            let mut b = State::loader(&before[HEAD + 1..]);
            self.sync(&mut b);
            return Err("This state is damaged.".into());
        }
        Ok(())
    }
}

/// Buttons' names as bits.
pub fn buttons(names: &[&str]) -> Result<u16, String> {
    names.iter().try_fold(0, |v, n| BUTTONS.iter().position(|b| b.eq_ignore_ascii_case(n)).map(|i| v | 1 << i).ok_or(format!("“{n}” isn’t a button. They’re: {}.", BUTTONS.join(", "))))
}
