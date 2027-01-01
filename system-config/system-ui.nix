{ pkgs, ... }:
{
  services.xserver = {
    enable = true;
    xkb = {
      layout = "us";
      variant = "";
    };
  };

  # Login manager (Wayland-enabled, pairs cleanly with Hyprland + KDE apps)
  services.displayManager.sddm = {
    enable = true;
    wayland.enable = true;
  };

  # Hyprland compositor + XWayland + xdg-desktop-portal-hyprland
  programs.hyprland = {
    enable = true;
    xwayland.enable = true;
  };

  # Ensure GTK file pickers and dialogs work smoothly alongside Hyprland's portal
  xdg.portal = {
    enable = true;
    extraPortals = [ pkgs.xdg-desktop-portal-gtk ];
  };

  # Use KDE's Qt platform integration & theming (without enabling full Plasma)
  qt = {
    enable = true;
    platformTheme = "kde";
  };

  security.polkit.enable = true;

  # Wayland / Electron apps run natively on Wayland
  environment.sessionVariables = {
    NIXOS_OZONE_WL = "1";
    XCURSOR_THEME = "breeze_cursors";
    XCURSOR_SIZE = "24";
  };

  # Start KDE's polkit auth agent automatically for graphical password prompts
  systemd.user.services.polkit-kde-agent-1 = {
    description = "KDE PolicyKit Authentication Agent";
    wantedBy = [ "graphical-session.target" ];
    wants = [ "graphical-session.target" ];
    after = [ "graphical-session.target" ];
    serviceConfig = {
      Type = "simple";
      ExecStart = "${pkgs.kdePackages.polkit-kde-agent-1}/libexec/polkit-kde-authentication-agent-1";
      Restart = "on-failure";
      RestartSec = 1;
      TimeoutStopSec = 10;
    };
  };

  environment.systemPackages = with pkgs; [
    # Hyprland ecosystem & Wayland desktop shell
    waybar
    fuzzel
    mako
    hyprlock
    hypridle
    hyprpaper

    # Wayland utilities (screenshots, clipboard, audio, brightness, network)
    grim
    slurp
    wl-clipboard
    brightnessctl
    playerctl
    networkmanagerapplet
    pavucontrol

    # KDE applications & thumbnailers
    kdePackages.dolphin
    kdePackages.kate
    kdePackages.konsole
    kdePackages.ark
    kdePackages.okular
    kdePackages.gwenview
    kdePackages.ffmpegthumbs
    kdePackages.kdegraphics-thumbnailers
    kdePackages.kservice
    kdePackages.polkit-kde-agent-1
    kdePackages.qtwayland
    kdePackages.qtsvg

    # Shared themes, icons & fonts (prevents missing cursor/font fallbacks)
    kdePackages.breeze
    kdePackages.breeze-icons
    kdePackages.breeze-gtk
    adwaita-icon-theme
    noto-fonts
    hack-font
  ];
}
