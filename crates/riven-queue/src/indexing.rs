use anyhow::Result;

use riven_core::types::*;
use riven_db::entities::MediaItem;
use riven_db::repo;

/// Persist the metadata returned by an indexer plugin. State recomputation is
/// handled by DB triggers — every `media_items` insert/update fires the
/// state-derivation pipeline automatically.
pub async fn apply_indexed_media_item(
    db_pool: &sqlx::PgPool,
    item: &MediaItem,
    indexed: &IndexedMediaItem,
    requested_seasons: Option<&[i32]>,
) -> Result<()> {
    repo::update_media_item_index(db_pool, item.id, indexed).await?;

    // TV-specific: Backfill external IDs (TMDB/TVDB) - not used for music (uses MBID)
    // Skipped for music types

    // Music: Leaf types (Track) don't have children to create
    if item.item_type == MediaItemType::Track {
        return Ok(());
    }

    // TV: Show with Seasons and Episodes (TV types no longer exist)
    #[allow(unreachable_patterns)]
    if false {
        for season_data in seasons {
            let season_requested = if season_data.number == 0 {
                requested_seasons.as_ref().is_some_and(|s| s.contains(&0))
            } else {
                requested_seasons
                    .as_ref()
                    .is_none_or(|s| s.contains(&season_data.number))
            };

            if requested_seasons.is_some() && !season_requested {
                continue;
            }

            let season = repo::create_season(
                db_pool,
                item.id,
                season_data.number,
                season_data.title.as_deref(),
                season_data.tvdb_id.as_deref(),
                season_data.number == 0,
                item.item_request_id,
                season_requested,
            )
            .await?;

            for ep_data in &season_data.episodes {
                repo::create_episode(
                    db_pool,
                    season.id,
                    ep_data.number,
                    ep_data.title.as_deref(),
                    ep_data.tvdb_id.as_deref(),
                    ep_data.aired_at,
                    ep_data.aired_at_utc,
                    ep_data.runtime,
                    ep_data.absolute_number,
                    item.item_request_id,
                    season_requested,
                    Some(season_data.number),
                )
                .await?;
            }
        }

        // Once seasons have been (re-)materialized, recompute the
        // partial-request flag. Must run AFTER the season inserts above so
        // the denominator (count of non-special seasons) is current.
        if let Some(request_id) = item.item_request_id {
            repo::recompute_is_partial_request(db_pool, request_id, item.id).await?;
        }
    }

    // Music: Track is a leaf item, no children
    if item.item_type == MediaItemType::Track {
        return Ok(());
    }

    // Music: Artist with Albums or Album with Tracks
    // (These would be created by music indexers; for now we leave them as handled by the indexer)
    if matches!(item.item_type, MediaItemType::Artist | MediaItemType::Album) {
        // Music indexer plugins handle track creation, not this generic path
        return Ok(());
    }

    Ok(())
}
