# steam-screenshot-discord

**Take a screenshot in a game on your Steam Deck or Steam Machine, and it is posted to your Discord channel automatically.**

It watches the folder where Steam saves screenshots and posts each new one, with the game's name and the time, to a Discord channel through a webhook. Screenshots taken offline are posted when the connection is back. It runs in the background in both Gaming Mode and Desktop Mode, and needs nothing beyond what SteamOS ships with.

> [!NOTE]
> This is an unofficial tool. It is not affiliated with Valve or Discord.

## Requirements

| | |
|---|---|
| System | SteamOS (Steam Deck, Steam Machine) or another Linux with systemd and podman |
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

The installer checks the URL with Discord before saving it (this posts nothing). It then builds the tool in a Rust container with podman: this takes a few minutes and downloads about 1 GB, removed afterwards. Finally it starts the tool as a systemd user service, which starts again with every session. To update, run the same command again; the URL already set is kept, and the tool is rebuilt only when its sources changed.

## What is posted

Each screenshot is posted as an image with a line like:

> 📸 **HELLDIVERS™ 2** — 2026-12-15 18:42:00

- Only screenshots taken after the service started are posted; older ones are left alone.
- Non-Steam games show the name of their Steam shortcut.
- Screenshots taken by any Steam account on the machine are posted.
- Steam saves screenshots as JPEG, well under Discord's 10 MB limit. A file over the limit is skipped and logged.
- Screenshots are SDR, even when the game is shown in HDR: in Gaming Mode, Steam saves them that way ([ValveSoftware/SteamOS#3210](https://github.com/ValveSoftware/SteamOS/issues/3210)).

### When the network is down

- While NetworkManager reports no internet connection, screenshots wait in a queue. They are posted in order as soon as the connection is back.
- If a post fails anyway (network error, or a Discord server error), it is tried again: after 5 seconds, then at growing intervals up to 5 minutes.
- The queue is kept in `~/.local/state/steam-screenshot-discord/queue`, so screenshots still waiting are posted after a restart too.
- If Discord refuses a screenshot (for example, the webhook was deleted), it is not tried again. The refusal is logged.
- Without NetworkManager, the tool posts right away and relies on the retries alone.

## Settings

The settings are in `~/.config/steam-screenshot-discord/config.env`:

| Setting | Meaning |
|---|---|
| `DISCORD_WEBHOOK_URL` | The webhook to post to |
| `MESSAGE_FORMAT` | The text posted with each screenshot. `{game}` and `{time}` are replaced. Default: `📸 **{game}** — {time}` |
| `DELETE_AFTER_POST` | `1` to delete each screenshot and its thumbnail from the machine once it has been posted. A screenshot that could not be posted is kept. Default: `0` |
| `STEAM_DIR` | Steam's data folder, if it is not found by itself |

> [!WARNING]
> With `DELETE_AFTER_POST=1`, Steam's **Media** view keeps a broken placeholder for each deleted screenshot. Restarting Steam does not remove it. Steam does not notice files deleted outside it ([ValveSoftware/steam-for-linux#11772](https://github.com/ValveSoftware/steam-for-linux/issues/11772)). You can remove the placeholders in Media: open a placeholder's menu and choose **Delete**.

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

Steam saves each screenshot as `~/.local/share/Steam/userdata/<account>/760/remote/<appid>/screenshots/<date>_<n>.jpg`, with a smaller copy in `thumbnails/`. The tool is a small program in Rust, built into a static binary. It watches these folders with Linux's inotify, including the folder Steam creates for a game's first screenshot. When an image is fully written, it adds it to the queue. A second thread posts the queue to the webhook as `multipart/form-data`. It follows NetworkManager's `Connectivity` over D-Bus to know when the network is there, and waits out Discord's rate limits.

The game's name comes from the game's `appmanifest_<appid>.acf`. For non-Steam games, it comes from `screenshots.vdf` or `shortcuts.vdf`.

## Uninstall

```
curl -fsSL https://raw.githubusercontent.com/KAMEDAkyosuke/steam-screenshot-discord/main/uninstall.sh | bash
```

This stops the service and removes the tool, its settings and its queue. The webhook stays in Discord; delete it in the channel's settings if you no longer need it.

## License

[MIT](LICENSE)
