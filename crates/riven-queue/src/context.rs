use std::collections::HashMap;

use riven_core::events::RivenEvent;
use riven_core::types::MediaItemType;
use riven_db::entities::{MediaItem, MediaItemHierarchy};
use riven_db::repo;

use crate::JobQueue;
use crate::discovery::{ParseContext, load_active_profiles, load_dubbed_anime_only};

#[allow(dead_code)]
pub struct ShowContext {
    pub title: String,
    pub imdb_id: Option<String>,
    pub tvdb_id: Option<String>,
}

pub struct ParseItemContext {
    pub item: MediaItem,
    pub item_title: String,
    pub item_type: MediaItemType,
    pub parse: ParseContext,
}

#[allow(dead_code)]
pub struct DownloadHierarchyContext {
    pub item: MediaItem,
    pub season_id: Option<i64>,
    pub season_number: Option<i32>,
    pub season_episodes: Vec<(i32, Option<i32>)>,
    pub show_id: Option<i64>,
    pub show_title: Option<String>,
    pub show_imdb_id: Option<String>,
    pub show_tvdb_id: Option<String>,
    pub show_year: Option<i32>,
    pub show_genres: Option<serde_json::Value>,
    pub show_network: Option<String>,
    pub show_rating: Option<f64>,
    pub show_content_rating: Option<riven_core::types::ContentRating>,
    pub show_language: Option<String>,
    pub show_country: Option<String>,
    pub show_is_anime: bool,
}

pub async fn load_media_item_hierarchy_or_log(
    db_pool: &sqlx::PgPool,
    id: i64,
    context: &str,
) -> Option<MediaItemHierarchy> {
    match repo::get_media_item_hierarchy(db_pool, id).await {
        Ok(Some(item)) => Some(item),
        Ok(None) => {
            tracing::error!(id, "media item not found for {context}");
            None
        }
        Err(e) => {
            tracing::error!(id, error = %e, "failed to load media item for {context}");
            None
        }
    }
}

/// Load a media item by id, logging an error and returning `None` on failure.
pub async fn load_media_item_or_log(
    db_pool: &sqlx::PgPool,
    id: i64,
    context: &str,
) -> Option<MediaItem> {
    match repo::get_media_item(db_pool, id).await {
        Ok(Some(item)) => Some(item),
        Ok(None) => {
            tracing::error!(id, "media item not found for {context}");
            None
        }
        Err(e) => {
            tracing::error!(id, error = %e, "failed to load media item for {context}");
            None
        }
    }
}

pub async fn load_media_item_or_download_error(
    queue: &JobQueue,
    id: i64,
    error_msg: &str,
) -> Option<MediaItem> {
    match load_media_item_or_log(&queue.db_pool, id, error_msg).await {
        Some(item) => Some(item),
        None => {
            queue
                .notify(RivenEvent::MediaItemDownloadError {
                    id,
                    title: String::new(),
                    error: error_msg.into(),
                })
                .await;
            None
        }
    }
}

#[allow(dead_code)]
pub async fn load_requested_seasons(db_pool: &sqlx::PgPool, item: &MediaItem) -> Option<Vec<i32>> {
    let req_id = item.item_request_id?;
    repo::get_item_request_by_id(db_pool, req_id)
        .await
        .ok()
        .flatten()
        .and_then(|req| req.seasons)
        .and_then(|s| serde_json::from_value(s).ok())
}

#[allow(dead_code)]
pub async fn load_show_context(db_pool: &sqlx::PgPool, item: &MediaItem) -> ShowContext {
    let Some(hierarchy) =
        load_media_item_hierarchy_or_log(db_pool, item.id, "load show context").await
    else {
        return ShowContext {
            title: item.title.clone(),
            imdb_id: item.imdb_id.clone(),
            tvdb_id: item.tvdb_id.clone(),
        };
    };

    if let Some(show_title) = hierarchy.resolved_show_title {
        ShowContext {
            title: show_title,
            imdb_id: hierarchy.resolved_show_imdb_id,
            tvdb_id: hierarchy.resolved_show_tvdb_id,
        }
    } else {
        ShowContext {
            title: item.title.clone(),
            imdb_id: item.imdb_id.clone(),
            tvdb_id: item.tvdb_id.clone(),
        }
    }
}

pub async fn build_parse_item_context(db_pool: &sqlx::PgPool, item: MediaItem) -> ParseItemContext {
    let hierarchy =
        load_media_item_hierarchy_or_log(db_pool, item.id, "build parse item context").await;
    build_parse_item_context_with_hierarchy(db_pool, item, hierarchy.as_ref()).await
}

pub async fn build_parse_item_context_with_hierarchy(
    db_pool: &sqlx::PgPool,
    item: MediaItem,
    hierarchy: Option<&MediaItemHierarchy>,
) -> ParseItemContext {
    let (
        (correct_title, parent_year, aliases, show_title_for_format),
        (season_episodes, show_season_numbers, _show_status),
        profiles,
        dubbed_anime_only,
    ) = tokio::join!(
        resolve_parent_info(&item, hierarchy),
        load_episode_or_season_data(db_pool, &item),
        load_active_profiles(db_pool),
        load_dubbed_anime_only(db_pool),
    );

    let item_title = item.title.clone();
    let item_type = item.item_type;

    let parse = ParseContext {
        item_type: item.item_type,
        season_number: item.season_number,
        episode_number: item.episode_number,
        absolute_number: item.absolute_number,
        item_year: item.year,
        parent_year,
        item_country: item.country.clone(),
        season_episodes,
        show_season_numbers,
        correct_title,
        aliases,
        profiles,
        dubbed_anime_only,
    };

    ParseItemContext {
        item,
        item_title,
        item_type,
        parse,
    }
}

#[allow(dead_code)]
pub async fn load_download_hierarchy_context(
    _db_pool: &sqlx::PgPool,
    item: &MediaItem,
) -> DownloadHierarchyContext {
    // TV-specific function - returns stub context since TV types no longer exist
    DownloadHierarchyContext {
        item: item.clone(),
        season_id: None,
        season_number: None,
        season_episodes: vec![],
        show_id: None,
        show_title: None,
        show_imdb_id: None,
        show_tvdb_id: None,
        show_year: None,
        show_genres: None,
        show_network: None,
        show_rating: None,
        show_content_rating: None,
        show_language: None,
        show_country: None,
        show_is_anime: false,
    }
}

/// Resolve the show title, year, and aliases for Season/Episode items by
/// walking up the parent chain. Returns (correct_title, parent_year, aliases,
/// show_title_for_format).
#[allow(dead_code)]
async fn resolve_parent_info(
    item: &MediaItem,
    _hierarchy: Option<&MediaItemHierarchy>,
) -> (
    String,
    Option<i32>,
    HashMap<String, Vec<String>>,
    Option<String>,
) {
    let initial_aliases: HashMap<String, Vec<String>> = item
        .aliases
        .as_ref()
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default();

    // TV-specific function - TV types no longer exist, return basic info
    (item.title.clone(), None, initial_aliases, None)
}

/// Load season episodes (Season items) or show season numbers (Show items).
/// Returns (season_episodes, show_season_numbers, show_status).
#[allow(dead_code)]
async fn load_episode_or_season_data(
    _db_pool: &sqlx::PgPool,
    _item: &MediaItem,
) -> (Vec<(i32, Option<i32>)>, Vec<i32>, Option<i32>) {
    // TV-specific function - returns empty data since TV types no longer exist
    (vec![], vec![], None)
}
