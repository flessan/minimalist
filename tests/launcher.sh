#!/usr/bin/env bash
set -eu
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
export XDG_RUNTIME_DIR=$tmp
for term in foot kitty alacritty wezterm; do
    export HYPRLAND_INSTANCE_SIGNATURE=$term MINIMALIST_TERMINAL="$tmp/$term"
    printf '%s\n' '#!/bin/sh' 'echo "$*" >>"$XDG_RUNTIME_DIR/calls"' >"$tmp/$term"
    chmod +x "$tmp/$term"
    packaging/minimalist-launch
    packaging/minimalist-launch
done
diff -u <(printf '%s\n' minimalist minimalist '-e minimalist' 'start -- minimalist') "$tmp/calls"
