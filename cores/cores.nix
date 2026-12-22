{ fetchFromGitHub }:
{
  fceumm = { };
  snes9x.subdir = "libretro";
  genesis-plus-gx = { };
  picodrive.hostStep = ''
    make -C cpu/cyclone CC=host-cc CXX=host-c++ CONFIG_FILE=../cyclone_config.h
  '';
  gambatte = { };
  # The mgba of newer nixpkgs has only CMake and no libretro Makefile.
  mgba.src = fetchFromGitHub {
    owner = "libretro";
    repo = "mgba";
    rev = "32de792178a3662cd0402c8568fccfaad4a764a1";
    hash = "sha256-Wz2qr657sF7D9R2jkHJLLs1BHkoKxYXd2rUAbroY5Rw=";
  };
  # The TV has no CD drive, and the Makefile does not link all files that the CD support needs.
  pcsx-rearmed.makeFlags = [ "HAVE_PHYSICAL_CDROM=0" ];
  stella = {
    # Without the file interface of libretro, the core does not find the ROM that it has in memory.
    postPatch = ''
      substituteInPlace src/os/libretro/FSNodeLIBRETRO.cxx --replace-fail \
        "bool FSNodeLIBRETRO::setFlags()
      {" \
        "bool FSNodeLIBRETRO::setFlags()
      {
        if(!libretro_vfs)
        {
          _isFile = isMemoryROM();
          _size = _isFile ? libretro_get_rom_size() : 0;
          return _isFile;
        }"
    '';
    subdir = "src/os/libretro";
    makefile = "Makefile";
  };
  atari800 = { };
  prosystem = { };
  handy = { };
  gearcoleco.subdir = "platforms/libretro";
  vice-x64.makeFlags = [ "EMUTYPE=x64" ];
  puae = { };
  # nixpkgs has no cap32.
  cap32.src = fetchFromGitHub {
    owner = "libretro";
    repo = "libretro-cap32";
    rev = "53ad3c3757fb8a7db1e77188248414be21ae20a0";
    hash = "sha256-FkYQ1QkeArYE6vkNQd5CO9a4pBEPMYBmg8dE/wnl3OE=";
  };
  vecx = {
    # The core reserves 8 bytes less than it writes to a save state when long has 4 bytes.
    postPatch = ''
      substituteInPlace vecx.c \
        --replace-fail "(sizeof(unsigned) * 37) + (sizeof(long) * 12)" "(sizeof(unsigned) * 38) + (sizeof(long) * 10)" \
        --replace-fail "e6809_statesz() + 58" "e6809_statesz() + 70"
    '';
    makeFlags = [ "HAS_GPU=0" ];
  };
  beetle-pce-fast = { };
  fbneo.subdir = "src/burner/libretro";
  beetle-ngp = { };
  beetle-vb = { };
  gw = { };
  beetle-pcfx = { };
  opera = { };
  yabause = {
    subdir = "yabause/src/libretro";
    makeFlags = [ "HAVE_SSE=0" ];
  };
  # nixpkgs has no YabaSanshiro. Its unix-armv platform adds the ARM SH2 dynarec and the GLES renderer.
  # The player resolves every gl* symbol through eglGetProcAddress, so the GL imports stay undefined.
  yabasanshiro = {
    src = fetchFromGitHub {
      owner = "libretro";
      repo = "yabause";
      rev = "10f50efbbfed745757ce20d34ced7c80f06c68dd";
      hash = "sha256-/Vxijb00+xNQ2J8mq6Pa7sOh85V15C+rkoMGv9grS3o=";
    };
    subdir = "yabause/src/libretro";
    makeFlags = [ "platform=unix-armv-neon" ];
    postPatch = ''
      substituteInPlace yabause/src/libretro/Makefile.common \
        --replace-fail "LDFLAGS += -lGLESv2" ""
      substituteInPlace yabause/src/libretro/Makefile \
        --replace-fail "-Wl,--no-undefined" "-Wl,-z,undefs"
    '';
  };
  virtualjaguar = {
    postPatch = "patchShebangs scripts";
    makeFlags = [ "BLITTER_SIMD=neon" ];
  };
  # The player resolves every gl* symbol through eglGetProcAddress, so the GL imports stay undefined.
  mupen64plus.makeFlags = [
    "platform=unix-armv"
    "FORCE_GLES3=1"
    "GL_LIB=-Wl,-z,undefs"
    "EGL_LIB="
  ];
  flycast = {
    subdir = "build";
    cmakeFlags = [
      "-DLIBRETRO=ON"
      "-DUSE_GLES=ON"
      "-DUSE_VULKAN=OFF"
      "-DUSE_OPENMP=OFF"
      "-DUSE_HOST_LIBZIP=OFF"
      "-DLIBRT=rt"
      "-DCMAKE_SHARED_LINKER_FLAGS=-Wl,-z,undefs"
    ];
  };
}
