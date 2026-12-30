#!/usr/bin/env bash
set -euo pipefail

cd "$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

HOST_NAME="$(hostname)"
USER_NAME="${SUDO_USER:-$(id -un)}"
USER_DESC=""
STATE_VERSION=""
FORCE=0
RUN_SWITCH=1

usage() {
  cat <<EOF
Usage: ./bootstrap.sh [options]

Register this machine under hosts/<hostname>/ and apply the NixOS flake.

Options:
  --host NAME          Override hostname (default: current hostname)
  --user NAME          Override primary username (default: current user)
  --description TEXT   Override user display name (default: from /etc/passwd)
  --state-version VER  Override system.stateVersion (default: from /etc/os-release)
  --force              Overwrite existing hosts/<hostname>/default.nix
  --no-switch          Generate files and stage in git without running nixos-rebuild
  -h, --help           Show this help message
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --host) HOST_NAME="$2"; shift 2 ;;
    --user) USER_NAME="$2"; shift 2 ;;
    --description) USER_DESC="$2"; shift 2 ;;
    --state-version) STATE_VERSION="$2"; shift 2 ;;
    --force) FORCE=1; shift ;;
    --no-switch) RUN_SWITCH=0; shift ;;
    -h|--help) usage; exit 0 ;;
    *) echo "Unknown option: $1" >&2; usage; exit 1 ;;
  esac
done

if [[ -z "$USER_DESC" ]]; then
  USER_DESC="$(getent passwd "$USER_NAME" | cut -d: -f5 | cut -d, -f1 || true)"
fi

if [[ -z "$STATE_VERSION" ]]; then
  # shellcheck disable=SC1091
  STATE_VERSION="$(. /etc/os-release && echo "${VERSION_ID:-26.05}")"
fi

HOST_DIR="hosts/${HOST_NAME}"
mkdir -p "$HOST_DIR"

echo "Generating ${HOST_DIR}/hardware-configuration.nix..."
nixos-generate-config --show-hardware-config > "${HOST_DIR}/hardware-configuration.nix"

if [[ ! -f "${HOST_DIR}/default.nix" || "$FORCE" -eq 1 ]]; then
  echo "Writing ${HOST_DIR}/default.nix (user=${USER_NAME}, host=${HOST_NAME}, stateVersion=${STATE_VERSION})..."
  cat > "${HOST_DIR}/default.nix" <<EOF
{ ... }:
{
  imports = [
    ./hardware-configuration.nix
  ];

  mySystem = {
    username = "${USER_NAME}";
    userDescription = "${USER_DESC}";
  };

  networking.hostName = "${HOST_NAME}";
  system.stateVersion = "${STATE_VERSION}";

  # If this machine uses systemd-boot instead of UEFI GRUB, uncomment:
  # boot.loader.grub.enable = lib.mkForce false;
  # boot.loader.systemd-boot.enable = lib.mkForce true;
  # boot.loader.efi.canTouchEfiVariables = lib.mkForce true;
}
EOF
else
  echo "${HOST_DIR}/default.nix already exists (use --force to overwrite)."
fi

if command -v git >/dev/null 2>&1 && git rev-parse --is-inside-work-tree >/dev/null 2>&1; then
  git add "$HOST_DIR"
fi

if [[ "$RUN_SWITCH" -eq 1 ]]; then
  echo "Rebuilding and activating NixOS configuration for ${HOST_NAME}..."
  sudo nixos-rebuild switch \
    --extra-experimental-features "nix-command flakes" \
    --flake ".#${HOST_NAME}" \
    --install-bootloader
fi

echo ""
echo "Done! Don't forget to commit and push ${HOST_DIR} so system.autoUpgrade can pull it:"
echo "  git add ${HOST_DIR} && git commit -m \"Add host ${HOST_NAME}\" && git push"
