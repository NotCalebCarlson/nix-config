{ ... }:
{
  imports = [
    ./hardware-configuration.nix
  ];

  mySystem = {
    username = "nix";
    userDescription = "Caleb Carlson";
  };

  networking.hostName = "nixos";
  system.stateVersion = "26.05";
}
