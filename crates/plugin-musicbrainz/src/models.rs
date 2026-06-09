// MusicBrainz API Response Models
// Serialized from MusicBrainz JSON API responses

use serde::{Deserialize, Serialize};

// ============================================================================
// ARTIST MODELS
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArtistResponse {
    pub id: String,
    pub name: String,
    #[serde(rename = "sort-name")]
    pub sort_name: Option<String>,
    pub country: Option<String>,
    pub area: Option<Area>,
    #[serde(rename = "type")]
    pub artist_type: Option<String>,
    pub tags: Option<Vec<Tag>>,
    pub recordings: Option<Vec<Recording>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArtistSearchResponse {
    pub artists: Vec<ArtistResponse>,
    pub count: i32,
    pub offset: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Area {
    pub id: String,
    pub name: String,
    #[serde(rename = "type")]
    pub area_type: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Tag {
    pub count: i32,
    pub name: String,
}

// ============================================================================
// RELEASE/ALBUM MODELS
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReleaseResponse {
    pub id: String,
    pub title: String,
    #[serde(rename = "artist-credit")]
    pub artist_credit: Option<Vec<ArtistCredit>>,
    pub date: Option<String>,
    pub country: Option<String>,
    pub media: Option<Vec<Media>>,
    #[serde(rename = "cover-art-archive")]
    pub cover_art_archive: Option<CoverArtArchive>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReleaseSearchResponse {
    pub releases: Vec<ReleaseResponse>,
    pub count: i32,
    pub offset: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArtistCredit {
    pub name: String,
    pub artist: Option<ArtistInfo>,
    pub joinphrase: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArtistInfo {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Media {
    pub position: i32,
    pub title: Option<String>,
    #[serde(rename = "track-count")]
    pub track_count: Option<i32>,
    pub tracks: Option<Vec<Track>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Track {
    pub id: Option<String>,
    pub number: Option<String>,
    pub position: Option<i32>,
    pub title: String,
    pub length: Option<i32>,
    pub recording: Option<Recording>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoverArtArchive {
    pub artwork: bool,
    pub count: i32,
    pub front: bool,
    pub back: bool,
}

// ============================================================================
// RECORDING/TRACK MODELS
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecordingResponse {
    pub id: String,
    pub title: String,
    pub length: Option<i32>,
    #[serde(rename = "artist-credit")]
    pub artist_credit: Option<Vec<ArtistCredit>>,
    pub releases: Option<Vec<ReleaseInfo>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Recording {
    pub id: String,
    pub title: String,
    pub length: Option<i32>,
    #[serde(rename = "artist-credit")]
    pub artist_credit: Option<Vec<ArtistCredit>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReleaseInfo {
    pub id: String,
    pub title: String,
    pub date: Option<String>,
    pub media: Option<Vec<Media>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecordingSearchResponse {
    pub recordings: Vec<RecordingResponse>,
    pub count: i32,
    pub offset: i32,
}

// ============================================================================
// HELPER TYPES
// ============================================================================

impl ArtistResponse {
    pub fn get_area_name(&self) -> Option<String> {
        self.area.as_ref().map(|a| a.name.clone())
    }

    pub fn get_primary_tag(&self) -> Option<String> {
        self.tags.as_ref().and_then(|tags| {
            tags.iter()
                .max_by_key(|t| t.count)
                .map(|t| t.name.clone())
        })
    }
}

impl ReleaseResponse {
    pub fn get_primary_artist(&self) -> Option<String> {
        self.artist_credit.as_ref().and_then(|credits| {
            credits.first().map(|c| c.name.clone())
        })
    }

    pub fn get_track_count(&self) -> i32 {
        self.media
            .as_ref()
            .map(|media| {
                media
                    .iter()
                    .filter_map(|m| m.track_count)
                    .sum()
            })
            .unwrap_or(0)
    }

    pub fn get_release_year(&self) -> Option<i32> {
        self.date.as_ref().and_then(|date| {
            date.split('-').next()
                .and_then(|year| year.parse().ok())
        })
    }
}

impl RecordingResponse {
    pub fn get_primary_artist(&self) -> Option<String> {
        self.artist_credit.as_ref().and_then(|credits| {
            credits.first().map(|c| c.name.clone())
        })
    }

    pub fn duration_seconds(&self) -> Option<i32> {
        self.length.map(|ms| ms / 1000)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_artist_response_parsing() {
        let json = r#"{
            "id": "b10bbbfc-cf9e-42e0-be17-e2c3e1d2600d",
            "name": "The Beatles",
            "sort-name": "Beatles, The",
            "type": "Group"
        }"#;

        let artist: ArtistResponse = serde_json::from_str(json).unwrap();
        assert_eq!(artist.name, "The Beatles");
        assert_eq!(artist.id, "b10bbbfc-cf9e-42e0-be17-e2c3e1d2600d");
    }

    #[test]
    fn test_release_response_parsing() {
        let json = r#"{
            "id": "9270bef0-0ea6-49e5-94b5-d89f5dd5c6d5",
            "title": "Abbey Road",
            "date": "1969-09-26"
        }"#;

        let release: ReleaseResponse = serde_json::from_str(json).unwrap();
        assert_eq!(release.title, "Abbey Road");
        assert_eq!(release.get_release_year(), Some(1969));
    }

    #[test]
    fn test_recording_response_parsing() {
        let json = r#"{
            "id": "a74b1b7f-a69b-43e0-b27a-1a59f1f4e6a6",
            "title": "Come Together",
            "length": 259000
        }"#;

        let recording: RecordingResponse = serde_json::from_str(json).unwrap();
        assert_eq!(recording.title, "Come Together");
        assert_eq!(recording.duration_seconds(), Some(259));
    }
}
