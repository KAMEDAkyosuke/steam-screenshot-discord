#!/bin/bash
# Stops steam-screenshot-discord and removes it and its settings (including
# the webhook URL). The webhook itself stays in Discord: delete it there if
# you no longer need it.
#
#   curl -fsSL https://raw.githubusercontent.com/KAMEDAkyosuke/steam-screenshot-discord/main/uninstall.sh | bash

set -u

NAME="steam-screenshot-discord"

systemctl --user disable --now "$NAME.service" >/dev/null 2>&1
rm -f "${HOME}/.config/systemd/user/$NAME.service"
systemctl --user daemon-reload >/dev/null 2>&1
rm -f "${HOME}/.local/bin/$NAME"
rm -rf "${HOME}/.local/lib/$NAME"
rm -rf "${XDG_CACHE_HOME:-$HOME/.cache}/$NAME"
rm -rf "${XDG_STATE_HOME:-$HOME/.local/state}/$NAME"
rm -rf "${HOME}/.config/$NAME"

echo "$NAME has been removed."
echo "The webhook still exists in Discord; delete it in the channel's settings if you no longer need it."
