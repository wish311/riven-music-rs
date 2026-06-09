use async_graphql::*;
use riven_core::types::MediaItemType;
use riven_db::entities::{MediaItem, Stream};
use riven_db::repo;
use sqlx::PgPool;

async fn load_streams(
    pool: &PgPool,
    media_item_id: i64,
    info_hashes: Option<Vec<String>>,
) -> Result<Vec<Stream>> {
    let mut streams = repo::get_streams_for_item(pool, media_item_id).await?;
    if let Some(info_hashes) = info_hashes {
        streams.retain(|stream| {
            info_hashes
                .iter()
                .any(|info_hash| stream.info_hash.eq_ignore_ascii_case(info_hash))
        });
    }
    Ok(streams)
}

/// Shared body for the `streams` resolver on every typed media item.
async fn load_streams_for(
    item: &MediaItem,
    ctx: &Context<'_>,
    info_hashes: Option<Vec<String>>,
) -> Result<Vec<Stream>> {
    let pool = ctx.data::<PgPool>()?;
    load_streams(pool, item.id, info_hashes).await
}

// ── Artist ─────────────────────────────────────────────────────────────────

pub struct Artist {
    pub item: MediaItem,
}

#[Object]
impl Artist {
    #[graphql(flatten)]
    async fn base(&self) -> &MediaItem {
        &self.item
    }

    async fn streams(
        &self,
        ctx: &Context<'_>,
        info_hashes: Option<Vec<String>>,
    ) -> Result<Vec<Stream>> {
        load_streams_for(&self.item, ctx, info_hashes).await
    }

    /// Albums by this artist.
    async fn albums(&self, ctx: &Context<'_>) -> Result<Vec<Album>> {
        let pool = ctx.data::<PgPool>()?;
        let items = repo::list_albums_for_artist(pool, self.item.id)
            .await
            .unwrap_or_default();
        Ok(items.into_iter().map(|item| Album { item }).collect())
    }

    /// Total expected downloadable track files.
    async fn expected_file_count(&self, ctx: &Context<'_>) -> Result<i64> {
        let pool = ctx.data::<PgPool>()?;
        Ok(repo::count_tracks_for_artist(pool, self.item.id)
            .await
            .unwrap_or(1) as i64)
    }
}

// ── Album ──────────────────────────────────────────────────────────────────

pub struct Album {
    pub item: MediaItem,
}

#[Object]
impl Album {
    #[graphql(flatten)]
    async fn base(&self) -> &MediaItem {
        &self.item
    }

    async fn streams(
        &self,
        ctx: &Context<'_>,
        info_hashes: Option<Vec<String>>,
    ) -> Result<Vec<Stream>> {
        load_streams_for(&self.item, ctx, info_hashes).await
    }

    /// The parent artist for this album.
    async fn artist(&self, ctx: &Context<'_>) -> Result<Artist> {
        let pool = ctx.data::<PgPool>()?;
        let parent_id = self
            .item
            .parent_id
            .ok_or_else(|| Error::new("Album has no parent artist"))?;
        let item = repo::get_media_item(pool, parent_id)
            .await?
            .ok_or_else(|| Error::new("Parent artist not found"))?;
        Ok(Artist { item })
    }

    /// All tracks in this album.
    async fn tracks(&self, ctx: &Context<'_>) -> Result<Vec<Track>> {
        let pool = ctx.data::<PgPool>()?;
        let items = repo::list_tracks_for_album(pool, self.item.id)
            .await
            .unwrap_or_default();
        Ok(items.into_iter().map(|item| Track { item }).collect())
    }

    /// Total number of tracks in this album.
    async fn total_tracks(&self, ctx: &Context<'_>) -> Result<i64> {
        let pool = ctx.data::<PgPool>()?;
        Ok(repo::count_tracks_in_album(pool, self.item.id)
            .await
            .unwrap_or(0) as i64)
    }

    /// Expected number of track files to download (equals total tracks).
    async fn expected_file_count(&self, ctx: &Context<'_>) -> Result<i64> {
        let pool = ctx.data::<PgPool>()?;
        Ok(repo::count_tracks_in_album(pool, self.item.id)
            .await
            .unwrap_or(0) as i64)
    }
}

// ── Track ──────────────────────────────────────────────────────────────────

pub struct Track {
    pub item: MediaItem,
}

#[Object]
impl Track {
    #[graphql(flatten)]
    async fn base(&self) -> &MediaItem {
        &self.item
    }

    async fn streams(
        &self,
        ctx: &Context<'_>,
        info_hashes: Option<Vec<String>>,
    ) -> Result<Vec<Stream>> {
        load_streams_for(&self.item, ctx, info_hashes).await
    }

    /// The parent album for this track.
    async fn album(&self, ctx: &Context<'_>) -> Result<Album> {
        let pool = ctx.data::<PgPool>()?;
        let parent_id = self
            .item
            .parent_id
            .ok_or_else(|| Error::new("Track has no parent album"))?;
        let item = repo::get_media_item(pool, parent_id)
            .await?
            .ok_or_else(|| Error::new("Parent album not found"))?;
        Ok(Album { item })
    }

    /// Track duration in seconds (converted from milliseconds).
    async fn duration_seconds(&self) -> Option<f64> {
        self.item.runtime.map(|ms| ms as f64 / 1000.0)
    }

    /// Always 1 — a track has exactly one expected media file.
    async fn expected_file_count(&self) -> i64 {
        1
    }
}

// ── Union ──────────────────────────────────────────────────────────────────

/// Discriminated union of all concrete media item types.
#[derive(Union)]
pub enum MediaItemUnion {
    Artist(Artist),
    Album(Album),
    Track(Track),
}

impl From<MediaItem> for MediaItemUnion {
    fn from(item: MediaItem) -> Self {
        match item.item_type {
            MediaItemType::Artist => MediaItemUnion::Artist(Artist { item }),
            MediaItemType::Album => MediaItemUnion::Album(Album { item }),
            MediaItemType::Track => MediaItemUnion::Track(Track { item }),
        }
    }
}
