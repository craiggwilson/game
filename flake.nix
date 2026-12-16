{
  description = "game";

  inputs = {
    nixpkgs.url = "github:nixos/nixpkgs/nixpkgs-unstable";

    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs =
    {
      self,
      nixpkgs,
      rust-overlay,
    }:
    let
      systems = [
        "aarch64-darwin"
        "aarch64-linux"
        "x86_64-darwin"
        "x86_64-linux"
      ];

      forAllSystems = f: builtins.foldl' (acc: system: acc // { ${system} = f system; }) { } systems;
    in
    {
      devShells = forAllSystems (
        system:
        let
          pkgs = import nixpkgs {
            inherit system;
            overlays = [ rust-overlay.overlays.default ];
            config.allowUnfree = true;
          };
        in
        {
          default = pkgs.mkShell {
            packages = [
              (pkgs.rust-bin.stable.latest.default.override {
                extensions = [
                  "rust-src"
                  "clippy"
                  "rustfmt"
                ];
                # The wasm lane builds the core to wasm32 for the HTML
                # prototype (crates/game-wasm).
                targets = [ "wasm32-unknown-unknown" ];
              })
              # Version-matched to the wasm-bindgen Rust crate pinned by
              # crates/game-wasm; a mismatch breaks the generated glue.
              pkgs.wasm-bindgen-cli
              pkgs.nixfmt
              pkgs.shellcheck
              pkgs.pkg-config
              pkgs.udev
              pkgs.openssl
              pkgs.alsa-lib
              pkgs.vulkan-loader
              pkgs.libxkbcommon
              pkgs.wayland
              pkgs.libx11
              pkgs.libxcursor
              pkgs.libxi
              pkgs.libxrandr
            ];

            # Bevy often needs these env vars on Nix
            LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath [
              pkgs.udev
              pkgs.openssl
              pkgs.alsa-lib
              pkgs.vulkan-loader
              pkgs.libxkbcommon
              pkgs.wayland
              pkgs.libx11
              pkgs.libxcursor
              pkgs.libxi
              pkgs.libxrandr
            ];
          };
        }
      );
    };
}
