use async_graphql::*;
use riven_core::types::*;
use riven_db::entities::*;
use riven_db::repo;

use crate::schema::helpers::derive_media_metadata;
use crate::schema::typed_items::MediaItemUnion;
use crate::schema::types::*;

/// Group items that are pre-sorted by their group key into consecutive runs.
/// Returns `Vec<(key, Vec<T>)>` — callers look up by key via linear scan,
/// which beats a HashMap for the small N typical of show/season queries.
fn group_sorted_by_key<T, K, F>(items: impl IntoIterator<Item = T>, key: F) -> Vec<(K, Vec<T>)>
where
    K: Eq,
    F: Fn(&T) -> K,
{
    let mut groups: Vec<(K, Vec<T>)> = Vec::new();
    for item in items {
        let k = key(&item);
        match groups.last_mut() {
            Some((last, bucket)) if *last == k => bucket.push(item),
            _ => groups.push((k, vec![item])),
        }
    }
    groups
}

// Note: This function is kept for backwards compatibility with existing code,
// but for music hierarchy (artist/album/track) the logic is inlined in media_item_full_inner
// and media_item_state_tree_inner since the pattern is simpler (no special handling needed).
#[allow(dead_code)]
async fn load_show_tree(
    pool: &sqlx::PgPool,
    show_id: i64,
) -> async_graphql::Result<(Vec<MediaItem>, Vec<(i64, Vec<MediaItem>)>)> {
    let seasons = repo::list_seasons(pool, show_id).await?;
    let season_ids: Vec<i64> = seasons.iter().map(|s| s.id).collect();
    let episodes = if season_ids.is_empty() {
        Vec::new()
    } else {
        sqlx::query_as::<_, MediaItem>(
            "SELECT * FROM media_items \
             WHERE item_type = 'episode' AND parent_id = ANY($1) \
             ORDER BY parent_id, episode_number",
        )
        .bind(&season_ids)
        .fetch_all(pool)
        .await?
    };

    // Episodes arrive sorted by parent_id (see ORDER BY above), so
    // a linear group-by produces contiguous buckets without a HashMap.
    let episodes_by_season = group_sorted_by_key(episodes, |e| e.parent_id.unwrap_or_default());
    Ok((seasons, episodes_by_season))
}

#[derive(Default)]
pub struct MediaQuery;

#[Object]
impl MediaQuery {
    async fn media_item_by_id(&self, ctx: &Context<'_>, id: i64) -> Result<Option<MediaItemUnion>> {
        let pool = ctx.data::<sqlx::PgPool>()?;
        Ok(repo::get_media_item(pool, id)
            .await?
            .map(MediaItemUnion::from))
    }

    async fn media_items(&self, ctx: &Context<'_>) -> Result<Vec<MediaItemUnion>> {
        let pool = ctx.data::<sqlx::PgPool>()?;
        let items = sqlx::query_as::<_, MediaItem>(
            "SELECT * FROM media_items ORDER BY created_at DESC LIMIT 25",
        )
        .fetch_all(pool)
        .await?;
        Ok(items.into_iter().map(MediaItemUnion::from).collect())
    }

    async fn media_item_by_imdb(
        &self,
        ctx: &Context<'_>,
        imdb_id: String,
    ) -> Result<Option<MediaItem>> {
        let pool = ctx.data::<sqlx::PgPool>()?;
        Ok(repo::get_media_item_by_imdb(pool, &imdb_id).await?)
    }

    async fn media_item_by_tmdb(
        &self,
        ctx: &Context<'_>,
        tmdb_id: String,
    ) -> Result<Option<MediaItem>> {
        let pool = ctx.data::<sqlx::PgPool>()?;
        Ok(repo::get_media_item_by_tmdb(pool, &tmdb_id).await?)
    }

    async fn media_item_by_tvdb(
        &self,
        ctx: &Context<'_>,
        tvdb_id: String,
    ) -> Result<Option<MediaItem>> {
        let pool = ctx.data::<sqlx::PgPool>()?;
        Ok(repo::get_media_item_by_tvdb(pool, &tvdb_id).await?)
    }

    async fn media_item_full_by_tmdb(
        &self,
        ctx: &Context<'_>,
        tmdb_id: String,
    ) -> Result<Option<MediaItemFull>> {
        let pool = ctx.data::<sqlx::PgPool>()?;
        let item = repo::get_media_item_by_tmdb(pool, &tmdb_id).await?;
        self.media_item_full_for(pool, item).await
    }

    async fn media_item_full_by_tvdb(
        &self,
        ctx: &Context<'_>,
        tvdb_id: String,
    ) -> Result<Option<MediaItemFull>> {
        let pool = ctx.data::<sqlx::PgPool>()?;
        let item = repo::get_media_item_by_tvdb(pool, &tvdb_id).await?;
        self.media_item_full_for(pool, item).await
    }

    async fn media_item_full(&self, ctx: &Context<'_>, id: i64) -> Result<Option<MediaItemFull>> {
        let pool = ctx.data::<sqlx::PgPool>()?;
        let Some(item) = repo::get_media_item(pool, id).await? else {
            return Ok(None);
        };
        self.media_item_full_inner(pool, item).await.map(Some)
    }

    async fn media_item_state_by_tmdb(
        &self,
        ctx: &Context<'_>,
        tmdb_id: String,
    ) -> Result<Option<MediaItemStateTree>> {
        let pool = ctx.data::<sqlx::PgPool>()?;
        let item = repo::get_media_item_by_tmdb(pool, &tmdb_id).await?;
        self.media_item_state_for(pool, item).await
    }

    async fn media_item_state_by_tvdb(
        &self,
        ctx: &Context<'_>,
        tvdb_id: String,
    ) -> Result<Option<MediaItemStateTree>> {
        let pool = ctx.data::<sqlx::PgPool>()?;
        let item = repo::get_media_item_by_tvdb(pool, &tvdb_id).await?;
        self.media_item_state_for(pool, item).await
    }

    async fn artists(&self, ctx: &Context<'_>) -> Result<Vec<MediaItem>> {
        let pool = ctx.data::<sqlx::PgPool>()?;
        Ok(sqlx::query_as::<_, MediaItem>(
            "SELECT * FROM media_items WHERE item_type = 'artist' ORDER BY title",
        )
        .fetch_all(pool)
        .await?)
    }

    async fn albums(&self, ctx: &Context<'_>, artist_id: Option<i64>) -> Result<Vec<MediaItem>> {
        let pool = ctx.data::<sqlx::PgPool>()?;
        if let Some(artist_id) = artist_id {
            Ok(repo::list_albums_for_artist(pool, artist_id).await?)
        } else {
            Ok(sqlx::query_as::<_, MediaItem>(
                "SELECT * FROM media_items WHERE item_type = 'album' ORDER BY year DESC, title",
            )
            .fetch_all(pool)
            .await?)
        }
    }

    async fn tracks(&self, ctx: &Context<'_>, album_id: i64) -> Result<Vec<MediaItem>> {
        let pool = ctx.data::<sqlx::PgPool>()?;
        Ok(repo::list_tracks_for_album(pool, album_id).await?)
    }

    // Legacy TV queries (kept for backward compatibility)
    async fn movies(&self, ctx: &Context<'_>) -> Result<Vec<MediaItem>> {
        let pool = ctx.data::<sqlx::PgPool>()?;
        Ok(repo::list_movies(pool).await?)
    }

    async fn shows(&self, ctx: &Context<'_>) -> Result<Vec<MediaItem>> {
        let pool = ctx.data::<sqlx::PgPool>()?;
        Ok(repo::list_shows(pool).await?)
    }

    async fn seasons(
        &self,
        ctx: &Context<'_>,
        show_id: i64,
        include_specials: Option<bool>,
    ) -> Result<Vec<MediaItem>> {
        let pool = ctx.data::<sqlx::PgPool>()?;
        if include_specials == Some(false) {
            Ok(repo::list_seasons_excluding_specials(pool, show_id).await?)
        } else {
            Ok(repo::list_seasons(pool, show_id).await?)
        }
    }

    async fn episodes(&self, ctx: &Context<'_>, season_id: i64) -> Result<Vec<MediaItem>> {
        let pool = ctx.data::<sqlx::PgPool>()?;
        Ok(repo::list_episodes(pool, season_id).await?)
    }

    async fn filesystem_entries(
        &self,
        ctx: &Context<'_>,
        media_item_id: i64,
    ) -> Result<Vec<FileSystemEntry>> {
        let pool = ctx.data::<sqlx::PgPool>()?;
        Ok(repo::get_filesystem_entries(pool, media_item_id).await?)
    }

    async fn items_by_state(
        &self,
        ctx: &Context<'_>,
        state: MediaItemState,
        item_type: MediaItemType,
    ) -> Result<Vec<MediaItem>> {
        let pool = ctx.data::<sqlx::PgPool>()?;
        Ok(repo::get_items_by_state(pool, state, item_type).await?)
    }

    async fn items(
        &self,
        ctx: &Context<'_>,
        page: Option<i64>,
        limit: Option<i64>,
        sort: Option<String>,
        types: Option<Vec<MediaItemType>>,
        search: Option<String>,
        states: Option<Vec<MediaItemState>>,
    ) -> Result<ItemsPage> {
        let pool = ctx.data::<sqlx::PgPool>()?;
        let page = page.unwrap_or(1);
        let limit = limit.unwrap_or(20);
        let items = repo::list_items_paginated(
            pool,
            page,
            limit,
            sort,
            types.clone(),
            search.clone(),
            states.clone(),
        )
        .await?;
        let total_items = repo::count_items_filtered(pool, types, search, states).await?;
        let total_pages = ((total_items + limit - 1) / limit).max(1);
        Ok(ItemsPage {
            items,
            page,
            limit,
            total_items,
            total_pages,
        })
    }

    async fn episode_by_tvdb(
        &self,
        ctx: &Context<'_>,
        tvdb_id: String,
        episode_number: i32,
        season_number: Option<i32>,
    ) -> Result<Option<MediaItem>> {
        let pool = ctx.data::<sqlx::PgPool>()?;
        Ok(repo::find_episode_by_show_tvdb(pool, &tvdb_id, episode_number, season_number).await?)
    }

    /// Return the number of media files expected for a media item:
    /// - Artist → total track count across all albums
    /// - Album → total track count
    /// - Track → 1
    async fn expected_file_count(&self, ctx: &Context<'_>, id: i64) -> Result<i64> {
        let pool = ctx.data::<sqlx::PgPool>()?;
        let item = repo::get_media_item(pool, id)
            .await?
            .ok_or_else(|| Error::new("Item not found"))?;
        let count = match item.item_type {
            MediaItemType::Track => 1,
            MediaItemType::Album => repo::count_tracks_in_album(pool, id).await? as i64,
            MediaItemType::Artist => repo::count_tracks_for_artist(pool, id).await? as i64,
        };
        Ok(count)
    }

    /// Return lookup key strings for an episode:
    /// `["abs:{absolute_number}", "{season_number}:{episode_number}"]`.
    async fn lookup_keys(&self, ctx: &Context<'_>, id: i64) -> Result<Vec<String>> {
        let pool = ctx.data::<sqlx::PgPool>()?;
        let item = repo::get_media_item(pool, id)
            .await?
            .ok_or_else(|| Error::new("Item not found"))?;
        let mut keys = Vec::new();
        if let Some(abs) = item.absolute_number {
            keys.push(format!("abs:{abs}"));
        }
        if let (Some(season), Some(episode)) = (item.season_number, item.episode_number) {
            keys.push(format!("{season}:{episode}"));
        }
        Ok(keys)
    }
}

// ── Non-GraphQL helpers ───────────────────────────────────────────────────────

impl MediaQuery {
    /// Build a `MediaItemFull` from an already-resolved lookup result,
    /// short-circuiting to `None` when the item was not found.
    async fn media_item_full_for(
        &self,
        pool: &sqlx::PgPool,
        item: Option<MediaItem>,
    ) -> Result<Option<MediaItemFull>> {
        let Some(item) = item else {
            return Ok(None);
        };
        self.media_item_full_inner(pool, item).await.map(Some)
    }

    /// Build a `MediaItemStateTree` from an already-resolved lookup result,
    /// short-circuiting to `None` when the item was not found.
    async fn media_item_state_for(
        &self,
        pool: &sqlx::PgPool,
        item: Option<MediaItem>,
    ) -> Result<Option<MediaItemStateTree>> {
        let Some(item) = item else {
            return Ok(None);
        };
        self.media_item_state_tree_inner(pool, item).await.map(Some)
    }

    pub(crate) async fn media_item_state_tree_inner(
        &self,
        pool: &sqlx::PgPool,
        item: MediaItem,
    ) -> async_graphql::Result<MediaItemStateTree> {
        let (albums, expected_file_count) = if item.item_type == MediaItemType::Artist {
            let albums_raw = repo::list_albums_for_artist(pool, item.id)
                .await
                .unwrap_or_default();

            // Collect all track info for all albums
            let mut tracks_by_album: Vec<(i64, Vec<MediaItem>)> = Vec::new();
            for album in &albums_raw {
                let tracks = repo::list_tracks_for_album(pool, album.id)
                    .await
                    .unwrap_or_default();
                tracks_by_album.push((album.id, tracks));
            }

            let artist_expected: i64 = tracks_by_album
                .iter()
                .map(|(_, tracks)| tracks.len() as i64)
                .sum();

            let albums: Vec<AlbumState> = albums_raw
                .into_iter()
                .map(|album| {
                    let tracks: Vec<TrackState> = tracks_by_album
                        .iter()
                        .find(|(aid, _)| *aid == album.id)
                        .map(|(_, tracks)| {
                            tracks
                                .iter()
                                .map(|track| TrackState {
                                    id: track.id,
                                    track_number: track.track_number,
                                    state: track.state,
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    let expected_file_count = tracks.len() as i64;
                    AlbumState {
                        id: album.id,
                        mbid: album.mbid.clone(),
                        state: album.state,
                        is_requested: album.is_requested,
                        expected_file_count,
                        tracks,
                    }
                })
                .collect();

            (albums, artist_expected)
        } else {
            (vec![], 1i64)
        };

        Ok(MediaItemStateTree {
            id: item.id,
            state: item.state,
            mbid: item.mbid.clone(),
            expected_file_count,
            albums,
        })
    }

    pub(super) async fn media_item_full_inner(
        &self,
        pool: &sqlx::PgPool,
        item: MediaItem,
    ) -> async_graphql::Result<MediaItemFull> {
        let with_metadata = |mut e: FileSystemEntry| {
            if e.media_metadata.is_none()
                && let Some(ref filename) = e.original_filename
            {
                e.media_metadata = Some(derive_media_metadata(filename));
            }
            e
        };

        let all_entries = repo::get_filesystem_entries(pool, item.id).await?;
        let media_entries: Vec<_> = all_entries
            .into_iter()
            .filter(|e| e.entry_type == FileSystemEntryType::Media)
            .map(with_metadata)
            .collect();
        let filesystem_entry = media_entries.first().cloned();
        let filesystem_entries = media_entries;

        let albums = if item.item_type == MediaItemType::Artist {
            let albums_raw = repo::list_albums_for_artist(pool, item.id)
                .await
                .unwrap_or_default();
            let track_ids: Vec<i64> = {
                let mut ids = Vec::new();
                for album in &albums_raw {
                    let tracks = repo::list_tracks_for_album(pool, album.id)
                        .await
                        .unwrap_or_default();
                    ids.extend(tracks.iter().map(|t| t.id));
                }
                ids
            };

            let mut track_entries = if track_ids.is_empty() {
                Vec::new()
            } else {
                sqlx::query_as::<_, FileSystemEntry>(
                    "SELECT * FROM filesystem_entries \
                     WHERE entry_type = 'media' AND media_item_id = ANY($1)",
                )
                .bind(&track_ids)
                .fetch_all(pool)
                .await?
            };

            track_entries.sort_by_key(|e| e.media_item_id);
            let mut entries_by_track = group_sorted_by_key(
                track_entries.into_iter().map(with_metadata),
                |e| e.media_item_id,
            );

            let mut album_fulls = Vec::with_capacity(albums_raw.len());
            for album in albums_raw {
                let album_tracks = repo::list_tracks_for_album(pool, album.id)
                    .await
                    .unwrap_or_default();
                let mut track_fulls = Vec::with_capacity(album_tracks.len());
                for track in album_tracks {
                    let tr_media = match entries_by_track
                        .iter()
                        .position(|(mid, _)| *mid == track.id)
                    {
                        Some(idx) => entries_by_track.swap_remove(idx).1,
                        None => Vec::new(),
                    };
                    let tr_fs = tr_media.first().cloned();
                    track_fulls.push(TrackFull {
                        item: track,
                        filesystem_entry: tr_fs,
                        filesystem_entries: tr_media,
                    });
                }
                album_fulls.push(AlbumFull {
                    item: album,
                    tracks: track_fulls,
                });
            }
            album_fulls
        } else {
            vec![]
        };

        Ok(MediaItemFull {
            item,
            filesystem_entry,
            filesystem_entries,
            albums,
        })
    }
}
