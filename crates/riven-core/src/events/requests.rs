use crate::types::MediaItemType;

pub struct ScrapeRequest<'a> {
    pub id: i64,
    pub item_type: MediaItemType,
    pub mbid: Option<&'a str>,
    pub title: &'a str,
    pub artist: Option<&'a str>,  // Artist name for album/track
    pub album: Option<&'a str>,   // Album name for track
}

pub struct IndexRequest<'a> {
    pub id: i64,
    pub item_type: MediaItemType,
    pub mbid: Option<&'a str>,
}

pub struct DownloadSuccessInfo<'a> {
    pub id: i64,
    pub title: &'a str,
    pub full_title: Option<&'a str>,
    pub item_type: MediaItemType,
    pub year: Option<i32>,
    pub mbid: Option<&'a str>,
    pub image: Option<&'a str>,  // Cover art for albums, artist image
    pub plugin_name: &'a str,
    pub provider: Option<&'a str>,
    pub duration_seconds: f64,
}
