{ config, pkgs, ... }:
{
  users.users."nix" = {
    isNormalUser = true;
    description = "Caleb Carlson";
    extraGroups = [ "networkmanager" "wheel" "dialout" "tty" "shared" "libvirtd" ];
  };
}
