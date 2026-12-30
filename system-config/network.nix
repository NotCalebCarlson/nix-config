{ config, pkgs, ... }:
{
  networking = {
    hostName = "nixos";
    networkmanager.enable = true;
  };

  powerManagement.resumeCommands = ''
    ${pkgs.systemd}/bin/systemctl restart NetworkManager
  '';
}
