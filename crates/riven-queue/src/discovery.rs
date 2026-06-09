use std::collections::{HashMap, HashSet};

use riven_core::types::*;
use riven_db::repo;
use riven_rank::rank::RankError;
use riven_rank::{QualityProfile, RankSettings};
use serde_json::Value;

#[derive(Clone)]
pub struct ParseContext {
    pub item_type: MediaItemType,
    pub season_number: Option<i32>,
    pub episode_number: Option<i32>,
    pub absolute_number: Option<i32>,
    pub item_year: Option<i32>,
    pub parent_year: Option<i32>,
    pub item_country: Option<String>,
    pub season_episodes: Vec<(i32, Option<i32>)>,
    pub show_season_numbers: Vec<i32>,
    pub correct_title: String,
    pub aliases: HashMap<String, Vec<String>>,
    pub profiles: Vec<(String, RankSettings)>,
    pub dubbed_anime_only: bool,
}

#[derive(Clone)]
pub struct RankedStreamCandidate {
    pub info_hash: String,
    pub title: String,
    pub parsed_data: Option<serde_json::Value>,
    pub rank: Option<i64>,
    pub file_size_bytes: Option<u64>,
}

fn log_rank_rejection(info_hash: &str, title: &str, profile_name: Option<&str>, error: &RankError) {
    match error {
        RankError::FetchChecksFailed { checks } => {
            tracing::debug!(
                info_hash,
                title,
                profile = profile_name,
                checks = ?checks,
                "stream rejected by ranking fetch checks"
            );
        }
        RankError::TitleSimilarity { ratio, threshold } => {
            tracing::debug!(
                info_hash,
                title,
                profile = profile_name,
                ratio,
                threshold,
                "stream rejected by title similarity"
            );
        }
        RankError::RankUnderThreshold { rank, threshold } => {
            tracing::debug!(
                info_hash,
                title,
                profile = profile_name,
                rank,
                threshold,
                "stream rejected by rank threshold"
            );
        }
        _ => {
            tracing::debug!(
                info_hash,
                title,
                profile = profile_name,
                error = %error,
                "stream rejected by ranking"
            );
        }
    }
}

fn year_candidates(year: i32) -> [i32; 3] {
    [year - 1, year, year + 1]
}

#[allow(dead_code)]
fn validate(_ctx: &ParseContext, _parsed: &riven_rank::ParsedData) -> Option<String> {
    // TV-specific validation - TV types no longer exist, allow all music types
    None
}

pub fn rank_streams(
    ctx: ParseContext,
    streams: HashMap<String, riven_core::types::ScrapeEntry>,
) -> Vec<RankedStreamCandidate> {
    let mut ordered_streams: Vec<(&String, &riven_core::types::ScrapeEntry)> =
        streams.iter().collect();
    ordered_streams.sort_by_key(|(a, _)| *a);

    ordered_streams
        .into_iter()
        .filter_map(|(info_hash, entry)| {
            let title = &entry.title;
            let parsed = riven_rank::parse(title);

            if let Some(reason) = validate(&ctx, &parsed) {
                tracing::debug!(info_hash, title, reason, "torrent skipped");
                return None;
            }

            let best = ctx.profiles
                .iter()
                .filter_map(|(profile_name, settings)| {
                    match riven_rank::rank_torrent_fast(
                        title,
                        info_hash,
                        &ctx.correct_title,
                        &ctx.aliases,
                        settings,
                    ) {
                        Ok(ranked) => Some(ranked),
                        Err(error) => {
                            log_rank_rejection(
                                info_hash,
                                title,
                                Some(profile_name.as_str()),
                                &error,
                            );
                            None
                        }
                    }
                })
                .max_by_key(|r| r.rank);

            let (parsed_value, rank) = match best {
                Some(ranked) => {
                    if let Some(bitrate) = ranked.data.bitrate.as_deref() {
                        tracing::info!(
                            info_hash,
                            rank = ranked.rank,
                            bitrate,
                            title,
                            "stream ranked"
                        );
                    } else {
                        tracing::info!(info_hash, rank = ranked.rank, title, "stream ranked");
                    }
                    (serde_json::to_value(&ranked.data).ok(), Some(ranked.rank))
                }
                None => {
                    tracing::debug!(info_hash, title, "stream rejected by all ranking profiles");
                    (serde_json::to_value(&parsed).ok(), None)
                }
            };

            Some(RankedStreamCandidate {
                info_hash: info_hash.clone(),
                title: title.clone(),
                parsed_data: parsed_value,
                rank,
                file_size_bytes: entry.file_size_bytes,
            })
        })
        .collect()
}

pub async fn load_active_profiles(db_pool: &sqlx::PgPool) -> Vec<(String, RankSettings)> {
    let profiles = match repo::get_enabled_profiles(db_pool).await {
        Ok(p) => p,
        Err(e) => {
            tracing::error!(error = %e, "failed to load enabled ranking profiles");
            return vec![("ultra_hd".to_string(), QualityProfile::UltraHd.base_settings().prepare())];
        }
    };

    let mut result: Vec<(String, RankSettings)> = profiles
        .into_iter()
        .filter_map(|p| {
            let settings = if p.is_builtin {
                QualityProfile::ALL
                    .iter()
                    .find(|q| q.id() == p.name.as_str())
                    .map(|q| {
                        let db_empty = matches!(&p.settings, serde_json::Value::Object(m) if m.is_empty())
                            || matches!(&p.settings, serde_json::Value::Null);
                        if db_empty {
                            return q.base_settings().prepare();
                        }
                        match merge_builtin_profile_settings(*q, &p.settings) {
                            Ok(s) => s,
                            Err(e) => {
                                tracing::warn!(profile = p.name, error = %e, "failed to parse DB settings, falling back to Rust defaults");
                                q.base_settings().prepare()
                            }
                        }
                    })
            } else {
                serde_json::from_value::<RankSettings>(p.settings)
                    .ok()
                    .map(RankSettings::prepare)
            };
            settings.map(|s| (p.name, s))
        })
        .collect();

    if result.is_empty() {
        result.push(("ultra_hd".to_string(), QualityProfile::UltraHd.base_settings().prepare()));
    }
    result
}

pub async fn load_dubbed_anime_only(db_pool: &sqlx::PgPool) -> bool {
    match repo::get_setting(db_pool, "general").await {
        Ok(Some(v)) => v
            .get("dubbed_anime_only")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false),
        _ => false,
    }
}

pub fn merge_builtin_profile_settings(
    profile: QualityProfile,
    override_settings: &Value,
) -> serde_json::Result<RankSettings> {
    let mut merged = serde_json::to_value(profile.base_settings())?;
    merge_json_value(&mut merged, override_settings);
    serde_json::from_value::<RankSettings>(merged).map(RankSettings::prepare)
}

fn merge_json_value(base: &mut Value, override_value: &Value) {
    match (base, override_value) {
        (Value::Object(base_obj), Value::Object(override_obj)) => {
            for (key, value) in override_obj {
                match base_obj.get_mut(key) {
                    Some(existing) => merge_json_value(existing, value),
                    None => {
                        base_obj.insert(key.clone(), value.clone());
                    }
                }
            }
        }
        (base_slot, replacement) => {
            *base_slot = replacement.clone();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::merge_builtin_profile_settings;
    use riven_rank::QualityProfile;
    use serde_json::json;

    #[test]
    fn built_in_profile_overrides_are_merged_on_top_of_preset() {
        let settings = merge_builtin_profile_settings(
            QualityProfile::UltraHd,
            &json!({
                "resolutions": {
                    "r1080p": true
                }
            }),
        )
        .expect("settings should parse");

        assert!(settings.resolutions.high_definition.r2160p);
        assert!(settings.resolutions.high_definition.r1080p);
        assert!(!settings.resolutions.high_definition.r720p);
        assert!(!settings.custom_ranks.quality.hdtv.fetch);
        assert!(!settings.custom_ranks.rips.webrip.fetch);
        assert!(!settings.custom_ranks.audio.mono.fetch);
    }
}
