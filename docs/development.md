# Development

This page is for work on the player and the packages. The [README](../README.md) describes the use.

## Source layout

- `src/` is the crate `retro`, the player. `src/lib.rs` opens the window and runs one game.
- `src/session.rs` reads the session.
- `src/retro.rs` loads a core with `dlopen`, runs the libretro loop, and saves the SRAM and the state.
- `src/video.rs` draws the frames with GLES. It also supports cores with a hardware render context.
- `src/audio.rs` resamples the audio and sends it to `tizenforge_media::AudioPlayback`.
- `src/input.rs` maps the game pads and the remote keys.
- `nix/wrap.nix` is `lib.wrap`. `nix/game.sh` unpacks the ROM and finds the launch file. `nix/systems.nix` has the systems.
- `cores/` builds the libretro cores for the TV.

The flake builds the player and each core once. `wrap` puts the built files into the package, so a new game compiles nothing.

## Add a system or a core

Add a system to `nix/systems.nix`, with its core and its launch extensions. Add a core to `cores/cores.nix`. The name of the core is its attribute in `libretro` of nixpkgs. Give `src` when nixpkgs does not have the core.

## Soft-float rules of the cores

The glibc of the TV uses the soft-float ABI, so the player and each core must use it too. The cores build with `tv-cc` and `tv-c++` of loader. The code can use VFP and NEON, but the calls pass floats in integer registers.

`cores/check.py` examines the ABI, the relocation types, the undefined symbols and the export of `retro_run`. The player gives the `gl` and `egl` functions to the cores.

## Session

`wrap` writes the session to `res/app/session.json`. For a test, write a second `session.json` to the data folder, `/home/owner/apps_rw/<package>/data`. Its keys replace the keys of the package for one start, and the player deletes the file.

- `core` and `game`: the paths of the core and the ROM, relative to `res/app`.
- `build`: the name of the state file. It changes with the core and the ROM. The player needs it when `resume` is `true`.
- `resume`: load the last state at the start, and save it at a pause and at the end (default `true`).
- `options`: an object with core options.
- `audio`: `true` (default), `false` or `"silent"`.
- `devices`: read the game pads (default `true`).
- `frames`: stop after this number of frames. The value 0 means no limit.
- `dump`: a list of `[frame, path]`. The player writes the frame as a PPM file to the path in the data folder.
- `input`: a list of `[frame, port, mask]`. The player replays these button masks.
- `stats_every`: the number of frames between two speed lines in the log (default 600).

The data folder has these folders:

- `saves/` has the SRAM file `game.srm` and the files that the core writes.
- `states/` has the state. The player deletes the state before the core loads it. Thus a state that crashes the core does not stop the next start.
- `system/` has a copy of the firmware, because some cores write to this folder.

## Game pads

The player reads the pads through the gamepad service of the TV, with `GamepadService` of `tizenforge-gamepad`. This needs no root and no privilege. [Samsung gamepad service](https://github.com/TizenForge/platform/blob/main/docs/gamepad.md) describes the service.

Each call waits for the service, so a thread in `src/input.rs` reads the pads, and the game takes the last state for each frame. The service handles one call at a time, and a call for an idle pad takes about 11 ms. Thus each idle pad delays the others, and one thread for each pad does not help. A test with virtual DualShock 4 pads gave this delay from the kernel event to the player:

| Pads | Median | 90 percent | Maximum |
| --- | ---: | ---: | ---: |
| 1 | 0.9 ms | 2.3 ms | 12.7 ms |
| 2, one idle | 8.4 ms | 14.8 ms | 26.3 ms |

The service gives inputs only while the app has the focus. It gives the same reply for no input and for a removed pad, so the player reads the list again after each signal of the service. After a pause it connects all pads again, because a pad that came back has the same UID and a new device.

The mode button, or Select and Start held for one second, closes the app.
