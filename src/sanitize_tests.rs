#[cfg(test)]
mod tests {
    use crate::sanitize::*;
    use rusqlite::Connection;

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
        crate::test_utils::execute_before_the_rules(
            &db,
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
        );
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
        crate::test_utils::execute_before_the_rules(
            &db,
            "UPDATE name SET name_label = 'water ' WHERE name_id = 7",
        );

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
        crate::test_utils::execute_before_the_rules(
            &db,
            "UPDATE cas_number SET cas_number_label = ' 1-2-3 ' WHERE cas_number_label = '7732-18-5';
             UPDATE name SET name_label = ' ethyl alcohol ' WHERE name_id = 7;",
        );
        let name = "SELECT name_label FROM name WHERE name_id = 7";

        // Without skip_errors, nothing is saved.
        assert!(sanitize(&mut db, false).is_err());
        assert_eq!(text(&db, name), Some(" ethyl alcohol ".to_string()));

        // With skip_errors, the invalid row is left unchanged, and the next
        // rows are sanitized.
        sanitize(&mut db, true).unwrap();
        assert_eq!(
            text(
                &db,
                "SELECT cas_number_label FROM cas_number WHERE cas_number_label LIKE '%1-2-3%'"
            ),
            Some(" 1-2-3 ".to_string())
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
        crate::test_utils::execute_before_the_rules(
            &db,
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
        );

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
        // Saved before the rules of the schema, which refuse them now.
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
            crate::test_utils::execute_before_the_rules(&db, sql);

            assert!(sanitize(&mut db, false).is_err(), "{sql}");
            // The row is kept, and the other rows sanitized.
            sanitize(&mut db, true).unwrap();
        }
    }
}
