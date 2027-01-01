#!/usr/bin/env bash
set -euo pipefail

REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$REPO_DIR"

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
  --host NAME          Unique hostname for this PC (default: current hostname)
  --user NAME          Primary username (default: current user)
  --description TEXT   User display name (default: from /etc/passwd)
  --state-version VER  system.stateVersion (default: from /etc/os-release)
  --force              Overwrite an existing hosts/<hostname>/ directory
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

if [[ "$USER_NAME" == "root" || -z "$USER_NAME" ]]; then
  if [[ -t 0 ]]; then
    read -r -p "Primary normal username to create (cannot be root): " USER_NAME
  fi
fi

if [[ -z "$USER_NAME" || "$USER_NAME" == "root" ]]; then
  echo "Error: primary username must be a normal user, not '${USER_NAME}' (pass --user <name>)." >&2
  exit 1
fi

if [[ -z "$USER_DESC" ]]; then
  USER_DESC="$(getent passwd "$USER_NAME" | cut -d: -f5 | cut -d, -f1 || true)"
fi

if [[ -z "$STATE_VERSION" ]]; then
  # shellcheck disable=SC1091
  STATE_VERSION="$(. /etc/os-release && echo "${VERSION_ID:-26.05}")"
fi

HOST_DIR="hosts/${HOST_NAME}"
if [[ -e "$HOST_DIR" && "$FORCE" -ne 1 ]]; then
  echo "Warning: '${HOST_DIR}' already exists in this repository (another PC may already use '${HOST_NAME}')."
  if [[ -t 0 ]]; then
    read -r -p "Enter a unique hostname for this PC (e.g. ${USER_NAME}-laptop): " NEW_HOST
    if [[ -z "$NEW_HOST" ]]; then
      echo "Error: hostname cannot be empty." >&2
      exit 1
    fi
    HOST_NAME="$NEW_HOST"
    HOST_DIR="hosts/${HOST_NAME}"
    if [[ -e "$HOST_DIR" ]]; then
      echo "Error: '${HOST_DIR}' also already exists (pass --force to overwrite)." >&2
      exit 1
    fi
  else
    echo "Error: pass --host <unique-name> (or --force to overwrite '${HOST_DIR}')." >&2
    exit 1
  fi
fi

if [[ -t 0 ]]; then
  echo ""
  echo "About to configure:"
  echo "  Host directory : ${HOST_DIR}/"
  echo "  Hostname       : ${HOST_NAME}"
  echo "  Username       : ${USER_NAME}"
  echo "  Description    : ${USER_DESC:-<empty>}"
  echo "  State version  : ${STATE_VERSION}"
  echo "  Run switch?    : $([[ "$RUN_SWITCH" -eq 1 ]] && echo yes || echo no)"
  if [[ "$HOST_NAME" == "nixos" ]]; then
    echo "  WARNING        : 'nixos' is the default hostname and may collide with another PC!"
  fi
  read -r -p "Proceed? [y/N]: " CONFIRM
  if [[ ! "$CONFIRM" =~ ^[Yy]$ ]]; then
    echo "Aborted."
    exit 0
  fi
fi

mkdir -p "$HOST_DIR"

echo "Generating ${HOST_DIR}/hardware-configuration.nix..."
nixos-generate-config --show-hardware-config > "${HOST_DIR}/hardware-configuration.nix"

echo "Writing ${HOST_DIR}/default.nix (user=${USER_NAME}, host=${HOST_NAME}, stateVersion=${STATE_VERSION})..."
cat > "${HOST_DIR}/default.nix" <<EOF
{ lib, ... }:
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

if [[ -n "${SUDO_USER:-}" ]]; then
  chown -R "${SUDO_USER}:$(id -gn "$SUDO_USER")" "$HOST_DIR"
fi

if command -v git >/dev/null 2>&1 && git -c safe.directory="$REPO_DIR" rev-parse --is-inside-work-tree >/dev/null 2>&1; then
  git -c safe.directory="$REPO_DIR" add "$HOST_DIR"
fi

if [[ "$RUN_SWITCH" -eq 1 ]]; then
  echo "Rebuilding and activating NixOS configuration for ${HOST_NAME}..."
  REBUILD_ARGS=(
    switch
    --option extra-experimental-features "nix-command flakes"
    --flake "path:${REPO_DIR}#${HOST_NAME}"
    --install-bootloader
  )
  if [[ "$EUID" -ne 0 ]]; then
    REBUILD_ARGS+=(--sudo)
  fi
  nixos-rebuild "${REBUILD_ARGS[@]}"
fi

echo ""
echo "Done! Commit and push ${HOST_DIR} so system.autoUpgrade can pull it:"
echo "  git add ${HOST_DIR} && git commit -m \"Add host ${HOST_NAME}\" && git push"
