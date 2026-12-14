use std::ffi::{CStr, CString};
use std::fs;
use std::os::raw::{c_char, c_int, c_void};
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
const SQLITE_TRANSIENT: isize = -1;

#[link(name = "sqlite3")]
extern "C" {
    fn sqlite3_open(filename: *const c_char, pp_db: *mut *mut Sqlite3) -> c_int;
    fn sqlite3_close(db: *mut Sqlite3) -> c_int;
    fn sqlite3_exec(
        db: *mut Sqlite3,
        sql: *const c_char,
        callback: Option<extern "C" fn(*mut c_void, c_int, *mut *mut c_char, *mut *mut c_char) -> c_int>,
        arg: *mut c_void,
        errmsg: *mut *mut c_char,
    ) -> c_int;
    fn sqlite3_free(ptr: *mut c_void);
    fn sqlite3_prepare_v2(
        db: *mut Sqlite3,
        z_sql: *const c_char,
        n_byte: c_int,
        pp_stmt: *mut *mut Sqlite3Stmt,
        pz_tail: *mut *const c_char,
    ) -> c_int;
    fn sqlite3_bind_text(
        stmt: *mut Sqlite3Stmt,
        idx: c_int,
        val: *const c_char,
        n: c_int,
        destructor: isize,
    ) -> c_int;
    fn sqlite3_bind_int(stmt: *mut Sqlite3Stmt, idx: c_int, val: c_int) -> c_int;
    fn sqlite3_step(stmt: *mut Sqlite3Stmt) -> c_int;
    fn sqlite3_column_text(stmt: *mut Sqlite3Stmt, col: c_int) -> *const u8;
    fn sqlite3_finalize(stmt: *mut Sqlite3Stmt) -> c_int;
}

#[derive(Debug, Clone)]
pub struct MemoryHit {
    pub title: String,
    pub body: String,
}

struct DbHandle(*mut Sqlite3);

impl DbHandle {
    fn open(path: &str) -> Result<Self, String> {
        if path != ":memory:" {
            if let Some(parent) = Path::new(path).parent() {
                if !parent.as_os_str().is_empty() {
                    let _ = fs::create_dir_all(parent);
                }
            }
        }
        let c_path = CString::new(path).map_err(|e| format!("Invalid db_path: {e}"))?;
        let mut db: *mut Sqlite3 = ptr::null_mut();
        let rc = unsafe { sqlite3_open(c_path.as_ptr(), &mut db) };
        if rc != SQLITE_OK || db.is_null() {
            if !db.is_null() {
                unsafe { sqlite3_close(db) };
            }
            return Err(format!("sqlite3_open failed (rc={rc}) for '{path}'"));
        }
        Ok(Self(db))
    }

    fn exec(&self, sql: &str) -> Result<(), String> {
        let c_sql = CString::new(sql).map_err(|e| format!("Invalid SQL: {e}"))?;
        let mut err_ptr: *mut c_char = ptr::null_mut();
        let rc = unsafe { sqlite3_exec(self.0, c_sql.as_ptr(), None, ptr::null_mut(), &mut err_ptr) };
        if rc != SQLITE_OK {
            let msg = if !err_ptr.is_null() {
                let s = unsafe { CStr::from_ptr(err_ptr).to_string_lossy().into_owned() };
                unsafe { sqlite3_free(err_ptr as *mut c_void) };
                s
            } else {
                format!("sqlite3_exec failed with rc={rc}")
            };
            return Err(msg);
        }
        Ok(())
    }
}

impl Drop for DbHandle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { sqlite3_close(self.0) };
        }
    }
}

fn validate_table_ident(table: &str) -> Result<(), String> {
    if table.is_empty() || !table.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Err(format!("Invalid SQLite table identifier '{table}'"));
    }
    Ok(())
}

/// Ensures the FTS5 virtual table exists and seeds default offline support articles if empty.
pub fn seed_default_support_kb(db_path: &str, table: &str) -> Result<(), String> {
    validate_table_ident(table)?;
    let db = DbHandle::open(db_path)?;
    db.exec(&format!(
        "CREATE VIRTUAL TABLE IF NOT EXISTS {table} USING fts5(title, body);"
    ))?;

    // Check if empty
    let count_sql = CString::new(format!("SELECT count(*) FROM {table};")).unwrap();
    let mut stmt: *mut Sqlite3Stmt = ptr::null_mut();
    let mut is_empty = false;
    unsafe {
        if sqlite3_prepare_v2(db.0, count_sql.as_ptr(), -1, &mut stmt, ptr::null_mut()) == SQLITE_OK {
            if sqlite3_step(stmt) == SQLITE_ROW {
                let ptr_txt = sqlite3_column_text(stmt, 0);
                if !ptr_txt.is_null() {
                    let s = CStr::from_ptr(ptr_txt as *const c_char).to_string_lossy();
                    is_empty = s.trim() == "0";
                }
            }
            sqlite3_finalize(stmt);
        }
    }

    if is_empty {
        db.exec(&format!(
            "INSERT INTO {table}(title, body) VALUES \
             ('Order Status Lookup', 'Orders with prefix ORD- are tracked locally via lookup_order. Standard shipping takes 3-5 business days.'), \
             ('Hardware Warranty Policy', 'Devices are covered under a 365-day hardware warranty. Use check_warranty(serial, days_since_purchase) to verify eligibility.'), \
             ('Offline Troubleshooting Guide', 'For device crash or firmware error codes, advise power cycling and collecting diagnostic logs locally.');"
        ))?;
    }
    Ok(())
}

/// Queries the local SQLite FTS5 table using sanitized keywords (zero SQL injection risk).
pub fn query_fts5(db_path: &str, table: &str, query: &str, top_k: usize) -> Result<Vec<MemoryHit>, String> {
    validate_table_ident(table)?;
    let fts_terms: Vec<String> = query
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| w.len() >= 3)
        .take(8)
        .map(|w| w.to_ascii_lowercase())
        .collect();

    if fts_terms.is_empty() {
        return Ok(Vec::new());
    }
    let match_expr = fts_terms.join(" OR ");

    let db = DbHandle::open(db_path)?;
    let sql = CString::new(format!(
        "SELECT title, body FROM {table} WHERE {table} MATCH ?1 ORDER BY bm25({table}) LIMIT ?2;"
    ))
    .map_err(|e| format!("Invalid FTS5 query: {e}"))?;

    let mut stmt: *mut Sqlite3Stmt = ptr::null_mut();
    let rc = unsafe { sqlite3_prepare_v2(db.0, sql.as_ptr(), -1, &mut stmt, ptr::null_mut()) };
    if rc != SQLITE_OK || stmt.is_null() {
        return Err(format!("Failed to prepare FTS5 query (rc={rc})"));
    }

    let c_match = CString::new(match_expr).unwrap();
    unsafe {
        sqlite3_bind_text(stmt, 1, c_match.as_ptr(), -1, SQLITE_TRANSIENT);
        sqlite3_bind_int(stmt, 2, top_k as c_int);
    }

    let mut hits = Vec::new();
    unsafe {
        while sqlite3_step(stmt) == SQLITE_ROW {
            let t_ptr = sqlite3_column_text(stmt, 0);
            let b_ptr = sqlite3_column_text(stmt, 1);
            let title = if !t_ptr.is_null() {
                CStr::from_ptr(t_ptr as *const c_char).to_string_lossy().into_owned()
            } else {
                String::new()
            };
            let body = if !b_ptr.is_null() {
                CStr::from_ptr(b_ptr as *const c_char).to_string_lossy().into_owned()
            } else {
                String::new()
            };
            hits.push(MemoryHit { title, body });
        }
        sqlite3_finalize(stmt);
    }

    Ok(hits)
}
