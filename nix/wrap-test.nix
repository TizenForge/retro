# Wraps files without real content, to test the search for the launch file, the firmware and the session.
{
  runCommand,
  writeText,
  _7zz,
  jq,
  wrap,
}:
let
  disc = runCommand "Disc (USA).7z" { nativeBuildInputs = [ _7zz ]; } ''
    mkdir "Disc & Co"
    echo track > "Disc & Co/Disc (USA).bin"
    echo cue > "Disc & Co/Disc (USA).cue"
    7zz a disc.7z "Disc & Co"
    mv disc.7z $out
  '';
  archive = wrap {
    id = "archive";
    name = "Archive & Co";
    system = "segacd";
    rom = disc;
    bios."bios_CD_U.bin" = writeText "bios" "bios";
    options.picodrive_region = "US";
    resume = false;
  };
  romset = wrap {
    id = "romset";
    name = "Romset";
    system = "arcade";
    rom = writeText "romset.zip" "romset";
  };
  folder = wrap {
    id = "folder";
    name = "Folder";
    system = "nes";
    rom = runCommand "folder" { } ''
      mkdir $out
      echo a > $out/a.nes
      echo b > $out/b.nes
    '';
    launch = "b.nes";
  };
in
runCommand "wrap-test" { nativeBuildInputs = [ jq ]; } ''
  check() {
    local app=$1/unsigned/res/app
    jq -e "$2" $app/session.json
    test -f "$app/$(jq -r .game $app/session.json)"
    test -f $app/core.so
    test -f $app/libtizenforge_retro.so
  }
  check ${archive} '.game == "game/Disc & Co/Disc (USA).cue" and .resume == false and .options.picodrive_region == "US"'
  test -f ${archive}/unsigned/res/app/system/bios_CD_U.bin
  check ${romset} '.game == "game/romset.zip" and .resume and (.build | length) == 16'
  check ${folder} '.game == "game/b.nes"'
  touch $out
''
