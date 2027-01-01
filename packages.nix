{ config, pkgs, ... }:
let
  pythonEnv = pkgs.python3.withPackages (
    ps: with ps; [
      beautifulsoup4
      matplotlib
      pygame-original
      pytest
      requests

      (buildPythonPackage rec {
        pname = "byu_pytest_utils";
        version = "0.8.4";
        pyproject = true;
        src = pkgs.fetchPypi {
          inherit pname version;
          hash = "sha256-nE1ZbEiQYGOanPvPFqX0tFlwfflyAo0M2pxwjJqJOSo=";
        };
        build-system = [ poetry-core ];
        dependencies = [
          beautifulsoup4
          jinja2
          pillow
          pytest
        ];
        doCheck = false;
      })

      (buildPythonPackage rec {
        pname = "byuimage";
        version = "0.5.0";
        pyproject = true;
        src = pkgs.fetchPypi {
          inherit pname version;
          hash = "sha256-ejBOzJZP94WIKk2IBgtE2IGNyOcq7/i+TcBstZH39+0=";
        };
        build-system = [ poetry-core ];
        pythonRelaxDeps = [ "pillow" ];
        dependencies = [ pillow ];
        doCheck = false;
      })
    ]
  );

  nixstat = pkgs.rustPlatform.buildRustPackage {
    pname = "nixstat";
    version = "0.2.0";
    src = pkgs.lib.fileset.toSource {
      root = ./nixstat;
      fileset = pkgs.lib.fileset.unions [
        ./nixstat/Cargo.toml
        ./nixstat/Cargo.lock
        ./nixstat/src
      ];
    };
    cargoLock.lockFile = ./nixstat/Cargo.lock;
  };

  vscodeConfigured = pkgs.vscode-with-extensions.override {
    vscode = pkgs.vscode.overrideAttrs (old: {
      postPatch = builtins.replaceStrings
        [ "resources/app/node_modules/@vscode/ripgrep/bin/rg" ]
        [ "resources/app/node_modules/@vscode/ripgrep-universal/bin/linux-x64/rg" ]
        old.postPatch;
    });
    vscodeExtensions =
      (with pkgs.vscode-extensions; [
        bbenoist.nix
        detachhead.basedpyright
        llvm-vs-code-extensions.vscode-clangd
        ms-python.python
        ziglang.vscode-zig
      ])
      ++ pkgs.vscode-utils.extensionsFromVscodeMarketplace [
        {
          name = "byu-cs-code-recorder";
          publisher = "byu-cs-course-ops";
          version = "2026.6.2";
          hash = "sha256-l3Icm5hTVHQhL9dgbCHbxxl7Q+djeH9/DOvAhcggtj4=";
        }
        {
          name = "google-antigravity";
          publisher = "Google";
          version = "1.11.0";
          sha256 = "sha256-KKhUKxsPYvuZhgkFTZemm2fMm/rLbrl0US7G5Jbo9Lg=";
        }
        {
          name = "platformio-ide";
          publisher = "platformio";
          version = "3.3.4";
          sha256 = "sha256-qfNz4IYjCmCMFLtAkbGTW5xnsVT8iDnFWjrgkmr2Slk=";
        }
      ];
  };
in
{
  users.users.${config.mySystem.username}.packages = with pkgs; [
    # Games
    mindustry
    prismlauncher

    # General Applications
    fastfetch
    firefox
    grub2
    libreoffice-qt
    nixstat
    vlc
    zoom-us
    discord
    krita

    # Development & Toolchains
    arduino-cli
    clang-tools
    cmake
    cppcheck
    ctags
    gcc
    gdb
    gh
    git
    gnumake
    pkg-config
    pkgsCross.mingwW64.buildPackages.gcc
    putty
    pythonEnv
    sshfs
    wine64
    zig
    zls

    # Media & Graphics Libraries
    ffmpeg
    glfw
    glfw.dev
    libGL
    libGL.dev

    # Editors & IDEs
    arduino-ide
    ghidra
    neovim
    yazi
    vscodeConfigured
  ];

  # Expose headers and pkg-config files from installed .dev packages
  environment.pathsToLink = [
    "/include"
    "/lib/pkgconfig"
  ];
  environment.sessionVariables.PKG_CONFIG_PATH =
    "/etc/profiles/per-user/${config.mySystem.username}/lib/pkgconfig:/run/current-system/sw/lib/pkgconfig";

  # Dynamic linker support for unpatched binaries
  programs.nix-ld = {
    enable = true;
    libraries = with pkgs; [
      glfw
      libGL
      stdenv.cc.cc
      zlib
    ];
  };
}
