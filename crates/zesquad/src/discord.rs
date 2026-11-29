//! Posts a squad's news to its Discord channel. Failures are logged and dropped: a missed
//! message isn't worth retrying, and a squad page never waits for Discord except when someone
//! sets a webhook up and wants to know it works.

use std::sync::Arc;
use std::time::Duration;

use anyhow::Context as _;
use reqwest::Url;
use zesquad_core::discord::{self as news, Message, Webhook};
use zesquad_core::render;

use crate::web::{character_path, squad_path};

/// Discord's API host.
pub const API_URL: &str = "https://discord.com";

pub struct Config {
    /// Discord's API host; only tests change it.
    pub api_url: Url,
    /// Where zesquad is reached, for links to squads in messages; `None` leaves them out.
    pub public_url: Option<Url>,
    /// Where Blizzard's character renders are downloaded from ([`render::HOST`]); only tests
    /// change it.
    pub render_url: Url,
}

pub struct Discord {
    http: reqwest::Client,
    config: Config,
}

impl Discord {
    /// # Errors
    ///
    /// When the HTTP client can't be built.
    pub fn new(config: Config) -> anyhow::Result<Self> {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .user_agent(concat!("zesquad/", env!("CARGO_PKG_VERSION")))
            .build()?;
        Ok(Self { http, config })
    }

    /// The squad's page, for linking to from a message.
    #[must_use]
    pub fn squad_link(&self, squad_id: &str) -> Option<String> {
        self.link(&squad_path(squad_id))
    }

    /// A squad's character's page, for linking a card's title to.
    #[must_use]
    pub fn character_link(&self, squad_id: &str, character_id: i64) -> Option<String> {
        self.link(&character_path(squad_id, character_id))
    }

    fn link(&self, path: &str) -> Option<String> {
        let base = self.config.public_url.as_ref()?;
        Some(format!("{}{path}", base.as_str().trim_end_matches('/')))
    }

    /// Posts a message and waits for Discord to take it.
    ///
    /// # Errors
    ///
    /// When Discord can't be reached or refuses the message; a deleted webhook answers 404.
    pub async fn post(&self, hook: &Webhook, message: &Message) -> anyhow::Result<()> {
        let path = hook.path();
        let sep = if path.contains('?') { '&' } else { '?' };
        let url = self
            .config
            .api_url
            .join(&format!("{path}{sep}wait=true"))
            .context("webhook URL")?;
        let mut body = message.json();
        body["username"] = "zesquad".into();
        // No @everyone, @here, role or user pings, whatever a name says.
        body["allowed_mentions"] = serde_json::json!({ "parse": [] });
        let request = self.http.post(url);
        let request = match &message.picture {
            None => request.json(&body),
            // A picture goes along as a file, with the JSON beside it.
            Some(png) => request.multipart(
                reqwest::multipart::Form::new()
                    .text("payload_json", body.to_string())
                    .part(
                        "files[0]",
                        reqwest::multipart::Part::bytes(png.clone())
                            .file_name(news::PICTURE)
                            .mime_str("image/png")?,
                    ),
            ),
        };
        let response = request
            .send()
            .await
            .with_context(|| format!("posting to Discord {hook}"))?;
        let status = response.status();
        anyhow::ensure!(status.is_success(), "Discord {hook} answered {status}");
        Ok(())
    }

    /// A character's render (`profile.render_url`) cropped to the character, for the corner of
    /// a card. Nothing when there's no render, it isn't on Blizzard's render host, or it can't
    /// be fetched or cropped; the card shows the avatar then.
    pub async fn render(&self, url: Option<&str>) -> Option<Vec<u8>> {
        let path = render::path(url?)?;
        let url = self.config.render_url.join(path).ok()?;
        let png = match self.download(url).await {
            Ok(png) => png,
            Err(e) => {
                tracing::info!("character render: {e:#}");
                return None;
            }
        };
        tokio::task::spawn_blocking(move || render::crop(&png))
            .await
            .ok()
            .flatten()
    }

    async fn download(&self, url: Url) -> anyhow::Result<Vec<u8>> {
        let mut response = self.http.get(url).send().await?.error_for_status()?;
        let mut body = Vec::new();
        while let Some(chunk) = response.chunk().await? {
            body.extend_from_slice(&chunk);
            anyhow::ensure!(
                body.len() <= render::MAX_BYTES,
                "over {} bytes",
                render::MAX_BYTES
            );
        }
        Ok(body)
    }

    /// Posts in the background, logging a failure.
    pub fn send(self: &Arc<Self>, hook: Webhook, message: Message) {
        let discord = self.clone();
        tokio::spawn(async move {
            if let Err(e) = discord.post(&hook, &message).await {
                tracing::warn!("discord: {e:#}");
            }
        });
    }
}
