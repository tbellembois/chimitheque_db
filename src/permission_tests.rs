#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use crate::permission::{
        person_belongs_to_entity, person_can_access_storages, person_can_read_products,
        person_can_read_restricted_products, person_can_write_products, person_manages_entity,
    };
    use crate::test_utils::profiles::*;
    use rusqlite::Connection;

    // The fixture, where new.user (person 6) is a member of Chemistry (1) with
    // only the given permissions, as (name, item, entity) tuples.
    const PERSON_ID: u64 = 6;

    fn init_test_permissions(permissions: &[(&str, &str, Option<u64>)]) -> Connection {
        let db = crate::test_utils::init_test_with_fixture();
        db.execute(
            "INSERT INTO personentities (personentities_person_id, personentities_entity_id) VALUES (?1, 1)",
            [PERSON_ID],
        )
        .unwrap();
        for (name, item, entity) in permissions {
            db.execute(
                "INSERT INTO permission (person, permission_name, permission_item, permission_entity) VALUES (?1, ?2, ?3, ?4)",
                (PERSON_ID, name, item, entity),
            )
            .unwrap();
        }
        db
    }

    #[test]
    fn test_person_can_access_storages() {
        let access = |permissions: &[(&str, &str, Option<u64>)], write, entity_id| {
            let db = init_test_permissions(permissions);
            person_can_access_storages(&db, PERSON_ID, write, entity_id).unwrap()
        };

        // r reads, w reads and writes, on the entity only.
        assert!(access(&[("r", "storages", Some(1))], false, Some(1)));
        assert!(!access(&[("r", "storages", Some(1))], true, Some(1)));
        assert!(access(&[("w", "storages", Some(1))], false, Some(1)));
        assert!(access(&[("w", "storages", Some(1))], true, Some(1)));
        assert!(!access(&[("w", "storages", Some(1))], false, Some(2)));

        // Any entity.
        assert!(access(&[("r", "storages", Some(1))], false, None));
        assert!(!access(&[("r", "storages", Some(1))], true, None));

        // Other items, or no permission: being a member is not enough.
        assert!(!access(&[("w", "products", None)], false, None));
        assert!(!access(&[], false, None));
    }

    #[test]
    fn test_person_can_write_and_read_restricted_products() {
        let db = init_test_permissions(&[("w", "products", None)]);
        assert!(person_can_write_products(&db, PERSON_ID).unwrap());
        assert!(!person_can_read_restricted_products(&db, PERSON_ID).unwrap());

        let db = init_test_permissions(&[("r", "rproducts", None)]);
        assert!(!person_can_write_products(&db, PERSON_ID).unwrap());
        assert!(person_can_read_restricted_products(&db, PERSON_ID).unwrap());

        let db = init_test_permissions(&[("w", "storages", Some(1))]);
        assert!(!person_can_write_products(&db, PERSON_ID).unwrap());
        assert!(!person_can_read_restricted_products(&db, PERSON_ID).unwrap());
    }

    // The roles and permissions of the fixture profiles.

    #[test]
    fn test_profiles_can_access_storages() {
        let db = crate::test_utils::init_test_with_fixture();
        let access = |person_id, write, entity_id| {
            person_can_access_storages(&db, person_id, write, entity_id).unwrap()
        };

        // (person, read Chemistry, write Chemistry, read Biology, write Biology,
        // read and write Physics)
        for (person_id, chemistry_r, chemistry_w, biology_r, biology_w, physics) in [
            (ADMIN, true, true, true, true, true),
            (CHEMISTRY_MANAGER, true, true, false, false, false),
            (CHEMISTRY_USER, true, true, false, false, false),
            (BIOLOGY_MANAGER, false, false, true, true, false),
            (BIOLOGY_USER, false, false, true, false, false),
            (NEW_USER, false, false, false, false, false),
            (CHEMISTRY_BIOLOGY_READER, true, false, true, false, false),
            (PRODUCT_EDITOR, false, false, false, false, false),
            // A manager has no access to the storages of the other entities,
            // even of an entity they are a member of.
            (PHYSICS_MANAGER, false, false, false, false, true),
        ] {
            assert_eq!(
                access(person_id, false, Some(1)),
                chemistry_r,
                "{person_id}"
            );
            assert_eq!(access(person_id, true, Some(1)), chemistry_w, "{person_id}");
            assert_eq!(access(person_id, false, Some(2)), biology_r, "{person_id}");
            assert_eq!(access(person_id, true, Some(2)), biology_w, "{person_id}");
            assert_eq!(access(person_id, false, Some(3)), physics, "{person_id}");
            assert_eq!(access(person_id, true, Some(3)), physics, "{person_id}");
            assert_eq!(
                access(person_id, false, None),
                chemistry_r || biology_r || physics,
                "{person_id}"
            );
            // Geology (4), with no member: the admin only.
            assert_eq!(
                access(person_id, false, Some(4)),
                person_id == ADMIN,
                "{person_id}"
            );
        }
    }

    #[test]
    fn test_profiles_roles() {
        let db = crate::test_utils::init_test_with_fixture();

        // (person, reads the products, writes the products, reads the restricted
        // products, manages Chemistry, manages any entity)
        for (person_id, read, write, restricted, manages_chemistry, manages) in [
            (ADMIN, true, true, true, true, true),
            (CHEMISTRY_MANAGER, true, true, true, true, true),
            (CHEMISTRY_USER, true, false, false, false, false),
            (BIOLOGY_MANAGER, true, true, true, false, true),
            (BIOLOGY_USER, true, false, true, false, false),
            (NEW_USER, false, false, false, false, false),
            (CHEMISTRY_BIOLOGY_READER, true, false, false, false, false),
            (PRODUCT_EDITOR, true, true, false, false, false),
            (PHYSICS_MANAGER, true, true, true, false, true),
        ] {
            assert_eq!(
                person_can_read_products(&db, person_id).unwrap(),
                read,
                "{person_id}"
            );
            assert_eq!(
                person_can_write_products(&db, person_id).unwrap(),
                write,
                "{person_id}"
            );
            assert_eq!(
                person_can_read_restricted_products(&db, person_id).unwrap(),
                restricted,
                "{person_id}"
            );
            assert_eq!(
                person_manages_entity(&db, person_id, Some(1)).unwrap(),
                manages_chemistry,
                "{person_id}"
            );
            assert_eq!(
                person_manages_entity(&db, person_id, None).unwrap(),
                manages,
                "{person_id}"
            );
        }
    }

    #[test]
    fn test_profiles_belong_to_entity() {
        let db = crate::test_utils::init_test_with_fixture();

        // (person, Chemistry, Biology, Physics); Geology (4), with no member:
        // the admin only.
        for (person_id, chemistry, biology, physics) in [
            (ADMIN, true, true, true),
            (CHEMISTRY_MANAGER, true, false, false),
            (CHEMISTRY_USER, true, false, false),
            (BIOLOGY_MANAGER, false, true, false),
            (BIOLOGY_USER, false, true, false),
            (NEW_USER, false, false, false),
            (CHEMISTRY_BIOLOGY_READER, true, true, false),
            (PRODUCT_EDITOR, true, false, false),
            (PHYSICS_MANAGER, false, true, true),
        ] {
            for (entity_id, expected) in [
                (1, chemistry),
                (2, biology),
                (3, physics),
                (4, person_id == ADMIN),
            ] {
                assert_eq!(
                    person_belongs_to_entity(&db, person_id, Some(entity_id)).unwrap(),
                    expected,
                    "{person_id} {entity_id}"
                );
            }
            assert_eq!(
                person_belongs_to_entity(&db, person_id, None).unwrap(),
                person_id != NEW_USER,
                "{person_id}"
            );
        }

        // The admin, before the first entity is created.
        db.execute_batch(
            "DELETE FROM permission; DELETE FROM entitypeople; DELETE FROM personentities;
             DELETE FROM storage; DELETE FROM store_location; DELETE FROM entity;",
        )
        .unwrap();
        assert!(person_belongs_to_entity(&db, ADMIN, None).unwrap());
        assert!(person_can_access_storages(&db, ADMIN, true, None).unwrap());
        assert!(person_can_read_products(&db, ADMIN).unwrap());
        assert!(!person_belongs_to_entity(&db, CHEMISTRY_USER, None).unwrap());
        assert!(!person_can_access_storages(&db, CHEMISTRY_USER, false, None).unwrap());
    }

    #[test]
    fn test_manager_not_member_belongs_to_entity() {
        let db = crate::test_utils::init_test_with_fixture();

        // A manager who is not a member any more, saved before the rules of
        // the schema, still belongs to the entity.
        crate::test_utils::execute_before_the_rules(
            &db,
            &format!(
                "DELETE FROM personentities WHERE personentities_person_id = {CHEMISTRY_MANAGER}"
            ),
        );
        assert!(person_belongs_to_entity(&db, CHEMISTRY_MANAGER, Some(1)).unwrap());
    }
}
