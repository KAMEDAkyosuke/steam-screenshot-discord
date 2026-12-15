# steam-screenshot-discord

**Take a screenshot in a game on your Steam Deck or Steam Machine, and it is posted to your Discord channel automatically.**

It watches the folder where Steam saves screenshots and posts each new one, with the game's name and the time, to a Discord channel through a webhook. It runs in the background in both Gaming Mode and Desktop Mode, and needs nothing beyond what SteamOS ships with.

> [!NOTE]
> This is an unofficial tool. It is not affiliated with Valve or Discord.

## Requirements

| | |
|---|---|
| System | SteamOS (Steam Deck, Steam Machine) or another Linux with systemd |
| Steam | The native Steam client; the Flatpak one is found too |
| Discord | A channel where you can create a webhook (the **Manage Webhooks** permission) |

## Install

1. **Create a webhook in Discord.** Open the channel's **Edit Channel → Integrations → Webhooks → New Webhook**, then **Copy Webhook URL**.
2. **Switch to Desktop Mode** (Steam button → Power → Switch to Desktop) and open **Konsole**.
3. **Paste this and press Enter**, then paste the webhook URL when asked:

   ```
   curl -fsSL https://raw.githubusercontent.com/KAMEDAkyosuke/steam-screenshot-discord/main/install.sh | bash
   ```

   Or give the URL on the command line:

   ```
   curl -fsSL https://raw.githubusercontent.com/KAMEDAkyosuke/steam-screenshot-discord/main/install.sh | bash -s -- --webhook 'https://discord.com/api/webhooks/...'
   ```

4. Go back to Gaming Mode and take a screenshot (Steam + R1 on a Steam Deck). It appears in the channel within a few seconds.

The installer checks the URL with Discord before saving it (this posts nothing), installs the tool, and starts it as a systemd user service that starts again with every session. To update, run the same command again; the URL already set is kept.

## What is posted

Each screenshot is posted as an image with a line like:

> 📸 **HELLDIVERS™ 2** — 2026-12-15 18:42:00

- Only screenshots taken after the service started are posted; older ones are left alone.
- Non-Steam games show the name of their Steam shortcut.
- Screenshots taken by any Steam account on the machine are posted.
- Steam saves screenshots as JPEG, well under Discord's 10 MB limit. A file over the limit is skipped and logged.

## Settings

The settings are in `~/.config/steam-screenshot-discord/config.env`:

| Setting | Meaning |
|---|---|
| `DISCORD_WEBHOOK_URL` | The webhook to post to |
| `MESSAGE_FORMAT` | The text posted with each screenshot. `{game}` and `{time}` are replaced. Default: `📸 **{game}** — {time}` |
| `STEAM_DIR` | Steam's data folder, if it is not found by itself |

After editing the file, restart the service:

```
systemctl --user restart steam-screenshot-discord
```

> [!IMPORTANT]
> Anyone who has the webhook URL can post to your channel. The installer makes the settings file readable only by you; do not share the URL. If it leaks, delete the webhook in Discord and install again with a new one.

## Commands

```
steam-screenshot-discord run        # watch and post (what the service runs)
steam-screenshot-discord test       # post a test message
steam-screenshot-discord post FILE  # post one image now
```

They read the webhook URL from the environment. To run one by hand, load the settings first:

```
set -a; . ~/.config/steam-screenshot-discord/config.env; set +a
~/.local/bin/steam-screenshot-discord test
```

## Troubleshooting

See what the service is doing:

```
systemctl --user status steam-screenshot-discord
journalctl --user -u steam-screenshot-discord -f
```

Each posted screenshot is logged as `posted ...`; a failure is logged with Discord's answer.

On a Linux PC where you do not stay logged in, the service runs only while you are logged in. To keep it running, enable lingering with `loginctl enable-linger`.

## How it works

Steam saves each screenshot as `~/.local/share/Steam/userdata/<account>/760/remote/<appid>/screenshots/<date>_<n>.jpg`, with a smaller copy in `thumbnails/`. The tool is a single Python script using only the standard library. It watches these folders with Linux's inotify (called through `ctypes`), including the folder Steam creates for a game's first screenshot. When an image is fully written, it posts it to the webhook as `multipart/form-data` and waits out Discord's rate limits.

The game's name comes from the game's `appmanifest_<appid>.acf`. For non-Steam games, it comes from `screenshots.vdf` or `shortcuts.vdf`.

## Uninstall

```
curl -fsSL https://raw.githubusercontent.com/KAMEDAkyosuke/steam-screenshot-discord/main/uninstall.sh | bash
```

This stops the service and removes the tool and its settings. The webhook stays in Discord; delete it in the channel's settings if you no longer need it.

## License

[MIT](LICENSE)
