#!/bin/bash
# Installs steam-screenshot-discord into ~/.local and starts it as a systemd
# user service.
#
#   curl -fsSL https://raw.githubusercontent.com/KAMEDAkyosuke/steam-screenshot-discord/main/install.sh | bash
#   or with the webhook URL given:
#   curl -fsSL .../install.sh | bash -s -- --webhook 'https://discord.com/api/webhooks/...'
#   or, from a checkout:  ./install.sh [--webhook URL]
#
# Run it again to update; the webhook URL already set is kept.

set -euo pipefail

NAME="steam-screenshot-discord"
REPO_RAW="https://raw.githubusercontent.com/KAMEDAkyosuke/$NAME/main"
PREFIX="${HOME}/.local"
# The unit file reads its settings from here (%h/.config/...), so this ignores
# XDG_CONFIG_HOME.
CONFIG_DIR="${HOME}/.config/$NAME"
CONFIG="$CONFIG_DIR/config.env"
UNIT_DIR="${HOME}/.config/systemd/user"

usage() { echo "usage: install.sh [--webhook URL]" >&2; }
die() { echo "$NAME: $*" >&2; exit 1; }

webhook=""
while (($#)); do
    case "$1" in
        --webhook) [[ $# -ge 2 ]] || { usage; exit 2; }; webhook="$2"; shift 2 ;;
        --webhook=*) webhook="${1#*=}"; shift ;;
        -h|--help) usage; exit 0 ;;
        *) usage; exit 2 ;;
    esac
done

for c in python3 systemctl curl; do
    command -v "$c" >/dev/null || die "$c is required"
done

# --- the webhook URL ---------------------------------------------------------
if [[ -z "$webhook" && -f "$CONFIG" ]]; then
    webhook="$(sed -n 's/^DISCORD_WEBHOOK_URL=//p' "$CONFIG" | tail -n1)"
    [[ -n "$webhook" ]] && echo "Keeping the webhook URL in $CONFIG."
fi
if [[ -z "$webhook" ]]; then
    if { : </dev/tty; } 2>/dev/null; then
        echo "Paste the Discord webhook URL (Channel settings > Integrations > Webhooks > Copy Webhook URL):"
        read -r webhook </dev/tty
    else
        die "no webhook URL: run again with --webhook URL"
    fi
fi
webhook="$(printf '%s' "$webhook" | tr -d '[:space:]')"
re='^https://((ptb|canary)\.)?discord(app)?\.com/api/(v[0-9]+/)?webhooks/[0-9]+/[A-Za-z0-9_-]+$'
[[ "$webhook" =~ $re ]] || die "this does not look like a Discord webhook URL"

# A GET only reads the webhook's details; it posts nothing.
code="$(curl -sS -o /dev/null -w '%{http_code}' "$webhook" || true)"
[[ "$code" == 200 ]] || die "Discord does not accept this webhook URL (HTTP $code)"

# --- files -------------------------------------------------------------------
# Use the files next to this script only when it runs from a checkout, not
# when piped from curl (the current directory could contain anything).
src_dir=""
if [[ -n "${BASH_SOURCE[0]:-}" && -f "${BASH_SOURCE[0]}" ]]; then
    src_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
fi
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
for f in "$NAME" "$NAME.service"; do
    if [[ -n "$src_dir" && -f "$src_dir/$f" ]]; then
        cp "$src_dir/$f" "$tmp/$f"
    else
        curl -fsSL "$REPO_RAW/$f" -o "$tmp/$f"
    fi
done

install -D -m 755 "$tmp/$NAME" "$PREFIX/bin/$NAME"
install -D -m 644 "$tmp/$NAME.service" "$UNIT_DIR/$NAME.service"

# The URL lets anyone post to the channel: only this user may read the file.
mkdir -p "$CONFIG_DIR"
chmod 700 "$CONFIG_DIR"
if [[ -f "$CONFIG" ]]; then
    tmpconf="$(mktemp "$CONFIG_DIR/.config.XXXXXX")"
    grep -v '^DISCORD_WEBHOOK_URL=' "$CONFIG" >"$tmpconf" || true
    printf 'DISCORD_WEBHOOK_URL=%s\n' "$webhook" >>"$tmpconf"
    chmod 600 "$tmpconf"
    mv "$tmpconf" "$CONFIG"
else
    (
        umask 077
        cat >"$CONFIG" <<EOF
# Settings of steam-screenshot-discord. After editing, run:
#   systemctl --user restart $NAME

# Keep this secret: anyone with the URL can post to the channel.
DISCORD_WEBHOOK_URL=$webhook

# Text posted with each screenshot; {game} and {time} are replaced.
#MESSAGE_FORMAT=📸 **{game}** — {time}

# Steam's data folder, if it is not found by itself.
#STEAM_DIR=$HOME/.local/share/Steam
EOF
    )
fi

# --- service -----------------------------------------------------------------
systemctl --user daemon-reload
systemctl --user enable "$NAME.service" >/dev/null
systemctl --user restart "$NAME.service"
sleep 1
if ! systemctl --user is-active --quiet "$NAME.service"; then
    journalctl --user -u "$NAME.service" -n 20 --no-pager >&2 || true
    die "the service did not start"
fi

echo
echo "Installed $NAME $("$PREFIX/bin/$NAME" version). It is running and starts with your session."
echo "New Steam screenshots will be posted to Discord."
echo
echo "To post a test message:  (set -a; . $CONFIG; $PREFIX/bin/$NAME test)"
echo "To see what it does:     journalctl --user -u $NAME -f"
