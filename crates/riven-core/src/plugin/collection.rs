use std::collections::HashMap;

use crate::events::HookResponse;
use crate::types::{ContentServiceResponse, ExternalIds};

#[derive(Default)]
pub struct ContentCollection {
    artists: HashMap<String, ExternalIds>,
    albums: HashMap<String, ExternalIds>,
}

impl ContentCollection {
    pub fn insert_artist(&mut self, ids: ExternalIds) {
        self.artists.entry(ids.artist_key()).or_insert(ids);
    }

    pub fn insert_album(&mut self, ids: ExternalIds) {
        self.albums.entry(ids.album_key()).or_insert(ids);
    }

    pub fn artist_count(&self) -> usize {
        self.artists.len()
    }

    pub fn album_count(&self) -> usize {
        self.albums.len()
    }

    pub fn into_response(self) -> ContentServiceResponse {
        ContentServiceResponse {
            artists: self.artists.into_values().collect(),
            albums: self.albums.into_values().collect(),
        }
    }

    pub fn into_hook_response(self) -> HookResponse {
        HookResponse::ContentService(Box::new(self.into_response()))
    }
}
