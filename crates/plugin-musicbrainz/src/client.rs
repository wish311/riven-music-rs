// MusicBrainz API Client
// Handles all HTTP requests to MusicBrainz API

use crate::models::*;
use anyhow::{anyhow, Result};
use reqwest::Client;
use std::time::Duration;
use tracing::{debug, warn};

const MUSICBRAINZ_API_URL: &str = "https://musicbrainz.org/ws/2";
const COVER_ART_API_URL: &str = "https://coverartarchive.org";
const USER_AGENT: &str = "Music Vault (riven-music/0.1.0)";
const REQUEST_TIMEOUT: u64 = 30;

/// MusicBrainz API Client
pub struct MusicBrainzClient {
    client: Client,
    base_url: String,
}

impl MusicBrainzClient {
    /// Create a new MusicBrainz client
    pub fn new() -> Self {
        let client = Client::builder()
            .user_agent(USER_AGENT)
            .timeout(Duration::from_secs(REQUEST_TIMEOUT))
            .build()
            .expect("Failed to create HTTP client");

        Self {
            client,
            base_url: MUSICBRAINZ_API_URL.to_string(),
        }
    }

    // ========================================================================
    // ARTIST METHODS
    // ========================================================================

    /// Get artist by MBID
    pub async fn get_artist(&self, mbid: &str) -> Result<ArtistResponse> {
        let url = format!(
            "{}/artist/{}?fmt=json&inc=recordings+tags+genres",
            self.base_url, mbid
        );

        debug!("Fetching artist from MusicBrainz: {}", mbid);
        self.get_with_retry::<ArtistResponse>(&url).await
    }

    /// Search for artists
    pub async fn search_artists(&self, query: &str) -> Result<ArtistSearchResponse> {
        let encoded_query = urlencoding::encode(query);
        let url = format!(
            "{}/artist?query={}&fmt=json&limit=10",
            self.base_url, encoded_query
        );

        debug!("Searching artists: {}", query);
        self.get_with_retry::<ArtistSearchResponse>(&url).await
    }

    /// Get artist's releases
    pub async fn get_artist_releases(&self, mbid: &str) -> Result<ReleaseSearchResponse> {
        let url = format!(
            "{}/release?artist={}&fmt=json&limit=100&status=Official&inc=cover-art-front",
            self.base_url, mbid
        );

        debug!("Fetching artist releases: {}", mbid);
        self.get_with_retry::<ReleaseSearchResponse>(&url).await
    }

    // ========================================================================
    // RELEASE/ALBUM METHODS
    // ========================================================================

    /// Get release (album) by MBID
    pub async fn get_release(&self, mbid: &str) -> Result<ReleaseResponse> {
        let url = format!(
            "{}/release/{}?fmt=json&inc=recordings+cover-art-front",
            self.base_url, mbid
        );

        debug!("Fetching release from MusicBrainz: {}", mbid);
        self.get_with_retry::<ReleaseResponse>(&url).await
    }

    /// Search for releases
    pub async fn search_releases(&self, query: &str) -> Result<ReleaseSearchResponse> {
        let encoded_query = urlencoding::encode(query);
        let url = format!(
            "{}/release?query={}&fmt=json&limit=10",
            self.base_url, encoded_query
        );

        debug!("Searching releases: {}", query);
        self.get_with_retry::<ReleaseSearchResponse>(&url).await
    }

    // ========================================================================
    // RECORDING/TRACK METHODS
    // ========================================================================

    /// Get recording (track) by MBID
    pub async fn get_recording(&self, mbid: &str) -> Result<RecordingResponse> {
        let url = format!(
            "{}/recording/{}?fmt=json&inc=artist-credits+releases",
            self.base_url, mbid
        );

        debug!("Fetching recording from MusicBrainz: {}", mbid);
        self.get_with_retry::<RecordingResponse>(&url).await
    }

    /// Search for recordings
    pub async fn search_recordings(&self, query: &str) -> Result<RecordingSearchResponse> {
        let encoded_query = urlencoding::encode(query);
        let url = format!(
            "{}/recording?query={}&fmt=json&limit=10",
            self.base_url, encoded_query
        );

        debug!("Searching recordings: {}", query);
        self.get_with_retry::<RecordingSearchResponse>(&url).await
    }

    // ========================================================================
    // COVER ART METHODS
    // ========================================================================

    /// Get cover art URL for a release
    pub async fn get_cover_art_url(&self, release_mbid: &str) -> Option<String> {
        let url = format!(
            "{}/release/{}/front-250.jpg",
            COVER_ART_API_URL, release_mbid
        );

        match self.client.head(&url).send().await {
            Ok(response) if response.status().is_success() => {
                debug!("Found cover art for release: {}", release_mbid);
                Some(url)
            }
            _ => {
                debug!("No cover art found for release: {}", release_mbid);
                None
            }
        }
    }

    // ========================================================================
    // UTILITY METHODS
    // ========================================================================

    /// Make GET request with automatic retry on rate limiting
    async fn get_with_retry<T: serde::de::DeserializeOwned>(&self, url: &str) -> Result<T> {
        let mut retry_count = 0;
        const MAX_RETRIES: u32 = 3;

        loop {
            match self.client.get(url).send().await {
                Ok(response) => {
                    match response.status() {
                        reqwest::StatusCode::OK => {
                            match response.json::<T>().await {
                                Ok(data) => return Ok(data),
                                Err(e) => return Err(anyhow!("Failed to parse JSON: {}", e)),
                            }
                        }
                        reqwest::StatusCode::TOO_MANY_REQUESTS
                        | reqwest::StatusCode::SERVICE_UNAVAILABLE => {
                            if retry_count < MAX_RETRIES {
                                retry_count += 1;
                                let wait_ms = 1000 * (2_u64.pow(retry_count - 1));
                                warn!(
                                    "Rate limited, retrying in {}ms (attempt {}/{})",
                                    wait_ms, retry_count, MAX_RETRIES
                                );
                                tokio::time::sleep(Duration::from_millis(wait_ms)).await;
                                continue;
                            } else {
                                return Err(anyhow!("Max retries exceeded"));
                            }
                        }
                        status => {
                            return Err(anyhow!(
                                "HTTP error {}: {}",
                                status,
                                response.text().await.unwrap_or_default()
                            ));
                        }
                    }
                }
                Err(e) => return Err(anyhow!("Network error: {}", e)),
            }
        }
    }
}

impl Default for MusicBrainzClient {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// TESTS
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_client_creation() {
        let client = MusicBrainzClient::new();
        assert!(!client.base_url.is_empty());
    }

    #[tokio::test]
    #[ignore] // Requires internet access
    async fn test_get_artist() {
        let client = MusicBrainzClient::new();
        // The Beatles MBID
        let result = client.get_artist("b10bbbfc-cf9e-42e0-be17-e2c3e1d2600d").await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    #[ignore] // Requires internet access
    async fn test_get_release() {
        let client = MusicBrainzClient::new();
        // Abbey Road MBID
        let result = client.get_release("9270bef0-0ea6-49e5-94b5-d89f5dd5c6d5").await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    #[ignore] // Requires internet access
    async fn test_get_recording() {
        let client = MusicBrainzClient::new();
        // "Come Together" MBID
        let result = client.get_recording("a74b1b7f-a69b-43e0-b27a-1a59f1f4e6a6").await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    #[ignore] // Requires internet access
    async fn test_search_artists() {
        let client = MusicBrainzClient::new();
        let result = client.search_artists("The Beatles").await;
        assert!(result.is_ok());
        if let Ok(response) = result {
            assert!(!response.artists.is_empty());
        }
    }

    #[tokio::test]
    #[ignore] // Requires internet access
    async fn test_cover_art_url() {
        let client = MusicBrainzClient::new();
        // Abbey Road - has cover art
        let url = client
            .get_cover_art_url("9270bef0-0ea6-49e5-94b5-d89f5dd5c6d5")
            .await;
        assert!(url.is_some());
    }
}
