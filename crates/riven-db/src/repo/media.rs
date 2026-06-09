use anyhow::Result;
use chrono::Utc;
use riven_core::types::*;
use sqlx::PgPool;

use crate::entities::*;

/// Shared INSERT … ON CONFLICT … RETURNING * implementation for top-level items.
/// This function is kept for reference but should not be used - only music types are supported.
#[allow(dead_code)]
async fn upsert_top_level_item(
    _pool: &PgPool,
    _title: &str,
    _imdb_id: Option<&str>,
    _second_id_col: &'static str,
    _second_id_val: Option<&str>,
    _item_type: &'static str,
    _item_request_id: Option<i64>,
    _is_requested: bool,
) -> Result<(MediaItem, bool)> {
    // This function is deprecated - music vault only supports create_artist/create_album
    Err(anyhow::anyhow!("Movie/Show functionality is not supported in music vault"))
}

pub async fn get_media_item(pool: &PgPool, id: i64) -> Result<Option<MediaItem>> {
    Ok(
        sqlx::query_as::<_, MediaItem>("SELECT * FROM media_items WHERE id = $1")
            .bind(id)
            .fetch_optional(pool)
            .await?,
    )
}

pub async fn list_media_items_by_ids(pool: &PgPool, ids: &[i64]) -> Result<Vec<MediaItem>> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }

    Ok(
        sqlx::query_as::<_, MediaItem>("SELECT * FROM media_items WHERE id = ANY($1)")
            .bind(ids)
            .fetch_all(pool)
            .await?,
    )
}

pub async fn get_media_item_by_imdb(pool: &PgPool, id: &str) -> Result<Option<MediaItem>> {
    Ok(
        sqlx::query_as::<_, MediaItem>("SELECT * FROM media_items WHERE imdb_id = $1")
            .bind(id)
            .fetch_optional(pool)
            .await?,
    )
}

pub async fn get_media_item_by_tmdb(pool: &PgPool, id: &str) -> Result<Option<MediaItem>> {
    Ok(
        sqlx::query_as::<_, MediaItem>("SELECT * FROM media_items WHERE tmdb_id = $1")
            .bind(id)
            .fetch_optional(pool)
            .await?,
    )
}

pub async fn get_media_item_by_tvdb(pool: &PgPool, id: &str) -> Result<Option<MediaItem>> {
    Ok(
        sqlx::query_as::<_, MediaItem>("SELECT * FROM media_items WHERE tvdb_id = $1")
            .bind(id)
            .fetch_optional(pool)
            .await?,
    )
}

pub async fn list_movies(pool: &PgPool) -> Result<Vec<MediaItem>> {
    Ok(sqlx::query_as::<_, MediaItem>(
        "SELECT * FROM media_items WHERE item_type = 'movie' ORDER BY title",
    )
    .fetch_all(pool)
    .await?)
}

pub async fn list_shows(pool: &PgPool) -> Result<Vec<MediaItem>> {
    Ok(sqlx::query_as::<_, MediaItem>(
        "SELECT * FROM media_items WHERE item_type = 'show' ORDER BY title",
    )
    .fetch_all(pool)
    .await?)
}

pub async fn get_items_by_state(
    pool: &PgPool,
    state: MediaItemState,
    item_type: MediaItemType,
) -> Result<Vec<MediaItem>> {
    Ok(sqlx::query_as::<_, MediaItem>(
        "SELECT * FROM media_items WHERE state = $1 AND item_type = $2",
    )
    .bind(state)
    .bind(item_type)
    .fetch_all(pool)
    .await?)
}

/// Fetch items ready for processing by a single state. Used for Ongoing shows
/// and other single-state lookups.
pub async fn get_items_ready_for_processing(
    pool: &PgPool,
    state: MediaItemState,
    item_type: MediaItemType,
    limit: i64,
) -> Result<Vec<MediaItem>> {
    Ok(sqlx::query_as::<_, MediaItem>(
        "SELECT * FROM media_items
         WHERE state = $1 AND item_type = $2 AND is_requested = true
         ORDER BY failed_attempts ASC, created_at ASC
         LIMIT $3",
    )
    .bind(state)
    .bind(item_type)
    .bind(limit)
    .fetch_all(pool)
    .await?)
}

/// Escalating cooldown applied to items with `failed_attempts > 0` so a
/// repeatedly-failing item doesn't get re-enqueued every retry cycle and
/// starve fresh content.
pub(crate) const FAILED_ATTEMPTS_COOLDOWN_SQL: &str = "(
    failed_attempts = 0
    OR last_scrape_attempt_at IS NULL
    OR last_scrape_attempt_at < NOW() - (CASE
        WHEN failed_attempts >= 10 THEN INTERVAL '24 hours'
        WHEN failed_attempts >= 5  THEN INTERVAL '6 hours'
        WHEN failed_attempts >= 2  THEN INTERVAL '2 hours'
        ELSE INTERVAL '30 minutes'
    END)
)";

/// Fetch all pending top-level items needing a retry: Indexed, Scraped, or PartiallyCompleted.
pub async fn get_pending_items_for_retry(
    pool: &PgPool,
    item_type: MediaItemType,
) -> Result<Vec<MediaItem>> {
    let sql = format!(
        "SELECT * FROM media_items
         WHERE state = ANY(ARRAY['indexed'::media_item_state, 'scraped'::media_item_state, 'partially_completed'::media_item_state])
           AND item_type = $1
           AND is_requested = true
           AND {FAILED_ATTEMPTS_COOLDOWN_SQL}
         ORDER BY failed_attempts ASC, last_scrape_attempt_at ASC NULLS FIRST, created_at ASC",
    );
    Ok(sqlx::query_as::<_, MediaItem>(&sql)
        .bind(item_type)
        .fetch_all(pool)
        .await?)
}

/// Fetch items stuck in Ongoing that haven't been updated in at least `min_age_minutes`.
/// Used by the retry scheduler to recover items left in Ongoing after a crash or lost
/// download session, without interfering with actively-downloading items.
pub async fn get_stuck_ongoing_items(
    pool: &PgPool,
    item_type: MediaItemType,
    min_age_minutes: i32,
    limit: i64,
) -> Result<Vec<MediaItem>> {
    Ok(sqlx::query_as::<_, MediaItem>(
        "SELECT * FROM media_items
         WHERE state = 'ongoing' AND item_type = $1 AND is_requested = true
           AND (updated_at IS NULL OR updated_at < NOW() - ($2 * INTERVAL '1 minute'))
         ORDER BY updated_at ASC NULLS FIRST
         LIMIT $3",
    )
    .bind(item_type)
    .bind(f64::from(min_age_minutes))
    .bind(limit)
    .fetch_all(pool)
    .await?)
}

/// Return the earliest requested unreleased descendant air date for a show.
pub async fn get_next_unreleased_air_date_for_show(
    pool: &PgPool,
    show_id: i64,
) -> Result<Option<chrono::NaiveDate>> {
    let next_air_date = sqlx::query_scalar::<_, Option<chrono::NaiveDate>>(
        r#"SELECT MIN(child.aired_at) AS "min?"
           FROM media_items child
           WHERE child.aired_at IS NOT NULL
             AND child.state = 'unreleased'
             AND child.is_requested = true
             AND (
               child.parent_id = $1
               OR child.parent_id IN (
                 SELECT season.id
                 FROM media_items season
                 WHERE season.parent_id = $1
               )
             )"#,
    )
    .bind(show_id)
    .fetch_one(pool)
    .await?;

    Ok(next_air_date)
}

/// Find an existing media item by type and any matching external ID.
pub async fn find_existing_media_item(
    pool: &PgPool,
    item_type: MediaItemType,
    imdb_id: Option<&str>,
    tmdb_id: Option<&str>,
    tvdb_id: Option<&str>,
) -> Result<Option<MediaItem>> {
    Ok(sqlx::query_as::<_, MediaItem>(
        "SELECT * FROM media_items
         WHERE item_type = $1
           AND ((imdb_id = $2 AND $2 IS NOT NULL)
             OR (tmdb_id = $3 AND $3 IS NOT NULL)
             OR (tvdb_id = $4 AND $4 IS NOT NULL))
         LIMIT 1",
    )
    .bind(item_type)
    .bind(imdb_id)
    .bind(tmdb_id)
    .bind(tvdb_id)
    .fetch_optional(pool)
    .await?)
}

/// Find an existing music item (artist or album) by MusicBrainz ID.
pub async fn find_existing_media_item_by_mbid(
    pool: &PgPool,
    item_type: MediaItemType,
    mbid: Option<&str>,
) -> Result<Option<MediaItem>> {
    Ok(sqlx::query_as::<_, MediaItem>(
        "SELECT * FROM media_items
         WHERE item_type = $1
           AND mbid = $2
           AND $2 IS NOT NULL
         LIMIT 1",
    )
    .bind(item_type)
    .bind(mbid)
    .fetch_optional(pool)
    .await?)
}

/// Returns `(item, was_created)`. `was_created` is false when an existing item was found.
pub async fn create_movie(
    pool: &PgPool,
    title: &str,
    imdb_id: Option<&str>,
    tmdb_id: Option<&str>,
    item_request_id: Option<i64>,
) -> Result<(MediaItem, bool)> {
    upsert_top_level_item(
        pool,
        title,
        imdb_id,
        "tmdb_id",
        tmdb_id,
        "movie",
        item_request_id,
        true,
    )
    .await
}

/// Returns `(item, was_created)`. `was_created` is false when an existing item was found.
pub async fn create_show(
    pool: &PgPool,
    title: &str,
    imdb_id: Option<&str>,
    tvdb_id: Option<&str>,
    item_request_id: Option<i64>,
) -> Result<(MediaItem, bool)> {
    upsert_top_level_item(
        pool,
        title,
        imdb_id,
        "tvdb_id",
        tvdb_id,
        "show",
        item_request_id,
        true,
    )
    .await
}

pub async fn create_movie_unrequested(
    pool: &PgPool,
    title: &str,
    imdb_id: Option<&str>,
    tmdb_id: Option<&str>,
) -> Result<(MediaItem, bool)> {
    upsert_top_level_item(
        pool, title, imdb_id, "tmdb_id", tmdb_id, "movie", None, false,
    )
    .await
}

pub async fn create_artist(
    pool: &PgPool,
    title: &str,
    mbid: Option<&str>,
    item_request_id: Option<i64>,
) -> Result<(MediaItem, bool)> {
    if let Some(existing) =
        find_existing_media_item_by_mbid(pool, MediaItemType::Artist, mbid).await?
    {
        // Update is_requested and link to the current request when not already set.
        let needs_update = !existing.is_requested
            || (item_request_id.is_some() && existing.item_request_id != item_request_id);
        if needs_update {
            sqlx::query(
                "UPDATE media_items \
                 SET is_requested = TRUE, \
                     item_request_id = COALESCE($1, item_request_id), \
                     updated_at = NOW() \
                 WHERE id = $2",
            )
            .bind(item_request_id)
            .bind(existing.id)
            .execute(pool)
            .await?;
            super::state::recompute(pool, &[existing.id]).await?;
        }
        return Ok((existing, false));
    }
    let item = sqlx::query_as::<_, MediaItem>(
        "INSERT INTO media_items (title, mbid, item_type, state, is_requested, created_at, item_request_id) \
         VALUES ($1, $2, 'artist', 'indexed', $3, $4, $5) \
         RETURNING *",
    )
    .bind(title)
    .bind(mbid)
    .bind(true)
    .bind(Utc::now())
    .bind(item_request_id)
    .fetch_one(pool)
    .await?;
    super::state::recompute(pool, &[item.id]).await?;
    Ok((item, true))
}

/// Returns `(item, was_created)`. `was_created` is false when an existing item was found.
/// Album is linked to its parent artist via parent_id.
pub async fn create_album(
    pool: &PgPool,
    title: &str,
    mbid: Option<&str>,
    artist_id: i64,
    item_request_id: Option<i64>,
) -> Result<(MediaItem, bool)> {
    if let Some(existing) =
        find_existing_media_item_by_mbid(pool, MediaItemType::Album, mbid).await?
    {
        // Update is_requested and link to the current request when not already set.
        let needs_update = !existing.is_requested
            || (item_request_id.is_some() && existing.item_request_id != item_request_id);
        if needs_update {
            sqlx::query(
                "UPDATE media_items \
                 SET is_requested = TRUE, \
                     item_request_id = COALESCE($1, item_request_id), \
                     updated_at = NOW() \
                 WHERE id = $2",
            )
            .bind(item_request_id)
            .bind(existing.id)
            .execute(pool)
            .await?;
            super::state::recompute(pool, &[existing.id]).await?;
        }
        return Ok((existing, false));
    }
    let item = sqlx::query_as::<_, MediaItem>(
        "INSERT INTO media_items (title, mbid, item_type, parent_id, state, is_requested, created_at, item_request_id) \
         VALUES ($1, $2, 'album', $3, 'indexed', $4, $5, $6) \
         RETURNING *",
    )
    .bind(title)
    .bind(mbid)
    .bind(artist_id)
    .bind(true)
    .bind(Utc::now())
    .bind(item_request_id)
    .fetch_one(pool)
    .await?;
    super::state::recompute(pool, &[item.id]).await?;
    Ok((item, true))
}

pub async fn create_show_unrequested(
    pool: &PgPool,
    title: &str,
    imdb_id: Option<&str>,
    tvdb_id: Option<&str>,
) -> Result<(MediaItem, bool)> {
    upsert_top_level_item(
        pool, title, imdb_id, "tvdb_id", tvdb_id, "show", None, false,
    )
    .await
}

pub(crate) fn to_json<T: serde::Serialize>(v: &T) -> serde_json::Value {
    serde_json::to_value(v).unwrap_or_default()
}

pub async fn update_media_item_index(
    pool: &PgPool,
    id: i64,
    indexed: &riven_core::types::IndexedMediaItem,
) -> Result<()> {
    // Update music items: title, mbid, image, year, genres, duration
    let now = Utc::now();
    sqlx::query(
        r#"UPDATE media_items SET
            title = COALESCE($2, title),
            mbid = COALESCE($3, mbid),
            image = COALESCE($4, image),
            year = COALESCE($5, year),
            genres = COALESCE($6, genres),
            indexed_at = $7,
            updated_at = $7,
            failed_attempts = 0
           WHERE id = $1"#,
    )
    .bind(id)
    .bind(indexed.title.as_deref())
    .bind(indexed.mbid.as_deref())
    .bind(indexed.image.as_deref())
    .bind(indexed.year)
    .bind(indexed.genres.as_ref().map(to_json))
    .bind(now)
    .execute(pool)
    .await?;
    super::state::recompute(pool, &[id]).await?;
    Ok(())
}

pub async fn set_active_stream(pool: &PgPool, id: i64, stream_id: i64) -> Result<()> {
    sqlx::query("UPDATE media_items SET active_stream_id = $2, updated_at = NOW() WHERE id = $1")
        .bind(id)
        .bind(stream_id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn update_scraped(pool: &PgPool, id: i64) -> Result<()> {
    sqlx::query!(
        "UPDATE media_items SET scraped_at = NOW(), scraped_times = scraped_times + 1, updated_at = NOW() WHERE id = $1",
        id
    )
    .execute(pool)
    .await?;
    Ok(())
}

/// Feed unreleased items whose air date has passed through the state
/// derivation pipeline. Like the TS MediaItemStateSubscriber, this does NOT
/// manually set the state — it just identifies the candidates and lets
/// `recompute` derive the correct state from first principles (so an episode
/// with existing streams lands on `Scraped`, not just `Indexed`). The cascade
/// inside `recompute` then propagates the change up to the season and show.
pub async fn transition_unreleased_aired(pool: &PgPool) -> Result<Vec<i64>> {
    let ids: Vec<i64> = sqlx::query_scalar!(
        r#"SELECT id FROM media_items
            WHERE state = 'unreleased' AND aired_at IS NOT NULL
              AND aired_at <= CURRENT_DATE AND is_requested = true"#,
    )
    .fetch_all(pool)
    .await?;
    super::state::recompute(pool, &ids).await?;
    Ok(ids)
}

pub async fn blacklist_stream_by_hash(
    pool: &PgPool,
    media_item_id: i64,
    info_hash: &str,
) -> Result<()> {
    let stream_id = sqlx::query_scalar!("SELECT id FROM streams WHERE info_hash = $1", info_hash)
        .fetch_optional(pool)
        .await?;
    if let Some(stream_id) = stream_id {
        sqlx::query!(
            "INSERT INTO media_item_blacklisted_streams (media_item_id, stream_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
            media_item_id,
            stream_id
        )
        .execute(pool)
        .await?;
        super::state::recompute(pool, &[media_item_id]).await?;
    }
    Ok(())
}

pub async fn increment_failed_attempts(pool: &PgPool, id: i64) -> Result<()> {
    sqlx::query!(
        "UPDATE media_items
         SET failed_attempts = failed_attempts + 1,
             last_scrape_attempt_at = NOW(),
             updated_at = NOW()
         WHERE id = $1",
        id
    )
    .execute(pool)
    .await?;
    super::state::recompute(pool, &[id]).await?;
    Ok(())
}

pub async fn reset_failed_attempts(pool: &PgPool, id: i64) -> Result<()> {
    sqlx::query("UPDATE media_items SET failed_attempts = 0, updated_at = NOW() WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await?;
    super::state::recompute(pool, &[id]).await?;
    Ok(())
}

pub async fn reset_failed_items(pool: &PgPool, older_than_secs: u64) -> Result<u64> {
    let cutoff = Utc::now() - chrono::Duration::seconds(older_than_secs as i64);
    let ids: Vec<i64> = sqlx::query_scalar!(
        r#"UPDATE media_items SET failed_attempts = 0, updated_at = NOW()
           WHERE is_requested = true AND failed_attempts > 0 AND updated_at < $1
           RETURNING id"#,
        cutoff
    )
    .fetch_all(pool)
    .await?;
    let count = ids.len() as u64;
    super::state::recompute(pool, &ids).await?;
    Ok(count)
}

/// Delete top-level items (movies/shows) whose content-service request is no
/// longer active.  Seasons and episodes cascade via the DB foreign key.
/// Items that were added manually (no `item_request_id`) are never touched.
///
/// `active_external_ids` is the union of every `external_request_id` returned
/// by all content-service plugins in the current run.
pub async fn delete_items_removed_from_content_services(
    pool: &PgPool,
    active_external_ids: &[String],
) -> Result<u64> {
    let result = sqlx::query!(
        r#"DELETE FROM media_items
           WHERE item_type IN ('movie', 'show')
             AND item_request_id IN (
               SELECT id FROM item_requests
               WHERE external_request_id IS NOT NULL
                 AND NOT (external_request_id = ANY($1))
             )"#,
        active_external_ids
    )
    .execute(pool)
    .await?;

    // Clean up the now-orphaned item_requests.
    sqlx::query!(
        r#"DELETE FROM item_requests
           WHERE external_request_id IS NOT NULL
             AND NOT (external_request_id = ANY($1))"#,
        active_external_ids
    )
    .execute(pool)
    .await?;

    Ok(result.rows_affected())
}

/// Add an unrequested media item - TV/Movie only, kept for backwards compatibility.
#[allow(dead_code)]
pub async fn add_media_item_unrequested(
    _pool: &PgPool,
    _item_type: MediaItemType,
    _title: String,
    _imdb_id: Option<String>,
    _tmdb_id: Option<String>,
    _tvdb_id: Option<String>,
) -> Result<MediaItem> {
    // Music items are only created through requests, not unrequested
    // This function is kept for backwards compatibility with TV/Movie code
    Err(anyhow::anyhow!(
        "Direct media item creation is not supported in music vault"
    ))
}
