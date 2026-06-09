use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize, async_graphql::SimpleObject)]
pub struct ExternalIds {
    pub mbid: Option<String>,           // MusicBrainz ID
    pub external_request_id: Option<String>,
    pub requested_by: Option<String>,
    pub requested_albums: Option<Vec<String>>, // Album MBIDs for artist requests
}

impl ExternalIds {
    /// Deduplication key for artists (uses MBID).
    pub fn artist_key(&self) -> String {
        self.mbid
            .as_ref()
            .cloned()
            .unwrap_or_default()
    }

    /// Deduplication key for albums (uses MBID).
    pub fn album_key(&self) -> String {
        self.mbid
            .as_ref()
            .cloned()
            .unwrap_or_default()
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, async_graphql::SimpleObject)]
pub struct ContentServiceResponse {
    pub artists: Vec<ExternalIds>,
    pub albums: Vec<ExternalIds>,
}
