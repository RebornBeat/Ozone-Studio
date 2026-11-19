#!/usr/bin/env bash
# Tighten the Cordial flatpak's permissions, REVERSIBLY (user-level overrides only; the manifest is untouched). Usage: cordial_permissions.sh show|apply|revert
# What is removed and why (sign-in and play need none of these; the review is in docs/ROBLOX_AND_GAME_RUNTIME_ARCHITECTURE_2026-11-18.md):
#   Discord IPC + Discord app dir  — only the (switched off) discord-presence plugin uses them
#   WiVRn / OpenXR paths           — VR is not used on this PC
#   Sober packages dir (ro)        — Cordial downloads the Roblox build itself (a one-time copy from a Sober install is optional)
# Kept: network, wayland, pulseaudio, dri, org.freedesktop.secrets (the session lives there — "nothing is written to the profile"), GameMode, at-spi, pipewire.
# Apply ONLY after sign-in is confirmed working, then re-test sign-in: if anything breaks, `revert` restores the manifest's permissions.
set -euo pipefail
APP=io.github.luohoa97.Cordial
PATHS=(
  "xdg-config/openxr"
  "xdg-run/wivrn"
  "xdg-run/app/com.discordapp.Discord"
  "xdg-run/discord-ipc-0"
  "~/.var/app/org.vinegarhq.Sober/data/sober/packages"
  "/var/lib/flatpak/app/io.github.wivrn.wivrn"
  "xdg-data/flatpak/app/io.github.wivrn.wivrn"
)
case "${1:-show}" in
  show) flatpak override --user --show "$APP" || true; echo "--- effective:"; flatpak info --user --show-permissions "$APP";;
  apply) for p in "${PATHS[@]}"; do flatpak override --user --nofilesystem="$p" "$APP"; done; echo "applied; effective filesystems:"; flatpak info --user --show-permissions "$APP" | grep -i filesystems;;
  revert) flatpak override --user --reset "$APP"; echo "reverted to the manifest's permissions";;
  *) echo "usage: $0 show|apply|revert" >&2; exit 2;;
esac
