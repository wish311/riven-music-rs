//! Lifecycle helpers — request upsert, retry of a request, request-state sync.
//!
//! All event-driven orchestration lives in `main_orchestrator::MainOrchestrator`;
//! this module just holds the request-DB helpers callers (and
//! `MainOrchestrator`) compose.

use anyhow::Result;

use riven_core::events::RivenEvent;
use riven_core::types::*;
use riven_db::entities::{ItemRequest, MediaItem};
use riven_db::repo::{self, ItemRequestUpsertAction};

use crate::{IndexJob, JobQueue, ProcessMediaItemJob};

pub struct RequestedItemOutcome {
    pub item: MediaItem,
    pub request: ItemRequest,
    pub action: ItemRequestUpsertAction,
}

impl RequestedItemOutcome {
    pub fn lifecycle_event(&self, requested_seasons: Option<&[i32]>) -> Option<RivenEvent> {
        let requested_seasons = requested_seasons.map(<[i32]>::to_vec);
        match self.action {
            ItemRequestUpsertAction::Created => Some(RivenEvent::ItemRequestCreated {
                request_id: self.request.id,
                item_id: self.item.id,
                request_type: self.request.request_type,
                requested_items: requested_seasons.map(|s| serde_json::to_value(s).ok()).flatten(),
            }),
            ItemRequestUpsertAction::Updated => Some(RivenEvent::ItemRequestUpdated {
                request_id: self.request.id,
                item_id: self.item.id,
                request_type: self.request.request_type,
                requested_items: requested_seasons.map(|s| serde_json::to_value(s).ok()).flatten(),
            }),
            ItemRequestUpsertAction::Unchanged => None,
        }
    }
}

pub struct LibraryOrchestrator<'a> {
    queue: &'a JobQueue,
}

impl<'a> LibraryOrchestrator<'a> {
    pub fn new(queue: &'a JobQueue) -> Self {
        Self { queue }
    }

    #[allow(dead_code)]
    pub async fn upsert_requested_movie(
        &self,
        _title: &str,
        _imdb_id: Option<&str>,
        _tmdb_id: Option<&str>,
        _requested_by: Option<&str>,
        _external_request_id: Option<&str>,
    ) -> Result<RequestedItemOutcome> {
        // TV function - Movie type no longer exists
        Err(anyhow::anyhow!("Movie requests are not supported in music mode"))
    }

    #[allow(dead_code)]
    pub async fn upsert_requested_show(
        &self,
        _title: &str,
        _imdb_id: Option<&str>,
        _tvdb_id: Option<&str>,
        _requested_by: Option<&str>,
        _external_request_id: Option<&str>,
        _requested_seasons: Option<&[i32]>,
    ) -> Result<RequestedItemOutcome> {
        // TV function - Show type no longer exists
        Err(anyhow::anyhow!("Show requests are not supported in music mode"))
    }

    pub async fn upsert_requested_artist(
        &self,
        title: &str,
        mbid: Option<&str>,
        requested_by: Option<&str>,
        external_request_id: Option<&str>,
    ) -> Result<RequestedItemOutcome> {
        let request = repo::create_item_request(
            &self.queue.db_pool,
            None,
            None,
            None,
            ItemRequestType::Artist,
            requested_by,
            external_request_id,
            None,
        )
        .await?;

        let (item, _) = repo::create_artist(
            &self.queue.db_pool,
            title,
            mbid,
            Some(request.request.id),
        )
        .await?;

        Ok(RequestedItemOutcome {
            item,
            request: request.request,
            action: request.action,
        })
    }

    pub async fn upsert_requested_album(
        &self,
        title: &str,
        artist_id: Option<i64>,
        mbid: Option<&str>,
        requested_by: Option<&str>,
        external_request_id: Option<&str>,
    ) -> Result<RequestedItemOutcome> {
        let request = repo::create_item_request(
            &self.queue.db_pool,
            None,
            None,
            None,
            ItemRequestType::Album,
            requested_by,
            external_request_id,
            None,
        )
        .await?;

        // If no artist_id provided, we can't link the album
        let artist_id = artist_id.unwrap_or(0);

        let (item, _) = repo::create_album(
            &self.queue.db_pool,
            title,
            mbid,
            artist_id,
            Some(request.request.id),
        )
        .await?;

        Ok(RequestedItemOutcome {
            item,
            request: request.request,
            action: request.action,
        })
    }

    pub async fn enqueue_after_request_action(
        &self,
        item: &MediaItem,
        action: ItemRequestUpsertAction,
        _requested_seasons: Option<&[i32]>,
    ) {
        match item.item_type {
            // Music types: Artist and Album always trigger indexing on creation
            MediaItemType::Artist | MediaItemType::Album if action == ItemRequestUpsertAction::Created => {
                self.queue.push_index(IndexJob::from_item(item)).await;
            }
            MediaItemType::Artist | MediaItemType::Album => {
                // For updates, process the item to check state
                self.queue
                    .push_process_media_item(ProcessMediaItemJob::new(item.id))
                    .await;
            }
            MediaItemType::Track => {
                // Tracks are typically added via album creation, not requested directly
            }
        }
    }

    pub async fn retry_item_request(&self, request: &ItemRequest) {
        let item = match request.request_type {
            ItemRequestType::Artist => repo::find_existing_media_item_by_mbid(
                &self.queue.db_pool,
                MediaItemType::Artist,
                request.mbid.as_deref(),
            )
            .await
            .ok()
            .flatten(),
            ItemRequestType::Album => repo::find_existing_media_item_by_mbid(
                &self.queue.db_pool,
                MediaItemType::Album,
                request.mbid.as_deref(),
            )
            .await
            .ok()
            .flatten(),
        };

        if let Some(item) = item {
            self.queue.push_index(IndexJob::from_item(&item)).await;
        }
    }

    pub async fn sync_item_request_state(&self, item: &MediaItem) {
        let Some(request_id) = item.item_request_id else {
            return;
        };

        let request = match repo::get_item_request_by_id(&self.queue.db_pool, request_id).await {
            Ok(Some(request)) => request,
            Ok(None) => return,
            Err(error) => {
                tracing::error!(
                    item_id = item.id,
                    request_id,
                    error = %error,
                    "failed to load item request"
                );
                return;
            }
        };

        let request_state = match repo::derive_item_request_state_for_request(
            &self.queue.db_pool,
            &request,
        )
        .await
        {
            Ok(state) => state,
            Err(error) => {
                tracing::error!(
                    item_id = item.id,
                    request_id,
                    error = %error,
                    "failed to derive item request state"
                );
                return;
            }
        };

        if let Err(error) =
            repo::update_item_request_state(&self.queue.db_pool, request_id, request_state).await
        {
            tracing::error!(
                item_id = item.id,
                request_id,
                error = %error,
                "failed to update item request state"
            );
        };
    }
}
