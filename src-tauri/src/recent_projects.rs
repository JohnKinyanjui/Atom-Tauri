use rusqlite::{params, Connection};
use serde::Serialize;
use std::{
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

use crate::{error, AppError};

const MAX_RECENT_PROJECTS: usize = 12;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecentProjectDto {
    pub name: String,
    pub path: String,
    pub last_opened: i64,
}

fn connect(database_path: &Path) -> Result<Connection, AppError> {
    let connection = Connection::open(database_path)
        .map_err(|source| error("RECENT_PROJECTS_OPEN_FAILED", source))?;
    connection
        .execute_batch(
            "PRAGMA journal_mode=WAL;
             PRAGMA busy_timeout=2000;
             CREATE TABLE IF NOT EXISTS recent_projects (
               path TEXT PRIMARY KEY NOT NULL,
               name TEXT NOT NULL,
               last_opened INTEGER NOT NULL
             );",
        )
        .map_err(|source| error("RECENT_PROJECTS_SCHEMA_FAILED", source))?;
    Ok(connection)
}

pub fn record(database_path: &Path, project_path: &Path) -> Result<(), AppError> {
    let canonical = project_path
        .canonicalize()
        .map_err(|source| error("PATH_NOT_FOUND", source))?;
    let name = canonical
        .file_name()
        .unwrap_or(canonical.as_os_str())
        .to_string_lossy()
        .into_owned();
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|source| error("CLOCK_ERROR", source))?
        .as_secs() as i64;
    let connection = connect(database_path)?;
    connection
        .execute(
            "INSERT INTO recent_projects(path, name, last_opened) VALUES (?1, ?2, ?3)
             ON CONFLICT(path) DO UPDATE SET name=excluded.name, last_opened=excluded.last_opened",
            params![canonical.to_string_lossy(), name, timestamp],
        )
        .map_err(|source| error("RECENT_PROJECTS_WRITE_FAILED", source))?;
    connection
        .execute(
            "DELETE FROM recent_projects WHERE path NOT IN (
               SELECT path FROM recent_projects ORDER BY last_opened DESC LIMIT ?1
             )",
            params![MAX_RECENT_PROJECTS as i64],
        )
        .map_err(|source| error("RECENT_PROJECTS_PRUNE_FAILED", source))?;
    Ok(())
}

pub fn list(database_path: &Path) -> Result<Vec<RecentProjectDto>, AppError> {
    let connection = connect(database_path)?;
    let mut statement = connection
        .prepare("SELECT name, path, last_opened FROM recent_projects ORDER BY last_opened DESC LIMIT ?1")
        .map_err(|source| error("RECENT_PROJECTS_READ_FAILED", source))?;
    let rows = statement
        .query_map(params![MAX_RECENT_PROJECTS as i64], |row| {
            Ok(RecentProjectDto {
                name: row.get(0)?,
                path: row.get(1)?,
                last_opened: row.get(2)?,
            })
        })
        .map_err(|source| error("RECENT_PROJECTS_READ_FAILED", source))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|source| error("RECENT_PROJECTS_READ_FAILED", source))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_and_orders_recent_projects() {
        let root = std::env::temp_dir().join(format!("atom-recents-{}", std::process::id()));
        let first = root.join("first");
        let second = root.join("second");
        std::fs::create_dir_all(&first).unwrap();
        std::fs::create_dir_all(&second).unwrap();
        let database = root.join("recents.sqlite3");

        record(&database, &first).unwrap();
        std::thread::sleep(std::time::Duration::from_secs(1));
        record(&database, &second).unwrap();

        let projects = list(&database).unwrap();
        assert_eq!(projects.len(), 2);
        assert_eq!(projects[0].name, "second");
        assert_eq!(projects[1].name, "first");

        std::fs::remove_dir_all(root).unwrap();
    }
}
