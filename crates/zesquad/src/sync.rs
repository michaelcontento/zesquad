//! Keeps squad members' and viewed guilds' Armory data fresh in the background.

use std::sync::Arc;
use std::time::Duration;

use sqlx::SqlitePool;
use tokio::sync::Notify;
use zesquad_core::Region;
use zesquad_core::armory::{Documents, Endpoint, Profile};
use zesquad_core::discord;
use zesquad_core::guild::{self, Slug};
use zesquad_core::refresh::Status;

use crate::armory::{Client, Lookup};
use crate::db::{self, Fetched};
use crate::discord::Discord;

/// Without a wake-up, look for due characters this often.
const TICK: Duration = Duration::from_secs(60);
/// Guilds nobody opened for this long stop being refreshed.
const GUILD_INTEREST: i64 = 7 * 86_400;
/// How long a join waits for a first fetch that keeps failing before it's posted as text.
const JOIN_PATIENCE: i64 = 15 * 60;
/// Pause between characters. With ~6 requests each this stays far below Battle.net's
/// 100 requests per second, and a squad of 40 still refreshes in a few seconds.
const PAUSE: Duration = Duration::from_millis(100);

pub struct Syncer {
    pub db: SqlitePool,
    pub client: Arc<Client>,
    pub interval: Duration,
    /// Notified when a character or guild is added or a refresh asked for, so it's fetched
    /// right away.
    pub wake: Arc<Notify>,
    /// Tells squads' Discord channels about joins, level-ups and new gear.
    pub discord: Arc<Discord>,
}

impl Syncer {
    /// Runs until the task is dropped.
    pub async fn run(self) {
        loop {
            if let Err(e) = self.refresh_due().await {
                tracing::warn!("armory refresh failed: {e:#}");
            }
            if let Err(e) = self.announce_joins().await {
                tracing::warn!("announcing joins failed: {e:#}");
            }
            if let Err(e) = self.refresh_guilds().await {
                tracing::warn!("guild refresh failed: {e:#}");
            }
            tokio::select! {
                () = self.wake.notified() => {}
                () = tokio::time::sleep(TICK) => {}
            }
        }
    }

    /// Fetches every character that's due. Fails only on database errors; Battle.net errors
    /// are stored per character instead.
    async fn refresh_due(&self) -> anyhow::Result<()> {
        let interval = i64::try_from(self.interval.as_secs()).unwrap_or(i64::MAX);
        let due = db::due(&self.db, db::now(), interval).await?;
        for (region, key) in &due {
            let before = db::armory_profile(&self.db, *region, key).await?;
            let worn = db::worn_items(&self.db, *region, key).await?;
            let fetched = self.fetch(*region, key).await;
            if let Fetched::Failed(e) = &fetched {
                tracing::warn!(character = %key, %region, "armory fetch failed: {e}");
            }
            let after = match &fetched {
                Fetched::Found(docs) => {
                    let mut parsed = Documents::default();
                    for (endpoint, doc) in docs {
                        parsed.set(*endpoint, doc.clone());
                    }
                    Some(Profile::from_documents(&parsed))
                }
                _ => None,
            };
            db::store(&self.db, region.as_str(), key, fetched).await?;
            if let Some(after) = after {
                self.keep_render(*region, key, &before, &after).await?;
                if let Some(news) = discord::news(&before, &after, &worn) {
                    self.announce(*region, key, &news, &after).await?;
                }
            }
            tokio::time::sleep(PAUSE).await;
        }
        Ok(())
    }

    /// Fetches and keeps the character's render when its gear changed or none is kept yet.
    /// Blizzard redraws it at logout, which is also when new gear shows on the Armory. A
    /// render that can't be had is skipped; the next gear change tries again.
    async fn keep_render(
        &self,
        region: Region,
        key: &str,
        before: &Profile,
        after: &Profile,
    ) -> anyhow::Result<()> {
        let has_one = !db::renders(&self.db, region, key).await?.is_empty();
        if has_one && before.gear == after.gear {
            return Ok(());
        }
        if let Some(png) = self.discord.render(after.render_url.as_deref()).await {
            db::store_render(&self.db, region, key, after.level, &png).await?;
        }
        Ok(())
    }

    /// Posts the characters that joined a squad, once their first fetch is done: a card when
    /// the Armory knows them, the line of text when it doesn't (or keeps failing).
    async fn announce_joins(&self) -> anyhow::Result<()> {
        let now = db::now();
        for join in db::pending_joins(&self.db).await? {
            let ready = match join.status {
                Status::Found | Status::NotFound => true,
                Status::Failed => now - join.added_at > JOIN_PATIENCE,
                Status::Pending => false,
            };
            if !ready {
                continue;
            }
            let squad = &join.squad;
            let link = self.discord.squad_link(&squad.squad_id);
            let page = self
                .discord
                .character_link(&squad.squad_id, squad.character_id);
            let profile = db::armory_profile(&self.db, join.region, &join.char_key).await?;
            let message = if profile.level.is_some() {
                let render = db::render_png(&self.db, join.region, &join.char_key, None).await?;
                discord::joined_card(&discord::Post {
                    character: &squad.character,
                    squad_name: &squad.squad_name,
                    link: link.as_deref(),
                    page: page.as_deref(),
                    profile: &profile,
                    render: render.as_deref(),
                    version: now,
                })
            } else {
                discord::joined(&squad.character, &squad.squad_name, link.as_deref()).into()
            };
            db::join_announced(&self.db, join.character_id).await?;
            self.discord.send(join.squad.webhook, message);
        }
        Ok(())
    }

    /// Fetches every guild that's due and was viewed lately.
    async fn refresh_guilds(&self) -> anyhow::Result<()> {
        let interval = i64::try_from(self.interval.as_secs()).unwrap_or(i64::MAX);
        let now = db::now();
        for (region, slug) in db::due_guilds(&self.db, now, interval, now - GUILD_INTEREST).await? {
            let fetched = self.fetch_guild(region, &slug).await;
            if let Fetched::Failed(e) = &fetched {
                tracing::warn!(guild = %slug, %region, "guild fetch failed: {e}");
            }
            db::store_guild(&self.db, region, &slug, fetched).await?;
            tokio::time::sleep(PAUSE).await;
        }
        Ok(())
    }

    /// The guild document decides whether the guild exists; a 404 on the roster leaves it out.
    async fn fetch_guild(&self, region: Region, slug: &Slug) -> Fetched<guild::Endpoint> {
        let mut docs = Vec::new();
        for endpoint in guild::Endpoint::ALL {
            match self.client.guild(region, slug, endpoint).await {
                Ok(Lookup::Found(doc)) => docs.push((endpoint, doc)),
                Ok(Lookup::NotFound) if endpoint == guild::Endpoint::Guild => {
                    return Fetched::NotFound;
                }
                Ok(Lookup::NotFound) => {}
                Err(e) => return Fetched::Failed(format!("{e:#}")),
            }
        }
        Fetched::Found(docs)
    }

    /// Tells every squad with this character and a Discord channel the news.
    async fn announce(
        &self,
        region: Region,
        key: &str,
        news: &discord::News,
        profile: &Profile,
    ) -> anyhow::Result<()> {
        let squads = db::discord_squads_with(&self.db, region, key).await?;
        if squads.is_empty() {
            return Ok(());
        }
        let version = db::now();
        let render = db::render_png(&self.db, region, key, None).await?;
        for squad in squads {
            let link = self.discord.squad_link(&squad.squad_id);
            let page = self
                .discord
                .character_link(&squad.squad_id, squad.character_id);
            let message = discord::message(
                news,
                &discord::Post {
                    character: &squad.character,
                    squad_name: &squad.squad_name,
                    link: link.as_deref(),
                    page: page.as_deref(),
                    profile,
                    render: render.as_deref(),
                    version,
                },
            );
            self.discord.send(squad.webhook, message);
        }
        Ok(())
    }

    /// The summary decides whether the character exists; the other endpoints are extras, so a
    /// 404 on one of them is skipped rather than failing the character.
    async fn fetch(&self, region: Region, key: &str) -> Fetched {
        let summary = match self.client.character(region, key, Endpoint::Summary).await {
            Ok(Lookup::Found(doc)) => doc,
            Ok(Lookup::NotFound) => return Fetched::NotFound,
            Err(e) => return Fetched::Failed(format!("{e:#}")),
        };
        let mut docs = Vec::new();
        for endpoint in Endpoint::ALL {
            if endpoint == Endpoint::Summary || !Profile::wants(&summary, endpoint) {
                continue;
            }
            match self.client.character(region, key, endpoint).await {
                Ok(Lookup::Found(doc)) => docs.push((endpoint, doc)),
                Ok(Lookup::NotFound) => {}
                Err(e) => return Fetched::Failed(format!("{e:#}")),
            }
        }
        docs.push((Endpoint::Summary, summary));
        Fetched::Found(docs)
    }
}
