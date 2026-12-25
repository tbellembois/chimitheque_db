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

        // The foreign keys hold; the rules across rows are checked by
        // chimitheque_migrate.
        assert_eq!(count("SELECT COUNT(*) FROM pragma_foreign_key_check"), 0);
    }
}
