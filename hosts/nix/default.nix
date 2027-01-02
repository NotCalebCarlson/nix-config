{ ... }:
{
  imports = [
    ./hardware-configuration.nix
  ];

  mySystem = {
    username = "nix";
    userDescription = "Caleb Carlson";
  };

  networking.hostName = "nix";
  system.stateVersion = "26.05";
}
