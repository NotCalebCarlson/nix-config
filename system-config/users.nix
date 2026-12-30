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
    users.users.${config.mySystem.username} = {
      isNormalUser = true;
      description = config.mySystem.userDescription;
      extraGroups = [ "networkmanager" "wheel" "dialout" "tty" "shared" "libvirtd" ];
    };
  };
}
