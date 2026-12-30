{ pkgs, ... }:
{
  networking.networkmanager.enable = true;

  powerManagement.resumeCommands = ''
    ${pkgs.systemd}/bin/systemctl restart NetworkManager
  '';
}
