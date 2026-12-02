//! Holder-owned hosting state and immutable decisions. The caller serializes
//! policy changes with HTTP and SSH through the existing root authorization gate.
use super::*;
use crate::protocol::{HostingChange, HostingDelegations, HostingReply, HostingRequest, HostingSettings};
use rusqlite::{params, Connection, OpenFlags, OptionalExtension};

fn db_error(error: rusqlite::Error) -> String { format!("hosting database: {error}") }
fn path(root: &Path) -> PathBuf { root.join(".wasm-git-hosting.sqlite3") }
fn open(root: &Path, writing: bool) -> Result<Option<Connection>, String> {
    let file = path(root);
    if !file.try_exists().map_err(|e| e.to_string())? {
        if !writing { return Ok(None); }
        let mut options = fs::OpenOptions::new(); options.write(true).create_new(true);
        #[cfg(unix)] { use std::os::unix::fs::OpenOptionsExt; options.mode(0o600); }
        options.open(&file).map_err(|e|e.to_string())?.sync_all().map_err(|e|e.to_string())?;
        crate::output::sync_directory(root)?;
    }
    let flags = if writing { OpenFlags::SQLITE_OPEN_READ_WRITE } else { OpenFlags::SQLITE_OPEN_READ_ONLY };
    let conn = Connection::open_with_flags(real_path(&file, false)?, flags | OpenFlags::SQLITE_OPEN_NOFOLLOW).map_err(db_error)?;
    conn.execute_batch("PRAGMA trusted_schema=OFF;").map_err(db_error)?;
    if writing {
        conn.execute_batch("PRAGMA synchronous=FULL;
          BEGIN IMMEDIATE;
          CREATE TABLE IF NOT EXISTS repository_settings(repository TEXT PRIMARY KEY, value BLOB NOT NULL);
          CREATE TABLE IF NOT EXISTS repository_delegation(repository TEXT PRIMARY KEY, value BLOB NOT NULL);
          CREATE TABLE IF NOT EXISTS hosting_operation(id TEXT PRIMARY KEY, reply BLOB NOT NULL);
          COMMIT;").map_err(db_error)?;
    }
    Ok(Some(conn))
}
fn read(conn: &Connection, repository: &str) -> Result<HostingSettings,String> {
    let bytes: Option<Vec<u8>> = conn.query_row("SELECT value FROM repository_settings WHERE repository=?1", [repository], |row| row.get(0)).optional().map_err(db_error)?;
    let value: HostingSettings = match bytes { Some(bytes) => crate::binary::decode(&bytes)?, None => HostingSettings::default() };
    value.validate()?; Ok(value)
}
pub(super) fn current(root: &Path, repository: &str) -> Result<HostingSettings, String> {
    match open(root, false)? { Some(conn) => read(&conn, repository), None => Ok(HostingSettings::default()) }
}
fn read_delegations(conn: &Connection, repository: &str) -> Result<HostingDelegations,String> {
    let exists: bool = conn.query_row("SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type='table' AND name='repository_delegation')", [], |r|r.get(0)).map_err(db_error)?;
    if !exists { return Ok(HostingDelegations::default()); }
    let value: Option<Vec<u8>> = conn.query_row("SELECT value FROM repository_delegation WHERE repository=?1",[repository],|r|r.get(0)).optional().map_err(db_error)?;
    let grants: HostingDelegations = match value { Some(bytes) => crate::binary::decode(&bytes)?, None => HostingDelegations::default() };
    grants.validate(repository)?;
    Ok(grants)
}
pub(super) fn delegations(root: &Path, repository: &str) -> Result<HostingDelegations,String> {
    match open(root,false)? { Some(conn) => read_delegations(&conn, repository), None => Ok(HostingDelegations::default()) }
}
pub(super) fn decide(root: &Path, request: &HostingRequest, action: impl FnOnce(HostingSettings,HostingDelegations)->Result<HostingReply,String>) -> Result<HostingReply,String> {
    let mut conn = open(root, true)?.ok_or("missing hosting database")?;
    let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(db_error)?;
    let prior: Option<Vec<u8>> = tx.query_row("SELECT reply FROM hosting_operation WHERE id=?1", [&request.operation_id], |row|row.get(0)).optional().map_err(db_error)?;
    if let Some(bytes) = prior { let reply: HostingReply = crate::binary::decode(&bytes)?; reply.validate_for(request)?; return Ok(reply); }
    let reply = action(read(&tx, &request.repository)?,read_delegations(&tx,&request.repository)?)?;
    reply.validate_for(request)?;
    if reply.outcome != crate::protocol::HostingOutcome::Pending {
        if let Some(settings) = &reply.settings {
            if let HostingChange::Delegate(grants) = &request.change {
                tx.execute("INSERT INTO repository_delegation(repository,value) VALUES(?1,?2) ON CONFLICT(repository) DO UPDATE SET value=excluded.value",
                    params![request.repository, crate::binary::encode(grants)?]).map_err(db_error)?;
            }
            tx.execute("INSERT INTO repository_settings(repository,value) VALUES(?1,?2) ON CONFLICT(repository) DO UPDATE SET value=excluded.value",
                params![request.repository, crate::binary::encode(settings)?]).map_err(db_error)?;
        }
        tx.execute("INSERT INTO hosting_operation(id,reply) VALUES(?1,?2)", params![request.operation_id,crate::binary::encode(&reply)?]).map_err(db_error)?;
    }
    tx.commit().map_err(db_error)?;
    Ok(reply)
}
