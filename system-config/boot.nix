{ config, pkgs, ... }:
let
  hyperfluentTheme = pkgs.fetchFromGitHub {
    owner = "Coopydood";
    repo = "HyperFluent-GRUB-Theme";
    rev = "50a69ef1c020d1e4e69a683f6f8cf79161fb1a92";
    hash = "sha256-l6oZqo6ATv9DWUKAe3fgx3c12SOX0qaqfwd3ppcdUZk=";
  };
in
{
  boot.loader = {
    systemd-boot.enable = false;
    efi.canTouchEfiVariables = false;
    grub = {
      enable = true;
      device = "nodev";
      efiSupport = true;
      efiInstallAsRemovable = true;
      useOSProber = true;
      theme = "${hyperfluentTheme}/nixos";
      gfxmodeEfi = "auto";
    };
  };

  boot.kernelPackages = pkgs.linuxPackages_latest;
}
