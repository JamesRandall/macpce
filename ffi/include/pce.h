// The emulator core (Rust) as C: see ffi/src/lib.rs.
#pragma once
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

/// A console with a HuCard or a disc in, its debugger and rewind. Use it from one thread at a time.
typedef struct PceSession PceSession;

#define PCE_SOUND_RATE 48000
#define PCE_THUMB_WIDTH 80
#define PCE_THUMB_HEIGHT 60

/// From JSON: {"path": a HuCard, a disc or a program's source, "region": "auto", "america" or "japan",
/// "console": "auto", "pcengine" or "supergrafx", "system": a System Card for discs (or there's our own), "arcade": whether there's an Arcade Card}.
/// NULL if it can't, with why in `error` (free it with pce_string_free).
PceSession *pce_new(const char *description, char **error);
void pce_free(PceSession *s);
void pce_string_free(char *s);
void pce_bytes_free(uint8_t *p, size_t length);

/// Runs for at most `clocks`: 0 it did, 1 a frame ended, 2 the debugger stopped it.
int32_t pce_run(PceSession *s, uint64_t clocks);
uint64_t pce_now(const PceSession *s);
/// Its clocks, a second.
double pce_hz(const PceSession *s);
double pce_refresh_rate(const PceSession *s);
/// Whether the program's stopped the processor for good.
bool pce_crashed(const PceSession *s);
/* How many sectors have been read from the disc: for a light. */
uint64_t pce_disc_reads(const PceSession *s);
/// The last whole frame, RGBA, until it next runs: up to 512 or so across, 242 down.
const uint32_t *pce_frame(const PceSession *s, uint32_t *width, uint32_t *height, uint64_t *number);
/// Video memory as a picture, RGBA: "tiles", "patterns", "map", "sprites", "sprite", "palette" or "screen". Free it with pce_bytes_free. NULL if there isn't one.
uint8_t *pce_picture(const PceSession *s, const char *what, const char *arguments, uint32_t *width, uint32_t *height, size_t *length);
/// Takes the sound made since last time: 48 kHz, left and right. Says how many numbers.
size_t pce_audio(PceSession *s, int16_t *out, size_t max);

/// Port 0 to 4, where any after the first need a multitap; kind 0 none, 1 a pad with two buttons, 2 a mouse, which has also moved so far, 3 a pad with six.
void pce_input(PceSession *s, uint32_t port, uint8_t kind, uint16_t buttons, int16_t dx, int16_t dy);

/// Everything else, as JSON: {"ok": …} or {"error": "…"}. With no session, the few that don't need one.
char *pce_command(PceSession *s, const char *name, const char *arguments);
void pce_peek(const PceSession *s, uint32_t address, uint8_t *out, size_t length);
bool pce_poke(PceSession *s, uint32_t address, const uint8_t *data, size_t length);

/// Free it with pce_bytes_free.
uint8_t *pce_save_state(PceSession *s, size_t *length);
/// NULL if it worked, or why it didn't.
char *pce_load_state(PceSession *s, const uint8_t *data, size_t length);

/// The backup memory; or NULL and none, if nothing's been kept there. Free it with pce_bytes_free.
uint8_t *pce_ram(const PceSession *s, size_t *length);
bool pce_load_ram(PceSession *s, const uint8_t *data, size_t length);

/// A small picture of a moment there is to go back to, and when it was.
uint64_t pce_thumbnail(const PceSession *s, size_t index, uint32_t *out);
