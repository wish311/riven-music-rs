use async_graphql::SimpleObject;
use riven_core::types::{MediaItemState, MediaItemType};
use riven_db::entities::*;

/// Track with its primary filesystem entry (media file only).
#[derive(SimpleObject)]
pub struct TrackFull {
    #[graphql(flatten)]
    pub item: MediaItem,
    pub filesystem_entry: Option<FileSystemEntry>,
    pub filesystem_entries: Vec<FileSystemEntry>,
}

/// Album with its tracks and their file info.
#[derive(SimpleObject)]
pub struct AlbumFull {
    #[graphql(flatten)]
    pub item: MediaItem,
    pub tracks: Vec<TrackFull>,
}

/// Media item (artist or album) with filesystem entry and, for artists, full album/track tree.
#[derive(SimpleObject)]
pub struct MediaItemFull {
    #[graphql(flatten)]
    pub item: MediaItem,
    pub filesystem_entry: Option<FileSystemEntry>,
    pub filesystem_entries: Vec<FileSystemEntry>,
    pub albums: Vec<AlbumFull>,
}

/// Lightweight track state used for live state subscriptions.
#[derive(SimpleObject)]
pub struct TrackState {
    pub id: i64,
    pub track_number: Option<i32>,
    pub state: MediaItemState,
}

/// Lightweight album state used for live state subscriptions.
#[derive(SimpleObject)]
pub struct AlbumState {
    pub id: i64,
    pub mbid: Option<String>,
    pub state: MediaItemState,
    pub is_requested: bool,
    pub expected_file_count: i64,
    pub tracks: Vec<TrackState>,
}

/// Lightweight media state tree used for live state subscriptions.
#[derive(SimpleObject)]
pub struct MediaItemStateTree {
    pub id: i64,
    pub state: MediaItemState,
    pub mbid: Option<String>,
    pub expected_file_count: i64,
    pub albums: Vec<AlbumState>,
}

#[derive(SimpleObject)]
pub struct ItemsPage {
    pub items: Vec<MediaItemListRow>,
    pub page: i64,
    pub limit: i64,
    pub total_items: i64,
    pub total_pages: i64,
}

#[derive(SimpleObject)]
pub struct PluginInfo {
    pub name: String,
    pub version: String,
    pub enabled: bool,
    pub valid: bool,
    /// JSON array of SettingField descriptors for rendering the settings form.
    pub schema: serde_json::Value,
}

#[derive(SimpleObject)]
pub struct InstanceStatus {
    pub setup_completed: bool,
}

#[derive(SimpleObject)]
pub struct DiscoveredStream {
    pub key: String,
    pub title: String,
    pub info_hash: String,
    pub magnet: String,
    pub parsed_data: Option<serde_json::Value>,
    pub rank: Option<i64>,
    pub file_size_bytes: Option<i64>,
    pub is_cached: bool,
    pub item_type: MediaItemType,
    /// For tracks in an album, the track number
    pub track_number: Option<i32>,
}
