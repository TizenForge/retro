{
  lib,
  callPackage,
  fetchFromGitHub,
  libretro,
  symlinkJoin,
  toolchain,
}:
let
  build =
    attr: spec:
    let
      upstream =
        libretro.${attr} or {
          core = attr;
          makefile = "Makefile";
        };
      name = lib.replaceStrings [ "-" ] [ "_" ] upstream.core;
    in
    callPackage ./core.nix (
      {
        inherit name toolchain;
        src = upstream.src or null;
        makefile = upstream.makefile;
      }
      // spec
      // {
        makeFlags = [
          "platform=unix"
          "ARCH=arm"
        ]
        ++ spec.makeFlags or [ ];
      }
    );
  cores = lib.mapAttrs' (attr: spec: {
    name = attr;
    value = build attr spec;
  }) (import ./cores.nix { inherit fetchFromGitHub; });
in
symlinkJoin {
  name = "tv-cores";
  paths = lib.attrValues cores;
  passthru = { inherit cores toolchain; };
}
