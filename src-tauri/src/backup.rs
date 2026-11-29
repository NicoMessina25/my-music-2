use std::{collections::HashSet, path::Path};

use rusqlite::Connection;

use crate::error::AppResult;

const PREFIX: &str = "mymusic-";
const DATE_LEN: usize = 15;

fn is_valid_filename(value: &str) -> bool {
    let bytes = value.as_bytes();

    bytes.len() == 26
        && bytes.starts_with(PREFIX.as_bytes())
        && bytes.ends_with(b".db")
        && bytes[16] == b'-'
        && bytes[8..16].iter().all(u8::is_ascii_digit)
        && bytes[17..23].iter().all(u8::is_ascii_digit)
}

fn date_of(name: &str) -> Option<&str> {
    name.get(PREFIX.len()..(PREFIX.len() + DATE_LEN))
}

fn to_keep(names: &[String]) -> HashSet<String> {
    let mut names_filtered: Vec<&String> = names.iter().filter(|&n| is_valid_filename(n)).collect();
    names_filtered.sort();
    names_filtered.reverse();

    let mut output: HashSet<String> = HashSet::new();

    let mut days = 1;
    let mut months = 1;
    let mut prev_date_str = "";
    for (i, &name) in names_filtered.iter().enumerate() {
        if let Some(date_str) = date_of(name) {
            let new_day = date_str.get(..8) != prev_date_str.get(..8);
            let new_month = date_str.get(..6) != prev_date_str.get(..6);
            if i < 5 || days <= 7 && new_day || months <= 3 && new_month {
                output.insert(name.to_string());
                days += new_day as u8;
                months += new_month as u8;
            }

            prev_date_str = date_str;
        }
    }

    output
}

pub enum BackupResult {
    Created,
    Duplicated,
    Skipped,
}

pub fn backup(conn: &Connection, dir: &Path) -> AppResult<BackupResult> {
    std::fs::create_dir_all(dir)?;

    let timestamp: String = conn.query_row(
        "SELECT strftime('%Y%m%d-%H%M%S', 'now', 'localtime')",
        [],
        |q| q.get(0),
    )?;

    let current_backup_name = &format!("{PREFIX}{timestamp}.db");
    let path = &dir.join(current_backup_name);

    if path.exists() {
        return Ok(BackupResult::Skipped);
    }

    conn.execute(
        "VACUUM INTO ?1",
        [path.to_str().ok_or_else(|| {
            let dir_diplay = dir.display();
            std::io::Error::other(format!(
                "La ruta del backup no es UTF-8 válido: {dir_diplay}"
            ))
        })?],
    )?;

    let read_dir = std::fs::read_dir(dir)?;
    let mut backup_names = read_dir
        .filter_map(|rd| rd.ok().and_then(|e| e.file_name().into_string().ok()))
        .filter(|name| is_valid_filename(name) && name != current_backup_name)
        .collect::<Vec<String>>();

    if let Some(last) = backup_names.iter().max()
        && std::fs::read(path)? == std::fs::read(dir.join(last))?
    {
        std::fs::remove_file(path)?;
        return Ok(BackupResult::Duplicated);
    }

    backup_names.push(current_backup_name.to_string());

    let names_to_keep = to_keep(&backup_names);

    for v_name_to_remove in backup_names
        .iter()
        .filter(|&vn| !names_to_keep.contains(vn))
    {
        std::fs::remove_file(dir.join(v_name_to_remove))?;
    }

    Ok(BackupResult::Created)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(dates: &[&str]) -> Vec<String> {
        dates.iter().map(|d| format!("mymusic-{d}.db")).collect()
    }

    fn set(dates: &[&str]) -> HashSet<String> {
        names(dates).into_iter().collect()
    }

    #[test]
    fn empty_list_keeps_nothing() {
        let result = to_keep(&[]);

        assert_eq!(result, HashSet::new());
    }

    #[test]
    fn fewer_than_five_keeps_all() {
        let input = names(&["20261128-080000", "20261128-120000", "20261128-200000"]);

        let result = to_keep(&input);

        assert_eq!(
            result,
            set(&["20261128-080000", "20261128-120000", "20261128-200000"])
        );
    }

    #[test]
    fn single_day_keeps_last_five() {
        let input = names(&[
            "20261128-010000",
            "20261128-020000",
            "20261128-030000",
            "20261128-040000",
            "20261128-050000",
            "20261128-060000",
            "20261128-070000",
        ]);

        let result = to_keep(&input);

        assert_eq!(
            result,
            set(&[
                "20261128-030000",
                "20261128-040000",
                "20261128-050000",
                "20261128-060000",
                "20261128-070000",
            ])
        );
    }

    #[test]
    fn input_order_does_not_matter() {
        let input = names(&[
            "20261128-050000",
            "20261128-010000",
            "20261128-070000",
            "20261128-030000",
            "20261128-060000",
            "20261128-020000",
            "20261128-040000",
        ]);

        let result = to_keep(&input);

        assert_eq!(
            result,
            set(&[
                "20261128-030000",
                "20261128-040000",
                "20261128-050000",
                "20261128-060000",
                "20261128-070000",
            ])
        );
    }

    #[test]
    fn keeps_latest_of_each_of_last_seven_days() {
        // 9 días con 2 backups cada uno, todos del mismo mes.
        let input = names(&[
            "20261120-080000",
            "20261120-200000",
            "20261121-080000",
            "20261121-200000",
            "20261122-080000",
            "20261122-200000",
            "20261123-080000",
            "20261123-200000",
            "20261124-080000",
            "20261124-200000",
            "20261125-080000",
            "20261125-200000",
            "20261126-080000",
            "20261126-200000",
            "20261127-080000",
            "20261127-200000",
            "20261128-080000",
            "20261128-200000",
        ]);

        let result = to_keep(&input);

        assert_eq!(
            result,
            set(&[
                // últimos 5
                "20261128-200000",
                "20261128-080000",
                "20261127-200000",
                "20261127-080000",
                "20261126-200000",
                // último de cada día hasta completar 7 días (28 al 22)
                "20261125-200000",
                "20261124-200000",
                "20261123-200000",
                "20261122-200000",
            ])
        );
    }

    #[test]
    fn keeps_latest_of_each_of_last_three_months() {
        let input = names(&[
            // agosto: cuarto mes, se descarta
            "20260810-120000",
            // septiembre: tercer mes
            "20260910-120000",
            // octubre: segundo mes, se queda el último
            "20261005-120000",
            "20261031-120000",
            // noviembre: días 20 y 21 quedan fuera de los 7 días
            "20261120-120000",
            "20261121-120000",
            "20261122-120000",
            "20261123-120000",
            "20261124-120000",
            "20261125-120000",
            "20261126-120000",
            "20261127-120000",
            // hoy: 6 backups
            "20261128-010000",
            "20261128-020000",
            "20261128-030000",
            "20261128-040000",
            "20261128-050000",
            "20261128-060000",
        ]);

        let result = to_keep(&input);

        assert_eq!(
            result,
            set(&[
                // últimos 5 (y último de hoy y de noviembre)
                "20261128-060000",
                "20261128-050000",
                "20261128-040000",
                "20261128-030000",
                "20261128-020000",
                // resto de los 7 días
                "20261127-120000",
                "20261126-120000",
                "20261125-120000",
                "20261124-120000",
                "20261123-120000",
                "20261122-120000",
                // meses 2 y 3
                "20261031-120000",
                "20260910-120000",
            ])
        );
    }

    #[test]
    fn year_change_keeps_chronological_order() {
        // 8 días seguidos cruzando el año nuevo.
        let input = names(&[
            "20261227-120000",
            "20261228-120000",
            "20261229-120000",
            "20261230-120000",
            "20261231-120000",
            "20270101-120000",
            "20270102-120000",
            "20270103-120000",
        ]);

        let result = to_keep(&input);

        assert_eq!(
            result,
            set(&[
                "20270103-120000",
                "20270102-120000",
                "20270101-120000",
                "20261231-120000",
                "20261230-120000",
                "20261229-120000",
                "20261228-120000",
            ])
        );
    }

    #[test]
    fn ignores_invalid_names() {
        let input: Vec<String> = [
            "otro.db",
            "notas.txt",
            "",
            "MYMUSIC-20261128-120000.db",
            "mymusic-20261128-120000.db.bak",
            "mymusic-20261128_120000.db",
            "mymusic-2026112-1200000.db",
            "mymusic-2026112a-120000.db",
            "mymusic-20261128-12000b.db",
            "mymusic-dev-20261128-1200.db",
            "mymusic-202611ñ-120000.db",
            "mymusic-20261128-120000.sql",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();

        let result = to_keep(&input);

        assert_eq!(result, HashSet::new());
    }

    #[test]
    fn invalid_names_do_not_take_recent_slots() {
        // Los inválidos ordenan después de los válidos ("x" > "2"):
        // si contaran, ocuparían los primeros lugares de los últimos 5.
        let mut input = names(&[
            "20261128-010000",
            "20261128-020000",
            "20261128-030000",
            "20261128-040000",
            "20261128-050000",
            "20261128-060000",
        ]);
        input.push("mymusic-x.db".to_string());
        input.push("mymusic-xx.db".to_string());

        let result = to_keep(&input);

        assert_eq!(
            result,
            set(&[
                "20261128-020000",
                "20261128-030000",
                "20261128-040000",
                "20261128-050000",
                "20261128-060000",
            ])
        );
    }

    #[test]
    fn accepts_expected_format() {
        assert!(is_valid_filename("mymusic-20261128-235959.db"));
    }

    // ───────────── backup ─────────────

    use crate::db::open_in_memory;
    use std::fs;
    use tempfile::TempDir;

    /// Nombres de los archivos de la carpeta, ordenados.
    fn files_in(dir: &Path) -> Vec<String> {
        let mut files: Vec<String> = fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        files.sort();
        files
    }

    /// Hace un backup de `conn` con un nombre fijo (simula uno de otro día).
    fn backup_with_name(conn: &Connection, dir: &Path, name: &str) {
        let path = dir.join(name);
        conn.execute("VACUUM INTO ?1", [path.to_str().unwrap()])
            .unwrap();
    }

    fn insert_song(conn: &Connection, title: &str) {
        conn.execute("INSERT INTO song (title) VALUES (?1)", [title])
            .unwrap();
    }

    /// El nombre que va a usar `backup` en este segundo y en el siguiente
    /// (por si el reloj cambia de segundo entre el test y la función).
    fn names_for_now_and_next_second(conn: &Connection) -> [String; 2] {
        let sql = "SELECT strftime('%Y%m%d-%H%M%S', 'now', 'localtime', ?1)";
        let now: String = conn.query_row(sql, ["+0 seconds"], |r| r.get(0)).unwrap();
        let next: String = conn.query_row(sql, ["+1 seconds"], |r| r.get(0)).unwrap();
        [format!("{PREFIX}{now}.db"), format!("{PREFIX}{next}.db")]
    }

    #[test]
    fn first_backup_is_created_and_contains_the_data() {
        let conn = open_in_memory().unwrap();
        insert_song(&conn, "Canción");
        let tmp = TempDir::new().unwrap();

        let result = backup(&conn, tmp.path()).unwrap();

        assert!(matches!(result, BackupResult::Created));
        let files = files_in(tmp.path());
        assert_eq!(files.len(), 1);
        assert!(is_valid_filename(&files[0]));
        let copy = Connection::open(tmp.path().join(&files[0])).unwrap();
        let title: String = copy
            .query_row("SELECT title FROM song", [], |r| r.get(0))
            .unwrap();
        assert_eq!(title, "Canción");
    }

    #[test]
    fn creates_the_folder_if_it_does_not_exist() {
        let conn = open_in_memory().unwrap();
        let tmp = TempDir::new().unwrap();
        let dir = tmp.path().join("backups").join("dev");

        let result = backup(&conn, &dir).unwrap();

        assert!(matches!(result, BackupResult::Created));
        assert_eq!(files_in(&dir).len(), 1);
    }

    #[test]
    fn backup_identical_to_the_last_one_is_discarded() {
        let conn = open_in_memory().unwrap();
        insert_song(&conn, "Canción");
        let tmp = TempDir::new().unwrap();
        backup_with_name(&conn, tmp.path(), "mymusic-20000101-000000.db");

        let result = backup(&conn, tmp.path()).unwrap();

        assert!(matches!(result, BackupResult::Duplicated));
        assert_eq!(files_in(tmp.path()), vec!["mymusic-20000101-000000.db"]);
    }

    #[test]
    fn compares_against_the_most_recent_backup() {
        // El más viejo es igual a la base actual; el más reciente, no.
        // Si comparara contra el viejo, lo descartaría como duplicado.
        let conn = open_in_memory().unwrap();
        let tmp = TempDir::new().unwrap();
        backup_with_name(&conn, tmp.path(), "mymusic-20000101-000000.db");
        insert_song(&conn, "Canción");
        backup_with_name(&conn, tmp.path(), "mymusic-20000102-000000.db");
        conn.execute("DELETE FROM song", []).unwrap();

        let result = backup(&conn, tmp.path()).unwrap();

        assert!(matches!(result, BackupResult::Created));
        assert_eq!(files_in(tmp.path()).len(), 3);
    }

    #[test]
    fn backup_with_changes_is_kept() {
        let conn = open_in_memory().unwrap();
        insert_song(&conn, "Canción");
        let tmp = TempDir::new().unwrap();
        backup_with_name(&conn, tmp.path(), "mymusic-20000101-000000.db");
        insert_song(&conn, "Otra");

        let result = backup(&conn, tmp.path()).unwrap();

        assert!(matches!(result, BackupResult::Created));
        let files = files_in(tmp.path());
        assert_eq!(files.len(), 2);
        assert_eq!(files[0], "mymusic-20000101-000000.db");
    }

    #[test]
    fn existing_backup_with_the_same_name_is_skipped() {
        let conn = open_in_memory().unwrap();
        let tmp = TempDir::new().unwrap();
        let names = names_for_now_and_next_second(&conn);
        for name in &names {
            fs::write(tmp.path().join(name), b"ya existe").unwrap();
        }

        let result = backup(&conn, tmp.path()).unwrap();

        assert!(matches!(result, BackupResult::Skipped));
        let mut expected = names.to_vec();
        expected.sort();
        assert_eq!(files_in(tmp.path()), expected);
        // No tocó el archivo existente.
        assert_eq!(fs::read(tmp.path().join(&names[0])).unwrap(), b"ya existe");
    }

    #[test]
    fn rotation_removes_old_backups_that_are_not_kept() {
        // 10 backups viejos del mismo día + el nuevo: quedan el nuevo y los
        // 4 viejos más recientes (últimos 5); el último del día ya está entre ellos.
        let conn = open_in_memory().unwrap();
        let tmp = TempDir::new().unwrap();
        for i in 0..10 {
            let name = format!("mymusic-20000101-0000{i:02}.db");
            fs::write(tmp.path().join(name), format!("viejo {i}")).unwrap();
        }

        let result = backup(&conn, tmp.path()).unwrap();

        assert!(matches!(result, BackupResult::Created));
        let files = files_in(tmp.path());
        assert_eq!(
            files[..4],
            [
                "mymusic-20000101-000006.db",
                "mymusic-20000101-000007.db",
                "mymusic-20000101-000008.db",
                "mymusic-20000101-000009.db",
            ]
        );
        assert_eq!(files.len(), 5);
        assert!(is_valid_filename(&files[4]));
        assert!(!files[4].starts_with("mymusic-2000"));
    }

    #[test]
    fn rotation_never_touches_foreign_files() {
        let conn = open_in_memory().unwrap();
        let tmp = TempDir::new().unwrap();
        for i in 0..10 {
            let name = format!("mymusic-20000101-0000{i:02}.db");
            fs::write(tmp.path().join(name), format!("viejo {i}")).unwrap();
        }
        let foreign = ["notas.txt", "otro.db", "mymusic-dev-20000101-000000.db"];
        for name in foreign {
            fs::write(tmp.path().join(name), b"ajeno").unwrap();
        }

        backup(&conn, tmp.path()).unwrap();

        let files = files_in(tmp.path());
        for name in foreign {
            assert!(files.contains(&name.to_string()), "se borró {name}");
        }
        assert_eq!(files.len(), 5 + foreign.len());
    }
}
