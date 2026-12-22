<img src="icon.svg" alt="" width="96" height="96">

# TizenForge Retro

Turn one game you own into a Samsung TV app. Play with a gamepad or the remote. The TV package includes the ROM, a [libretro](https://www.libretro.com/) core and the player. It needs no root or separate emulator app.

[Package a game](#package-a-game) · [Controls](#play) · [Remove a game](#remove-a-game)

## Status

This project is experimental. Expect faults, and test each game on your TV.

One free test ROM or homebrew game for each system ran for about 30 seconds on a Samsung S90C:

| Result | Systems |
| --- | --- |
| Correct picture at full speed | NES, SNES, Game Boy, Game Boy Color, Game Boy Advance, Virtual Boy, Mega Drive, Master System, Game Gear, Saturn, PlayStation, Atari 2600, PC Engine, Neo Geo Pocket Color |
| Not reliable | N64: one game crashes, and one test ROM shows a black picture. Vectrex: the title shows, and then the picture is black. Atari 7800: the picture is black. |
| Crash at the start | Dreamcast |
| Not tested, or no usable test ROM | All other systems |

## Package a game

You need a Linux PC (`x86_64`) with [Nix](https://nixos.org/download/) and flakes. Write a `flake.nix` next to your ROM:

```nix
{
  inputs.retro.url = "git+https://github.com/TizenForge/retro.git";

  outputs =
    { retro, ... }:
    {
      packages.x86_64-linux.default = retro.lib.wrap {
        id = "my-game";
        name = "My Game";
        system = "gba";
        rom = ./my-game.gba;
        icon = ./my-game.png;
      };
    };
}
```

Enable Developer Mode and use the [development CLI](https://github.com/TizenForge/tizenforge#getting-started). Check the TV, then build, install and start the game from the folder with the flake.

```sh
tizenforge check
tizenforge run .
```

Without your own ROM, `nix build` in this repository packages the free 240p Test Suite.

## Arguments of `wrap`

`id`, `name`, `system` and `rom` are necessary. `system` selects the core, for example `nes`, `snes`, `n64`, `gba`, `psx` or `arcade`. [Arguments of wrap](docs/wrap.md) lists all arguments.

The package contains your ROM and firmware. Do not share a package when you do not have the right to share its content.

## Play

The app starts the game immediately. The Back key saves the position and closes the app. The red key resets the game.

The remote control is the first controller:

| Key | Button |
| --- | --- |
| Arrow keys | D-pad |
| OK | A |
| Backspace | B |
| Play | Start |
| Key code 563 | Select |

Connect a game pad to the TV over Bluetooth or USB, as for other apps. The game then uses it, and the first pad is the first controller. [Development](docs/development.md#game-pads) gives the input delay. When a game pad is connected, the Back key does not close the app. Hold Select and Start for one second, or press the mode button.

The app keeps the save file and the position in its data folder. An update of the package keeps the save file. A new core or a new ROM removes the saved position. If you uninstall the app, the TV deletes both.

## Remove a game

Uninstalling deletes the save file and saved position. Use the package ID of your game. For the example above, run this command.

```sh
tizenforge uninstall io.github.tizenforge.rom.my-game
```

## Limits

- A game cannot change its disc.
- The build keeps several copies of the ROM in the Nix store, so a large disc image needs much space.

## Documentation

- [Arguments of wrap](docs/wrap.md) lists the arguments of `lib.wrap`.
- [Development](docs/development.md) describes the source, the cores, the session and the game pads.

> Most of the code and the documentation in this repository were written with AI tools.

## License

Copyright (C) 2026 TizenForge contributors.

This program is released under the [GNU General Public License v3.0](LICENSE) (GPL-3.0-only). Each emulator core keeps the license of its own project.

TizenForge is an independent project. Samsung, Google and The Linux Foundation do not make, approve or support it. Samsung is a trademark of Samsung Electronics Co., Ltd. Tizen is a trademark of The Linux Foundation. Android and Google Play are trademarks of Google LLC. Other names, for example the names of consoles and games, are trademarks of their owners. TizenForge does not supply games or BIOS files.
