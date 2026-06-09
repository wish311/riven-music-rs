/// Music-specific filename parsing for audio files
/// Extracts quality information from music filenames and streams

use regex::Regex;
use std::sync::LazyLock;

/// Audio quality and format information extracted from music filenames
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MusicParsedData {
    /// Original filename
    pub raw_filename: String,
    /// Extracted artist name
    pub artist: Option<String>,
    /// Extracted album name
    pub album: Option<String>,
    /// Extracted track title
    pub track_title: Option<String>,
    /// Track number if found
    pub track_number: Option<i32>,
    /// Audio format (flac, mp3, opus, aac, wav, etc.)
    pub format: Option<String>,
    /// Audio bitrate in kbps (320, 128, 256, etc.) or None for lossless
    pub bitrate: Option<i32>,
    /// Audio codec (flac, aac, vorbis, mp3, opus, etc.)
    pub codec: Option<String>,
    /// Number of channels (mono, stereo, 5.1, 7.1, etc.)
    pub channels: Option<String>,
    /// Sample rate (44100, 48000, 96000, etc.)
    pub sample_rate: Option<String>,
    /// Bit depth (16, 24, 32 bits)
    pub bit_depth: Option<i32>,
    /// Release year if present
    pub year: Option<i32>,
    /// Whether this appears to be lossless quality
    pub is_lossless: bool,
    /// Quality score for ranking (higher is better)
    pub quality_score: i32,
}

// Regex patterns for music file parsing
static RE_FORMAT_FLAC: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\.(flac)$").unwrap());
static RE_FORMAT_MP3: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\.(mp3)$").unwrap());
static RE_FORMAT_OPUS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\.(opus|ogg)$").unwrap());
static RE_FORMAT_AAC: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\.(aac|m4a)$").unwrap());
static RE_FORMAT_WAV: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\.(wav)$").unwrap());

// Bitrate patterns - look for patterns like "320kbps", "320k", "320 kbps", etc.
static RE_BITRATE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b(\d{2,3})\s*(?:kbps|k(?:bps)?)\b").unwrap()
});

// Format indicators in brackets or parentheses
static RE_QUALITY_BRACKET: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\[([^\]]*(?:FLAC|320|128|VBR|MP3|AAC|OPUS)[^\]]*)\]").unwrap()
});
static RE_QUALITY_PAREN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\(([^)]*(?:FLAC|320|128|VBR|MP3|AAC|OPUS)[^)]*)\)").unwrap()
});

// Track number patterns: "01 - Title", "01. Title", "Track 01:", etc.
static RE_TRACK_NUMBER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?:^|[\s\-])(0?\d{1,2})\s*[\.\-\:\s]+").unwrap()
});

// Year pattern: 4 digits in isolation
static RE_YEAR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b(19|20)\d{2}\b").unwrap());

// Sample rate patterns
static RE_SAMPLE_RATE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b(\d{4,6})\s*(?:Hz|kHz)\b").unwrap()
});

// Bit depth patterns
static RE_BIT_DEPTH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b(\d{2})-?bit\b").unwrap());

pub fn parse_music_filename(filename: &str) -> MusicParsedData {
    let mut data = MusicParsedData {
        raw_filename: filename.to_string(),
        ..Default::default()
    };

    // Remove extension and normalize
    let name_without_ext = filename
        .rfind('.')
        .map(|idx| &filename[..idx])
        .unwrap_or(filename);

    // Extract format from extension
    if RE_FORMAT_FLAC.is_match(filename) {
        data.format = Some("flac".to_string());
        data.codec = Some("FLAC".to_string());
        data.is_lossless = true;
        data.quality_score = 100;
    } else if RE_FORMAT_MP3.is_match(filename) {
        data.format = Some("mp3".to_string());
        data.codec = Some("MP3".to_string());
    } else if RE_FORMAT_OPUS.is_match(filename) {
        data.format = Some("opus".to_string());
        data.codec = Some("Opus".to_string());
    } else if RE_FORMAT_AAC.is_match(filename) {
        data.format = Some("aac".to_string());
        data.codec = Some("AAC".to_string());
    } else if RE_FORMAT_WAV.is_match(filename) {
        data.format = Some("wav".to_string());
        data.codec = Some("PCM".to_string());
        data.is_lossless = true;
        data.quality_score = 100;
    }

    // Look for quality indicators in brackets or parentheses
    if let Some(caps) = RE_QUALITY_BRACKET.captures(filename) {
        let quality_str = caps.get(1).map(|m| m.as_str()).unwrap_or("");
        parse_quality_string(quality_str, &mut data);
    } else if let Some(caps) = RE_QUALITY_PAREN.captures(filename) {
        let quality_str = caps.get(1).map(|m| m.as_str()).unwrap_or("");
        parse_quality_string(quality_str, &mut data);
    }

    // Extract bitrate
    if let Some(caps) = RE_BITRATE.captures(name_without_ext) {
        if let Ok(bitrate) = caps.get(1).unwrap().as_str().parse::<i32>() {
            data.bitrate = Some(bitrate);

            // Set quality score based on bitrate
            data.quality_score = match bitrate {
                320 => 80,
                256 => 70,
                192 => 60,
                128 => 40,
                96 => 20,
                _ => 50,
            };
        }
    }

    // Extract track number
    if let Some(caps) = RE_TRACK_NUMBER.captures(name_without_ext) {
        if let Ok(num) = caps.get(1).unwrap().as_str().parse::<i32>() {
            data.track_number = Some(num);
        }
    }

    // Extract year
    if let Some(caps) = RE_YEAR.captures(name_without_ext) {
        if let Ok(year) = caps.get(0).unwrap().as_str().parse::<i32>() {
            if year >= 1900 && year <= 2100 {
                data.year = Some(year);
            }
        }
    }

    // Extract sample rate
    if let Some(caps) = RE_SAMPLE_RATE.captures(name_without_ext) {
        data.sample_rate = caps.get(1).map(|m| m.as_str().to_string());
    }

    // Extract bit depth
    if let Some(caps) = RE_BIT_DEPTH.captures(name_without_ext) {
        if let Ok(depth) = caps.get(1).unwrap().as_str().parse::<i32>() {
            data.bit_depth = Some(depth);
        }
    }

    // Try to extract artist, album, track from common patterns
    // Pattern: "Artist - Album - 01 Track Title"
    // Or: "Artist - 01 - Track Title"
    // Or: "01 - Artist - Track Title"
    parse_metadata_from_filename(name_without_ext, &mut data);

    data
}

/// Parse a quality string like "FLAC" or "320kbps" or "320 kbps MP3"
fn parse_quality_string(quality_str: &str, data: &mut MusicParsedData) {
    let upper = quality_str.to_uppercase();

    // Check for format/codec indicators
    if upper.contains("FLAC") {
        data.format = Some("flac".to_string());
        data.codec = Some("FLAC".to_string());
        data.is_lossless = true;
        data.quality_score = 100;
    } else if upper.contains("WAV") {
        data.format = Some("wav".to_string());
        data.codec = Some("PCM".to_string());
        data.is_lossless = true;
        data.quality_score = 100;
    } else if upper.contains("AAC") {
        data.codec = Some("AAC".to_string());
    } else if upper.contains("OPUS") {
        data.codec = Some("Opus".to_string());
    } else if upper.contains("MP3") {
        data.codec = Some("MP3".to_string());
    }

    // Check for bitrate
    if let Some(caps) = RE_BITRATE.captures(quality_str) {
        if let Ok(bitrate) = caps.get(1).unwrap().as_str().parse::<i32>() {
            data.bitrate = Some(bitrate);
            if data.quality_score == 0 {
                data.quality_score = match bitrate {
                    320 => 80,
                    256 => 70,
                    192 => 60,
                    128 => 40,
                    _ => 50,
                };
            }
        }
    }

    // Check for VBR indicator
    if upper.contains("VBR") {
        data.quality_score = 85;
    }
}

/// Try to extract artist, album, track from filename
fn parse_metadata_from_filename(filename: &str, _data: &mut MusicParsedData) {
    // This is a best-effort approach
    // Real metadata should come from MusicBrainz
    // Filenames can vary widely, so we don't try too hard here

    // Split by common delimiters
    let parts: Vec<&str> = filename.split(" - ").collect();

    // Very basic heuristic:
    // If we have 3+ parts and one looks like a track number, assume:
    // "Artist - Album - 01 Track Title" or similar
    if parts.len() >= 2 {
        // First part could be artist or track number
        if !parts[0].chars().all(|c| c.is_numeric()) {
            _data.artist = Some(parts[0].trim().to_string());
        }

        // Middle parts could be album or track info
        if parts.len() >= 3 {
            _data.album = Some(parts[1].trim().to_string());
            _data.track_title = Some(parts[2].trim().to_string());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_flac() {
        let data = parse_music_filename("Artist - Album - 01 Track Title [FLAC].flac");
        assert_eq!(data.format, Some("flac".to_string()));
        assert_eq!(data.codec, Some("FLAC".to_string()));
        assert!(data.is_lossless);
        assert_eq!(data.track_number, Some(1));
    }

    #[test]
    fn test_parse_320kbps_mp3() {
        let data = parse_music_filename("01 - Track Title [320 kbps].mp3");
        assert_eq!(data.format, Some("mp3".to_string()));
        assert_eq!(data.bitrate, Some(320));
        assert_eq!(data.track_number, Some(1));
    }

    #[test]
    fn test_parse_128kbps() {
        let data = parse_music_filename("track.128kbps.mp3");
        assert_eq!(data.bitrate, Some(128));
    }

    #[test]
    fn test_parse_with_year() {
        let data = parse_music_filename("Album (2023) [FLAC].flac");
        assert_eq!(data.year, Some(2023));
        assert!(data.is_lossless);
    }

    #[test]
    fn test_parse_opus() {
        let data = parse_music_filename("track [Opus].opus");
        assert_eq!(data.format, Some("opus".to_string()));
        assert_eq!(data.codec, Some("Opus".to_string()));
    }
}
