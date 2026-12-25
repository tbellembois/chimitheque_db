#[cfg(test)]
mod tests {
    use crate::test_utils::*;

    #[test]
    fn test_fixture_labels_are_found() {
        let db = init_test_with_fixture();
        let count = |sql: &str| -> i64 { db.query_row(sql, [], |row| row.get(0)).unwrap() };

        // The base data rows are referred to by label: none must be missing.
        assert_eq!(
            count(
                "SELECT COUNT(*) FROM product WHERE product_id = 2 AND (cas_number IS NULL OR physical_state IS NULL OR signal_word IS NULL OR producer_ref IS NULL OR unit_molecular_weight IS NULL OR unit_temperature IS NULL OR unit_concentration IS NULL)"
            ),
            0
        );
        assert_eq!(
            count("SELECT COUNT(*) FROM product WHERE product_id = 5 AND category IS NULL"),
            0
        );
        assert_eq!(
            count("SELECT COUNT(*) FROM producer_ref WHERE producer IS NULL"),
            0
        );
        assert_eq!(
            count("SELECT COUNT(*) FROM supplier_ref WHERE supplier IS NULL"),
            0
        );
        assert_eq!(
            count("SELECT COUNT(*) FROM storage WHERE unit_quantity IS NULL"),
            0
        );
        assert_eq!(
            count("SELECT COUNT(*) FROM storage WHERE storage_id = 2 AND supplier IS NULL"),
            0
        );
        for (table, column, expected) in [
            ("productsymbols", "productsymbols_symbol_id", 3),
            (
                "producthazardstatements",
                "producthazardstatements_hazard_statement_id",
                4,
            ),
            (
                "productprecautionarystatements",
                "productprecautionarystatements_precautionary_statement_id",
                1,
            ),
            (
                "productclassesofcompounds",
                "productclassesofcompounds_class_of_compound_id",
                1,
            ),
            ("producttags", "producttags_tag_id", 1),
        ] {
            assert_eq!(
                count(&format!("SELECT COUNT({column}) FROM {table}")),
                expected,
                "{table}"
            );
        }

        // The foreign keys hold.
        assert_eq!(count("SELECT COUNT(*) FROM pragma_foreign_key_check"), 0);

        // The rules across rows hold.
        assert_eq!(broken_rules(&db), Vec::<&str>::new());
    }

    #[test]
    fn test_broken_rules_finds_each_rule() {
        use profiles::*;

        // One row breaking each rule of RULES, in its order, on the fixture.
        let breaks = [
            // Cabinet [CB], of Biology, in Room 101, of Chemistry.
            "UPDATE store_location SET store_location = 1 WHERE store_location_id = 6".to_string(),
            // Room 101 in its Shelf.
            "UPDATE store_location SET store_location = 3 WHERE store_location_id = 1".to_string(),
            // Storage 2, with history row 4, a history row of storage 1.
            "UPDATE storage SET storage = 1 WHERE storage_id = 2".to_string(),
            // History row 4 borrowed.
            format!(
                "INSERT INTO borrowing (person, borrower, storage) VALUES ({CHEMISTRY_USER}, {CHEMISTRY_USER}, 4)"
            ),
            format!("INSERT INTO personentities VALUES ({ADMIN}, 1)"),
            format!("INSERT INTO entitypeople VALUES (1, {ADMIN})"),
            format!("INSERT INTO permission VALUES ({ADMIN}, 'w', 'products', NULL)"),
            // Manager of Geology, of which they are not a member.
            format!("INSERT INTO entitypeople VALUES (4, {CHEMISTRY_USER})"),
            format!("INSERT INTO permission VALUES ({NEW_USER}, 'r', 'rproducts', NULL)"),
        ];
        assert_eq!(breaks.len(), RULES.len());
        for (sql, (rule, _)) in breaks.iter().zip(RULES) {
            let db = init_test_with_fixture();
            db.execute_batch(sql).unwrap();
            assert!(broken_rules(&db).contains(&rule), "{sql}");
        }
    }
}
