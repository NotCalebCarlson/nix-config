{ ... }:
{
  nix.settings.experimental-features = [
    "nix-command"
    "flakes"
  ];

  system.autoUpgrade = {
    enable = true;
    flake = "github:NotCalebCarlson/nix-config";
    operation = "boot";
    dates = "daily";
    randomizedDelaySec = "15min";
    upgrade = false;
  };
}
