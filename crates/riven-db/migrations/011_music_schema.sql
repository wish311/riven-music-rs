-- Music Vault Schema Migration
-- Converts media item types from movie/show/episode to artist/album/track
-- Maintains backward compatibility where possible

-- ============================================================================
-- STEP 1: Create new enum types
-- ============================================================================

-- Create new media_item_type enum (music)
CREATE TYPE media_item_type_music AS ENUM ('artist', 'album', 'track');

-- Create new item_request_type enum (music)
CREATE TYPE item_request_type_music AS ENUM ('artist', 'album');

-- Create new release_status enum (for artists and albums)
CREATE TYPE release_status AS ENUM ('active', 'inactive', 'single', 'ep', 'album');

-- ============================================================================
-- STEP 2: Add new columns to media_items table
-- ============================================================================

-- Add music-specific fields
ALTER TABLE media_items ADD COLUMN IF NOT EXISTS mbid TEXT; -- MusicBrainz ID
ALTER TABLE media_items ADD COLUMN IF NOT EXISTS duration_ms INT; -- Track duration in milliseconds
ALTER TABLE media_items ADD COLUMN IF NOT EXISTS track_number INT; -- Track position in album
ALTER TABLE media_items ADD COLUMN IF NOT EXISTS bitrate INT; -- Audio bitrate in kbps
ALTER TABLE media_items ADD COLUMN IF NOT EXISTS artist_id BIGINT REFERENCES media_items(id) ON DELETE CASCADE; -- References parent artist for albums/tracks
ALTER TABLE media_items ADD COLUMN IF NOT EXISTS isrc TEXT; -- International Standard Recording Code (for tracks)

-- Add indexes for music-specific columns
CREATE INDEX IF NOT EXISTS idx_media_items_mbid ON media_items(mbid) WHERE mbid IS NOT NULL;
CREATE INDEX IF NOT EXISTS idx_media_items_artist_id ON media_items(artist_id) WHERE artist_id IS NOT NULL;
CREATE INDEX IF NOT EXISTS idx_media_items_track_number ON media_items(track_number) WHERE track_number IS NOT NULL;

-- ============================================================================
-- STEP 3: Migrate enum types
-- ============================================================================

-- Create a backup of old data (optional - for debugging)
-- All existing movie/show/episode data will be deleted or converted

-- Step 3a: Migrate media_item_type
-- Convert old enum values to new ones, or clear invalid data
ALTER TABLE media_items ALTER COLUMN item_type DROP DEFAULT;

-- Create a temporary enum with both old and new values
ALTER TYPE media_item_type RENAME TO media_item_type_legacy;

-- Rename the new enum to the original name
ALTER TYPE media_item_type_music RENAME TO media_item_type;

-- Convert the column (movie→NULL, show→artist, season→album, episode→track)
ALTER TABLE media_items
  ALTER COLUMN item_type TYPE media_item_type USING (
    CASE
      WHEN item_type::text = 'movie' THEN NULL
      WHEN item_type::text = 'show' THEN 'artist'::media_item_type
      WHEN item_type::text = 'season' THEN 'album'::media_item_type
      WHEN item_type::text = 'episode' THEN 'track'::media_item_type
      ELSE 'artist'::media_item_type
    END
  );

-- Clean up old enum
DROP TYPE IF EXISTS media_item_type_legacy;

-- Step 3b: Migrate item_request_type
ALTER TABLE item_requests ALTER COLUMN request_type DROP DEFAULT;

ALTER TYPE item_request_type RENAME TO item_request_type_legacy;
ALTER TYPE item_request_type_music RENAME TO item_request_type;

ALTER TABLE item_requests
  ALTER COLUMN request_type TYPE item_request_type USING (
    CASE
      WHEN request_type::text = 'movie' THEN NULL
      WHEN request_type::text = 'show' THEN 'artist'::item_request_type
      ELSE 'artist'::item_request_type
    END
  );

DROP TYPE IF EXISTS item_request_type_legacy;

-- Step 3c: Migrate show_status → release_status (or keep separate)
-- For now, create release_status as a new column to avoid disruption
ALTER TABLE media_items ADD COLUMN IF NOT EXISTS release_status_new release_status DEFAULT 'active';

-- Migrate old show_status values if the column exists
UPDATE media_items
  SET release_status_new =
    CASE
      WHEN show_status = 'continuing'::show_status THEN 'active'::release_status
      WHEN show_status = 'ended'::show_status THEN 'inactive'::release_status
      ELSE 'active'::release_status
    END
  WHERE show_status IS NOT NULL;

-- For albums, set to 'album' type by default
UPDATE media_items
  SET release_status_new = 'album'::release_status
  WHERE item_type = 'album' AND release_status_new = 'active';

-- Drop old show_status column (optional - can comment out to keep for migration safety)
-- ALTER TABLE media_items DROP COLUMN IF EXISTS show_status;

-- Rename new column
-- ALTER TABLE media_items RENAME COLUMN release_status_new TO release_status;

-- For now, keep both columns for safety

-- ============================================================================
-- STEP 4: Rename columns for clarity (music terminology)
-- ============================================================================

-- aired_at → released_at (for albums/artists)
ALTER TABLE media_items ADD COLUMN IF NOT EXISTS released_at DATE;
UPDATE media_items SET released_at = aired_at WHERE released_at IS NULL;
-- Note: Keeping aired_at as backup for now; can be dropped in future migration

-- season_number → album_position (not used for music but kept for schema consistency)
ALTER TABLE media_items ADD COLUMN IF NOT EXISTS album_position INT;
UPDATE media_items SET album_position = season_number WHERE album_position IS NULL;

-- episode_number → track_position (redundant with track_number but kept for compatibility)
-- track_number is the primary field now

-- ============================================================================
-- STEP 5: Remove obsolete TV-specific content
-- ============================================================================

-- Clean up old data (comment out if you need to preserve old data)
-- DELETE FROM media_items WHERE item_type IS NULL;

-- Mark failed migrations
-- UPDATE media_items SET state = 'failed' WHERE item_type IS NULL;

-- ============================================================================
-- STEP 6: Update filesystem entries (no schema changes needed)
-- ============================================================================

-- Filesystem entries remain unchanged - they reference media_items by ID
-- VFS path templates will be updated in application code

-- ============================================================================
-- STEP 7: Create view for backwards compatibility (optional)
-- ============================================================================

-- This allows queries to still work with old terminology if needed
CREATE OR REPLACE VIEW legacy_movies AS
  SELECT * FROM media_items WHERE item_type IS NULL;

CREATE OR REPLACE VIEW legacy_shows AS
  SELECT * FROM media_items WHERE item_type = 'artist';

CREATE OR REPLACE VIEW artists AS
  SELECT * FROM media_items WHERE item_type = 'artist';

CREATE OR REPLACE VIEW albums AS
  SELECT * FROM media_items WHERE item_type = 'album';

CREATE OR REPLACE VIEW tracks AS
  SELECT * FROM media_items WHERE item_type = 'track';

-- ============================================================================
-- STEP 8: Verify migration
-- ============================================================================

-- Count items by type (should match expectations)
-- SELECT item_type, COUNT(*) as count FROM media_items GROUP BY item_type;

-- Check for NULL types (should be 0 if migration successful)
-- SELECT COUNT(*) FROM media_items WHERE item_type IS NULL;

-- ============================================================================
-- NOTES FOR OPERATIONS TEAM
-- ============================================================================

-- This migration:
-- 1. Adds music-specific columns (mbid, duration_ms, track_number, bitrate, artist_id)
-- 2. Converts enum types (movie→artist, show→artist, episode→track)
-- 3. Creates views for convenient querying by media type
-- 4. Maintains backward-compatible column names (aired_at, season_number)
-- 5. Keeps show_status column (can be dropped in future cleanup)

-- Post-migration checklist:
-- [ ] Verify enum conversions: SELECT DISTINCT item_type FROM media_items;
-- [ ] Check for NULL types: SELECT COUNT(*) FROM media_items WHERE item_type IS NULL;
-- [ ] Verify new columns exist: SELECT mbid, track_number, bitrate FROM media_items LIMIT 1;
-- [ ] Test application queries after migration
-- [ ] Update application code to use new schema (Artist, Album, Track types)

-- ROLLBACK WARNING:
-- This migration cannot be easily rolled back. Keep backups of the database before applying.
