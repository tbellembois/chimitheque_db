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
                 INSERT INTO person (person_id, person_email) VALUES (1, 'admin@example.com');",
            )
            .unwrap();

        let insert = |product_id: i64, product_type: &str| {
            db_connection.execute(
                "INSERT INTO product (product_id, product_type, name, person) VALUES (?1, ?2, 1, 1)",
                params![product_id, product_type],
            )
        };
        for (product_id, product_type) in [(1, "chem"), (2, "bio"), (3, "cons")] {
            insert(product_id, product_type).unwrap();
        }
        let error = insert(4, "xyz").unwrap_err();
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

    /// A new database with foreign keys on, one name, person, entity and product;
    /// the person is a member of the entity.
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
                 INSERT INTO personentities (personentities_person_id, personentities_entity_id) VALUES (1, 1);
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
            // Rows referring to themselves.
            "INSERT INTO store_location (store_location_id, store_location_name, entity, store_location) VALUES (5, 'a', 1, 5)",
            "INSERT INTO unit (unit_id, unit_label, unit_type, unit) VALUES (5, 'x', 'quantity', 5)",
            "INSERT INTO storage (storage_id, product, store_location, storage) VALUES (5, 1, 1, 5)",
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
                 INSERT INTO person (person_id, person_email) VALUES (2, 'other@example.com');
                 INSERT INTO admin (admin_person_id) VALUES (2);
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
    fn an_entity_with_members_can_not_be_deleted() {
        // The permissions on an entity are the ones of its members: an entity
        // with members, and so with permissions, can not be deleted.
        let db_connection = constraints_db();
        db_connection
            .execute(
                "INSERT INTO permission (person, permission_name, permission_item, permission_entity)
                    VALUES (1, 'w', 'storages', 1)",
                [],
            )
            .unwrap();
        assert_rejected(
            &db_connection,
            "DELETE FROM entity WHERE entity_id = 1",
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
}
