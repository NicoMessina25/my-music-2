mod backup;
mod commands;
mod db;
mod error;
mod export;
mod model;
mod repo;
mod utils;

use std::{path::PathBuf, sync::Mutex};
use tauri::{Manager, RunEvent};

use crate::backup::BackupResult::{Created, Duplicated, Skipped};

pub struct BackupDir(pub PathBuf);

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init()) // si la plantilla lo trae, dejalo
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;

            let db_name = if cfg!(debug_assertions) {
                "mymusic-dev.db"
            } else {
                "mymusic.db"
            };

            let backup_dir_name = if cfg!(debug_assertions) {
                "backups-dev"
            } else {
                "backups"
            };

            let conn = db::open(&dir.join(db_name))?;

            app.manage(db::Db(Mutex::new(conn)));
            app.manage(BackupDir(dir.join(backup_dir_name)));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::artist::list_artists,
            commands::artist::update_artist,
            commands::song::list_songs,
            commands::song::create_song,
            commands::song::update_song,
            commands::song::get_song,
            commands::song::archive_song,
            commands::song::restore_song,
            commands::export::export_songs_csv,
        ])
        .build(tauri::generate_context!())
        .expect("error while running tauri application")
        .run(|handle, event| {
            if let RunEvent::Exit = event {
                let db = handle.state::<db::Db>();
                let dir = handle.state::<BackupDir>();

                let Ok(conn) = db.conn() else {
                    eprintln!("Fallo al recuperar conexión");
                    return;
                };
                let result = backup::backup(&conn, &dir.0);

                match result {
                    Ok(Created) => println!("Backup creado correctamente."),
                    Ok(Duplicated) => println!("Backup igual al existente."),
                    Ok(Skipped) => println!("Backup estaba creado."),
                    Err(e) => eprintln!("{e}"),
                }
            }
        });
}
