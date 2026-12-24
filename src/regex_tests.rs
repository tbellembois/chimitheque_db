#[cfg(test)]
mod tests {
    fn init_test() {
        let _ = env_logger::builder().is_test(true).try_init();
    }

    #[test]
    fn regex_functions() {
        use rusqlite::types::Value;

        init_test();
        let db_connection = crate::init::connect_test();
        let query = |sql: &str| -> rusqlite::Result<Value> {
            db_connection.query_row(sql, [], |row| row.get(0))
        };

        assert_eq!(
            query("SELECT 'H350' REGEXP '^H[0-9]+$'").unwrap(),
            Value::Integer(1)
        );
        assert_eq!(
            query("SELECT 'P350' REGEXP '^H[0-9]+$'").unwrap(),
            Value::Integer(0)
        );
        assert_eq!(
            query("SELECT 'c1a  m2' REGEXP '(?i)^C1A(?:\\s+M2)*$'").unwrap(),
            Value::Integer(1)
        );
        assert_eq!(
            query("SELECT NULL REGEXP '^H[0-9]+$'").unwrap(),
            Value::Null
        );
        assert!(query("SELECT 'H350' REGEXP '('").is_err());

        let capture = "regex_capture('^[_a-zA-Z]+(?P<major>[0-9]+)\\.([0-9]+)$', ";
        assert_eq!(
            query(&format!("SELECT {capture}'CHEM12.3', 'major')")).unwrap(),
            Value::Text("12".to_string())
        );
        assert_eq!(
            query(&format!("SELECT {capture}'CHEM12.3', 2)")).unwrap(),
            Value::Text("3".to_string())
        );
        assert_eq!(
            query(&format!("SELECT {capture}'CHEM12.3', 'minor')")).unwrap(),
            Value::Null
        );
        assert_eq!(
            query(&format!("SELECT {capture}'12.3', 'major')")).unwrap(),
            Value::Null
        );
        assert_eq!(
            query(&format!("SELECT {capture}NULL, 'major')")).unwrap(),
            Value::Null
        );
        assert!(query(&format!("SELECT {capture}'CHEM12.3', 1.5)")).is_err());
    }
}
