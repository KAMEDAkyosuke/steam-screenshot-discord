//! Posts new Steam screenshots to a Discord channel through a webhook.
//!
//! Settings come from the environment; the systemd unit reads them from
//! ~/.config/steam-screenshot-discord/config.env.

mod discord;
mod network;
mod queue;
mod sender;
mod steam;
mod watch;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "\
usage: steam-screenshot-discord [COMMAND]

commands:
  run         watch for new screenshots and post them (the default)
  test        post a short text message to check the webhook
  post FILE   post one image now
  version     print the version

environment:
  DISCORD_WEBHOOK_URL  the webhook to post to (required)
  MESSAGE_FORMAT       text posted with each screenshot; {game} and {time}
                       are replaced (default: \"📸 **{game}** — {time}\")
  DELETE_AFTER_POST    1 to delete a screenshot (and its thumbnail) from
                       this machine once it is posted (default: 0)
  STEAM_DIR            Steam's data folder, if it is not found by itself";

const DEFAULT_FORMAT: &str = "📸 **{game}** — {time}";

pub struct Config {
    pub webhook: String,
    pub message_format: String,
    pub delete_after_post: bool,
    pub steam: steam::Steam,
}

fn env_value(name: &str) -> Option<String> {
    std::env::var(name).ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = args.first().map(String::as_str).unwrap_or("run");
    match cmd {
        "-h" | "--help" | "help" => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        "-V" | "--version" | "version" => {
            println!("{}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        _ => {}
    }

    let Some(webhook) = env_value("DISCORD_WEBHOOK_URL") else {
        eprintln!("steam-screenshot-discord: DISCORD_WEBHOOK_URL is not set");
        return ExitCode::FAILURE;
    };
    let config = Config {
        webhook,
        message_format: env_value("MESSAGE_FORMAT").unwrap_or_else(|| DEFAULT_FORMAT.to_string()),
        delete_after_post: env_value("DELETE_AFTER_POST")
            .is_some_and(|v| matches!(v.to_ascii_lowercase().as_str(), "1" | "true" | "yes" | "on")),
        steam: steam::Steam::find(env_value("STEAM_DIR").map(PathBuf::from)),
    };
    let client = discord::Client::new(&config.webhook);

    let result = match (cmd, args.len()) {
        ("run", 1) | ("run", 0) => watch::run(&config, &client),
        ("test", 1) => client
            .post_text("✅ steam-screenshot-discord is connected. New Steam screenshots will be posted here.")
            .map(|()| println!("Posted a test message."))
            .map_err(|e| e.to_string()),
        ("post", 2) => {
            let path = std::fs::canonicalize(&args[1]).unwrap_or_else(|_| PathBuf::from(&args[1]));
            post_screenshot(&config, &client, &path)
                .map(|()| println!("Posted {}", args[1]))
                .map_err(|e| e.to_string())
        }
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("steam-screenshot-discord: {e}");
            ExitCode::FAILURE
        }
    }
}

/// The text posted with a screenshot.
pub fn message(config: &Config, path: &Path) -> String {
    config
        .message_format
        .replace("{game}", &config.steam.game_name(path))
        .replace("{time}", &steam::shot_time(path))
}

pub fn post_screenshot(config: &Config, client: &discord::Client, path: &Path) -> Result<(), discord::SendError> {
    client.post_image(path, &message(config, path))
}
