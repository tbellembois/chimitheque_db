#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use crate::stock::compute_stock;
    use crate::test_utils::in_transaction;
    use crate::test_utils::profiles::*;
    use rusqlite::Connection;

    // See the fixture description in resources/test_fixture.sql. Ethanol (2) is
    // stored on Shelf (3, Chemistry): 500 mL, with a history row of 1 L; in
    // Fridge (4, Chemistry): 2 L archived; in Cabinet [CB] (6, Biology): 1 L.
    const ETHANOL: u64 = 2;
    // Acetone (4) is restricted: 1 L in Cabinet [CA] (Chemistry).
    const ACETONE: u64 = 4;
    // Sodium chloride (3) has no storage: the tests give it some.
    const SODIUM_CHLORIDE: u64 = 3;

    // Base data unit ids.
    const L: u64 = 1;
    const ML: u64 = 2;
    const G: u64 = 4;
    const KG: u64 = 5;
    const ITEM: u64 = 25;

    // The fixture, with the given storages of sodium chloride on Shelf (3), as
    // (quantity, unit id, archived) tuples.
    fn init_test_stock(storages: &[(f64, Option<u64>, bool)]) -> Connection {
        let db = crate::test_utils::init_test_with_fixture();
        for (quantity, unit_id, archive) in storages {
            db.execute(
                "INSERT INTO storage (storage_quantity, unit_quantity, storage_archive, person, product, store_location)
                 VALUES (?1, ?2, ?3, 3, ?4, 3)",
                (quantity, unit_id, archive, SODIUM_CHLORIDE),
            )
            .unwrap();
        }
        db
    }

    // Gives new.user (6), who has no entity, only the given permissions, as
    // (name, item, entity) tuples: saved before the rules of the schema, which
    // refuse them now.
    fn set_permissions(db: &Connection, permissions: &[(&str, &str, Option<u64>)]) {
        let inserts: Vec<String> = permissions
            .iter()
            .map(|(name, item, entity)| {
                let entity = entity.map_or("NULL".to_string(), |entity| entity.to_string());
                format!(
                    "INSERT INTO permission (person, permission_name, permission_item, permission_entity)
                     VALUES (6, '{name}', '{item}', {entity});"
                )
            })
            .collect();
        crate::test_utils::execute_before_the_rules(
            db,
            &format!(
                "DELETE FROM permission WHERE person = 6; {}",
                inserts.join(" ")
            ),
        );
    }

    // The stock lines as (store location, unit label, quantity) tuples, sorted.
    fn stock_lines(
        db: &Connection,
        product_id: u64,
        person_id: u64,
    ) -> Vec<(String, Option<String>, f64)> {
        let mut lines: Vec<(String, Option<String>, f64)> =
            compute_stock(db, product_id, person_id)
                .unwrap()
                .into_iter()
                .map(|stock| {
                    (
                        stock.store_location.store_location_name,
                        stock.unit.map(|unit| unit.unit_label),
                        stock.quantity,
                    )
                })
                .collect();
        lines.sort_by(|a, b| (&a.0, &a.1).cmp(&(&b.0, &b.1)));
        lines
    }

    fn assert_stock(
        lines: &[(String, Option<String>, f64)],
        expected: &[(&str, Option<&str>, f64)],
    ) {
        assert_eq!(lines.len(), expected.len(), "{lines:?}");
        for ((location, unit, quantity), (expected_location, expected_unit, expected_quantity)) in
            lines.iter().zip(expected)
        {
            assert_eq!(location, expected_location, "{lines:?}");
            assert_eq!(unit.as_deref(), *expected_unit, "{lines:?}");
            assert!(
                (quantity - expected_quantity).abs() < 1e-9,
                "{lines:?} expected {expected:?}"
            );
        }
    }

    #[test]
    fn test_compute_stock_of_the_fixture() {
        let db = crate::test_utils::init_test_with_fixture();

        // The archived storage and the history row are not counted.
        assert_stock(
            &stock_lines(&db, ETHANOL, 1),
            &[("Cabinet [CB]", Some("L"), 1.0), ("Shelf", Some("L"), 0.5)],
        );
    }

    #[test]
    fn test_compute_stock_sums_by_base_unit() {
        // 1 L + 500 mL, and 200 g + 3 kg.
        let db = init_test_stock(&[
            (1.0, Some(L), false),
            (500.0, Some(ML), false),
            (200.0, Some(G), false),
            (3.0, Some(KG), false),
        ]);

        assert_stock(
            &stock_lines(&db, SODIUM_CHLORIDE, 1),
            &[("Shelf", Some("L"), 1.5), ("Shelf", Some("g"), 3200.0)],
        );
    }

    #[test]
    fn test_compute_stock_without_quantity() {
        // A number of items, and a storage without quantity nor unit: not
        // counted.
        let db = init_test_stock(&[(12.0, Some(ITEM), false)]);
        db.execute(
            "INSERT INTO storage (person, product, store_location) VALUES (3, ?1, 3)",
            [SODIUM_CHLORIDE],
        )
        .unwrap();

        assert_stock(
            &stock_lines(&db, SODIUM_CHLORIDE, 1),
            &[("Shelf", Some("item"), 12.0)],
        );
    }

    #[test]
    fn test_compute_stock_archived() {
        let db = init_test_stock(&[
            (2.0, Some(L), false),
            // Archived: not counted.
            (100.0, Some(L), true),
            (100.0, Some(ML), true),
        ]);

        assert_stock(
            &stock_lines(&db, SODIUM_CHLORIDE, 1),
            &[("Shelf", Some("L"), 2.0)],
        );
    }

    #[test]
    fn test_compute_stock_without_history() {
        let db = crate::test_utils::init_test_with_fixture();
        let mut storage = chimitheque_types::storage::Storage::default();
        storage.product.product_id = Some(SODIUM_CHLORIDE);
        storage.person.person_id = Some(3);
        storage.store_location.store_location_id = Some(3);
        storage.storage_quantity = Some(1.0);
        storage.unit_quantity = Some(chimitheque_types::unit::Unit {
            unit_id: Some(L),
            ..Default::default()
        });

        // Created, then updated twice: two history rows.
        let storage_ids = in_transaction(&db, |db_transaction| {
            crate::storage::create_update_storage(db_transaction, storage.clone(), 1, false)
        })
        .unwrap();
        storage.storage_id = Some(storage_ids[0]);
        for quantity in [2.0, 3.0] {
            storage.storage_quantity = Some(quantity);
            in_transaction(&db, |db_transaction| {
                crate::storage::create_update_storage(db_transaction, storage.clone(), 1, false)
            })
            .unwrap();
        }

        assert_stock(
            &stock_lines(&db, SODIUM_CHLORIDE, 1),
            &[("Shelf", Some("L"), 3.0)],
        );
    }

    #[test]
    fn test_compute_stock_permissions() {
        let db = crate::test_utils::init_test_with_fixture();
        let chemistry = [("Shelf", Some("L"), 0.5)];
        let biology = [("Cabinet [CB]", Some("L"), 1.0)];
        let all = [("Cabinet [CB]", Some("L"), 1.0), ("Shelf", Some("L"), 0.5)];

        // The stock of the entities the person reads the storages of.
        for (person_id, expected) in [
            (ADMIN, &all[..]),
            (CHEMISTRY_MANAGER, &chemistry[..]),
            (CHEMISTRY_USER, &chemistry[..]),
            (BIOLOGY_MANAGER, &biology[..]),
            (BIOLOGY_USER, &biology[..]),
            (NEW_USER, &[][..]),
            (CHEMISTRY_BIOLOGY_READER, &all[..]),
            (PRODUCT_EDITOR, &[][..]),
            // A member of Biology, managing Physics: not the Biology stock.
            (PHYSICS_MANAGER, &[][..]),
        ] {
            assert_stock(&stock_lines(&db, ETHANOL, person_id), expected);
        }

        // A permission on another item gives nothing.
        set_permissions(&db, &[("w", "products", None), ("r", "rproducts", None)]);
        assert_stock(&stock_lines(&db, ETHANOL, NEW_USER), &[]);
    }

    #[test]
    fn test_compute_stock_with_several_matching_permissions() {
        let db = crate::test_utils::init_test_with_fixture();

        // An admin, with permissions on Chemistry and Biology: each storage is
        // counted once.
        crate::test_utils::execute_before_the_rules(
            &db,
            "INSERT INTO admin (admin_person_id) VALUES (6)",
        );
        set_permissions(
            &db,
            &[("w", "storages", Some(1)), ("r", "storages", Some(2))],
        );
        assert_stock(
            &stock_lines(&db, ETHANOL, 6),
            &[("Cabinet [CB]", Some("L"), 1.0), ("Shelf", Some("L"), 0.5)],
        );
    }

    #[test]
    fn test_compute_stock_of_a_restricted_product() {
        let db = crate::test_utils::init_test_with_fixture();
        let cabinet = [("Cabinet [CA]", Some("L"), 1.0)];

        // As in get_products: only for the people who can read the restricted
        // products.
        for (person_id, expected) in [
            (ADMIN, &cabinet[..]),
            (CHEMISTRY_MANAGER, &cabinet[..]),
            (CHEMISTRY_USER, &[][..]),
            (CHEMISTRY_BIOLOGY_READER, &[][..]),
            // Reads the restricted products, but not the Chemistry storages.
            (BIOLOGY_USER, &[][..]),
        ] {
            assert_stock(&stock_lines(&db, ACETONE, person_id), expected);
        }

        // product.editor, reading the Chemistry storages: writing the
        // products does not give the restricted ones.
        db.execute(
            "INSERT INTO permission (person, permission_name, permission_item, permission_entity) VALUES (?1, 'r', 'storages', 1)",
            [PRODUCT_EDITOR],
        )
        .unwrap();
        assert_stock(&stock_lines(&db, ACETONE, PRODUCT_EDITOR), &[]);
        assert_stock(
            &stock_lines(&db, ETHANOL, PRODUCT_EDITOR),
            &[("Shelf", Some("L"), 0.5)],
        );

        // chemistry.user, allowed to read the restricted products.
        db.execute(
            "INSERT INTO permission (person, permission_name, permission_item, permission_entity) VALUES (?1, 'r', 'rproducts', NULL)",
            [CHEMISTRY_USER],
        )
        .unwrap();
        assert_stock(&stock_lines(&db, ACETONE, CHEMISTRY_USER), &cabinet);
    }
}
