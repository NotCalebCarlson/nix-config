{ config, pkgs, ... }:
{
  services.xserver = {
    enable = true;
    xkb = {
      layout = "us";
      variant = "";
    };
  };

  # Lightweight greetd display manager with graphical ReGreet (GTK on cage)
  services.greetd.enable = true;
  programs.regreet = {
    enable = true;
    extraCss = ../dotfiles/regreet/style.css;
    iconTheme = {
      package = pkgs.kdePackages.breeze-icons;
      name = "breeze-dark";
    };
    cursorTheme = {
      package = pkgs.kdePackages.breeze;
      name = "breeze_cursors";
    };
    settings = {
      background = {
        path = "${../dotfiles/hypr/wallpaper.png}";
        fit = "Cover";
      };
      GTK = {
        application_prefer_dark_theme = true;
      };
    };
  };

  # Hyprland compositor + XWayland + UWSM (matches SDDM's default hyprland-uwsm session)
  programs.hyprland = {
    enable = true;
    xwayland.enable = true;
    withUWSM = true;
  };

  # Use Hyprland portal for screencasting, KDE for file pickers, GTK as fallback
  xdg.portal = {
    enable = true;
    extraPortals = [
      pkgs.xdg-desktop-portal-gtk
      pkgs.kdePackages.xdg-desktop-portal-kde
    ];
    config.hyprland = {
      default = [
        "hyprland"
        "gtk"
      ];
      "org.freedesktop.impl.portal.FileChooser" = [ "kde" ];
    };
  };

  # Use KDE's Qt platform integration & theming (without enabling full Plasma)
  qt = {
    enable = true;
    platformTheme = "kde";
  };

  security.polkit.enable = true;

  # Wayland / Electron apps run natively on Wayland and use XDG portals for file dialogs
  environment.sessionVariables = {
    NIXOS_OZONE_WL = "1";
    GTK_USE_PORTAL = "1";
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

    # Wayland utilities (screenshots, clipboard, audio, brightness, network, dialogs)
    grim
    slurp
    wl-clipboard
    brightnessctl
    playerctl
    networkmanagerapplet
    pavucontrol
    wlogout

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

  # Shared Waybar, Fuzzel, Hyprland & XDG menu configs deployed system-wide under /etc/xdg/
  # and symlinked into the user's ~/.config/ so /etc/nixos/dotfiles/ is the single source of truth.
  environment.etc = {
    "xdg/waybar/config.jsonc".source = ../dotfiles/waybar/config.jsonc;
    "xdg/waybar/style.css".source = ../dotfiles/waybar/style.css;
    "xdg/fuzzel/fuzzel.ini".source = ../dotfiles/fuzzel/fuzzel.ini;
    "xdg/wlogout/layout".source = ../dotfiles/wlogout/layout;
    "xdg/wlogout/style.css".source = ../dotfiles/wlogout/style.css;
    "xdg/wlogout/icons".source = "${pkgs.wlogout}/share/wlogout/icons";
    "xdg/hypr/hyprland.lua".source = ../dotfiles/hypr/hyprland.lua;
    "xdg/hypr/hypridle.conf".source = ../dotfiles/hypr/hypridle.conf;
    "xdg/hypr/hyprlock.conf".source = ../dotfiles/hypr/hyprlock.conf;
    "xdg/hypr/hyprpaper.conf".source = ../dotfiles/hypr/hyprpaper.conf;
    "xdg/hypr/wallpaper.png".source = ../dotfiles/hypr/wallpaper.png;
    "xdg/menus/applications.menu".source = ../dotfiles/menus/applications.menu;
    "xdg/kdeglobals".source = ../dotfiles/kde/kdeglobals;
  };

  systemd.user.tmpfiles.users.${config.mySystem.username}.rules = [
    "d %h/.config/hypr 0755 - - -"
    "L+ %h/.config/hypr/hyprland.lua - - - - /etc/xdg/hypr/hyprland.lua"
    "L+ %h/.config/hypr/hypridle.conf - - - - /etc/xdg/hypr/hypridle.conf"
    "L+ %h/.config/hypr/hyprlock.conf - - - - /etc/xdg/hypr/hyprlock.conf"
    "L+ %h/.config/hypr/hyprpaper.conf - - - - /etc/xdg/hypr/hyprpaper.conf"
    "L+ %h/.config/hypr/wallpaper.png - - - - /etc/xdg/hypr/wallpaper.png"
    "d %h/.config/waybar 0755 - - -"
    "L+ %h/.config/waybar/config.jsonc - - - - /etc/xdg/waybar/config.jsonc"
    "L+ %h/.config/waybar/style.css - - - - /etc/xdg/waybar/style.css"
    "d %h/.config/fuzzel 0755 - - -"
    "L+ %h/.config/fuzzel/fuzzel.ini - - - - /etc/xdg/fuzzel/fuzzel.ini"
    "d %h/.config/wlogout 0755 - - -"
    "L+ %h/.config/wlogout/layout - - - - /etc/xdg/wlogout/layout"
    "L+ %h/.config/wlogout/style.css - - - - /etc/xdg/wlogout/style.css"
    "d %h/.config/menus 0755 - - -"
    "L+ %h/.config/menus/applications.menu - - - - /etc/xdg/menus/applications.menu"
    "L+ %h/.config/kdeglobals - - - - /etc/xdg/kdeglobals"
  ];

  # Icon fonts for waybar glyphs (battery, wifi, memory, etc.)
  fonts.packages = with pkgs; [
    font-awesome
    nerd-fonts.symbols-only
  ];
}
