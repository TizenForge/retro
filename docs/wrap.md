# Arguments of `wrap`

`lib.wrap` takes these arguments. The [README](../README.md#package-a-game) shows an example.

| Argument | Description |
| --- | --- |
| `id` | The end of the package ID. The package ID is `<prefix>.<id>` and has 3 to 127 characters. |
| `name` | The name of the app on the TV. |
| `system` | A system of [nix/systems.nix](../nix/systems.nix), for example `nes`, `snes`, `n64`, `gba`, `psx` or `arcade`. It selects the core. |
| `rom` | A file, a folder or a `.zip` or `.7z` archive. The build unpacks an archive, but not for `arcade` and `neogeoaes`. |
| `launch` | The path of the launch file in the folder or archive. You need it only when the build finds more than one file. |
| `bios` | The firmware files, for example `{ "bios_CD_U.bin" = ./bios_CD_U.bin; }`. The build gives a warning when the system needs a file that is not there. |
| `core` | Another core of [cores/cores.nix](../cores/cores.nix). |
| `options` | The options of the core, for example `{ picodrive_region = "US"; }`. |
| `resume` | Continue at the last position (default `true`). With `false`, each start is a new start of the game. |
| `icon` | A PNG file. |
| `version` | The version of the package (default `1.0.0`). |
| `prefix` | The start of the package ID (default `io.github.tizenforge.rom`). |
| `privileges`, `metadata` | More values for the manifest, as in `lib.nativeApp` of [loader](https://github.com/TizenForge/loader). |
