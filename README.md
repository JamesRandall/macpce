# MacPCE

A PC Engine, TurboGrafx-16 and SuperGrafx emulator for the Mac and Linux, with the CD-ROM² and Arcade Card: a Rust core with a native app for each (SwiftUI and Metal, or GTK 4 and libadwaita), a Game Library, a debugger that steps backwards, and an MCP server for AI agents.

![The welcome screen](docs/welcome.jpg)

It comes with three small programs of its own, so there's something to run. It doesn't come with games: use ones you own.

MacPCE is a sibling of the [Acorn Playground](https://acornplayground.org) emulators, and is built the way they are:

- **[MacBeeb](https://github.com/acorn-playground/macbeeb)**: the BBC Micro
- **[MacElk](https://github.com/acorn-playground/macelk)**: the Acorn Electron
- **[MacArch](https://github.com/acorn-playground/macarch)**: the Acorn Archimedes

You can try all three in your browser at [acornplayground.org](https://acornplayground.org).

## Build and run

You need macOS 26, Xcode 26 and Rust (`rustup`, with the `aarch64-apple-darwin` target, and `x86_64-apple-darwin` for universal builds).

```sh
scripts/build-app.sh && open build/MacPCE.app
DEV=1 scripts/build-app.sh      # while working on it: quicker
```

`scripts/release.sh` makes a signed and notarised release.

### On Linux

MacPCE is a GNOME app on Linux, with the same core, library, debugger and agent tools. Releases have a `.deb` for Ubuntu and Debian (26.04's libraries or later) and a `.tar.xz` with an installer for others, for Intel and Arm. To build it you need Swift 6.2, Rust, GTK 4 and libadwaita:

```sh
scripts/linux-deps.sh           # what it builds against
scripts/install-linux.sh        # builds it, and installs it in ~/.local
```

Shortcuts use Ctrl where this page has ⌘. [docs/linux.md](docs/linux.md) has the rest.

## The app

![Firefly, one of the programs that come with it](docs/console.jpg)

- **Welcome screen**, with ways into the console, the library and the debugger. Choose what opens first at its foot.
- **HuCards**: PCE, SGX and BIN, zipped or not, with or without a header, American ones (whose bits are the other way round) included. **Discs**: CUE with BIN, ISO or WAV, CHD, CCD and ISO. **Source**: `.asm` files are assembled and run. Open one, drop it on the window, or double-click it in the Finder.
- **Game Library** (⌘L): drag in games or whole folders. They stay where they are. Covers are yours to choose. The PC Engine Classics shelf is a Top 25 that lights up as you add your own.
- **States**: Quick Save ⌘S, Quick Load ⌥⌘S, four slots, or files. Games continue where you left them.
- **Saved games**: the CD unit's backup memory is kept as an `.srm` file for each game, which you can copy in and out.
- **Rewind** (⌘Z, or ⌥⌘Z for the timeline) over the last minute.
- **Controllers**: anything that works with your Mac, for up to five players, with two buttons or six. Or the keyboard: arrows, Z and X are II and I, C, A, S and D are III to VI, Return Run, Space Select. Change them in Settings. Your mouse can be the PC Engine's.
- PC Engine or SuperGrafx, American or Japanese, chosen by the game or by you; sharp, smooth or CRT display, screenshots, movies, full speed.

### System Cards

A disc needs a System Card to start it. The real ones are copyrighted, so they aren't here. MacPCE has a small free one of its own (`resources/card/Card.asm`), written from public documentation, with the calls for reading, CD audio, ADPCM, backup memory, pads, the screen and arithmetic. It runs a good deal of homebrew. It hasn't the music player, the graphics BIOS or the Kanji font, nor square roots, sines, cosines and arctangents, so most games that were sold need a real card. Add yours in Settings ▸ CD-ROM²: MacPCE knows it by its contents. (`--system FILE` for `macpce-cli` and `macpce-mcp`.)

## The debugger (⌘D)

![The debugger, stopped at a video interrupt](docs/debugger.png)

Disassembly with your source lines; an editor for every kind of memory; registers, banks, the call stack and the hardware. Breakpoints on code, reads, writes, interrupts, crashes and lines of the picture, with conditions, counts, and messages instead of stopping. Step over F6, into F7, out F8, a frame F9, **back ⇧F7**, and run backwards to a breakpoint ⇧F5. Trace, profile, and change instructions as it runs.

**Video Memory** (⇧⌘D) shows the map, tiles, sprite patterns, sprites and colours, for either of a SuperGrafx's chips. **Hardware** shows each register written on the way down the picture, the eight voices (the six PSG ones with the waves they're playing, ADPCM and CD audio; click one to silence it), and the CD unit with what it's been asked.

![Lake, line by line](docs/raster.png)

Expressions work wherever an address does: `x + 4`, `w[$2010]`, `Main`. `03:4120` is $4120 with bank 3 there, whether or not it's there now. Symbols come from the assembler, from PCEAS's or HuC's `.sym` files, from ca65's debugging information (with source lines), or a plain list of names and addresses.

**VS Code**: `Tools/vscode` is an extension that debugs in the app's window. Any editor with DAP can use `macpce-mcp --dap --attach`.

## AI agents (MCP)

MCP ▸ Connect an AI Agent… has the command for Claude Code or Codex. With `--attach` agents use the console in the window as you watch, and the Activity Log shows what they did; without it, `macpce-mcp` has a hidden one of its own. There are tools to play, look, search memory, set breakpoints, step, patch, trace and profile.

## Layout

| | |
|---|---|
| `core/` | The console, in Rust: the HuC6280 and its PSG, the HuC6270, HuC6260 and HuC6202, the CD unit, HuCards and discs; rewind, debugger, assembler, symbols. `session.rs` puts them behind named commands |
| `ffi/` | The C interface Swift uses |
| `cli/` | `macpce-cli`: runs, inspects and measures without a window |
| `resources/programs/` | Hello, Lake and Firefly, in HuC6280 source. `Tools/programs/art.py` drew their pictures |
| `resources/card/` | The free System Card |
| `Apps/PceKit` | Swift over the C interface |
| `Apps/MacPCE` | The app; its Linux interface is in `Linux/` |
| `Apps/System` | The libraries it uses on Linux |
| `Tools/PceAgent`, `Tools/macpce-mcp` | MCP and DAP |

The core is deterministic: the same input gives the same machine to the cycle, which is what makes rewind and stepping backwards work.

## Tests

```sh
cargo test --profile quick                    # the core
swift test                                    # the agent tools (after scripts/build-core.sh)
Tests/scripts/agents.py mcp build/MacPCE.app/Contents/MacOS/macpce-mcp resources/programs/Firefly.asm
Tests/scripts/agents.py dap build/MacPCE.app/Contents/MacOS/macpce-mcp resources/programs/Firefly.asm
Tests/scripts/selftest.sh FOLDER              # the app
node Tests/scripts/wasm.mjs WEBSITE           # the WebAssembly build (after scripts/build-wasm.sh)
```

`selftest.sh` goes through the app's windows, and leaves pictures and `results.txt` in the folder. It keeps its settings and files apart from yours.

The core's own tests cover stepping and going back, states, breakpoints, HuCards of odd sizes and kinds, controllers, discs, ADPCM and the System Card's calls. Besides those:

- **HuC6280**: all 640,000 cases in 256 files of SingleStepTests' huc6280 suite, for registers, memory, each bus access and time. (Of a long block move, the suite only records how it begins and ends.) Set `PCE_CPU_TESTS` to its `v1` folder.
- **Against a console's own figures**, which John Brandwood measured and keeps with [HuC](https://github.com/pce-devel/huc)'s test programs: 36 of 36 times for video DMA are within 6 cycles, the furthest 4 out; 6 of 6 times at which the scroll registers are read within 2; and 38 of 38 counts of sprites on a line are right. Set `PCE_HARDWARE` to HuC's `examples/asm/elmer`.
- **Homebrew**: the 52 HuCards and discs that come built with HuC all start and draw what we'd expect by eye, with our own System Card for the discs. (Two want a Turbo EverDrive, and say so.)

## What it doesn't do yet

- The free System Card's missing calls, above. Games with music from the card's own player are silent in it, if they start.
- The Memory Base 128 and Tennokoe Bank, light guns, the 3D glasses, the printer, and CD+G.
- A disc can't say it's for a SuperGrafx: choose the console in Settings.
- Backup memory is each game's own, where a console has one 2K for them all: a game can't see another's saves.
- Seek times follow published measurements of a drive, but not to the sector.
- The composite video signal: colours are the plain 512, and bleed only as much as the CRT display makes them.

## Thanks

To the authors of [SingleStepTests](https://github.com/SingleStepTests); to John Brandwood and the others who look after HuC and PCEAS, for their test programs and what they've found out; to Dave Shadoff, for measuring the drive; to zeograd, for the System Card's documentation; and to [Mesen](https://github.com/SourMesen/Mesen2)'s authors, whose source answered questions of timing that no document did. None of their code is here. Licences for what is are in `Licences/`.

MacPCE is free under the GPL, version 3 or later. PC Engine, TurboGrafx-16, SuperGrafx and CD-ROM² are other people's trademarks, and they have nothing to do with this.

## Licensing

This project is publicly distributed under the GNU General Public License, version 3 or later.

James Randall, as copyright holder, retains the right to distribute and license his original code under alternative terms, including incorporation into proprietary commercial products published under the Playable Things brand.

Third-party components remain subject to their respective licences. This statement does not alter the rights granted to recipients under the GNU General Public License.
