use std::{
    fs::OpenOptions,
    io::Write,
    path::{Path, PathBuf},
};

use serde::Serialize;

use crate::{
    error::AppResult,
    model::song::SongView,
    utils::{date_to_iso, get_timestamp},
};

#[derive(Serialize)]
struct SongCsvRow {
    title: String,
    artists: String,
    album: Option<String>,
    release_date: Option<String>,
    duration_ms: Option<i64>,
    notes: Option<String>,
    created_at: String,
    archived_at: Option<String>,
}

impl From<&SongView> for SongCsvRow {
    fn from(s: &SongView) -> Self {
        Self {
            album: s.album.clone(),
            archived_at: s.archived_at.as_deref().map(date_to_iso),
            artists: s
                .artists
                .iter()
                .map(|a| a.name.as_str())
                .collect::<Vec<_>>()
                .join(" || "),
            created_at: date_to_iso(&s.created_at),
            duration_ms: s.duration_ms,
            notes: s.notes.clone(),
            release_date: s.release_date.clone(),
            title: s.title.clone(),
        }
    }
}

fn write_songs_csv<W: Write>(songs: &[SongView], out: W) -> AppResult<()> {
    let mut writer = csv::Writer::from_writer(out);

    for song_row in songs.iter().map(SongCsvRow::from) {
        writer.serialize(song_row).map_err(std::io::Error::from)?;
    }

    writer.flush()?;

    Ok(())
}

pub fn export_csv(songs: &[SongView], dir: &Path) -> AppResult<PathBuf> {
    let timestamp: String = get_timestamp();
    let file_name = format!("mymusic-canciones-{timestamp}.csv");
    let path = dir.join(file_name);

    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)?;
    file.write_all(b"\xEF\xBB\xBF")?;
    write_songs_csv(songs, file)?;

    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::AppError;
    use crate::model::artist::ArtistRef;
    use std::fs;
    use tempfile::TempDir;

    const HEADER: &str =
        "title,artists,album,release_date,duration_ms,notes,created_at,archived_at\n";

    /// Canción con lo mínimo; el resto se completa con struct update.
    fn song(title: &str, artists: &[&str]) -> SongView {
        SongView {
            id: 1,
            title: title.to_string(),
            artists: artists
                .iter()
                .enumerate()
                .map(|(i, name)| ArtistRef {
                    id: i as i64 + 1,
                    name: name.to_string(),
                })
                .collect(),
            album: None,
            release_date: None,
            duration_ms: None,
            notes: None,
            created_at: "2020-01-01 00:00:00".to_string(),
            archived_at: None,
        }
    }

    fn csv_of(songs: &[SongView]) -> String {
        let mut out = Vec::new();
        write_songs_csv(songs, &mut out).unwrap();
        String::from_utf8(out).unwrap()
    }

    // ───────────── write_songs_csv ─────────────

    #[test]
    fn writes_header_and_every_field() {
        let songs = [SongView {
            album: Some("Disco".to_string()),
            release_date: Some("2020-05".to_string()),
            duration_ms: Some(215000),
            notes: Some("nota".to_string()),
            ..song("Tema", &["Uno"])
        }];

        let result = csv_of(&songs);

        assert_eq!(
            result,
            format!("{HEADER}Tema,Uno,Disco,2020-05,215000,nota,2020-01-01T00:00:00Z,\n")
        );
    }

    #[test]
    fn missing_values_are_empty_cells() {
        let result = csv_of(&[song("Tema", &["Uno"])]);

        assert_eq!(
            result,
            format!("{HEADER}Tema,Uno,,,,,2020-01-01T00:00:00Z,\n")
        );
    }

    #[test]
    fn artists_are_joined_in_order_with_double_pipe() {
        let result = csv_of(&[song("Tema", &["Uno", "Dos", "Tres"])]);

        assert_eq!(
            result,
            format!("{HEADER}Tema,Uno || Dos || Tres,,,,,2020-01-01T00:00:00Z,\n")
        );
    }

    #[test]
    fn archived_songs_are_included_with_their_date() {
        let songs = [
            song("Activa", &["Uno"]),
            SongView {
                archived_at: Some("2021-02-03 04:05:06".to_string()),
                ..song("Archivada", &["Dos"])
            },
        ];

        let result = csv_of(&songs);

        assert_eq!(
            result,
            format!(
                "{HEADER}Activa,Uno,,,,,2020-01-01T00:00:00Z,\n\
                 Archivada,Dos,,,,,2020-01-01T00:00:00Z,2021-02-03T04:05:06Z\n"
            )
        );
    }

    #[test]
    fn dates_are_exported_as_iso_utc() {
        // En la base: UTC sin marca ("AAAA-MM-DD HH:MM:SS").
        let songs = [SongView {
            created_at: "2026-11-29 12:34:56".to_string(),
            archived_at: Some("2026-11-30 23:59:59".to_string()),
            ..song("Tema", &["Uno"])
        }];

        let result = csv_of(&songs);

        assert_eq!(
            result,
            format!("{HEADER}Tema,Uno,,,,,2026-11-29T12:34:56Z,2026-11-30T23:59:59Z\n")
        );
    }

    #[test]
    fn values_with_commas_quotes_or_newlines_are_quoted() {
        let songs = [SongView {
            notes: Some("línea 1\nlínea 2".to_string()),
            ..song("Hola, \"mundo\"", &["Jay-Z", "AC/DC"])
        }];

        let result = csv_of(&songs);

        assert_eq!(
            result,
            format!(
                "{HEADER}\"Hola, \"\"mundo\"\"\",Jay-Z || AC/DC,,,,\"línea 1\nlínea 2\",2020-01-01T00:00:00Z,\n"
            )
        );
    }

    #[test]
    fn keeps_non_ascii_text() {
        let result = csv_of(&[song("Canción", &["Ñandú"])]);

        assert_eq!(
            result,
            format!("{HEADER}Canción,Ñandú,,,,,2020-01-01T00:00:00Z,\n")
        );
    }

    /// Destino que falla al escribir (como un disco lleno).
    struct FailingWriter;

    impl Write for FailingWriter {
        fn write(&mut self, _buf: &[u8]) -> std::io::Result<usize> {
            Err(std::io::Error::other("disco lleno"))
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn write_errors_are_reported() {
        // El `Writer` de csv junta los datos en un búfer: el error aparece
        // recién al vaciarlo. Sin `flush()?` se perdería en el `Drop`.
        let result = write_songs_csv(&[song("Tema", &["Uno"])], FailingWriter);

        assert!(matches!(result, Err(AppError::Io(_))));
    }

    // ───────────── export_csv ─────────────

    #[test]
    fn export_creates_named_file_inside_dir() {
        let tmp = TempDir::new().unwrap();

        let path = export_csv(&[song("Tema", &["Uno"])], tmp.path()).unwrap();

        assert_eq!(path.parent().unwrap(), tmp.path());
        let name = path.file_name().unwrap().to_str().unwrap();
        assert!(name.starts_with("mymusic-canciones-"), "nombre: {name}");
        assert!(name.ends_with(".csv"), "nombre: {name}");
        assert!(path.exists());
    }

    #[test]
    fn export_starts_with_bom_followed_by_csv() {
        let tmp = TempDir::new().unwrap();

        let path = export_csv(&[song("Tema", &["Uno"])], tmp.path()).unwrap();

        let bytes = fs::read(&path).unwrap();
        assert_eq!(&bytes[..3], b"\xEF\xBB\xBF");
        assert_eq!(
            String::from_utf8(bytes[3..].to_vec()).unwrap(),
            format!("{HEADER}Tema,Uno,,,,,2020-01-01T00:00:00Z,\n")
        );
    }

    #[test]
    fn export_never_overwrites_an_existing_file() {
        // Ocupa el nombre de este segundo y del siguiente (por si cambia el reloj).
        let tmp = TempDir::new().unwrap();
        let now = chrono::Local::now();
        let names: Vec<String> = [now, now + chrono::TimeDelta::seconds(1)]
            .iter()
            .map(|t| format!("mymusic-canciones-{}.csv", t.format("%Y%m%d-%H%M%S")))
            .collect();
        for name in &names {
            fs::write(tmp.path().join(name), "mío").unwrap();
        }

        let result = export_csv(&[song("Tema", &["Uno"])], tmp.path());

        assert!(matches!(result, Err(AppError::Io(_))));
        for name in &names {
            assert_eq!(fs::read_to_string(tmp.path().join(name)).unwrap(), "mío");
        }
    }
}
