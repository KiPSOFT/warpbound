-- WARPBOUND — Cloudflare D1 (SQLite) Schema

CREATE TABLE IF NOT EXISTS pilots (
  pilot_name TEXT PRIMARY KEY,
  email TEXT NOT NULL DEFAULT '',
  pass_hash TEXT NOT NULL,
  token TEXT NOT NULL,
  system_id TEXT NOT NULL DEFAULT 'merkez',
  pos_x REAL NOT NULL DEFAULT 0.0,
  pos_y REAL NOT NULL DEFAULT 20.0,
  pos_z REAL NOT NULL DEFAULT 1120.0,
  credits INTEGER NOT NULL DEFAULT 1200,
  fuel REAL NOT NULL DEFAULT 100.0,
  ship_id TEXT NOT NULL DEFAULT 'mekik',
  cargo_level INTEGER NOT NULL DEFAULT 0,
  fuel_level INTEGER NOT NULL DEFAULT 0,
  warp_level INTEGER NOT NULL DEFAULT 0,
  docked_station_id TEXT,
  cargo_json TEXT NOT NULL DEFAULT '[{"id":"tibbi","amount":4}]',
  active_missions_json TEXT NOT NULL DEFAULT '[]',
  autopilot_json TEXT,
  exploration_json TEXT NOT NULL DEFAULT '{"visited_systems":["merkez"],"scanned_bodies":[],"charted_routes":[],"pending_data":[]}',
  last_notice TEXT NOT NULL DEFAULT '',
  last_seen_unix INTEGER NOT NULL DEFAULT 0
);

CREATE INDEX IF NOT EXISTS idx_pilots_token ON pilots(token);
CREATE INDEX IF NOT EXISTS idx_pilots_email ON pilots(email);

-- Ephemeral guest presence (auto-pruned after 35s, never stores guest progress!)
CREATE TABLE IF NOT EXISTS guests (
  guest_id TEXT PRIMARY KEY,
  system_id TEXT NOT NULL,
  pos_x REAL NOT NULL,
  pos_y REAL NOT NULL,
  pos_z REAL NOT NULL,
  ship_name TEXT NOT NULL,
  docked_station_id TEXT,
  last_seen_unix INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS markets (
  station_id TEXT NOT NULL,
  commodity_id TEXT NOT NULL,
  stock REAL NOT NULL,
  PRIMARY KEY (station_id, commodity_id)
);

CREATE TABLE IF NOT EXISTS board_missions (
  id TEXT PRIMARY KEY,
  title TEXT NOT NULL,
  kind TEXT NOT NULL,
  origin_station_id TEXT NOT NULL,
  target_station_id TEXT NOT NULL,
  target_system_id TEXT NOT NULL,
  target_station_name TEXT NOT NULL,
  commodity_id TEXT NOT NULL,
  amount INTEGER NOT NULL,
  reward INTEGER NOT NULL,
  time_remaining REAL NOT NULL,
  cargo_provided INTEGER NOT NULL DEFAULT 0,
  updated_unix INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS completed_missions (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  mission_id TEXT NOT NULL,
  pilot_name TEXT NOT NULL,
  title TEXT NOT NULL,
  kind TEXT NOT NULL,
  target_station_id TEXT NOT NULL,
  target_station_name TEXT NOT NULL,
  commodity_id TEXT NOT NULL,
  amount INTEGER NOT NULL,
  reward INTEGER NOT NULL,
  completed_unix INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS warp_lanes (
  lane_id TEXT PRIMARY KEY,
  discovered INTEGER NOT NULL DEFAULT 0,
  discovered_by TEXT
);

CREATE TABLE IF NOT EXISTS shared_discoveries (
  discovery_id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  kind TEXT NOT NULL,
  first_discoverer TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS station_chat (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  station_id TEXT NOT NULL,
  pilot_name TEXT NOT NULL,
  ship_name TEXT NOT NULL,
  text TEXT NOT NULL,
  ts_unix INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS direct_messages (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  from_pilot TEXT NOT NULL,
  to_pilot TEXT NOT NULL,
  text TEXT NOT NULL,
  ts_unix INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS global_notices (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  kind TEXT NOT NULL,
  text TEXT NOT NULL,
  ts_unix INTEGER NOT NULL
);
