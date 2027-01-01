{ lib, ... }:
{
  imports = [
    ./hardware-configuration.nix
  ];

  mySystem = {
    username = "caleb";
    userDescription = "Caleb Carlson";
  };

  networking.hostName = "caleb";
  system.stateVersion = "26.05";
}
