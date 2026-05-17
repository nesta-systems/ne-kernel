# Franken-flake that takes the IDF installation from here:
# - https://github.com/ksevelyar/nixie-clock/blob/1eb7a6d348d1fd7ab33b5be2dc390c849976af94/flake.nix
#
# And the Xtensa toolchain from here:
# - https://github.com/ede1998/ireplay/blob/main/shell.nix
# - https://github.com/oxalica/rust-overlay/issues/89#issuecomment-2535801379
{
  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-25.11";

    rust-overlay.url = "github:oxalica/rust-overlay";
    rust-overlay.inputs.nixpkgs.follows = "nixpkgs";

    flake-utils.url = "github:numtide/flake-utils";

    esp-dev.url = "github:mirrexagon/nixpkgs-esp-dev";
    esp-dev.inputs.nixpkgs.follows = "nixpkgs";
  };

  outputs =
    {
      nixpkgs,
      flake-utils,
      rust-overlay,
      esp-dev,
      ...
    }:
    flake-utils.lib.eachSystem [ "x86_64-linux" ] (
      system:
      let
        pkgs = import nixpkgs {
          inherit system;
          overlays = [
            rust-overlay.overlays.default
            esp-dev.overlays.default
          ];
          config.permittedInsecurePackages = [ "python3.13-ecdsa-0.19.1" ];
        };

        # --- Derivation for Rust Toolchain ---
        host-triple = "x86_64-unknown-linux-gnu";
        gcc-arch = "xtensa-esp-elf";
        gcc-release = "15.2.0_20251204";

        toolchain-pkg = pkgs.stdenv.mkDerivation rec {
          pname = "esp32-xtensa-rust-toolchain";
          version = "1.92.0.0";

          srcs = [
            (pkgs.fetchurl {
              url = "https://github.com/esp-rs/rust-build/releases/download/v${version}/rust-${version}-${host-triple}.tar.xz";
              hash = "sha256-vLCRgGo+El8ParhSFcHrcXT7w4g5dZdlUJ6d0lVl65U=";
            })
            (pkgs.fetchurl {
              url = "https://github.com/espressif/crosstool-NG/releases/download/esp-${gcc-release}/${gcc-arch}-${gcc-release}-x86_64-linux-gnu.tar.xz";
              hash = "sha256-PVD1zV8XOs/VJOB8HNabyZWFcxpBXKLlvOh5mX/mArg=";
            })
            (pkgs.fetchurl {
              url = "https://github.com/esp-rs/rust-build/releases/download/v${version}/rust-src-${version}.tar.xz";
              hash = "sha256-FZV3I1rHhZHIUKQyrRqYJzX+kQ0EldJufFwXZDrMS08=";
            })
          ];

          sourceRoot = ".";

          nativeBuildInputs = [ pkgs.autoPatchelfHook ];
          buildInputs = [
            pkgs.zlib
            pkgs.stdenv.cc.cc.lib # Provides libstdc++
          ];

          installPhase = ''
            runHook preInstall

            # The install scripts need shebang patching to run on NixOS
            patchShebangs --build rust-nightly-x86_64-unknown-linux-gnu/install.sh rust-src-nightly/install.sh

            # Install Rust
            rust-nightly-x86_64-unknown-linux-gnu/install.sh --destdir="$out" --prefix="" --without=rust-docs-json-preview,rust-docs --disable-ldconfig
            rust-src-nightly/install.sh --destdir="$out" --prefix="" --disable-ldconfig

            # Install GCC/Xtensa bins
            # We copy the whole directory and then symlink binaries to $out/bin so they are in PATH
            cp -pr --reflink=auto -- xtensa-esp-elf "$out";
            ln -s $out/xtensa-esp-elf/bin/* "$out/bin/"

            runHook postInstall
          '';
        };
      in
      {
        devShell = pkgs.mkShell {
          SSID = "ssid";
          PASS = "pass";
          UTC_OFFSET = "180";

          LIBCLANG_PATH = "${pkgs.llvmPackages.libclang.lib}/lib";
          buildInputs = with pkgs; [
            # (rust-bin.nightly."2026-04-10".default.override {
            #   # Originally on `rust-bin.nightly.latest...`, changed because of this issue: https://github.com/esp-rs/esp-idf-sys/issues/419
            #   extensions = [ "rust-src" ];
            # })

            # Custom ESP-Rust
            toolchain-pkg

            esp-idf-full
            ldproxy
            espflash

            cargo-generate
            rust-analyzer
          ];
        };
      }
    );
}
