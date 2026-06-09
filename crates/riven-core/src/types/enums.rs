use serde::{Deserialize, Serialize};

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, sqlx::Type, async_graphql::Enum,
)]
#[sqlx(type_name = "media_item_type", rename_all = "lowercase")]
pub enum MediaItemType {
    Artist,
    Album,
    Track,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, sqlx::Type, async_graphql::Enum,
)]
#[sqlx(type_name = "media_item_state", rename_all = "snake_case")]
#[graphql(rename_items = "PascalCase")]
pub enum MediaItemState {
    Indexed,
    Unreleased,
    Scraped,
    Ongoing,
    PartiallyCompleted,
    Completed,
    Paused,
    Failed,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, sqlx::Type, async_graphql::Enum,
)]
#[sqlx(type_name = "release_status", rename_all = "lowercase")]
pub enum ReleaseStatus {
    Active,
    Inactive,
    Single,
    Ep,
    Album,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, sqlx::Type, async_graphql::Enum,
)]
#[sqlx(type_name = "content_rating")]
pub enum ContentRating {
    #[serde(rename = "G")]
    #[sqlx(rename = "G")]
    G,
    #[serde(rename = "PG")]
    #[sqlx(rename = "PG")]
    Pg,
    #[serde(rename = "PG-13")]
    #[sqlx(rename = "PG-13")]
    Pg13,
    #[serde(rename = "R")]
    #[sqlx(rename = "R")]
    R,
    #[serde(rename = "NC-17")]
    #[sqlx(rename = "NC-17")]
    Nc17,
    #[serde(rename = "TV-Y")]
    #[graphql(name = "TV_Y")]
    #[sqlx(rename = "TV-Y")]
    TvY,
    #[serde(rename = "TV-Y7")]
    #[graphql(name = "TV_Y7")]
    #[sqlx(rename = "TV-Y7")]
    TvY7,
    #[serde(rename = "TV-G")]
    #[graphql(name = "TV_G")]
    #[sqlx(rename = "TV-G")]
    TvG,
    #[serde(rename = "TV-PG")]
    #[graphql(name = "TV_PG")]
    #[sqlx(rename = "TV-PG")]
    TvPg,
    #[serde(rename = "TV-14")]
    #[graphql(name = "TV_14")]
    #[sqlx(rename = "TV-14")]
    Tv14,
    #[serde(rename = "TV-MA")]
    #[graphql(name = "TV_MA")]
    #[sqlx(rename = "TV-MA")]
    TvMa,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, sqlx::Type, async_graphql::Enum,
)]
#[sqlx(type_name = "filesystem_entry_type", rename_all = "lowercase")]
pub enum FileSystemEntryType {
    Media,
    Subtitle,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, sqlx::Type, async_graphql::Enum,
)]
#[sqlx(type_name = "item_request_type", rename_all = "lowercase")]
pub enum ItemRequestType {
    Artist,
    Album,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, sqlx::Type, async_graphql::Enum,
)]
#[sqlx(type_name = "item_request_state", rename_all = "snake_case")]
pub enum ItemRequestState {
    Requested,
    /// An existing request had additional albums appended after it was
    /// already completed/ongoing. Signals to the indexer that it should
    /// re-process this artist; the recompute pipeline will then transition it
    /// back to its derived state (completed/ongoing/unreleased).
    RequestedAdditionalAlbums,
    Completed,
    Failed,
    Ongoing,
    Unreleased,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, async_graphql::Enum,
)]
#[graphql(rename_items = "PascalCase")]
pub enum AudioQuality {
    Flac,
    Kbps320,
    Kbps128,
    Opus,
    Aac,
}

impl AudioQuality {
    /// Returns the bitrate in kbps, or None for lossless formats
    pub fn bitrate(&self) -> Option<u32> {
        match self {
            Self::Flac => None,     // Lossless
            Self::Kbps320 => Some(320),
            Self::Kbps128 => Some(128),
            Self::Opus => Some(128),
            Self::Aac => Some(256),
        }
    }

    /// Returns a human-readable quality label
    pub fn label(&self) -> &'static str {
        match self {
            Self::Flac => "FLAC (Lossless)",
            Self::Kbps320 => "320 kbps MP3",
            Self::Kbps128 => "128 kbps MP3",
            Self::Opus => "Opus 128 kbps",
            Self::Aac => "AAC 256 kbps",
        }
    }
}
