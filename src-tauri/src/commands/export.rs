use tauri::Manager;
use tauri::State;

use crate::export;
use crate::repo;
use crate::{db::Db, error::AppResult};

#[tauri::command]
pub fn export_songs_csv(app: tauri::AppHandle, db: State<'_, Db>) -> AppResult<String> {
    let dir = app
        .path()
        .download_dir()
        .map_err(|e| std::io::Error::other(e.to_string()))?;

    let songs = repo::song::list(&*db.conn()?, true)?;

    let path = export::export_csv(&songs, dir.as_path())?;

    Ok(path.display().to_string())
}
