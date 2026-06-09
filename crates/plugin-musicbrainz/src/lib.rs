// Plugin: MusicBrainz Metadata Indexer
// Purpose: Fetch artist, album, and track metadata from MusicBrainz API
// Replaces: plugin-tmdb (for music metadata instead of movies)

pub mod client;
pub mod models;

use async_trait::async_trait;
use riven_core::plugin::{Plugin, PluginContext};
use riven_core::events::{HookResponse, IndexRequest};
use riven_core::types::MediaItemType;
use std::sync::Arc;
use tracing::{debug, info};

pub use client::MusicBrainzClient;
pub use models::*;

// ============================================================================
// PLUGIN STRUCT
// ============================================================================

pub struct MusicBrainzPlugin {
    client: Arc<MusicBrainzClient>,
}

impl MusicBrainzPlugin {
    pub fn new() -> Self {
        Self {
            client: Arc::new(MusicBrainzClient::new()),
        }
    }

    pub fn client(&self) -> Arc<MusicBrainzClient> {
        self.client.clone()
    }
}

impl Default for MusicBrainzPlugin {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// PLUGIN TRAIT IMPLEMENTATION
// ============================================================================

#[async_trait]
impl Plugin for MusicBrainzPlugin {
    fn name(&self) -> &'static str {
        "musicbrainz"
    }

    fn version(&self) -> &'static str {
        env!("CARGO_PKG_VERSION")
    }

    async fn on_index_requested(
        &self,
        req: &IndexRequest<'_>,
        _ctx: &PluginContext,
    ) -> anyhow::Result<HookResponse> {
        debug!("MusicBrainz: Handling index request for {} ({:?})", req.id, req.item_type);

        // Only handle music types
        match req.item_type {
            MediaItemType::Artist | MediaItemType::Album | MediaItemType::Track => {
                info!("MusicBrainz: Processing {:?} for indexing", req.item_type);
                Ok(HookResponse::Empty)
            }
        }
    }
}


// ============================================================================
// TESTS
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_plugin_metadata() {
        let plugin = MusicBrainzPlugin::new();
        assert_eq!(plugin.name(), "musicbrainz");
        assert_eq!(plugin.version(), "0.1.0");
    }

    #[tokio::test]
    async fn test_plugin_creation() {
        let plugin = MusicBrainzPlugin::new();
        assert!(plugin.client().is_some());
    }
}
