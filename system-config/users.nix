{ config, lib, ... }:
{
  options.mySystem = {
    username = lib.mkOption {
      type = lib.types.str;
      description = "Primary normal user account name for this host.";
    };

    userDescription = lib.mkOption {
      type = lib.types.str;
      default = "";
      description = "Display name / GECOS description for the primary user.";
    };
  };

  config = {
    assertions = [
      {
        assertion = config.mySystem.username != "root" && config.mySystem.username != "";
        message = "mySystem.username must be a normal user account (not 'root' or empty).";
      }
    ];

    warnings = lib.optional (config.networking.hostName == "nixos")
      "networking.hostName is still the default 'nixos'. Give this host a unique name under hosts/<name>/ to avoid collisions across PCs.";

    users.users.${config.mySystem.username} = {
      isNormalUser = true;
      description = config.mySystem.userDescription;
      extraGroups = [ "networkmanager" "wheel" "dialout" "tty" "shared" "libvirtd" "docker" ];
    };
  };
}
