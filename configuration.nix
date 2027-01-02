{ ... }:
{
  imports = [
    ./packages.nix
    ./system-config/audio.nix
    ./system-config/auto-upgrade.nix
    ./system-config/bluetooth.nix
    ./system-config/boot.nix
    ./system-config/network.nix
    ./system-config/odysseus.nix
    ./system-config/printing.nix
    ./system-config/system-ui.nix
    ./system-config/time.nix
    ./system-config/users.nix
    ./system-config/virtualization.nix
  ];

  nixpkgs.config.allowUnfree = true;

  # Allow root (e.g. sudo nixos-rebuild switch) to evaluate /etc/nixos when owned by a user
  programs.git.config.safe.directory = "/etc/nixos";
}
