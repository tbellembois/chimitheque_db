#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use crate::entity::*;
    use crate::test_utils::in_transaction;
    use crate::test_utils::profiles::*;
    use chimitheque_types::{person::Person, sortorder::SortOrder};
    use rusqlite::Connection;

    // See the fixture description in resources/test_fixture.sql: Chemistry
    // (1, managed by 2), Biology (2, managed by 4), Physics (3, managed by 9,
    // no store location), Geology (4, empty).

    fn count(db: &Connection, sql: &str) -> i64 {
        db.query_row(sql, [], |row| row.get(0)).unwrap()
    }

    fn names(entities: &[EntityStruct]) -> Vec<&str> {
        entities
            .iter()
            .map(|entity| entity.entity_name.as_str())
            .collect()
    }

    fn manager_ids(db: &Connection, entity_id: u64) -> Vec<u64> {
        let mut stmt = db
            .prepare("SELECT entitypeople_person_id FROM entitypeople WHERE entitypeople_entity_id = ?1 ORDER BY 1")
            .unwrap();
        stmt.query_map([entity_id], |row| row.get(0))
            .unwrap()
            .collect::<Result<Vec<u64>, _>>()
            .unwrap()
    }

    fn person(person_id: u64) -> Person {
        Person {
            person_id: Some(person_id),
            ..Default::default()
        }
    }

    #[test]
    fn test_get_entities_permissions() {
        let db = crate::test_utils::init_test_with_fixture();

        // The admin reads all the entities, the managers and members their
        // entities, the others none.
        for (person_id, expected) in [
            (ADMIN, vec!["Biology", "Chemistry", "Geology", "Physics"]),
            (CHEMISTRY_MANAGER, vec!["Chemistry"]),
            (CHEMISTRY_USER, vec!["Chemistry"]),
            (BIOLOGY_MANAGER, vec!["Biology"]),
            (BIOLOGY_USER, vec!["Biology"]),
            (NEW_USER, vec![]),
            (CHEMISTRY_BIOLOGY_READER, vec!["Biology", "Chemistry"]),
            (PRODUCT_EDITOR, vec!["Chemistry"]),
            // A manager reads the entities they are a member of too.
            (PHYSICS_MANAGER, vec!["Biology", "Physics"]),
        ] {
            let (entities, count) = get_entities(&db, RequestFilter::default(), person_id).unwrap();
            assert_eq!(count, expected.len(), "{person_id}");
            assert_eq!(names(&entities), expected, "{person_id}");
        }

        // A filter does not give more than what the person can read.
        let filter = RequestFilter {
            id: Some(2),
            ..Default::default()
        };
        let (entities, _) = get_entities(&db, filter, CHEMISTRY_MANAGER).unwrap();
        assert_eq!(entities.len(), 0);
    }

    #[test]
    fn test_get_entities_sorting() {
        let db = crate::test_utils::init_test_with_fixture();

        let filter = RequestFilter {
            order: SortOrder::Asc,
            ..Default::default()
        };
        let (entities, _) = get_entities(&db, filter, 1).unwrap();
        assert_eq!(
            names(&entities),
            ["Biology", "Chemistry", "Geology", "Physics"]
        );

        let filter = RequestFilter {
            order: SortOrder::Desc,
            ..Default::default()
        };
        let (entities, _) = get_entities(&db, filter, 1).unwrap();
        assert_eq!(
            names(&entities),
            ["Physics", "Geology", "Chemistry", "Biology"]
        );
    }

    #[test]
    fn test_get_entities_filtering() {
        let db = crate::test_utils::init_test_with_fixture();

        let filter = RequestFilter {
            entity_name: Some("Chemistry".to_string()),
            ..Default::default()
        };
        let (entities, _) = get_entities(&db, filter, 1).unwrap();
        assert_eq!(names(&entities), ["Chemistry"]);

        let filter = RequestFilter {
            id: Some(2),
            ..Default::default()
        };
        let (entities, _) = get_entities(&db, filter, 1).unwrap();
        assert_eq!(names(&entities), ["Biology"]);

        let filter = RequestFilter {
            search: Some("Phys".to_string()),
            ..Default::default()
        };
        let (entities, _) = get_entities(&db, filter, 1).unwrap();
        assert_eq!(names(&entities), ["Physics"]);

        // The entities of a person, with all their people counted.
        let filter = RequestFilter {
            person: Some(CHEMISTRY_BIOLOGY_READER),
            ..Default::default()
        };
        let (entities, count) = get_entities(&db, filter, 1).unwrap();
        assert_eq!(count, 2);
        assert_eq!(names(&entities), ["Biology", "Chemistry"]);
        let (all_entities, _) = get_entities(&db, RequestFilter::default(), 1).unwrap();
        for entity in &entities {
            let same = all_entities
                .iter()
                .find(|other| other.entity_id == entity.entity_id)
                .unwrap();
            assert_eq!(entity.entity_nb_people, same.entity_nb_people);
        }

        // A manager is a member of the entities they manage.
        let filter = RequestFilter {
            person: Some(PHYSICS_MANAGER),
            ..Default::default()
        };
        let (entities, _) = get_entities(&db, filter, 1).unwrap();
        assert_eq!(names(&entities), ["Biology", "Physics"]);

        let filter = RequestFilter {
            entity_name: Some("NonExistentDepartment".to_string()),
            ..Default::default()
        };
        let (entities, count) = get_entities(&db, filter, 1).unwrap();
        assert_eq!(count, 0);
        assert_eq!(entities.len(), 0);
    }

    #[test]
    fn test_get_entities_managers_and_counts() {
        let db = crate::test_utils::init_test_with_fixture();

        let (entities, _) = get_entities(&db, RequestFilter::default(), 1).unwrap();
        let entity = |entity_id| {
            entities
                .iter()
                .find(|entity| entity.entity_id == Some(entity_id))
                .unwrap()
        };

        let managers = entity(1).managers.as_ref().unwrap();
        assert_eq!(managers.len(), 1);
        assert_eq!(managers[0].person_id, Some(2));
        assert_eq!(managers[0].person_email, "chemistry.manager@example.com");
        assert_eq!(entity(2).managers.as_ref().unwrap()[0].person_id, Some(4));
        assert_eq!(entity(3).managers.as_ref().unwrap()[0].person_id, Some(9));
        assert!(entity(4).managers.is_none());

        // Chemistry: 4 members, 4 store locations.
        assert_eq!(entity(1).entity_nb_people, Some(4));
        assert_eq!(entity(1).entity_nb_store_locations, Some(4));
        // Physics: its manager; Geology: nobody.
        assert_eq!(entity(3).entity_nb_people, Some(1));
        assert_eq!(entity(4).entity_nb_people, Some(0));
    }

    #[test]
    fn test_create_entity() {
        let db = crate::test_utils::init_test_with_fixture();

        let new_entity = EntityStruct {
            entity_name: "Mathematics".to_string(),
            entity_description: Some("Mathematics laboratory".to_string()),
            managers: Some(vec![person(3)]),
            ..Default::default()
        };
        let entity_id = in_transaction(&db, |db_transaction| {
            create_update_entity(db_transaction, new_entity)
        })
        .unwrap();

        assert_eq!(entity_id, 5);
        assert_eq!(
            count(
                &db,
                "SELECT COUNT(*) FROM entity WHERE entity_id = 5 AND entity_name = 'Mathematics'"
            ),
            1
        );
        // chemistry.user manages it: they keep their storages permission on
        // Chemistry, the entity they do not manage.
        assert_eq!(manager_ids(&db, 5), [3]);
        assert_eq!(
            count(
                &db,
                "SELECT COUNT(*) FROM permission WHERE person = 3
                 AND permission_name = 'w' AND permission_item = 'storages' AND permission_entity = 1"
            ),
            1
        );
        assert_eq!(
            count(&db, "SELECT COUNT(*) FROM permission WHERE person = 3"),
            1
        );
    }

    #[test]
    fn test_create_entity_unique_name_constraint() {
        let db = crate::test_utils::init_test_with_fixture();

        let duplicate = EntityStruct {
            entity_name: "Chemistry".to_string(),
            ..Default::default()
        };

        assert!(
            in_transaction(&db, |db_transaction| create_update_entity(
                db_transaction,
                duplicate
            ))
            .is_err()
        );
    }

    #[test]
    fn test_create_update_entity_managers() {
        let mut db = crate::test_utils::init_test_with_fixture();

        // Chemistry is managed by chemistry.user and biology.user instead of
        // chemistry.manager.
        let entity = EntityStruct {
            entity_id: Some(1),
            entity_name: "Chemistry".to_string(),
            managers: Some(vec![person(3), person(5)]),
            ..Default::default()
        };
        let tx = db.transaction().unwrap();
        create_update_entity_managers(&tx, &entity).unwrap();
        tx.commit().unwrap();

        assert_eq!(manager_ids(&db, 1), [3, 5]);
        // The new managers lose their permissions on the products and on
        // Chemistry: biology.user keeps their storages permission on Biology.
        assert_eq!(
            count(
                &db,
                "SELECT COUNT(*) FROM permission WHERE person IN (3, 5)"
            ),
            1
        );
        assert_eq!(
            count(
                &db,
                "SELECT COUNT(*) FROM permission WHERE person = 5
                 AND permission_item = 'storages' AND permission_entity = 2"
            ),
            1
        );
        // The former manager stays a member, with no permission.
        assert!(crate::person::is_person_member_of(&db, 2, 1).unwrap());
    }

    #[test]
    fn test_update_entity_without_managers_keeps_them() {
        let db = crate::test_utils::init_test_with_fixture();

        // Renamed without its managers: chemistry.manager stays the manager.
        let entity = EntityStruct {
            entity_id: Some(1),
            entity_name: "Organic chemistry".to_string(),
            managers: None,
            ..Default::default()
        };
        in_transaction(&db, |db_transaction| {
            create_update_entity(db_transaction, entity)
        })
        .unwrap();
        assert_eq!(manager_ids(&db, 1), [2]);

        // An empty list removes them.
        let entity = EntityStruct {
            entity_id: Some(1),
            entity_name: "Organic chemistry".to_string(),
            managers: Some(vec![]),
            ..Default::default()
        };
        in_transaction(&db, |db_transaction| {
            create_update_entity(db_transaction, entity)
        })
        .unwrap();
        assert_eq!(manager_ids(&db, 1), [0u64; 0]);
    }

    #[test]
    fn test_update_entity() {
        let db = crate::test_utils::init_test_with_fixture();

        let entity = EntityStruct {
            entity_id: Some(1),
            entity_name: "Organic chemistry".to_string(),
            entity_description: Some("Organic chemistry laboratory".to_string()),
            managers: Some(vec![person(3)]),
            ..Default::default()
        };
        assert_eq!(
            in_transaction(&db, |db_transaction| create_update_entity(
                db_transaction,
                entity
            ))
            .unwrap(),
            1
        );

        assert_eq!(
            count(
                &db,
                "SELECT COUNT(*) FROM entity WHERE entity_id = 1 AND entity_name = 'Organic chemistry'"
            ),
            1
        );
        assert_eq!(manager_ids(&db, 1), [3]);
    }

    #[test]
    fn test_create_entity_with_invalid_manager() {
        let db = crate::test_utils::init_test_with_fixture();

        let entity = EntityStruct {
            entity_name: "Mathematics".to_string(),
            managers: Some(vec![person(999)]),
            ..Default::default()
        };

        assert!(
            in_transaction(&db, |db_transaction| create_update_entity(
                db_transaction,
                entity
            ))
            .is_err()
        );
        // Nothing is saved.
        assert_eq!(count(&db, "SELECT COUNT(*) FROM entity"), 4);
    }

    #[test]
    fn test_delete_entity() {
        let db = crate::test_utils::init_test_with_fixture();

        // Geology, with no member and no store location.
        in_transaction(&db, |db_transaction| delete_entity(db_transaction, 4)).unwrap();

        assert_eq!(
            count(&db, "SELECT COUNT(*) FROM entity WHERE entity_id = 4"),
            0
        );
    }

    #[test]
    fn test_delete_entity_with_store_locations() {
        let db = crate::test_utils::init_test_with_fixture();

        assert!(in_transaction(&db, |db_transaction| delete_entity(db_transaction, 1)).is_err());
        assert_eq!(
            count(&db, "SELECT COUNT(*) FROM entity WHERE entity_id = 1"),
            1
        );
    }

    #[test]
    fn test_delete_entity_with_people() {
        let db = crate::test_utils::init_test_with_fixture();

        // Physics has a member, its manager, and no store location: the member
        // blocks the deletion.
        let error =
            in_transaction(&db, |db_transaction| delete_entity(db_transaction, 3)).unwrap_err();
        assert!(
            error.to_string().contains("FOREIGN KEY constraint failed"),
            "{error}"
        );
        assert_eq!(
            count(&db, "SELECT COUNT(*) FROM entity WHERE entity_id = 3"),
            1
        );
    }

    #[test]
    fn test_delete_entity_after_removing_members() {
        let db = crate::test_utils::init_test_with_fixture();
        // Its managers and the permissions on it go before its members.
        db.execute_batch(
            "DELETE FROM permission WHERE permission_entity = 3;
             DELETE FROM entitypeople WHERE entitypeople_entity_id = 3;
             DELETE FROM personentities WHERE personentities_entity_id = 3;",
        )
        .unwrap();

        in_transaction(&db, |db_transaction| delete_entity(db_transaction, 3)).unwrap();

        // The entity is gone, with its managers and permissions.
        assert_eq!(
            count(&db, "SELECT COUNT(*) FROM entity WHERE entity_id = 3"),
            0
        );
        assert_eq!(
            count(
                &db,
                "SELECT COUNT(*) FROM entitypeople WHERE entitypeople_entity_id = 3"
            ),
            0
        );
        assert_eq!(
            count(
                &db,
                "SELECT COUNT(*) FROM permission WHERE permission_entity = 3"
            ),
            0
        );
    }

    #[test]
    fn test_entity_name_exists() {
        let db = crate::test_utils::init_test_with_fixture();

        assert!(entity_name_exists(&db, "Biology", None).unwrap());
        assert!(entity_name_exists(&db, "Biology", Some(1)).unwrap());
        // The entity being updated keeps its own name.
        assert!(!entity_name_exists(&db, "Biology", Some(2)).unwrap());
        // Names are compared exactly, like the UNIQUE constraint.
        assert!(!entity_name_exists(&db, "biology", None).unwrap());
        assert!(!entity_name_exists(&db, "Unknown", None).unwrap());
    }

    #[test]
    fn test_entity_has_members_and_store_locations() {
        let db = crate::test_utils::init_test_with_fixture();

        assert!(entity_has_members(&db, 2).unwrap());
        assert!(entity_has_members(&db, 3).unwrap());
        assert!(!entity_has_members(&db, 4).unwrap());
        assert!(entity_has_store_locations(&db, 1).unwrap());
        assert!(!entity_has_store_locations(&db, 3).unwrap());
        assert!(!entity_has_store_locations(&db, 4).unwrap());
    }
}
