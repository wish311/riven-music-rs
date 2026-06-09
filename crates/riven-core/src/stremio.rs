//! Stremio addon identifier helpers. Series requests are episode-addressed —
//! Show falls back to `:1:1`, Season to `:N:1`, since most addons don't expose
//! Show- or Season-level endpoints.
//!
//! NOTE: Stremio is disabled for music vault — it only supports movie/TV content.
//! This module is kept for reference/legacy compatibility.

use crate::events::ScrapeRequest;
use crate::types::MediaItemType;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StremioKind {
    Movie,
    Series,
}

impl StremioKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Movie => "movie",
            Self::Series => "series",
        }
    }
}

#[derive(Debug, Clone)]
pub struct StremioScrapeConfig<'a> {
    pub mbid: &'a str,
    pub kind: StremioKind,
    pub album_id: Option<i32>,
}

impl<'a> StremioScrapeConfig<'a> {
    /// Always returns None for music content — Stremio is movie/TV only.
    #[allow(dead_code)]
    pub fn from_request(req: &ScrapeRequest<'a>) -> Option<Self> {
        // Music types (Artist, Album, Track) don't have stremio equivalents
        match req.item_type {
            MediaItemType::Artist | MediaItemType::Album | MediaItemType::Track => None,
        }
    }

    /// `:A` for albums, empty for artists — appended to the mbid in URL paths.
    #[allow(dead_code)]
    pub fn id_suffix(&self) -> String {
        match self.album_id {
            Some(a) => format!(":{a}"),
            None => String::new(),
        }
    }

    /// `mbid` for artists, `mbid:A` for albums — colon-joined single token.
    #[allow(dead_code)]
    pub fn full_id(&self) -> String {
        match self.album_id {
            Some(a) => format!("{}:{a}", self.mbid),
            None => self.mbid.to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn artist_request_returns_none() {
        let req = ScrapeRequest {
            id: 0,
            item_type: MediaItemType::Artist,
            mbid: Some("artist-mbid"),
            title: "Radiohead",
            artist: None,
            album: None,
        };
        assert!(StremioScrapeConfig::from_request(&req).is_none());
    }

    #[test]
    fn album_request_returns_none() {
        let req = ScrapeRequest {
            id: 0,
            item_type: MediaItemType::Album,
            mbid: Some("album-mbid"),
            title: "OK Computer",
            artist: Some("Radiohead"),
            album: None,
        };
        assert!(StremioScrapeConfig::from_request(&req).is_none());
    }

    #[test]
    fn track_request_returns_none() {
        let req = ScrapeRequest {
            id: 0,
            item_type: MediaItemType::Track,
            mbid: Some("track-mbid"),
            title: "Airbag",
            artist: Some("Radiohead"),
            album: Some("OK Computer"),
        };
        assert!(StremioScrapeConfig::from_request(&req).is_none());
    }
}
