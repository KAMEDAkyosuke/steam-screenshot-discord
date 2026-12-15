//! Posting to a Discord webhook.

use std::fmt;
use std::io::Read;
use std::path::Path;
use std::thread::sleep;
use std::time::Duration;

/// Discord's upload limit without server boosts.
const MAX_BYTES: u64 = 10 * 1024 * 1024;
const USER_AGENT: &str = concat!("steam-screenshot-discord/", env!("CARGO_PKG_VERSION"));

pub enum SendError {
    /// Trying again will not help: the webhook is gone, the file is too
    /// large, and so on.
    Permanent(String),
    /// The network or Discord failed; trying again later may work.
    Transient(String),
}

impl fmt::Display for SendError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            SendError::Permanent(e) | SendError::Transient(e) => f.write_str(e),
        }
    }
}

pub struct Client {
    url: String,
    agent: ureq::Agent,
}

impl Client {
    pub fn new(url: &str) -> Client {
        let agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .timeout_global(Some(Duration::from_secs(60)))
            .build()
            .into();
        Client { url: url.to_string(), agent }
    }

    pub fn post_text(&self, content: &str) -> Result<(), SendError> {
        let body = serde_json::json!({ "content": content }).to_string();
        self.send(body.as_bytes(), "application/json")
    }

    pub fn post_image(&self, path: &Path, content: &str) -> Result<(), SendError> {
        let unreadable = |e: std::io::Error| SendError::Permanent(format!("{}: {e}", path.display()));
        let size = std::fs::metadata(path).map_err(unreadable)?.len();
        if size > MAX_BYTES {
            return Err(SendError::Permanent(format!("{size} bytes is over Discord's {MAX_BYTES} byte limit")));
        }
        let data = std::fs::read(path).map_err(unreadable)?;
        let filename: String = path
            .file_name()
            .map(|n| n.to_string_lossy())
            .unwrap_or_default()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || "._-".contains(c) { c } else { '_' })
            .collect();
        let is_png = filename.to_ascii_lowercase().ends_with(".png");
        let payload = serde_json::json!({ "content": content }).to_string();
        let boundary = boundary();

        let mut body = Vec::with_capacity(data.len() + 1024);
        body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
        body.extend_from_slice(b"Content-Disposition: form-data; name=\"payload_json\"\r\n");
        body.extend_from_slice(b"Content-Type: application/json\r\n\r\n");
        body.extend_from_slice(payload.as_bytes());
        body.extend_from_slice(format!("\r\n--{boundary}\r\n").as_bytes());
        body.extend_from_slice(
            format!("Content-Disposition: form-data; name=\"files[0]\"; filename=\"{filename}\"\r\n").as_bytes(),
        );
        body.extend_from_slice(if is_png { b"Content-Type: image/png\r\n\r\n" } else { b"Content-Type: image/jpeg\r\n\r\n" });
        body.extend_from_slice(&data);
        body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());

        self.send(&body, &format!("multipart/form-data; boundary={boundary}"))
    }

    /// POSTs to the webhook once, waiting out Discord's rate limits.
    fn send(&self, body: &[u8], content_type: &str) -> Result<(), SendError> {
        for _ in 0..5 {
            let result = self
                .agent
                .post(&self.url)
                .header("Content-Type", content_type)
                .header("User-Agent", USER_AGENT)
                .send(body);
            let mut resp = match result {
                Ok(r) => r,
                Err(e) => return Err(SendError::Transient(format!("network error: {e}"))),
            };
            let status = resp.status().as_u16();
            if (200..300).contains(&status) {
                return Ok(());
            }
            let text = resp.body_mut().read_to_string().unwrap_or_default();
            if status == 429 {
                let wait = serde_json::from_str::<serde_json::Value>(&text)
                    .ok()
                    .and_then(|v| v.get("retry_after")?.as_f64())
                    .unwrap_or(5.0)
                    .clamp(0.0, 600.0);
                println!("WARNING rate limited, waiting {wait:.1} s");
                sleep(Duration::from_secs_f64(wait + 0.5));
                continue;
            }
            let text: String = text.chars().take(300).collect();
            let e = format!("Discord answered {status}: {text}");
            return Err(if status >= 500 { SendError::Transient(e) } else { SendError::Permanent(e) });
        }
        Err(SendError::Transient("still rate limited".to_string()))
    }
}

/// A multipart boundary that will not occur in the image.
fn boundary() -> String {
    let mut bytes = [0u8; 16];
    let random = std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut bytes));
    if random.is_err() {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
        bytes.copy_from_slice(&t.as_nanos().to_le_bytes());
    }
    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    format!("steam-screenshot-discord-{hex}")
}
