{
  description = "TizenForge Retro: package a retro game as a standalone TV app with its own icon";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-26.11";
    loader = {
      url = "git+https://github.com/TizenForge/loader.git";
      inputs.nixpkgs.follows = "nixpkgs";
    };
    platform = {
      url = "git+https://github.com/TizenForge/platform.git";
      inputs.nixpkgs.follows = "nixpkgs";
      inputs.loader.follows = "loader";
    };
  };

  outputs =
    {
      self,
      nixpkgs,
      loader,
      platform,
    }:
    let
      system = "x86_64-linux";
      pkgs = nixpkgs.legacyPackages.${system};
      inherit (pkgs) lib;
      cores = pkgs.callPackage ./cores { toolchain = loader.lib.toolchain; };
      player = loader.lib.nativeApp {
        crate = lib.fileset.toSource {
          root = ./.;
          fileset = lib.fileset.unions [
            ./Cargo.toml
            ./Cargo.lock
            ./rustfmt.toml
            ./src
          ];
        };
        inherit platform;
        id = "retro";
        name = "Retro";
        prefix = "io.github.tizenforge";
      };
      wrap = pkgs.callPackage ./nix/wrap.nix {
        inherit (loader.lib) nativeApp;
        inherit (loader.lib.tv) rustTarget;
        inherit (cores) cores;
        inherit player;
      };
      example = wrap {
        id = "240p";
        name = "240p Test Suite";
        system = "gba";
        rom = pkgs.fetchurl {
          url = "https://github.com/pinobatch/240p-test-mini/releases/download/v0.23/240pee_mb.gba";
          hash = "sha256-R4RPcUBzigb487wJeA2jqwlVOaJQuHD2FP7tVh2dbzQ=";
        };
        licenses = {
          "game-LICENSE" = pkgs.fetchurl {
            url = "https://raw.githubusercontent.com/pinobatch/240p-test-mini/v0.23/LICENSE";
            hash = "sha256-gXf5dRMhNSbfLPYYTY/5hsZ1r7UU1OaKQEAQUhuIBkM=";
          };
          "game-SOURCE.txt" = pkgs.writeText "SOURCE.txt" ''
            The game is the release v0.23 of https://github.com/pinobatch/240p-test-mini, without changes.
          '';
        };
      };
    in
    {
      lib = { inherit wrap; };
      packages.${system} = {
        inherit cores;
        default = example;
        inherit (example) debug;
      };
      checks.${system} = player.checks // {
        inherit example;
        wrap = pkgs.callPackage ./nix/wrap-test.nix { inherit wrap; };
        cores-soft-float =
          pkgs.runCommand "cores-soft-float"
            {
              nativeBuildInputs = [
                pkgs.binutils
                pkgs.python3
              ];
            }
            ''
              for core in ${cores}/*.so; do
                python3 -I ${./cores/check.py} $core
              done
              touch $out
            '';
      };
      apps.${system} = example.apps;
      devShells.${system}.default = loader.devShells.${system}.default;
      formatter.${system} = pkgs.nixfmt;
    };
}
