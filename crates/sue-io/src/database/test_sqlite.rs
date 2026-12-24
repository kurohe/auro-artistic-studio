use super::*;

fn table(name: &str, rows: usize, blob: usize) -> NewTable {
    NewTable {
        name: name.to_owned(),
        sql: format!(
            "CREATE TABLE {name}(_PW_ID INTEGER PRIMARY KEY AUTOINCREMENT, MainId INTEGER DEFAULT NULL, Name TEXT DEFAULT NULL, Data BLOB DEFAULT NULL, Scale REAL DEFAULT NULL)"
        ),
        rows: (1..=rows as i64)
            .map(|rowid| {
                (
                    rowid,
                    vec![
                        Value::Null,
                        Value::Integer(rowid * 1_000_003 - 70_000),
                        Value::Text(format!("row {rowid} \u{65e5}\u{672c}")),
                        Value::Blob(
                            (0..blob).map(|i| (i * 7 + rowid as usize) as u8).collect(),
                        ),
                        Value::Real(rowid as f64 / 3.0),
                    ],
                )
            })
            .collect(),
    }
}

#[test]
fn a_schema_too_long_for_page_one_but_short_of_a_page_reads_back() {
    // The statements grow a column at a time, 28 bytes each, so some
    // fill more than page 1 holds after the file header and less
    // than a whole page.
    let wide = |name: &str, columns: usize| NewTable {
        name: name.to_owned(),
        sql: format!(
            "CREATE TABLE {name}(_PW_ID INTEGER PRIMARY KEY AUTOINCREMENT, {})",
            (0..columns)
                .map(|i| format!("C{i:04} INTEGER DEFAULT NULL"))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        rows: vec![(
            1,
            std::iter::once(Value::Null)
                .chain((0..columns).map(|i| Value::Integer(i as i64)))
                .collect(),
        )],
    };
    for columns in 120..=150 {
        let tables = vec![wide("First", 10), wide("Second", columns)];
        let bytes = write(&tables);
        let read = read(&bytes).unwrap_or_else(|error| panic!("{columns}: {error}"));
        let second = read
            .iter()
            .find(|table| table.name == "Second")
            .expect("both tables read");
        assert_eq!(second.rows[0].1.len(), columns + 1, "{columns}");
    }
}

#[test]
fn records_round_trip_every_kind_of_value() {
    let values = vec![
        Value::Null,
        Value::Integer(0),
        Value::Integer(1),
        Value::Integer(-1),
        Value::Integer(300),
        Value::Integer(-70_000),
        Value::Integer(1 << 40),
        Value::Integer(i64::MIN),
        Value::Integer(4_294_967_295),
        Value::Real(-2.5),
        Value::Text("Ebene \u{1f58c}".to_owned()),
        Value::Blob(vec![0, 255, 7]),
    ];
    let reader = Reader {
        bytes: &[],
        page_size: PAGE,
        usable: PAGE,
        utf16: None,
    };
    assert_eq!(reader.record(&encode_record(&values)).unwrap(), values);
    for value in [0_u64, 127, 128, 16_383, 16_384, 1 << 40, u64::MAX] {
        let mut out = Vec::new();
        put_varint(&mut out, value);
        assert_eq!(varint(&out, 0), Some((value, out.len())), "{value}");
    }
}

#[test]
fn small_and_large_databases_read_back_as_written() {
    // Many rows (several leaves and interior levels), big blobs
    // (overflow chains), and a schema too long for page 1 alone.
    let mut tables = vec![
        table("Small", 3, 10),
        table("Big", 40, 20_000),
        table("Many", 5_000, 3),
    ];
    for i in 0..60 {
        tables.push(table(&format!("Extra{i}"), 1, 1));
    }
    tables.push(NewTable {
        name: "Plain".to_owned(),
        sql: "CREATE TABLE Plain(ExternalID BLOB, Offset INTEGER)".to_owned(),
        rows: vec![(
            1,
            vec![Value::Text("extrnlid0".to_owned()), Value::Integer(80)],
        )],
    });
    let bytes = write(&tables);
    assert_eq!(bytes.len() % PAGE, 0);
    let read = read(&bytes).unwrap();
    for table in &tables {
        let back = read.iter().find(|t| t.name == table.name).unwrap();
        assert_eq!(back.rows.len(), table.rows.len(), "{}", table.name);
        for ((rowid, values), (back_id, back_values)) in table.rows.iter().zip(&back.rows) {
            assert_eq!(rowid, back_id);
            // The rowid column reads back as the rowid.
            let mut expect = values.clone();
            if back.column("_PW_ID") == Some(0) {
                expect[0] = Value::Integer(*rowid);
            }
            assert_eq!(&expect, back_values, "{} row {rowid}", table.name);
        }
    }
    let sequence = read.iter().find(|t| t.name == "sqlite_sequence").unwrap();
    assert!(sequence.rows.iter().any(|(_, row)| row
        == &vec![Value::Text("Many".to_owned()), Value::Integer(5_000)]));
    assert!(
        !sequence
            .rows
            .iter()
            .any(|(_, row)| row[0] == Value::Text("Plain".to_owned()))
    );
}

#[test]
fn columns_come_from_the_create_statement() {
    let (columns, key) = columns_of(
        "CREATE TABLE \"Odd\"(_PW_ID INTEGER PRIMARY KEY AUTOINCREMENT, [A b] TEXT, `c` NULL DEFAULT NULL, d, PRIMARY KEY(d))",
    );
    assert_eq!(columns, ["_PW_ID", "A b", "c", "d"]);
    assert_eq!(key, Some(0));
    assert!(read(b"not a database").is_err());
    let mut broken = write(&[table("T", 1, 1)]);
    broken[16] = 3;
    assert!(read(&broken).is_err());
}
