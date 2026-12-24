#[cfg(test)]
mod tests {
    use crate::init::*;

    fn init_test() {
        let _ = env_logger::builder().is_test(true).try_init();
    }

    #[test]
    fn connect_success() {
        init_test();
        assert!(connect("/tmp/storage.db").is_ok());
    }

    #[test]
    fn regex_functions() {
        use rusqlite::types::Value;

        init_test();
        let db_connection = connect_test();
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

    #[test]
    fn init_db_success() {
        init_test();
        let mut db_connection = connect_test();
        create_tables(&mut db_connection).unwrap();
        assert!(populate_db_with_base_data(&mut db_connection).is_ok());
    }

    #[test]
    fn populate_db_with_base_data_success() {
        init_test();
        let mut db_connection = connect_test();
        create_tables(&mut db_connection).unwrap();
        assert!(populate_db_with_base_data(&mut db_connection).is_ok());
    }

    #[test]
    fn update_ghs_statements_success() {
        init_test();
        let mut db_connection = connect_test();
        create_tables(&mut db_connection).unwrap();
        populate_db_with_base_data(&mut db_connection).unwrap();
        let tx = db_connection.transaction().unwrap();
        assert!(update_ghs_statements(&tx).is_ok());
    }

    #[test]
    fn ghs_statements_include_combined_and_suffixed_codes() {
        init_test();
        let mut db_connection = connect_test();
        create_tables(&mut db_connection).unwrap();
        populate_db_with_base_data(&mut db_connection).unwrap();

        let label = |table: &str, reference: &str| -> String {
            db_connection
                .query_row(
                    &format!("SELECT {table}_label FROM {table} WHERE {table}_reference = ?1"),
                    [reference],
                    |row| row.get(0),
                )
                .unwrap()
        };
        assert_eq!(
            label("hazard_statement", "H350i"),
            "May cause cancer by inhalation"
        );
        assert_eq!(
            label("hazard_statement", "H300+H310+H330"),
            "Fatal if swallowed, in contact with skin or if inhaled"
        );
        assert_eq!(
            label("precautionary_statement", "P301+P330+P331"),
            "IF SWALLOWED: Rinse mouth. Do NOT induce vomiting."
        );
        // Not the label of the deleted P235+P410.
        assert_eq!(
            label("precautionary_statement", "P410"),
            "Protect from sunlight."
        );

        let count = |table: &str| -> i64 {
            db_connection
                .query_row(&format!("SELECT count(*) FROM {table}"), [], |row| {
                    row.get(0)
                })
                .unwrap()
        };
        assert_eq!(count("hazard_statement"), 113);
        assert_eq!(count("precautionary_statement"), 169);
    }

    #[test]
    fn product_type_check_constraint() {
        init_test();
        let mut db_connection = connect_test();
        create_tables(&mut db_connection).unwrap();
        db_connection
            .execute_batch(
                "INSERT INTO name (name_id, name_label) VALUES (1, 'ETHANOL');
                 INSERT INTO person (person_id, person_email) VALUES (1, 'admin@example.com');
                 INSERT INTO producer (producer_id, producer_label) VALUES (1, 'P');
                 INSERT INTO producer_ref (producer_ref_id, producer_ref_label, producer) VALUES (1, 'REF', 1);",
            )
            .unwrap();

        let insert = |product_id: i64, product_type: &str, producer_ref: Option<i64>| {
            db_connection.execute(
                "INSERT INTO product (product_id, product_type, name, person, producer_ref)
                 VALUES (?1, ?2, 1, 1, ?3)",
                params![product_id, product_type, producer_ref],
            )
        };
        for (product_id, product_type, producer_ref) in [
            (1, "chem", None),
            (2, "chem", Some(1)),
            (3, "bio", Some(1)),
            (4, "cons", Some(1)),
        ] {
            insert(product_id, product_type, producer_ref).unwrap();
        }
        // Biological products and consumables need a producer reference.
        for (product_id, product_type) in [(5, "bio"), (6, "cons")] {
            let error = insert(product_id, product_type, None).unwrap_err();
            assert!(
                error.to_string().contains("CHECK constraint failed"),
                "{product_type}: {error}"
            );
        }
        let error = db_connection
            .execute(
                "UPDATE product SET producer_ref = NULL WHERE product_id = 3",
                [],
            )
            .unwrap_err();
        assert!(
            error.to_string().contains("CHECK constraint failed"),
            "{error}"
        );

        let error = insert(7, "xyz", None).unwrap_err();
        assert!(
            error.to_string().contains("CHECK constraint failed"),
            "{error}"
        );

        let error = db_connection
            .execute(
                "UPDATE product SET product_type = 'Chem' WHERE product_id = 1",
                [],
            )
            .unwrap_err();
        assert!(
            error.to_string().contains("CHECK constraint failed"),
            "{error}"
        );
    }

    /// A new database with foreign keys on, one name, person, entity and product.
    fn constraints_db() -> Connection {
        init_test();
        let mut db_connection = connect_test();
        create_tables(&mut db_connection).unwrap();
        db_connection
            .execute_batch(
                "PRAGMA foreign_keys = ON;
                 INSERT INTO name (name_id, name_label) VALUES (1, 'ETHANOL');
                 INSERT INTO person (person_id, person_email) VALUES (1, 'admin@example.com');
                 INSERT INTO entity (entity_id, entity_name) VALUES (1, 'lab');
                 INSERT INTO product (product_id, product_type, name) VALUES (1, 'chem', 1);",
            )
            .unwrap();
        db_connection
    }

    fn assert_rejected(db_connection: &Connection, sql: &str, expected: &str) {
        let error = db_connection.execute(sql, []).unwrap_err();
        assert!(error.to_string().contains(expected), "{sql}: {error}");
    }

    #[test]
    fn create_tables_is_idempotent() {
        let mut db_connection = constraints_db();
        create_tables(&mut db_connection).unwrap();
        populate_db_with_base_data(&mut db_connection).unwrap();
        create_tables(&mut db_connection).unwrap();
        let products: i64 = db_connection
            .query_row("SELECT COUNT(*) FROM product", [], |row| row.get(0))
            .unwrap();
        assert_eq!(products, 1);
    }

    #[test]
    fn schema_rejects_invalid_values() {
        let db_connection = constraints_db();
        let check = "CHECK constraint failed";
        for sql in [
            // Empty labels.
            "INSERT INTO name (name_label) VALUES ('')",
            "INSERT INTO tag (tag_label) VALUES ('')",
            "INSERT INTO person (person_email) VALUES ('')",
            "INSERT INTO store_location (store_location_name, entity) VALUES ('', 1)",
            // Booleans.
            "UPDATE product SET product_restricted = 2 WHERE product_id = 1",
            "INSERT INTO store_location (store_location_name, entity, store_location_can_store) VALUES ('a', 1, -1)",
            // Allowed values.
            "INSERT INTO unit (unit_label, unit_type) VALUES ('x', 'volume')",
            "INSERT INTO permission (person, permission_name, permission_item) VALUES (1, 'x', 'products')",
            "INSERT INTO permission (person, permission_name, permission_item) VALUES (1, 'r', 'x')",
            "INSERT INTO permission (person, permission_name, permission_item) VALUES (1, 'all', 'all')",
            "INSERT INTO permission (person, permission_name, permission_item, permission_entity) VALUES (1, 'r', 'entities', 1)",
            // Allowed permissions: on the storages of an entity, w on the
            // products, r on the restricted products.
            "INSERT INTO permission (person, permission_name, permission_item) VALUES (1, 'r', 'storages')",
            "INSERT INTO permission (person, permission_name, permission_item) VALUES (1, 'r', 'products')",
            "INSERT INTO permission (person, permission_name, permission_item, permission_entity) VALUES (1, 'w', 'products', 1)",
            "INSERT INTO permission (person, permission_name, permission_item) VALUES (1, 'w', 'rproducts')",
            // Ranges.
            "UPDATE product SET product_molecular_weight = 0 WHERE product_id = 1",
            "UPDATE product SET product_number_per_carton = 0 WHERE product_id = 1",
            "UPDATE product SET product_concentration = -1 WHERE product_id = 1",
            "INSERT INTO unit (unit_label, unit_type, unit_multiplier) VALUES ('x', 'quantity', 0)",
            // Own parent.
            "INSERT INTO store_location (store_location_id, store_location_name, entity, store_location) VALUES (5, 'a', 1, 5)",
            // A value without its unit.
            "UPDATE product SET product_molecular_weight = 46.07 WHERE product_id = 1",
            "UPDATE product SET product_temperature = 4 WHERE product_id = 1",
            "UPDATE product SET product_concentration = 1 WHERE product_id = 1",
            "INSERT INTO storage (storage_quantity, product, store_location) VALUES (1, 1, 1)",
            "INSERT INTO storage (storage_concentration, product, store_location) VALUES (1, 1, 1)",
        ] {
            assert_rejected(&db_connection, sql, check);
        }

        for sql in [
            "UPDATE product SET product_restricted = NULL WHERE product_id = 1",
            "INSERT INTO unit (unit_label) VALUES ('x')",
        ] {
            assert_rejected(&db_connection, sql, "NOT NULL constraint failed");
        }
    }

    #[test]
    fn schema_accepts_valid_and_missing_optional_values() {
        let db_connection = constraints_db();
        db_connection
            .execute_batch(
                "INSERT INTO unit (unit_id, unit_label, unit_type) VALUES
                    (1, 'g/mol', 'molecular_weight'), (2, '%', 'concentration'), (3, 'L', 'quantity');
                 UPDATE product SET product_restricted = 1, product_molecular_weight = 46.07,
                    unit_molecular_weight = 1, product_number_per_carton = NULL,
                    product_concentration = 0, unit_concentration = 2 WHERE product_id = 1;
                 INSERT INTO store_location (store_location_id, store_location_name, entity, store_location_can_store)
                    VALUES (1, 'shelf', 1, 1);
                 INSERT INTO store_location (store_location_name, entity, store_location) VALUES ('box', 1, 1);
                 INSERT INTO permission (person, permission_name, permission_item, permission_entity)
                    VALUES (1, 'w', 'products', NULL), (1, 'r', 'rproducts', NULL), (1, 'r', 'storages', 1);
                 INSERT INTO admin (admin_person_id) VALUES (1);
                 INSERT INTO storage (storage_quantity, unit_quantity, storage_concentration,
                    unit_concentration, product, store_location) VALUES (1, 3, 0, 2, 1, 1);
                 INSERT INTO storage (product, store_location) VALUES (1, 1);",
            )
            .unwrap();
    }

    #[test]
    fn bookmark_is_unique_per_person_and_product() {
        let db_connection = constraints_db();
        db_connection
            .execute("INSERT INTO bookmark (person, product) VALUES (1, 1)", [])
            .unwrap();
        assert_rejected(
            &db_connection,
            "INSERT INTO bookmark (person, product) VALUES (1, 1)",
            "UNIQUE constraint failed",
        );
    }

    #[test]
    fn deleting_an_entity_deletes_its_permissions() {
        let db_connection = constraints_db();
        db_connection
            .execute_batch(
                "INSERT INTO permission (person, permission_name, permission_item, permission_entity)
                    VALUES (1, 'w', 'storages', 1), (1, 'w', 'products', NULL);
                 DELETE FROM entity WHERE entity_id = 1;",
            )
            .unwrap();
        let permissions: Vec<Option<i64>> = db_connection
            .prepare("SELECT permission_entity FROM permission")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(permissions, [None]);

        assert_rejected(
            &db_connection,
            "INSERT INTO permission (person, permission_name, permission_item, permission_entity) VALUES (1, 'r', 'storages', 99)",
            "FOREIGN KEY constraint failed",
        );
    }

    #[test]
    fn references_are_unique_per_producer_and_supplier() {
        let db_connection = constraints_db();
        db_connection
            .execute_batch(
                "INSERT INTO producer (producer_id, producer_label) VALUES (1, 'P1'), (2, 'P2');
                 INSERT INTO supplier (supplier_id, supplier_label) VALUES (1, 'S1'), (2, 'S2');
                 INSERT INTO producer_ref (producer_ref_label, producer) VALUES ('REF', 1), ('REF', 2);
                 INSERT INTO supplier_ref (supplier_ref_label, supplier) VALUES ('REF', 1), ('REF', 2);",
            )
            .unwrap();
        for sql in [
            "INSERT INTO producer_ref (producer_ref_label, producer) VALUES ('REF', 1)",
            "INSERT INTO supplier_ref (supplier_ref_label, supplier) VALUES ('REF', 1)",
        ] {
            assert_rejected(&db_connection, sql, "UNIQUE constraint failed");
        }
    }

    #[test]
    fn permissions_are_unique() {
        let db_connection = constraints_db();
        db_connection
            .execute_batch(
                "INSERT INTO permission (person, permission_name, permission_item, permission_entity)
                    VALUES (1, 'w', 'products', NULL), (1, 'r', 'storages', 1);",
            )
            .unwrap();

        // Duplicates are rejected, including with a NULL entity (the products),
        // and one permission per item and entity: w includes r.
        for sql in [
            "INSERT INTO permission (person, permission_name, permission_item, permission_entity) VALUES (1, 'w', 'products', NULL)",
            "INSERT INTO permission (person, permission_name, permission_item, permission_entity) VALUES (1, 'r', 'storages', 1)",
            "INSERT INTO permission (person, permission_name, permission_item, permission_entity) VALUES (1, 'w', 'storages', 1)",
        ] {
            assert_rejected(&db_connection, sql, "UNIQUE constraint failed");
        }

        // REPLACE, used when saving a person's permissions, keeps a single row.
        db_connection
            .execute(
                "REPLACE INTO permission (person, permission_name, permission_item, permission_entity) VALUES (1, 'w', 'products', NULL)",
                [],
            )
            .unwrap();
        let count: i64 = db_connection
            .query_row("SELECT COUNT(*) FROM permission", [], |row| row.get(0))
            .unwrap();
        assert_eq!(count, 2);
    }

    #[test]
    fn base_data_admin_is_not_duplicated_at_each_startup() {
        let mut db_connection = constraints_db();
        let count_admins = |db_connection: &Connection| -> i64 {
            db_connection
                .query_row("SELECT COUNT(*) FROM admin", [], |row| row.get(0))
                .unwrap()
        };
        populate_db_with_base_data(&mut db_connection).unwrap();
        assert_eq!(count_admins(&db_connection), 1);
        create_tables(&mut db_connection).unwrap();
        populate_db_with_base_data(&mut db_connection).unwrap();
        assert_eq!(count_admins(&db_connection), 1);
    }

    #[test]
    fn storage_is_in_a_store_location_that_can_store() {
        let db_connection = constraints_db();
        let rejected = "the store location can not store";
        db_connection
            .execute_batch(
                "INSERT INTO store_location (store_location_id, store_location_name, entity, store_location_can_store)
                    VALUES (1, 'shelf', 1, 1), (2, 'room', 1, 0);
                 INSERT INTO storage (storage_id, product, store_location) VALUES (1, 1, 1);",
            )
            .unwrap();

        // A new storage, or a storage moved, in the room.
        assert_rejected(
            &db_connection,
            "INSERT INTO storage (product, store_location) VALUES (1, 2)",
            rejected,
        );
        assert_rejected(
            &db_connection,
            "UPDATE storage SET store_location = 2 WHERE storage_id = 1",
            rejected,
        );

        // The shelf can not store any more: its storage stays, is updated, and
        // gets history rows; new storages are refused.
        db_connection
            .execute_batch(
                "UPDATE store_location SET store_location_can_store = 0 WHERE store_location_id = 1;
                 UPDATE storage SET store_location = 1, storage_comment = 'kept' WHERE storage_id = 1;
                 INSERT INTO storage (product, store_location, storage) VALUES (1, 1, 1);",
            )
            .unwrap();
        assert_rejected(
            &db_connection,
            "INSERT INTO storage (product, store_location) VALUES (1, 1)",
            rejected,
        );
    }

    #[test]
    fn storage_exit_date_is_not_before_entry_date() {
        let db_connection = constraints_db();
        db_connection
            .execute(
                "INSERT INTO store_location (store_location_id, store_location_name, entity, store_location_can_store) VALUES (1, 'shelf', 1, 1)",
                [],
            )
            .unwrap();
        let insert = |entry: Option<i64>, exit: Option<i64>| {
            db_connection.execute(
                "INSERT INTO storage (storage_entry_date, storage_exit_date, product, store_location) VALUES (?1, ?2, 1, 1)",
                params![entry, exit],
            )
        };
        insert(Some(100), Some(200)).unwrap();
        insert(Some(100), Some(100)).unwrap();
        insert(None, Some(100)).unwrap();
        insert(Some(100), None).unwrap();
        let error = insert(Some(200), Some(100)).unwrap_err();
        assert!(
            error.to_string().contains("CHECK constraint failed"),
            "{error}"
        );
    }

    #[test]
    fn storage_expiration_date_is_not_before_entry_date() {
        let db_connection = constraints_db();
        db_connection
            .execute(
                "INSERT INTO store_location (store_location_id, store_location_name, entity, store_location_can_store) VALUES (1, 'shelf', 1, 1)",
                [],
            )
            .unwrap();
        let insert = |entry: Option<i64>, expiration: Option<i64>| {
            db_connection.execute(
                "INSERT INTO storage (storage_entry_date, storage_expiration_date, product, store_location) VALUES (?1, ?2, 1, 1)",
                params![entry, expiration],
            )
        };
        insert(Some(100), Some(200)).unwrap();
        insert(Some(100), Some(100)).unwrap();
        insert(None, Some(100)).unwrap();
        insert(Some(100), None).unwrap();
        let error = insert(Some(200), Some(100)).unwrap_err();
        assert!(
            error.to_string().contains("CHECK constraint failed"),
            "{error}"
        );
    }

    #[test]
    fn storage_opening_date_is_not_before_entry_date() {
        let db_connection = constraints_db();
        db_connection
            .execute(
                "INSERT INTO store_location (store_location_id, store_location_name, entity, store_location_can_store) VALUES (1, 'shelf', 1, 1)",
                [],
            )
            .unwrap();
        let insert = |entry: Option<i64>, opening: Option<i64>| {
            db_connection.execute(
                "INSERT INTO storage (storage_entry_date, storage_opening_date, product, store_location) VALUES (?1, ?2, 1, 1)",
                params![entry, opening],
            )
        };
        insert(Some(100), Some(200)).unwrap();
        insert(Some(100), Some(100)).unwrap();
        insert(None, Some(100)).unwrap();
        insert(Some(100), None).unwrap();
        let error = insert(Some(200), Some(100)).unwrap_err();
        assert!(
            error.to_string().contains("CHECK constraint failed"),
            "{error}"
        );
    }

    /// Data of the previous version, on top of its base data (person 1, the
    /// admin, manager and member of the sample entity 1):
    /// - 2 manager of entity 2 and member of entity 3, 3 to 5 and 7 members, 6
    ///   with no entity, 8 with the email of 3 in another case;
    /// - permissions of each kind, on an entity or on all of them (-1);
    /// - a unit added by hand (mmol), and one with no type (weird);
    /// - products with temperatures, a producer reference or a number per
    ///   carton, and storages with quantities and concentrations;
    /// - values without unit: a product temperature and concentration (6), a
    ///   storage quantity and concentration (8), and a storage quantity in the
    ///   unit with no type (6).
    const PREVIOUS_VERSION_DATA: &str = "
        INSERT INTO entity VALUES (2, 'B', NULL), (3, 'C', NULL);
        INSERT INTO person VALUES
            (2, 'manager@x', 'p', 'k'), (3, 'user@x', 'p', 'k'), (4, 'reader@x', 'p', 'k'),
            (5, 'editor@x', 'p', 'k'), (6, 'orphan@x', 'p', 'k'), (7, 'multi@x', 'p', 'k'),
            (8, 'User@X', 'p', 'k');
        INSERT INTO personentities VALUES (2, 2), (2, 3), (3, 2), (4, 2), (4, 3), (5, 2), (7, 2), (7, 3);
        INSERT INTO entitypeople VALUES (2, 2);
        INSERT INTO permission (person, permission_perm_name, permission_item_name, permission_entity_id) VALUES
            (2, 'all', 'all', 2), (2, 'w', 'storages', 3), (2, 'r', 'products', -1),
            (3, 'r', 'products', -1), (3, 'r', 'entities', 2), (3, 'w', 'storages', 2),
            (3, 'r', 'storages', 2), (3, 'w', 'storages', 3), (3, 'r', 'people', 2),
            (4, 'r', 'storages', -1), (4, 'r', 'products', -1),
            (5, 'w', 'products', -1), (5, 'n', 'storages', 2), (5, 'b', 'storages', 2),
            (6, 'w', 'products', -1), (6, 'r', 'storages', -1),
            (7, 'all', 'all', 3), (7, 'r', 'rproducts', -1), (7, 'r', 'products', -1),
            (8, 'r', 'products', -1);
        INSERT INTO unit (unit_id, unit_label, unit_multiplier, unit_type, unit) VALUES
            (23, 'mmol', 1, 'quantity', NULL), (24, 'weird', 1, NULL, NULL);
        INSERT INTO name (name_id, name_label) VALUES (1, 'WATER'), (2, 'ETHANOL'), (3, 'SALT');
        INSERT INTO producer (producer_id, producer_label) VALUES (900, 'P');
        INSERT INTO producerref (producerref_id, producerref_label, producer) VALUES (1, 'REF', 900);
        INSERT INTO product (product_id, person, name, product_temperature, unit_temperature) VALUES
            (1, 1, 1, 20, 13), (2, 1, 2, 300, 11), (3, 1, 3, NULL, NULL);
        INSERT INTO product (product_id, person, name, product_temperature, product_concentration) VALUES
            (6, 1, 3, 4, 70);
        INSERT INTO product (product_id, person, name, producerref) VALUES (4, 1, 1, 1);
        INSERT INTO product (product_id, person, name, product_number_per_carton) VALUES (5, 1, 2, 10);
        INSERT INTO storelocation (storelocation_id, storelocation_name, entity, storelocation_canstore, storelocation_fullpath)
            VALUES (1, 'Shelf', 2, 1, 'Shelf'), (2, 'Room', 2, 0, 'Room');
        INSERT INTO storage (storage_id, storage_creationdate, storage_modificationdate, storage_entrydate,
                             person, product, storelocation, storage_quantity, unit_quantity,
                             storage_concentration, unit_concentration, storage_archive, storage_todestroy, storage_barecode) VALUES
            (1, '2024-01-01', '2024-01-01', '2024-01-01', 2, 1, 1, 1, 1, NULL, NULL, 0, 0, 'A1.1'),
            (2, '2024-01-01', '2024-01-01', '2024-01-01', 2, 2, 1, 500, 2, 5, 16, 0, 0, 'A2.1'),
            (3, '2024-01-01', '2024-01-01', '2024-01-01', 2, 2, 1, 2, 4, 10, 19, 0, 0, 'A2.2'),
            (4, '2024-01-01', '2024-01-01', '2024-01-01', 2, 3, 1, 5, 9, 2, 15, 0, 0, 'A3.1'),
            (5, '2024-01-01', '2024-01-01', '2024-01-01', 2, 3, 1, 3, 23, NULL, NULL, 0, 0, 'A3.2'),
            (6, '2024-01-01', '2024-01-01', '2024-01-01', 2, 3, 1, 3, 24, NULL, NULL, 0, 0, 'A3.3'),
            (7, '2024-01-01', '2024-01-01', '2024-01-01', 2, 3, 2, 1, 1, NULL, NULL, 0, 0, 'R3.1'),
            (8, '2024-01-01', '2024-01-01', '2024-01-01', 2, 3, 1, 4, NULL, 1, NULL, 0, 0, 'A3.4');
    ";

    #[test]
    fn migration_converts_the_previous_version() {
        init_test();

        // The database of the previous version (shema-old.sql), in memory,
        // attached by its name instead of ./storage.db.
        let old_uri = "file:migration_previous_version?mode=memory&cache=shared";
        let old_db = Connection::open(old_uri).unwrap();
        // Its base data inserts the managers before the people: the previous
        // version did not enforce the foreign keys.
        old_db.execute("PRAGMA foreign_keys = OFF", []).unwrap();
        old_db
            .execute_batch(include_str!("resources/shema-old.sql"))
            .unwrap();
        old_db.execute_batch(PREVIOUS_VERSION_DATA).unwrap();

        // The migration fails on its first error, unlike the sqlite3 tool.
        let mut db = connect_test();
        create_tables(&mut db).unwrap();
        let migration = include_str!("resources/migration.sql");
        assert!(migration.contains("'./storage.db'"));
        db.execute_batch(&migration.replace("'./storage.db'", &format!("'{old_uri}'")))
            .unwrap();

        let rows = |sql: &str| -> Vec<String> {
            db.prepare(sql)
                .unwrap()
                .query_map([], |row| row.get(0))
                .unwrap()
                .collect::<Result<_, _>>()
                .unwrap()
        };

        // Admins: all on all the entities.
        assert_eq!(rows("SELECT admin_person_id || '' FROM admin"), ["1"]);

        // The permissions of the members, on their entities: none for the
        // admin and the person with no entity; the manager only on the
        // storages of the entity they do not manage.
        assert_eq!(
            rows(
                "SELECT person || ' ' || permission_name || ' ' || permission_item || ' ' || IFNULL(permission_entity, '-')
                 FROM permission ORDER BY 1"
            ),
            [
                // Not all on entity 2, they manage, nor on the products.
                "2 w storages 3",
                // w over r; not on entity 3, of which 3 is not a member.
                "3 w storages 2",
                // On all the entities: on each of their entities.
                "4 r storages 2",
                "4 r storages 3",
                // Writing the products read the restricted products too.
                "5 r rproducts -",
                "5 w products -",
                // all on all of entity 3.
                "7 r rproducts -",
                "7 w products -",
                "7 w storages 3",
            ]
        );

        // The units of a new database, the item unit included, and the unit
        // added by hand.
        assert_eq!(
            rows("SELECT COUNT(*) || '' FROM unit"),
            [(UNITS.len() + 1).to_string()]
        );
        assert_eq!(
            rows("SELECT unit_label || ' ' || unit_type FROM unit WHERE unit_id > 25"),
            ["mmol quantity"]
        );

        // The products, with their type and the new units of their temperature
        // and concentration: a value without unit gets °C or %.
        assert_eq!(
            rows(
                "SELECT product_id || ' ' || product_type || ' ' || IFNULL(t.unit_label, '-')
                    || ' ' || IFNULL(c.unit_label, '-')
                 FROM product
                 LEFT JOIN unit t ON t.unit_id = unit_temperature
                 LEFT JOIN unit c ON c.unit_id = unit_concentration
                 ORDER BY product_id"
            ),
            [
                "1 chem °C -",
                "2 chem K -",
                "3 chem - -",
                "4 bio - -",
                "5 cons - -",
                "6 chem °C %"
            ]
        );

        // The consumable without producer reference is given the "unknown" one,
        // of an "unknown" producer; the other products keep theirs.
        assert_eq!(
            rows(
                "SELECT product_id || ' ' || IFNULL(producer_ref_label || ' of ' || producer_label, '-')
                 FROM product
                 LEFT JOIN producer_ref ON producer_ref_id = product.producer_ref
                 LEFT JOIN producer ON producer.producer_id = producer_ref.producer
                 ORDER BY product_id"
            ),
            ["1 -", "2 -", "3 -", "4 REF of P", "5 unknown of unknown", "6 -"]
        );

        // The storages, with the new units; a quantity without unit, or in the
        // unit with no type, is a number of items, a concentration without
        // unit is in %.
        assert_eq!(
            rows(
                "SELECT storage_id || ' ' || IFNULL(q.unit_label, '-') || ' ' || IFNULL(c.unit_label, '-')
                 FROM storage
                 LEFT JOIN unit q ON q.unit_id = unit_quantity
                 LEFT JOIN unit c ON c.unit_id = unit_concentration
                 ORDER BY storage_id"
            ),
            [
                "1 L -",
                "2 mL mM",
                "3 kg mg/L",
                "4 dm µM",
                "5 mmol -",
                "6 item -",
                // In a store location that can not store: kept.
                "7 L -",
                "8 item %"
            ]
        );

        // The memberships and managers are kept; the emails are lowercased.
        assert_eq!(rows("SELECT COUNT(*) || '' FROM personentities"), ["9"]);
        assert_eq!(
            rows("SELECT entitypeople_person_id || '' FROM entitypeople ORDER BY 1"),
            ["1", "2"]
        );
        assert_eq!(
            rows("SELECT person_email FROM person WHERE person_id IN (3, 8) ORDER BY person_id"),
            ["user@x_3", "user@x"]
        );

        assert_eq!(rows("PRAGMA foreign_key_check"), Vec::<String>::new());
        assert_eq!(
            rows("SELECT user_version || '' FROM pragma_user_version"),
            ["10"]
        );
    }

    /// The text of the first column of `sql`.
    fn text(db: &Connection, sql: &str) -> Option<String> {
        db.query_row(sql, [], |row| row.get(0)).unwrap()
    }

    #[test]
    fn sanitize_keeps_valid_rows() {
        let mut db = crate::test_utils::init_test_with_fixture();
        let changes = db.total_changes();

        // The base data and the fixture are valid and clean: nothing to save.
        sanitize(&mut db, false).unwrap();
        assert_eq!(db.total_changes(), changes);
    }

    #[test]
    fn sanitize_cleans_every_table() {
        let mut db = crate::test_utils::init_test_with_fixture();
        db.execute_batch(
            "UPDATE cas_number SET cas_number_label = ' 7732-18-5 ', cas_number_cmr = ' ' WHERE cas_number_label = '7732-18-5';
             UPDATE name SET name_label = ' ethyl alcohol ' WHERE name_id = 7;
             UPDATE empirical_formula SET empirical_formula_label = 'OC3H6' WHERE empirical_formula_id = 4;
             UPDATE tag SET tag_label = ' ' || tag_label || ' ' WHERE tag_id = 1;
             UPDATE hazard_statement SET hazard_statement_label = hazard_statement_label || ' ', hazard_statement_cmr = '' WHERE hazard_statement_reference = 'H350';
             UPDATE producer_ref SET producer_ref_label = ' ETOH-96 ' WHERE producer_ref_id = 1;
             UPDATE unit SET unit_label = ' ' || unit_label WHERE unit_label = 'mL';
             UPDATE entity SET entity_description = ' ' WHERE entity_id = 4;
             UPDATE person SET person_email = ' ' || upper(person_email) WHERE person_id = 6;
             UPDATE store_location SET store_location_name = ' Freezer ', store_location_color = '' WHERE store_location_id = 7;
             UPDATE product SET product_remark = ' a remark ', product_msds = ' ' WHERE product_id = 1;
             UPDATE storage SET storage_comment = ' a comment ', storage_batch_number = '' WHERE storage_id = 1;
             UPDATE borrowing SET borrowing_comment = '  ' WHERE borrowing_id = 1;",
        )
        .unwrap();
        let tag = text(&db, "SELECT trim(tag_label) FROM tag WHERE tag_id = 1");
        let hazard_statement = text(
            &db,
            "SELECT trim(hazard_statement_label) FROM hazard_statement WHERE hazard_statement_reference = 'H350'",
        );
        let email = text(
            &db,
            "SELECT lower(trim(person_email)) FROM person WHERE person_id = 6",
        );

        sanitize(&mut db, false).unwrap();

        for (sql, expected) in [
            (
                "SELECT cas_number_cmr FROM cas_number WHERE cas_number_label = '7732-18-5'",
                None,
            ),
            (
                "SELECT name_label FROM name WHERE name_id = 7",
                Some("ETHYL ALCOHOL".to_string()),
            ),
            (
                "SELECT empirical_formula_label FROM empirical_formula WHERE empirical_formula_id = 4",
                Some("C3H6O".to_string()),
            ),
            ("SELECT tag_label FROM tag WHERE tag_id = 1", tag),
            (
                "SELECT hazard_statement_label FROM hazard_statement WHERE hazard_statement_reference = 'H350'",
                hazard_statement,
            ),
            (
                "SELECT hazard_statement_cmr FROM hazard_statement WHERE hazard_statement_reference = 'H350'",
                None,
            ),
            (
                "SELECT producer_ref_label FROM producer_ref WHERE producer_ref_id = 1",
                Some("ETOH-96".to_string()),
            ),
            (
                "SELECT unit_label FROM unit WHERE unit_label = 'mL'",
                Some("mL".to_string()),
            ),
            (
                "SELECT entity_description FROM entity WHERE entity_id = 4",
                None,
            ),
            ("SELECT person_email FROM person WHERE person_id = 6", email),
            (
                "SELECT store_location_name FROM store_location WHERE store_location_id = 7",
                Some("Freezer".to_string()),
            ),
            (
                "SELECT store_location_color FROM store_location WHERE store_location_id = 7",
                None,
            ),
            (
                "SELECT product_remark FROM product WHERE product_id = 1",
                Some("a remark".to_string()),
            ),
            (
                "SELECT product_msds FROM product WHERE product_id = 1",
                None,
            ),
            (
                "SELECT storage_comment FROM storage WHERE storage_id = 1",
                Some("a comment".to_string()),
            ),
            (
                "SELECT storage_batch_number FROM storage WHERE storage_id = 1",
                None,
            ),
            (
                "SELECT borrowing_comment FROM borrowing WHERE borrowing_id = 1",
                None,
            ),
        ] {
            assert_eq!(text(&db, sql), expected, "{sql}");
        }

        // Once sanitized, the rows are kept.
        let changes = db.total_changes();
        sanitize(&mut db, false).unwrap();
        assert_eq!(db.total_changes(), changes);
    }

    #[test]
    fn sanitize_keeps_a_row_sanitized_into_another() {
        let mut db = crate::test_utils::init_test_with_fixture();
        db.execute(
            "UPDATE name SET name_label = 'water ' WHERE name_id = 7",
            [],
        )
        .unwrap();

        assert!(sanitize(&mut db, false).is_err());

        sanitize(&mut db, true).unwrap();
        assert_eq!(
            text(&db, "SELECT name_label FROM name WHERE name_id = 7"),
            Some("water ".to_string())
        );
    }

    #[test]
    fn sanitize_invalid_row() {
        let mut db = crate::test_utils::init_test_with_fixture();
        db.execute_batch(
            "UPDATE cas_number SET cas_number_label = ' 1-2-3 ' WHERE cas_number_label = '7732-18-5';
             UPDATE name SET name_label = ' ethyl alcohol ' WHERE name_id = 7;",
        )
        .unwrap();
        let name = "SELECT name_label FROM name WHERE name_id = 7";

        // Without skip_errors, nothing is saved.
        assert!(sanitize(&mut db, false).is_err());
        assert_eq!(text(&db, name), Some(" ethyl alcohol ".to_string()));

        // With skip_errors, the invalid row keeps its cleaned values, and the
        // next rows are sanitized.
        sanitize(&mut db, true).unwrap();
        assert_eq!(
            text(
                &db,
                "SELECT cas_number_label FROM cas_number WHERE cas_number_label LIKE '%1-2-3%'"
            ),
            Some("1-2-3".to_string())
        );
        assert_eq!(text(&db, name), Some("ETHYL ALCOHOL".to_string()));
    }

    /// The rows of `sql`, one text per row.
    fn texts(db: &Connection, sql: &str) -> Vec<String> {
        db.prepare(sql)
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
    }

    #[test]
    fn sanitize_fixes_the_people() {
        let mut db = crate::test_utils::init_test_with_fixture();
        let permissions = |db: &Connection| {
            texts(
                db,
                "SELECT person || ' ' || permission_name || ' ' || permission_item || ' ' || IFNULL(permission_entity, '')
                 FROM permission ORDER BY 1",
            )
        };
        let valid_permissions = permissions(&db);
        db.execute_batch(
            // The admin (1) is a member and a manager of Geology (4), with a
            // permission.
            "INSERT INTO personentities (personentities_person_id, personentities_entity_id) VALUES (1, 4);
             INSERT INTO entitypeople (entitypeople_entity_id, entitypeople_person_id) VALUES (4, 1);
             INSERT INTO permission (person, permission_name, permission_item, permission_entity) VALUES (1, 'w', 'products', NULL);
             -- chemistry.manager (2) is not a member of Chemistry (1), which they
             -- manage, and has permissions on the products and on Chemistry.
             DELETE FROM personentities WHERE personentities_person_id = 2;
             INSERT INTO permission (person, permission_name, permission_item, permission_entity) VALUES
                 (2, 'w', 'products', NULL), (2, 'w', 'storages', 1);
             -- new.user (6) has no entity, biology.user (5) is not a member of
             -- Chemistry (1).
             INSERT INTO permission (person, permission_name, permission_item, permission_entity) VALUES
                 (6, 'r', 'rproducts', NULL), (5, 'w', 'storages', 1);
             -- physics.manager (9) reads the storages of Biology (2), which they
             -- do not manage: kept.
             INSERT INTO permission (person, permission_name, permission_item, permission_entity) VALUES
                 (9, 'r', 'storages', 2);",
        )
        .unwrap();

        sanitize(&mut db, false).unwrap();

        let mut expected_permissions = valid_permissions;
        expected_permissions.push("9 r storages 2".to_string());
        expected_permissions.sort();
        assert_eq!(permissions(&db), expected_permissions);
        assert_eq!(
            texts(
                &db,
                "SELECT 'member of ' || personentities_entity_id FROM personentities WHERE personentities_person_id IN (1, 2)
                 UNION ALL SELECT 'manager of ' || entitypeople_entity_id FROM entitypeople WHERE entitypeople_person_id IN (1, 2)"
            ),
            ["member of 1", "manager of 1"]
        );

        // Once fixed, the people are kept.
        let changes = db.total_changes();
        sanitize(&mut db, false).unwrap();
        assert_eq!(db.total_changes(), changes);
    }

    #[test]
    fn sanitize_reports_the_rules_it_can_not_fix() {
        for sql in [
            // A store location of Biology in one of Chemistry.
            "UPDATE store_location SET store_location = 1 WHERE store_location_id = 6",
            // Room 101 inside its Shelf.
            "UPDATE store_location SET store_location = 3 WHERE store_location_id = 1",
            // The borrowing of a storage history row.
            "UPDATE borrowing SET storage = 4 WHERE borrowing_id = 1",
            // A quantity unit as the temperature unit of a product, or as the
            // concentration unit of a storage.
            "UPDATE product SET unit_temperature = (SELECT unit_id FROM unit WHERE unit_label = 'mL') WHERE product_id = 2",
            "UPDATE storage SET storage_concentration = 1, unit_concentration = (SELECT unit_id FROM unit WHERE unit_label = 'mL') WHERE storage_id = 1",
        ] {
            let mut db = crate::test_utils::init_test_with_fixture();
            db.execute(sql, []).unwrap();

            assert!(sanitize(&mut db, false).is_err(), "{sql}");
            // The row is kept, and the other rows sanitized.
            sanitize(&mut db, true).unwrap();
        }
    }
}
