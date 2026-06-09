use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use super::ReleaseStatus;

/// Indexed metadata for an Artist, Album, or Track from MusicBrainz or similar provider
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct IndexedMediaItem {
    // Common fields
    pub title: Option<String>,          // Artist name, Album title, or Track title
    pub full_title: Option<String>,     // Full name with disambiguation info
    pub mbid: Option<String>,           // MusicBrainz ID
    pub image: Option<String>,          // Artist image or album cover art
    pub year: Option<i32>,              // Release year (for albums/tracks)
    pub genres: Option<Vec<String>>,    // Music genres
    pub country: Option<String>,        // Artist country of origin
    pub language: Option<String>,       // Artist country ISO code
    pub rating: Option<f64>,            // Popularity score
    pub aliases: Option<HashMap<String, Vec<String>>>, // Artist aliases
    pub released_at: Option<chrono::NaiveDate>, // Release date (album/track)

    // Artist fields
    pub bio: Option<String>,            // Artist biography
    pub founded: Option<i32>,           // Artist formation year
    pub artist_status: Option<ReleaseStatus>, // active/inactive

    // Album fields
    pub album_type: Option<ReleaseStatus>, // single/ep/album
    pub artist_id: Option<i64>,         // Reference to parent artist (from DB, not provider)
    pub tracks: Option<Vec<IndexedTrack>>, // Album tracklist
    pub cover_art_url: Option<String>,  // Specific album cover

    // Track fields
    pub track_number: Option<i32>,      // Position in album
    pub duration_ms: Option<i32>,       // Duration in milliseconds
    pub isrc: Option<String>,           // International Standard Recording Code
    pub bitrate: Option<i32>,           // Audio bitrate in kbps
    pub format: Option<String>,         // Audio format (flac, mp3, etc)
    pub artist_name: Option<String>,    // For tracks, the artist name
}

impl IndexedMediaItem {
    /// Merge another `IndexedMediaItem` into this one. Fields from `other` take
    /// precedence when present (non-None), otherwise the existing value is kept.
    pub fn merge(self, other: Self) -> Self {
        Self {
            title: other.title.or(self.title),
            full_title: other.full_title.or(self.full_title),
            mbid: other.mbid.or(self.mbid),
            image: other.image.or(self.image),
            year: other.year.or(self.year),
            genres: other.genres.or(self.genres),
            country: other.country.or(self.country),
            language: other.language.or(self.language),
            rating: other.rating.or(self.rating),
            aliases: other.aliases.or(self.aliases),
            released_at: other.released_at.or(self.released_at),
            bio: other.bio.or(self.bio),
            founded: other.founded.or(self.founded),
            artist_status: other.artist_status.or(self.artist_status),
            album_type: other.album_type.or(self.album_type),
            artist_id: other.artist_id.or(self.artist_id),
            tracks: other.tracks.or(self.tracks),
            cover_art_url: other.cover_art_url.or(self.cover_art_url),
            track_number: other.track_number.or(self.track_number),
            duration_ms: other.duration_ms.or(self.duration_ms),
            isrc: other.isrc.or(self.isrc),
            bitrate: other.bitrate.or(self.bitrate),
            format: other.format.or(self.format),
            artist_name: other.artist_name.or(self.artist_name),
        }
    }
}

/// Metadata for an Album (from MusicBrainz or similar provider)
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct IndexedAlbum {
    pub mbid: String,
    pub title: String,
    pub artist_name: String,
    pub artist_mbid: Option<String>,
    pub cover_art: Option<String>,
    pub released_at: Option<chrono::NaiveDate>,
    pub album_type: Option<ReleaseStatus>, // single/ep/album
    pub genres: Option<Vec<String>>,
    pub tracks: Vec<IndexedTrack>,
}

/// Metadata for a Track (from MusicBrainz or similar provider)
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct IndexedTrack {
    pub mbid: Option<String>,
    pub title: String,
    pub track_number: i32,
    pub duration_ms: Option<i32>,
    pub isrc: Option<String>,
    pub artist_name: Option<String>,
    pub artist_mbid: Option<String>,
    pub bitrate: Option<i32>,    // May be discovered during scraping
    pub format: Option<String>,  // May be discovered during scraping
}
