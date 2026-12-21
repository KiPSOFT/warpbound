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
  hull REAL NOT NULL DEFAULT 100.0,
  ship_id TEXT NOT NULL DEFAULT 'mekik',
  cargo_level INTEGER NOT NULL DEFAULT 0,
  fuel_level INTEGER NOT NULL DEFAULT 0,
  warp_level INTEGER NOT NULL DEFAULT 0,
  weapon_level INTEGER NOT NULL DEFAULT 0,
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
  text_en TEXT NOT NULL DEFAULT '',
  ts_unix INTEGER NOT NULL
);

-- Universea AI Game Master & Dynamic Universe Tables
CREATE TABLE IF NOT EXISTS dynamic_systems (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  subtitle TEXT NOT NULL DEFAULT '',
  lore TEXT NOT NULL DEFAULT '',
  map_x REAL NOT NULL,
  map_y REAL NOT NULL,
  sun_color TEXT NOT NULL DEFAULT '#ffdca8',
  parent_system_id TEXT NOT NULL,
  lane_id TEXT NOT NULL,
  distance_ly REAL NOT NULL DEFAULT 8.0,
  discovered_by TEXT NOT NULL DEFAULT 'Universea',
  discovered_unix INTEGER NOT NULL DEFAULT 0,
  bodies_json TEXT NOT NULL DEFAULT '[]',
  stations_json TEXT NOT NULL DEFAULT '[]'
);

CREATE TABLE IF NOT EXISTS dynamic_stations (
  id TEXT PRIMARY KEY,
  system_id TEXT NOT NULL,
  name TEXT NOT NULL,
  kind TEXT NOT NULL DEFAULT 'outpost',
  pos_x REAL NOT NULL,
  pos_y REAL NOT NULL,
  pos_z REAL NOT NULL,
  radius REAL NOT NULL DEFAULT 220.0,
  dock_r REAL NOT NULL DEFAULT 580.0,
  fuel_price REAL NOT NULL DEFAULT 1.9,
  has_shipyard INTEGER NOT NULL DEFAULT 0,
  has_research INTEGER NOT NULL DEFAULT 0,
  description TEXT NOT NULL DEFAULT '',
  created_unix INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS station_projects (
  id TEXT PRIMARY KEY,
  system_id TEXT NOT NULL,
  name TEXT NOT NULL,
  name_en TEXT NOT NULL DEFAULT '',
  kind TEXT NOT NULL DEFAULT 'outpost',
  pos_x REAL NOT NULL,
  pos_y REAL NOT NULL,
  pos_z REAL NOT NULL,
  radius REAL NOT NULL DEFAULT 225.0,
  dock_r REAL NOT NULL DEFAULT 620.0,
  fuel_price REAL NOT NULL DEFAULT 2.0,
  has_shipyard INTEGER NOT NULL DEFAULT 0,
  has_research INTEGER NOT NULL DEFAULT 0,
  description TEXT NOT NULL DEFAULT '',
  requirements_json TEXT NOT NULL DEFAULT '{}',
  delivered_json TEXT NOT NULL DEFAULT '{}',
  contributions_json TEXT NOT NULL DEFAULT '{}',
  max_perk_pct REAL NOT NULL DEFAULT 0.25,
  unit_pay_mult REAL NOT NULL DEFAULT 1.25,
  status TEXT NOT NULL DEFAULT 'active',
  founders_json TEXT NOT NULL DEFAULT '[]',
  created_unix INTEGER NOT NULL DEFAULT 0,
  completed_unix INTEGER
);

CREATE TABLE IF NOT EXISTS station_service_signals (
  system_id TEXT NOT NULL,
  pilot_name TEXT NOT NULL,
  kind TEXT NOT NULL,
  observed_unix INTEGER NOT NULL,
  pos_x REAL NOT NULL,
  pos_y REAL NOT NULL,
  pos_z REAL NOT NULL,
  PRIMARY KEY (system_id, pilot_name, kind)
);

CREATE TABLE IF NOT EXISTS station_delivery_receipts (
  seq INTEGER PRIMARY KEY,
  pilot_name TEXT NOT NULL,
  request_id TEXT NOT NULL,
  attempt_id TEXT NOT NULL,
  intent_json TEXT NOT NULL,
  message TEXT NOT NULL,
  UNIQUE (pilot_name, request_id)
);

CREATE INDEX IF NOT EXISTS idx_delivery_receipts_pilot_seq
  ON station_delivery_receipts(pilot_name, seq DESC);

CREATE TABLE IF NOT EXISTS universea_proposals (
  id TEXT PRIMARY KEY,
  kind TEXT NOT NULL,
  title TEXT NOT NULL,
  summary TEXT NOT NULL,
  reasoning TEXT NOT NULL DEFAULT '',
  payload_json TEXT NOT NULL DEFAULT '{}',
  status TEXT NOT NULL DEFAULT 'pending',
  triggered_by TEXT NOT NULL DEFAULT 'cron',
  created_unix INTEGER NOT NULL DEFAULT 0,
  decided_unix INTEGER,
  admin_note TEXT NOT NULL DEFAULT ''
);

CREATE TABLE IF NOT EXISTS universea_config (
  key TEXT PRIMARY KEY,
  value TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS universea_logs (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  trigger_name TEXT NOT NULL,
  model TEXT NOT NULL,
  prompt_summary TEXT NOT NULL DEFAULT '',
  result_summary TEXT NOT NULL DEFAULT '',
  ok INTEGER NOT NULL DEFAULT 1,
  error_text TEXT NOT NULL DEFAULT '',
  ts_unix INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS universea_chat (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  role TEXT NOT NULL,
  content TEXT NOT NULL,
  model TEXT NOT NULL DEFAULT '',
  ts_unix INTEGER NOT NULL DEFAULT 0
);

-- One successful raid per server convoy dispatch; wanted status survives login.
CREATE TABLE IF NOT EXISTS convoy_raids (
  seq INTEGER PRIMARY KEY,
  raid_key TEXT NOT NULL UNIQUE,
  attempt_id TEXT NOT NULL,
  pilot_name TEXT NOT NULL,
  wanted_until INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_convoy_raids_pilot_seq ON convoy_raids(pilot_name, seq DESC);

CREATE TABLE IF NOT EXISTS convoy_encounters (
  raid_key TEXT NOT NULL, pilot_name TEXT NOT NULL, expires_unix INTEGER NOT NULL,
  last_shot INTEGER NOT NULL DEFAULT 0,
  PRIMARY KEY (raid_key, pilot_name)
);
CREATE INDEX IF NOT EXISTS idx_convoy_encounters_pilot ON convoy_encounters(pilot_name, expires_unix);

CREATE TABLE IF NOT EXISTS convoy_damage (
  raid_key TEXT PRIMARY KEY, damage INTEGER NOT NULL, expires_unix INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_convoy_damage_expiry ON convoy_damage(expires_unix);

-- Five-minute aggregate online presence snapshots, retained for 31 days.
CREATE TABLE IF NOT EXISTS pilot_presence_samples (
  bucket_unix INTEGER PRIMARY KEY, sampled_unix INTEGER NOT NULL,
  pilots INTEGER NOT NULL CHECK(pilots>=0), guests INTEGER NOT NULL CHECK(guests>=0)
);
