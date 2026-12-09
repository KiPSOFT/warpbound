use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_double, c_int, c_void};
use std::path::Path;
use std::ptr;

#[repr(C)]
struct Sqlite3 {
    _private: [u8; 0],
}

#[repr(C)]
struct Sqlite3Stmt {
    _private: [u8; 0],
}

const SQLITE_OK: c_int = 0;
const SQLITE_ROW: c_int = 100;
const SQLITE_DONE: c_int = 101;
const SQLITE_NULL: c_int = 5;

#[link(name = "sqlite3")]
extern "C" {
    fn sqlite3_open(filename: *const c_char, pp_db: *mut *mut Sqlite3) -> c_int;
    fn sqlite3_close(db: *mut Sqlite3) -> c_int;
    fn sqlite3_exec(
        db: *mut Sqlite3,
        sql: *const c_char,
        callback: *const c_void,
        arg: *mut c_void,
        errmsg: *mut *mut c_char,
    ) -> c_int;
    fn sqlite3_free(ptr: *mut c_void);
    fn sqlite3_errmsg(db: *mut Sqlite3) -> *const c_char;
    fn sqlite3_prepare_v2(
        db: *mut Sqlite3,
        z_sql: *const c_char,
        n_byte: c_int,
        pp_stmt: *mut *mut Sqlite3Stmt,
        pz_tail: *mut *const c_char,
    ) -> c_int;
    fn sqlite3_step(stmt: *mut Sqlite3Stmt) -> c_int;
    fn sqlite3_finalize(stmt: *mut Sqlite3Stmt) -> c_int;
    fn sqlite3_bind_text(
        stmt: *mut Sqlite3Stmt,
        idx: c_int,
        val: *const c_char,
        n: c_int,
        destructor: isize,
    ) -> c_int;
    fn sqlite3_bind_int64(stmt: *mut Sqlite3Stmt, idx: c_int, val: i64) -> c_int;
    fn sqlite3_bind_double(stmt: *mut Sqlite3Stmt, idx: c_int, val: c_double) -> c_int;
    fn sqlite3_bind_null(stmt: *mut Sqlite3Stmt, idx: c_int) -> c_int;
    fn sqlite3_column_type(stmt: *mut Sqlite3Stmt, col: c_int) -> c_int;
    fn sqlite3_column_text(stmt: *mut Sqlite3Stmt, col: c_int) -> *const u8;
    fn sqlite3_column_bytes(stmt: *mut Sqlite3Stmt, col: c_int) -> c_int;
    fn sqlite3_column_int64(stmt: *mut Sqlite3Stmt, col: c_int) -> i64;
    fn sqlite3_column_double(stmt: *mut Sqlite3Stmt, col: c_int) -> c_double;
}

const SQLITE_TRANSIENT: isize = -1;

pub struct Db {
    handle: *mut Sqlite3,
}

// Guarded by Mutex<ServerWorld>
unsafe impl Send for Db {}

#[derive(Clone, Debug)]
pub struct PilotRow {
    pub pilot_name: String,
    pub email: String,
    pub pass_hash: String,
    pub token: String,
    pub system_id: String,
    pub pos_x: f64,
    pub pos_y: f64,
    pub pos_z: f64,
    pub credits: i64,
    pub fuel: f64,
    pub ship_id: String,
    pub cargo_level: u32,
    pub fuel_level: u32,
    pub warp_level: u32,
    pub docked_station_id: Option<String>,
    pub cargo_json: String,
    pub active_missions_json: String,
    pub autopilot_json: Option<String>,
    pub exploration_json: String,
    pub last_seen_unix: u64,
}

pub struct MarketRow {
    pub station_id: String,
    pub commodity_id: String,
    pub stock: f64,
}

pub struct WarpLaneRow {
    pub lane_id: String,
    pub discovered: bool,
    pub discovered_by: Option<String>,
}

pub struct DiscoveryRow {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub first_discoverer: String,
}

pub struct StationChatRow {
    pub station_id: String,
    pub pilot_name: String,
    pub ship_name: String,
    pub text: String,
    pub ts_unix: u64,
}

pub struct DirectMsgRow {
    pub from_pilot: String,
    pub to_pilot: String,
    pub text: String,
    pub ts_unix: u64,
}

#[derive(Clone)]
pub struct BoardMissionRow {
    pub id: String,
    pub title: String,
    pub kind: String,
    pub origin_station_id: String,
    pub target_station_id: String,
    pub target_system_id: String,
    pub target_station_name: String,
    pub commodity_id: String,
    pub amount: u32,
    pub reward: i64,
    pub time_remaining: f64,
    pub cargo_provided: bool,
}

#[derive(Clone)]
pub struct CompletedMissionRow {
    pub mission_id: String,
    pub pilot_name: String,
    pub title: String,
    pub kind: String,
    pub target_station_id: String,
    pub target_station_name: String,
    pub commodity_id: String,
    pub amount: u32,
    pub reward: i64,
    pub completed_unix: u64,
}

impl Drop for Db {
    fn drop(&mut self) {
        if !self.handle.is_null() {
            unsafe {
                sqlite3_close(self.handle);
            }
        }
    }
}

impl Db {
    pub fn open(path: &Path) -> Result<Self, String> {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let c_path = CString::new(path.to_string_lossy().as_bytes())
            .map_err(|_| "Geçersiz DB yolu".to_string())?;
        let mut handle: *mut Sqlite3 = ptr::null_mut();
        let rc = unsafe { sqlite3_open(c_path.as_ptr(), &mut handle) };
        if rc != SQLITE_OK || handle.is_null() {
            return Err(format!("SQLite açılamadı (kod {})", rc));
        }
        let db = Self { handle };
        db.init_schema()?;
        Ok(db)
    }

    fn last_error(&self) -> String {
        unsafe {
            let p = sqlite3_errmsg(self.handle);
            if p.is_null() {
                "Bilinmeyen SQLite hatası".into()
            } else {
                CStr::from_ptr(p).to_string_lossy().into_owned()
            }
        }
    }

    pub fn exec(&self, sql: &str) -> Result<(), String> {
        let c_sql = CString::new(sql).map_err(|_| "Null byte in SQL".to_string())?;
        let mut errmsg: *mut c_char = ptr::null_mut();
        let rc = unsafe {
            sqlite3_exec(self.handle, c_sql.as_ptr(), ptr::null(), ptr::null_mut(), &mut errmsg)
        };
        if rc != SQLITE_OK {
            let msg = if !errmsg.is_null() {
                let s = unsafe { CStr::from_ptr(errmsg).to_string_lossy().into_owned() };
                unsafe { sqlite3_free(errmsg as *mut c_void) };
                s
            } else {
                self.last_error()
            };
            return Err(msg);
        }
        Ok(())
    }

    fn init_schema(&self) -> Result<(), String> {
        self.exec(
            "PRAGMA journal_mode=WAL;
             PRAGMA synchronous=NORMAL;
             CREATE TABLE IF NOT EXISTS server_meta (
               key TEXT PRIMARY KEY,
               value TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS pilots (
               pilot_name TEXT PRIMARY KEY,
               email TEXT NOT NULL DEFAULT '',
               pass_hash TEXT NOT NULL,
               token TEXT NOT NULL,
               system_id TEXT NOT NULL,
               pos_x REAL NOT NULL,
               pos_y REAL NOT NULL,
               pos_z REAL NOT NULL,
               credits INTEGER NOT NULL,
               fuel REAL NOT NULL,
               ship_id TEXT NOT NULL,
               cargo_level INTEGER NOT NULL,
               fuel_level INTEGER NOT NULL,
               warp_level INTEGER NOT NULL,
               docked_station_id TEXT,
               cargo_json TEXT NOT NULL,
               active_missions_json TEXT NOT NULL,
               autopilot_json TEXT,
               exploration_json TEXT NOT NULL,
               last_seen_unix INTEGER NOT NULL
             );
             CREATE TABLE IF NOT EXISTS markets (
               station_id TEXT NOT NULL,
               commodity_id TEXT NOT NULL,
               stock REAL NOT NULL,
               PRIMARY KEY (station_id, commodity_id)
             );
             CREATE TABLE IF NOT EXISTS warp_lanes (
               lane_id TEXT PRIMARY KEY,
               discovered INTEGER NOT NULL,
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
               cargo_provided INTEGER NOT NULL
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
             );",
        )?;
        // Safe migration for pre-existing DBs created before email column existed
        let _ = self.exec("ALTER TABLE pilots ADD COLUMN email TEXT NOT NULL DEFAULT '';");
        Ok(())
    }

    fn prepare(&self, sql: &str) -> Result<*mut Sqlite3Stmt, String> {
        let c_sql = CString::new(sql).map_err(|_| "Null byte in SQL".to_string())?;
        let mut stmt: *mut Sqlite3Stmt = ptr::null_mut();
        let rc = unsafe {
            sqlite3_prepare_v2(self.handle, c_sql.as_ptr(), -1, &mut stmt, ptr::null_mut())
        };
        if rc != SQLITE_OK || stmt.is_null() {
            return Err(self.last_error());
        }
        Ok(stmt)
    }

    pub fn get_meta(&self, key: &str) -> Option<String> {
        let stmt = self.prepare("SELECT value FROM server_meta WHERE key = ?1").ok()?;
        bind_str(stmt, 1, key);
        let res = unsafe {
            if sqlite3_step(stmt) == SQLITE_ROW {
                col_str(stmt, 0)
            } else {
                None
            }
        };
        unsafe { sqlite3_finalize(stmt) };
        res
    }

    pub fn set_meta(&self, key: &str, value: &str) -> Result<(), String> {
        let stmt = self.prepare("INSERT OR REPLACE INTO server_meta(key, value) VALUES (?1, ?2)")?;
        bind_str(stmt, 1, key);
        bind_str(stmt, 2, value);
        let rc = unsafe { sqlite3_step(stmt) };
        unsafe { sqlite3_finalize(stmt) };
        if rc != SQLITE_DONE {
            return Err(self.last_error());
        }
        Ok(())
    }

    pub fn upsert_pilot(&self, p: &PilotRow) -> Result<(), String> {
        let stmt = self.prepare(
            "INSERT OR REPLACE INTO pilots (
               pilot_name, email, pass_hash, token, system_id, pos_x, pos_y, pos_z,
               credits, fuel, ship_id, cargo_level, fuel_level, warp_level,
               docked_station_id, cargo_json, active_missions_json,
               autopilot_json, exploration_json, last_seen_unix
             ) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20)",
        )?;
        bind_str(stmt, 1, &p.pilot_name);
        bind_str(stmt, 2, &p.email);
        bind_str(stmt, 3, &p.pass_hash);
        bind_str(stmt, 4, &p.token);
        bind_str(stmt, 5, &p.system_id);
        unsafe {
            sqlite3_bind_double(stmt, 6, p.pos_x);
            sqlite3_bind_double(stmt, 7, p.pos_y);
            sqlite3_bind_double(stmt, 8, p.pos_z);
            sqlite3_bind_int64(stmt, 9, p.credits);
            sqlite3_bind_double(stmt, 10, p.fuel);
        }
        bind_str(stmt, 11, &p.ship_id);
        unsafe {
            sqlite3_bind_int64(stmt, 12, p.cargo_level as i64);
            sqlite3_bind_int64(stmt, 13, p.fuel_level as i64);
            sqlite3_bind_int64(stmt, 14, p.warp_level as i64);
        }
        bind_opt_str(stmt, 15, p.docked_station_id.as_deref());
        bind_str(stmt, 16, &p.cargo_json);
        bind_str(stmt, 17, &p.active_missions_json);
        bind_opt_str(stmt, 18, p.autopilot_json.as_deref());
        bind_str(stmt, 19, &p.exploration_json);
        unsafe { sqlite3_bind_int64(stmt, 20, p.last_seen_unix as i64) };
        let rc = unsafe { sqlite3_step(stmt) };
        unsafe { sqlite3_finalize(stmt) };
        if rc != SQLITE_DONE {
            return Err(self.last_error());
        }
        Ok(())
    }

    pub fn load_pilots(&self) -> Vec<PilotRow> {
        let mut out = Vec::new();
        let stmt = match self.prepare(
            "SELECT pilot_name, email, pass_hash, token, system_id, pos_x, pos_y, pos_z,
                    credits, fuel, ship_id, cargo_level, fuel_level, warp_level,
                    docked_station_id, cargo_json, active_missions_json,
                    autopilot_json, exploration_json, last_seen_unix
             FROM pilots",
        ) {
            Ok(s) => s,
            Err(_) => return out,
        };
        unsafe {
            while sqlite3_step(stmt) == SQLITE_ROW {
                out.push(PilotRow {
                    pilot_name: col_str(stmt, 0).unwrap_or_default(),
                    email: col_str(stmt, 1).unwrap_or_default(),
                    pass_hash: col_str(stmt, 2).unwrap_or_default(),
                    token: col_str(stmt, 3).unwrap_or_default(),
                    system_id: col_str(stmt, 4).unwrap_or_else(|| "merkez".into()),
                    pos_x: sqlite3_column_double(stmt, 5),
                    pos_y: sqlite3_column_double(stmt, 6),
                    pos_z: sqlite3_column_double(stmt, 7),
                    credits: sqlite3_column_int64(stmt, 8),
                    fuel: sqlite3_column_double(stmt, 9),
                    ship_id: col_str(stmt, 10).unwrap_or_else(|| "mekik".into()),
                    cargo_level: sqlite3_column_int64(stmt, 11).max(0) as u32,
                    fuel_level: sqlite3_column_int64(stmt, 12).max(0) as u32,
                    warp_level: sqlite3_column_int64(stmt, 13).max(0) as u32,
                    docked_station_id: col_str(stmt, 14),
                    cargo_json: col_str(stmt, 15).unwrap_or_else(|| "[]".into()),
                    active_missions_json: col_str(stmt, 16).unwrap_or_else(|| "[]".into()),
                    autopilot_json: col_str(stmt, 17),
                    exploration_json: col_str(stmt, 18).unwrap_or_else(|| "{}".into()),
                    last_seen_unix: sqlite3_column_int64(stmt, 19).max(0) as u64,
                });
            }
            sqlite3_finalize(stmt);
        }
        out
    }

    pub fn upsert_market(&self, station_id: &str, commodity_id: &str, stock: f64) -> Result<(), String> {
        let stmt = self.prepare(
            "INSERT OR REPLACE INTO markets(station_id, commodity_id, stock) VALUES (?1, ?2, ?3)",
        )?;
        bind_str(stmt, 1, station_id);
        bind_str(stmt, 2, commodity_id);
        unsafe { sqlite3_bind_double(stmt, 3, stock) };
        let rc = unsafe { sqlite3_step(stmt) };
        unsafe { sqlite3_finalize(stmt) };
        if rc != SQLITE_DONE {
            return Err(self.last_error());
        }
        Ok(())
    }

    pub fn load_markets(&self) -> Vec<MarketRow> {
        let mut out = Vec::new();
        let stmt = match self.prepare("SELECT station_id, commodity_id, stock FROM markets") {
            Ok(s) => s,
            Err(_) => return out,
        };
        unsafe {
            while sqlite3_step(stmt) == SQLITE_ROW {
                out.push(MarketRow {
                    station_id: col_str(stmt, 0).unwrap_or_default(),
                    commodity_id: col_str(stmt, 1).unwrap_or_default(),
                    stock: sqlite3_column_double(stmt, 2),
                });
            }
            sqlite3_finalize(stmt);
        }
        out
    }

    pub fn upsert_warp_lane(&self, lane_id: &str, discovered: bool, discovered_by: Option<&str>) -> Result<(), String> {
        let stmt = self.prepare(
            "INSERT OR REPLACE INTO warp_lanes(lane_id, discovered, discovered_by) VALUES (?1, ?2, ?3)",
        )?;
        bind_str(stmt, 1, lane_id);
        unsafe { sqlite3_bind_int64(stmt, 2, if discovered { 1 } else { 0 }) };
        bind_opt_str(stmt, 3, discovered_by);
        let rc = unsafe { sqlite3_step(stmt) };
        unsafe { sqlite3_finalize(stmt) };
        if rc != SQLITE_DONE {
            return Err(self.last_error());
        }
        Ok(())
    }

    pub fn load_warp_lanes(&self) -> Vec<WarpLaneRow> {
        let mut out = Vec::new();
        let stmt = match self.prepare("SELECT lane_id, discovered, discovered_by FROM warp_lanes") {
            Ok(s) => s,
            Err(_) => return out,
        };
        unsafe {
            while sqlite3_step(stmt) == SQLITE_ROW {
                out.push(WarpLaneRow {
                    lane_id: col_str(stmt, 0).unwrap_or_default(),
                    discovered: sqlite3_column_int64(stmt, 1) != 0,
                    discovered_by: col_str(stmt, 2),
                });
            }
            sqlite3_finalize(stmt);
        }
        out
    }

    pub fn upsert_discovery(&self, id: &str, name: &str, kind: &str, first_discoverer: &str) -> Result<(), String> {
        let stmt = self.prepare(
            "INSERT OR REPLACE INTO shared_discoveries(discovery_id, name, kind, first_discoverer) VALUES (?1, ?2, ?3, ?4)",
        )?;
        bind_str(stmt, 1, id);
        bind_str(stmt, 2, name);
        bind_str(stmt, 3, kind);
        bind_str(stmt, 4, first_discoverer);
        let rc = unsafe { sqlite3_step(stmt) };
        unsafe { sqlite3_finalize(stmt) };
        if rc != SQLITE_DONE {
            return Err(self.last_error());
        }
        Ok(())
    }

    pub fn load_discoveries(&self) -> Vec<DiscoveryRow> {
        let mut out = Vec::new();
        let stmt = match self.prepare("SELECT discovery_id, name, kind, first_discoverer FROM shared_discoveries") {
            Ok(s) => s,
            Err(_) => return out,
        };
        unsafe {
            while sqlite3_step(stmt) == SQLITE_ROW {
                out.push(DiscoveryRow {
                    id: col_str(stmt, 0).unwrap_or_default(),
                    name: col_str(stmt, 1).unwrap_or_default(),
                    kind: col_str(stmt, 2).unwrap_or_default(),
                    first_discoverer: col_str(stmt, 3).unwrap_or_default(),
                });
            }
            sqlite3_finalize(stmt);
        }
        out
    }

    pub fn insert_station_chat(&self, station_id: &str, pilot_name: &str, ship_name: &str, text: &str, ts_unix: u64) -> Result<(), String> {
        let stmt = self.prepare(
            "INSERT INTO station_chat(station_id, pilot_name, ship_name, text, ts_unix) VALUES (?1,?2,?3,?4,?5)",
        )?;
        bind_str(stmt, 1, station_id);
        bind_str(stmt, 2, pilot_name);
        bind_str(stmt, 3, ship_name);
        bind_str(stmt, 4, text);
        unsafe { sqlite3_bind_int64(stmt, 5, ts_unix as i64) };
        let rc = unsafe { sqlite3_step(stmt) };
        unsafe { sqlite3_finalize(stmt) };
        if rc != SQLITE_DONE {
            return Err(self.last_error());
        }
        Ok(())
    }

    pub fn load_station_chat(&self) -> Vec<StationChatRow> {
        let mut out = Vec::new();
        let stmt = match self.prepare(
            "SELECT station_id, pilot_name, ship_name, text, ts_unix FROM station_chat ORDER BY id DESC LIMIT 300",
        ) {
            Ok(s) => s,
            Err(_) => return out,
        };
        unsafe {
            while sqlite3_step(stmt) == SQLITE_ROW {
                out.push(StationChatRow {
                    station_id: col_str(stmt, 0).unwrap_or_default(),
                    pilot_name: col_str(stmt, 1).unwrap_or_default(),
                    ship_name: col_str(stmt, 2).unwrap_or_default(),
                    text: col_str(stmt, 3).unwrap_or_default(),
                    ts_unix: sqlite3_column_int64(stmt, 4).max(0) as u64,
                });
            }
            sqlite3_finalize(stmt);
        }
        out.reverse();
        out
    }

    pub fn insert_direct_msg(&self, from_pilot: &str, to_pilot: &str, text: &str, ts_unix: u64) -> Result<(), String> {
        let stmt = self.prepare(
            "INSERT INTO direct_messages(from_pilot, to_pilot, text, ts_unix) VALUES (?1,?2,?3,?4)",
        )?;
        bind_str(stmt, 1, from_pilot);
        bind_str(stmt, 2, to_pilot);
        bind_str(stmt, 3, text);
        unsafe { sqlite3_bind_int64(stmt, 4, ts_unix as i64) };
        let rc = unsafe { sqlite3_step(stmt) };
        unsafe { sqlite3_finalize(stmt) };
        if rc != SQLITE_DONE {
            return Err(self.last_error());
        }
        Ok(())
    }

    pub fn load_direct_msgs(&self) -> Vec<DirectMsgRow> {
        let mut out = Vec::new();
        let stmt = match self.prepare(
            "SELECT from_pilot, to_pilot, text, ts_unix FROM direct_messages ORDER BY id DESC LIMIT 300",
        ) {
            Ok(s) => s,
            Err(_) => return out,
        };
        unsafe {
            while sqlite3_step(stmt) == SQLITE_ROW {
                out.push(DirectMsgRow {
                    from_pilot: col_str(stmt, 0).unwrap_or_default(),
                    to_pilot: col_str(stmt, 1).unwrap_or_default(),
                    text: col_str(stmt, 2).unwrap_or_default(),
                    ts_unix: sqlite3_column_int64(stmt, 3).max(0) as u64,
                });
            }
            sqlite3_finalize(stmt);
        }
        out.reverse();
        out
    }

    pub fn replace_board_missions(&self, rows: &[BoardMissionRow]) -> Result<(), String> {
        self.exec("DELETE FROM board_missions;")?;
        for r in rows {
            let stmt = self.prepare(
                "INSERT OR REPLACE INTO board_missions(
                  id, title, kind, origin_station_id, target_station_id, target_system_id,
                  target_station_name, commodity_id, amount, reward, time_remaining, cargo_provided
                ) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)",
            )?;
            bind_str(stmt, 1, &r.id);
            bind_str(stmt, 2, &r.title);
            bind_str(stmt, 3, &r.kind);
            bind_str(stmt, 4, &r.origin_station_id);
            bind_str(stmt, 5, &r.target_station_id);
            bind_str(stmt, 6, &r.target_system_id);
            bind_str(stmt, 7, &r.target_station_name);
            bind_str(stmt, 8, &r.commodity_id);
            unsafe {
                sqlite3_bind_int64(stmt, 9, r.amount as i64);
                sqlite3_bind_int64(stmt, 10, r.reward);
                sqlite3_bind_double(stmt, 11, r.time_remaining);
                sqlite3_bind_int64(stmt, 12, if r.cargo_provided { 1 } else { 0 });
            }
            let rc = unsafe { sqlite3_step(stmt) };
            unsafe { sqlite3_finalize(stmt) };
            if rc != SQLITE_DONE {
                return Err(self.last_error());
            }
        }
        Ok(())
    }

    pub fn load_board_missions(&self) -> Vec<BoardMissionRow> {
        let mut out = Vec::new();
        let stmt = match self.prepare(
            "SELECT id, title, kind, origin_station_id, target_station_id, target_system_id,
                    target_station_name, commodity_id, amount, reward, time_remaining, cargo_provided
             FROM board_missions",
        ) {
            Ok(s) => s,
            Err(_) => return out,
        };
        unsafe {
            while sqlite3_step(stmt) == SQLITE_ROW {
                out.push(BoardMissionRow {
                    id: col_str(stmt, 0).unwrap_or_default(),
                    title: col_str(stmt, 1).unwrap_or_default(),
                    kind: col_str(stmt, 2).unwrap_or_default(),
                    origin_station_id: col_str(stmt, 3).unwrap_or_default(),
                    target_station_id: col_str(stmt, 4).unwrap_or_default(),
                    target_system_id: col_str(stmt, 5).unwrap_or_default(),
                    target_station_name: col_str(stmt, 6).unwrap_or_default(),
                    commodity_id: col_str(stmt, 7).unwrap_or_default(),
                    amount: sqlite3_column_int64(stmt, 8).max(1) as u32,
                    reward: sqlite3_column_int64(stmt, 9),
                    time_remaining: sqlite3_column_double(stmt, 10),
                    cargo_provided: sqlite3_column_int64(stmt, 11) != 0,
                });
            }
            sqlite3_finalize(stmt);
        }
        out
    }

    pub fn insert_completed_mission(&self, r: &CompletedMissionRow) -> Result<(), String> {
        let stmt = self.prepare(
            "INSERT INTO completed_missions(
               mission_id, pilot_name, title, kind, target_station_id, target_station_name,
               commodity_id, amount, reward, completed_unix
             ) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
        )?;
        bind_str(stmt, 1, &r.mission_id);
        bind_str(stmt, 2, &r.pilot_name);
        bind_str(stmt, 3, &r.title);
        bind_str(stmt, 4, &r.kind);
        bind_str(stmt, 5, &r.target_station_id);
        bind_str(stmt, 6, &r.target_station_name);
        bind_str(stmt, 7, &r.commodity_id);
        unsafe {
            sqlite3_bind_int64(stmt, 8, r.amount as i64);
            sqlite3_bind_int64(stmt, 9, r.reward);
            sqlite3_bind_int64(stmt, 10, r.completed_unix as i64);
        }
        let rc = unsafe { sqlite3_step(stmt) };
        unsafe { sqlite3_finalize(stmt) };
        if rc != SQLITE_DONE {
            return Err(self.last_error());
        }
        Ok(())
    }

    pub fn load_completed_missions(&self) -> Vec<CompletedMissionRow> {
        let mut out = Vec::new();
        let stmt = match self.prepare(
            "SELECT mission_id, pilot_name, title, kind, target_station_id, target_station_name,
                    commodity_id, amount, reward, completed_unix
             FROM completed_missions ORDER BY id DESC LIMIT 100",
        ) {
            Ok(s) => s,
            Err(_) => return out,
        };
        unsafe {
            while sqlite3_step(stmt) == SQLITE_ROW {
                out.push(CompletedMissionRow {
                    mission_id: col_str(stmt, 0).unwrap_or_default(),
                    pilot_name: col_str(stmt, 1).unwrap_or_default(),
                    title: col_str(stmt, 2).unwrap_or_default(),
                    kind: col_str(stmt, 3).unwrap_or_default(),
                    target_station_id: col_str(stmt, 4).unwrap_or_default(),
                    target_station_name: col_str(stmt, 5).unwrap_or_default(),
                    commodity_id: col_str(stmt, 6).unwrap_or_default(),
                    amount: sqlite3_column_int64(stmt, 7).max(1) as u32,
                    reward: sqlite3_column_int64(stmt, 8),
                    completed_unix: sqlite3_column_int64(stmt, 9).max(0) as u64,
                });
            }
            sqlite3_finalize(stmt);
        }
        out
    }
}

fn bind_str(stmt: *mut Sqlite3Stmt, idx: c_int, s: &str) {
    unsafe {
        sqlite3_bind_text(
            stmt,
            idx,
            s.as_ptr() as *const c_char,
            s.len() as c_int,
            SQLITE_TRANSIENT,
        );
    }
}

fn bind_opt_str(stmt: *mut Sqlite3Stmt, idx: c_int, s: Option<&str>) {
    match s {
        Some(v) => bind_str(stmt, idx, v),
        None => unsafe {
            sqlite3_bind_null(stmt, idx);
        },
    }
}

unsafe fn col_str(stmt: *mut Sqlite3Stmt, col: c_int) -> Option<String> {
    if sqlite3_column_type(stmt, col) == SQLITE_NULL {
        return None;
    }
    let ptr = sqlite3_column_text(stmt, col);
    if ptr.is_null() {
        return None;
    }
    let len = sqlite3_column_bytes(stmt, col).max(0) as usize;
    let slice = std::slice::from_raw_parts(ptr, len);
    Some(String::from_utf8_lossy(slice).into_owned())
}
