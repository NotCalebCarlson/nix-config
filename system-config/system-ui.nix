{ config, lib, pkgs, ... }:
{
  services.xserver = {
    enable = true;
    xkb = {
      layout = "us";
      variant = "";
    };
  };

  services.displayManager.gdm.enable = true;
  services.desktopManager.gnome.enable = true;

  # Install and enable GNOME extensions system-wide
  environment.systemPackages = with pkgs; [
    gnomeExtensions.dash-to-dock
  ];

  programs.dconf.profiles.user.databases = [
    {
      settings = {
        "org/gnome/mutter" = {
          check-alive-timeout = lib.gvariant.mkUint32 0;
        };
        "org/gnome/shell" = {
          disable-user-extensions = false;
          enabled-extensions = [
            "dash-to-dock@micxgx.gmail.com"
          ];
        };
      };
    }
  ];
}
