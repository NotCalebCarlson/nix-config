{ config, pkgs, ... }:
{
  systemd.services.odysseus = {
    description = "Odysseus Self-Hosted AI Workspace (Docker Compose)";
    after = [ "docker.service" "network-online.target" ];
    wants = [ "network-online.target" ];
    requires = [ "docker.service" ];
    wantedBy = [ "multi-user.target" ];
    restartIfChanged = false;

    path = with pkgs; [
      config.virtualisation.docker.package
      coreutils
      git
    ];

    environment = {
      SSL_CERT_FILE = "${pkgs.cacert}/etc/ssl/certs/ca-bundle.crt";
    };

    serviceConfig = {
      Type = "oneshot";
      RemainAfterExit = true;
      StateDirectory = "odysseus";
      TimeoutStartSec = "15min";
    };

    script = ''
      APP_DIR="/var/lib/odysseus/app"

      if [ ! -d "$APP_DIR/.git" ]; then
        git clone -b main https://github.com/odysseus-dev/odysseus.git "$APP_DIR"
      fi

      USER_UID="$(id -u ${config.mySystem.username})"
      USER_GID="$(id -g ${config.mySystem.username})"

      if [ ! -f "$APP_DIR/.env" ]; then
        cp "$APP_DIR/.env.example" "$APP_DIR/.env"
        printf '\nPUID=%s\nPGID=%s\n' "$USER_UID" "$USER_GID" >> "$APP_DIR/.env"
      fi

      for d in data logs cookbook-data/ssh cookbook-data/huggingface cookbook-data/local; do
        if [ ! -d "$APP_DIR/$d" ]; then
          mkdir -p "$APP_DIR/$d"
          chown "$USER_UID:$USER_GID" "$APP_DIR/$d"
        fi
      done

      docker compose --project-directory "$APP_DIR" up -d
    '';

    preStop = ''
      APP_DIR="/var/lib/odysseus/app"
      if [ -f "$APP_DIR/docker-compose.yml" ]; then
        docker compose --project-directory "$APP_DIR" stop
      fi
    '';
  };
}
