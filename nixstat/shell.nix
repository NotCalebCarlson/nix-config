{ pkgs ? import <nixpkgs> {} }:
pkgs.mkShell {
  packages = with pkgs; [
    rustc
    cargo
    clippy
    rustfmt
    rust-analyzer
  ];

  shellHook = ''
    echo "nixstat dev shell ($(rustc --version))"
    echo "Run: cargo run"
  '';
}
