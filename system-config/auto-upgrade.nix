{ ... }:
{
  nix.settings.experimental-features = [
    "nix-command"
    "flakes"
  ];

  system.autoUpgrade = {
    enable = true;
    flake = "github:NotCalebCarlson/nix-config";
    dates = "daily";
    randomizedDelaySec = "15min";
    upgrade = false;
  };
}
