use std::collections::HashSet;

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

pub fn to_keep(names: &[String]) -> HashSet<String> {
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
}
