retro packages one game, one libretro core and a player as an app. [README.md](README.md) describes the use, and [docs/development.md](docs/development.md) describes the source.

While you change the player, use `tizenforge run --root . --dev`. It builds the player with cargo, puts it into the package of the example game, and installs and starts the game on the TV. Run `nix flake check` only before a commit.

For performance measurements, build in the shell with `CARGO_PROFILE_RELEASE_LTO=fat CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1`.

To test a change of `platform` or `loader` that is not pushed, follow [Test a local change](https://github.com/TizenForge/platform#test-a-local-change).
