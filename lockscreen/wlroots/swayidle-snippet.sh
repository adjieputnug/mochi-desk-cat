#!/usr/bin/env bash
# Mochi Desk Cat — swayidle + swaylock integration example
# Generate wallpaper first:
#   ./run.sh --export-lockscreen-wallpaper "${XDG_DATA_HOME:-$HOME/.local/share}/mochi-desk-cat/lockscreen-wallpaper.png" --count 2

WALLPAPER="${XDG_DATA_HOME:-$HOME/.local/share}/mochi-desk-cat/lockscreen-wallpaper.png"
BIN="${HOME}/.local/bin/mochi-desk-cat"

exec swayidle -w \
    timeout 180 "${BIN} --screensaver --count 2 --bg-color '#1b2230'" \
    resume 'pkill -f "mochi-desk-cat --screensaver" || true' \
    timeout 300 "swaylock -f -i '${WALLPAPER}'" \
    before-sleep "swaylock -f -i '${WALLPAPER}'"
