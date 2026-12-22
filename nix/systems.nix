# The ID of a system is its platform slug in RomM.
# core is an attribute of cores/cores.nix. extensions has the launch files in the order of preference, so an index
# file, for example a .cue file, comes before the files that it names. bios has the firmware that the core needs.
{
  nes = {
    core = "fceumm";
    extensions = [
      "nes"
      "unf"
      "unif"
      "fds"
    ];
  };
  snes = {
    core = "snes9x";
    extensions = [
      "sfc"
      "smc"
      "swc"
      "fig"
    ];
  };
  n64 = {
    core = "mupen64plus";
    extensions = [
      "z64"
      "n64"
      "v64"
    ];
  };
  virtualboy = {
    core = "beetle-vb";
    extensions = [
      "vb"
      "vboy"
    ];
  };
  gb = {
    core = "gambatte";
    extensions = [
      "gb"
      "gbc"
    ];
  };
  gbc = {
    core = "gambatte";
    extensions = [
      "gbc"
      "gb"
    ];
  };
  gba = {
    core = "mgba";
    extensions = [ "gba" ];
  };
  g-and-w = {
    core = "gw";
    extensions = [ "mgw" ];
  };
  sega32 = {
    core = "picodrive";
    extensions = [ "32x" ];
  };
  segacd = {
    core = "picodrive";
    extensions = [
      "m3u"
      "cue"
      "chd"
      "iso"
    ];
    bios = [ "bios_CD_U.bin" ];
  };
  dc = {
    core = "flycast";
    extensions = [
      "m3u"
      "gdi"
      "cue"
      "chd"
      "cdi"
    ];
  };
  gamegear = {
    core = "genesis-plus-gx";
    extensions = [ "gg" ];
  };
  genesis-slash-megadrive = {
    core = "genesis-plus-gx";
    extensions = [
      "md"
      "gen"
      "smd"
      "bin"
    ];
  };
  sms = {
    core = "genesis-plus-gx";
    extensions = [ "sms" ];
  };
  saturn = {
    core = "yabause";
    extensions = [
      "m3u"
      "cue"
      "ccd"
      "chd"
      "iso"
    ];
  };
  sg1000 = {
    core = "genesis-plus-gx";
    extensions = [
      "sg"
      "sc"
    ];
  };
  psx = {
    core = "pcsx-rearmed";
    extensions = [
      "m3u"
      "cue"
      "ccd"
      "chd"
      "pbp"
      "iso"
    ];
  };
  atari2600 = {
    core = "stella";
    extensions = [
      "a26"
      "bin"
    ];
  };
  atari5200 = {
    core = "atari800";
    extensions = [
      "a52"
      "bin"
    ];
    bios = [ "5200.rom" ];
  };
  atari7800 = {
    core = "prosystem";
    extensions = [
      "a78"
      "bin"
    ];
  };
  atari8bit = {
    core = "atari800";
    extensions = [
      "atr"
      "xex"
      "cas"
      "rom"
      "bas"
    ];
  };
  jaguar = {
    core = "virtualjaguar";
    extensions = [
      "j64"
      "jag"
      "rom"
      "abs"
      "cof"
    ];
  };
  lynx = {
    core = "handy";
    extensions = [ "lnx" ];
    bios = [ "lynxboot.img" ];
  };
  "3do" = {
    core = "opera";
    extensions = [
      "cue"
      "chd"
      "iso"
    ];
    bios = [ "panafz10.bin" ];
  };
  acpc = {
    core = "cap32";
    extensions = [
      "cpr"
      "dsk"
      "sna"
      "cdt"
    ];
  };
  colecovision = {
    core = "gearcoleco";
    extensions = [
      "col"
      "rom"
    ];
    bios = [ "colecovision.rom" ];
  };
  c64 = {
    core = "vice-x64";
    extensions = [
      "m3u"
      "d64"
      "t64"
      "prg"
      "crt"
      "tap"
    ];
  };
  amiga = {
    core = "puae";
    extensions = [
      "m3u"
      "lha"
      "hdf"
      "adf"
      "ipf"
    ];
  };
  vectrex = {
    core = "vecx";
    extensions = [
      "vec"
      "bin"
    ];
  };
  pc-fx = {
    core = "beetle-pcfx";
    extensions = [
      "m3u"
      "cue"
      "ccd"
      "chd"
    ];
    bios = [ "pcfx.rom" ];
  };
  # A CD game also needs the firmware syscard3.pce.
  tg16 = {
    core = "beetle-pce-fast";
    extensions = [
      "m3u"
      "cue"
      "ccd"
      "chd"
      "pce"
    ];
  };
  # FBNeo reads the archive and finds the game by the name of the archive.
  neogeoaes = {
    core = "fbneo";
    extensions = [ "zip" ];
    bios = [ "neogeo.zip" ];
  };
  arcade = {
    core = "fbneo";
    extensions = [ "zip" ];
  };
  neo-geo-pocket = {
    core = "beetle-ngp";
    extensions = [
      "ngp"
      "ngc"
    ];
  };
  neo-geo-pocket-color = {
    core = "beetle-ngp";
    extensions = [
      "ngc"
      "ngp"
    ];
  };
}
