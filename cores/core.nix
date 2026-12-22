{
  lib,
  stdenvNoCC,
  gnumake,
  binutils,
  python3,
  llvm,
  cmake,
  toolchain,
  name,
  src,
  makefile ? "Makefile",
  makeFlags ? [ ],
  subdir ? ".",
  library ? "${name}_libretro.so",
  patches ? [ ],
  postPatch ? "",
  cmakeFlags ? null,
  hostStep ? "",
}:
stdenvNoCC.mkDerivation {
  pname = "tv-core-${name}";
  passthru.licenses = "share/licenses/${name}";
  version = src.rev or "0";
  inherit src patches postPatch;
  nativeBuildInputs = [
    toolchain
    gnumake
    binutils
    python3
    llvm
  ]
  ++ lib.optional (cmakeFlags != null) cmake;
  dontConfigure = true;
  # clang accepts only the unified ARM assembler syntax.
  preBuild = ''
    python3 ${toolchain.unifyAsm} .
  '';
  buildPhase = ''
    runHook preBuild
    export ZIG_GLOBAL_CACHE_DIR=$TMPDIR/zig
  ''
  + lib.optionalString (cmakeFlags != null) ''
    cmake -S . -B ${subdir} -DCMAKE_BUILD_TYPE=Release \
      -DCMAKE_SYSTEM_NAME=Linux -DCMAKE_SYSTEM_PROCESSOR=arm \
      -DCMAKE_C_COMPILER=tv-cc -DCMAKE_CXX_COMPILER=tv-c++ \
      -DCMAKE_AR=$(command -v tv-ar) -DCMAKE_RANLIB=$(command -v tv-ranlib) \
      ${lib.escapeShellArgs cmakeFlags}
  ''
  + lib.optionalString (hostStep != "") (
    hostStep
    + ''
      python3 ${toolchain.unifyAsm} .
    ''
  )
  + ''
    make -C ${subdir} -f ${makefile} -j$NIX_BUILD_CORES \
      CC=tv-cc CXX=tv-c++ AR=tv-ar RANLIB=tv-ranlib LD=tv-cc \
      ${lib.escapeShellArgs makeFlags}
    runHook postBuild
  '';
  doCheck = true;
  checkPhase = ''
    runHook preCheck
    python3 ${./check.py} ${subdir}/${library}
    runHook postCheck
  '';
  installPhase = ''
    runHook preInstall
    mkdir -p $out
    llvm-strip --strip-debug -o $out/${name}.so ${subdir}/${library}
    chmod 444 $out/${name}.so
    # The license files of the core and of the libraries in its source tree.
    find . -maxdepth 3 -type f \( -iname 'licen[cs]e*' -o -iname 'copying*' -o -iname 'copyright*' \) \
      ! -regex '.*\.\(c\|cc\|cpp\|h\|hpp\|o\|py\|sh\|in\)$' -printf '%P\n' | while IFS= read -r file; do
      install -Dm444 "$file" "$out/share/licenses/${name}/$file"
    done
    [ -d $out/share/licenses/${name} ] || { echo "${name}: no license file" >&2; exit 1; }
    cat > $out/share/licenses/${name}/SOURCE.txt <<EOF
    The core ${name} is built from ${src.gitRepoUrl or src.url}, revision ${src.rev}.
    cores/cores.nix in the TizenForge retro repository has the local changes of the build.
    EOF
    runHook postInstall
  '';
}
