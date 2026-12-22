# The TPK of one game: the player, one core, the ROM and the firmware.
{
  lib,
  runCommand,
  _7zz,
  jq,
  writeShellApplication,
  nativeApp,
  # The Rust target of the TV, which names the output folder of cargo.
  rustTarget,
  # The package of the player. Its library goes into each game without a new build.
  player,
  cores,
}:
let
  systems = import ./systems.nix;
  pick =
    kind: set: id: name:
    set.${name}
      or (throw "wrap: ${id} has the unknown ${kind} ${name}. Use one of ${lib.concatStringsSep ", " (lib.attrNames set)}");
  # A store path cannot have all characters of a ROM name, so the copy gets a fixed name.
  store =
    file:
    if builtins.isPath file then
      builtins.path {
        path = file;
        name = "file";
      }
    else
      file;
  fileName =
    file:
    let
      base = baseNameOf (builtins.unsafeDiscardStringContext (toString file));
      stored = builtins.match "[0-9a-z]{32}-(.+)" base;
    in
    if stored == null then base else lib.head stored;
in
{
  id,
  name,
  system,
  rom,
  # A path in the ROM folder or archive, when the build cannot find the launch file.
  launch ? null,
  bios ? { },
  core ? null,
  options ? { },
  resume ? true,
  icon ? null,
  version ? "1.0.0",
  prefix ? "io.github.tizenforge.rom",
  privileges ? [ ],
  metadata ? { },
  # The license files of the game, as names in res/licenses and their sources.
  licenses ? { },
}:
let
  spec = pick "system" systems id system;
  corePackage = pick "core" cores id (if core == null then spec.core else core);
  romFile = store rom;
  missing = lib.subtractLists (lib.attrNames bios) (spec.bios or [ ]);
  files =
    runCommand "${id}-files"
      {
        nativeBuildInputs = [
          _7zz
          jq
        ];
        __structuredAttrs = true;
        rom = romFile;
        romName = fileName rom;
        launch = if launch == null then "" else launch;
        inherit (spec) extensions;
        session = {
          core = "core.so";
          inherit options resume;
          # A state fits only the core build and the ROM that made it.
          build = lib.substring 0 16 (
            builtins.hashString "sha256" (builtins.unsafeDiscardStringContext "${corePackage} ${romFile}")
          );
        };
      }
      ''
        mkdir -p $out/game
        cp ${corePackage}/*.so $out/core.so
        ${lib.concatStrings (
          lib.mapAttrsToList (target: file: ''
            install -Dm644 ${store file} $out/system/${lib.escapeShellArg target}
          '') bios
        )}
        source ${./game.sh}
      '';
  package =
    player:
    nativeApp {
      inherit
        id
        name
        prefix
        version
        privileges
        metadata
        ;
      icon = if icon == null then null else store icon;
      prebuilt = "${player.native}/libtizenforge_retro.so";
      repository = "https://github.com/TizenForge/retro";
      tag = "v${player.version}";
      licenses = {
        "THIRD-PARTY.txt" = "${player.licenseFolder}/THIRD-PARTY.txt";
        core = "${corePackage}/${corePackage.licenses}";
      }
      // licenses;
      extraFiles = [
        {
          source = files;
          target = "res/app";
        }
      ];
    };
  game = package player;
in
lib.warnIf (missing != [ ])
  "wrap: ${id} has no firmware ${lib.concatStringsSep ", " missing}, which most ${system} games need"
  (game // {
    debug = package player.debug;
    # Builds the player with cargo in the current folder and packs it with this game.
    dev = writeShellApplication {
      name = "dev";
      text = ''
        out=''${1:-target/dev}
        ${lib.getExe player.dev} "$out" >&2
        exec ${lib.getExe game.pack} "''${CARGO_TARGET_DIR:-target}/${rustTarget}/release/libtizenforge_retro.so" "$out"
      '';
    };
  })
