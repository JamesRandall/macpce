# MacPCE: PC Engine debugger

Debug PC Engine and TurboGrafx-16 programs from VS Code, running in [MacPCE](../../README.md)'s window.

Press F5 in some HuC6280 source, or with a configuration like this in `launch.json`:

```json
{ "type": "macpce", "request": "launch", "name": "Run", "program": "${workspaceFolder}/main.asm" }
```

MacPCE assembles `.asm` files itself. If you build with something else, make `program` the ROM or the disc and `symbols` its `.sym` (from PCEAS or HuC), or ca65's `.dbg`, which has your source lines too. `"request": "attach"` joins whatever's running in the window.

There are breakpoints on lines, functions, instructions and data, with conditions, counts and log messages; stepping back and running backwards, over the last minute; registers and banks (which you can change), memory and disassembly.

To install it from here: `npx @vscode/vsce package` in this folder, then *Install from VSIX…* in VS Code.
