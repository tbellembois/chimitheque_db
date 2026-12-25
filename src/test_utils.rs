#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::too_many_lines
)]

use crate::init::{connect_test, create_tables};
use rusqlite::{Connection, Transaction};
use std::sync::Once;

static INIT: Once = Once::new();

/// Returns an in-memory database with the tables, for the tests.
#[must_use]
pub fn init_test() -> Connection {
    INIT.call_once(|| {
        let _ = env_logger::builder().is_test(true).try_init();
    });

    let mut db_connection = connect_test();

    create_tables(&mut db_connection).unwrap();

    db_connection
}

/// The rules of the data across rows, checked by `chimitheque_back` and not by
/// the schema, each with the query of the rows that break it. The rules of the
/// values are checked by `chimitheque_types`; `chimitheque_migrate` checks
/// both on the migrated data. A store location that can not store, an
/// archived storage, or a borrower out of the entity of the storage are not
/// rules of the stored data: they can happen after a storage or a borrowing.
pub const RULES: [(&str, &str); 9] = [
    (
        "a store location is in the entity of its parent",
        "SELECT 1 FROM store_location child
         JOIN store_location parent ON parent.store_location_id = child.store_location
         WHERE parent.entity <> child.entity",
    ),
    (
        "a store location is not inside itself",
        "WITH RECURSIVE ancestor (store_location_id, ancestor_id) AS (
             SELECT store_location_id, store_location FROM store_location
             WHERE store_location IS NOT NULL
             UNION
             SELECT ancestor.store_location_id, store_location.store_location FROM ancestor
             JOIN store_location ON store_location.store_location_id = ancestor.ancestor_id
             WHERE store_location.store_location IS NOT NULL)
         SELECT 1 FROM ancestor WHERE ancestor_id = store_location_id",
    ),
    (
        "a storage history row belongs to a current storage",
        "SELECT 1 FROM storage history
         JOIN storage current ON current.storage_id = history.storage
         WHERE current.storage IS NOT NULL",
    ),
    (
        "a storage history row is not borrowed",
        "SELECT 1 FROM borrowing
         JOIN storage ON storage_id = borrowing.storage
         WHERE storage.storage IS NOT NULL",
    ),
    (
        "an admin has no entity",
        "SELECT 1 FROM admin JOIN personentities ON personentities_person_id = admin_person_id",
    ),
    (
        "an admin manages no entity",
        "SELECT 1 FROM admin JOIN entitypeople ON entitypeople_person_id = admin_person_id",
    ),
    (
        "an admin has no permission",
        "SELECT 1 FROM admin JOIN permission ON person = admin_person_id",
    ),
    (
        "a manager is a member of the entities they manage, and only has storages permissions, on the entities they do not manage",
        "SELECT 1 FROM entitypeople
         WHERE NOT EXISTS (SELECT 1 FROM personentities
                 WHERE personentities_person_id = entitypeople_person_id
                     AND personentities_entity_id = entitypeople_entity_id)
             OR EXISTS (SELECT 1 FROM permission
                 WHERE person = entitypeople_person_id
                     AND (permission_entity IS NULL OR permission_entity = entitypeople_entity_id))",
    ),
    (
        "a person has no permission outside their entities",
        "SELECT 1 FROM permission
         WHERE NOT EXISTS (SELECT 1 FROM personentities
             WHERE personentities_person_id = person
                 AND (permission_entity IS NULL OR personentities_entity_id = permission_entity))",
    ),
];

/// Returns the [`RULES`] the data breaks.
///
/// # Panics
///
/// Panics if a query fails.
#[must_use]
pub fn broken_rules(db_connection: &Connection) -> Vec<&'static str> {
    RULES
        .iter()
        .filter(|(_, sql)| {
            db_connection
                .query_row(&format!("SELECT EXISTS ({sql})"), [], |row| row.get(0))
                .unwrap()
        })
        .map(|(rule, _)| *rule)
        .collect()
}

/// The people of the test fixture (`resources/test_fixture.sql`), by profile.
pub mod profiles {
    /// The admin, in the `admin` table.
    pub const ADMIN: u64 = 1;
    /// Manager of Chemistry (1).
    pub const CHEMISTRY_MANAGER: u64 = 2;
    /// Member of Chemistry: writes its storages.
    pub const CHEMISTRY_USER: u64 = 3;
    /// Manager of Biology (2).
    pub const BIOLOGY_MANAGER: u64 = 4;
    /// Member of Biology: reads its storages, and the restricted products.
    pub const BIOLOGY_USER: u64 = 5;
    /// No entity: no access, as a new user.
    pub const NEW_USER: u64 = 6;
    /// Member of Chemistry and Biology: reads their storages.
    pub const CHEMISTRY_BIOLOGY_READER: u64 = 7;
    /// Member of Chemistry: writes the products.
    pub const PRODUCT_EDITOR: u64 = 8;
    /// Manager of Physics (3), and member of Biology: reads its entity and
    /// people, not its storages.
    pub const PHYSICS_MANAGER: u64 = 9;

    /// All the profiles.
    pub const ALL: [u64; 9] = [
        ADMIN,
        CHEMISTRY_MANAGER,
        CHEMISTRY_USER,
        BIOLOGY_MANAGER,
        BIOLOGY_USER,
        NEW_USER,
        CHEMISTRY_BIOLOGY_READER,
        PRODUCT_EDITOR,
        PHYSICS_MANAGER,
    ];
}

/// Loads the test data of `resources/test_fixture.sql`, described at the top
/// of that file, into a database with the tables and the base data
/// (`populate_db_with_base_data`), and the foreign keys on.
///
/// # Panics
///
/// Panics if a statement of the test data fails.
pub fn load_test_fixture(db_connection: &Connection) {
    db_connection
        .execute_batch(include_str!("resources/test_fixture.sql"))
        .unwrap();
}

/// Returns `init_test` with the base data and the test data of
/// `resources/test_fixture.sql` (see [`load_test_fixture`]).
///
/// # Panics
///
/// Panics if the base data or a statement of the test data fails.
#[must_use]
pub fn init_test_with_fixture() -> Connection {
    let mut db_connection = init_test();
    crate::init::populate_db_with_base_data(&mut db_connection).unwrap();
    load_test_fixture(&db_connection);
    db_connection
}

/// Runs `write` in a transaction, committed when it succeeds and rolled back
/// otherwise: the write functions take the transaction of their caller, as in
/// `chimitheque_back`, where the checks of a request run in it too.
///
/// # Panics
///
/// Panics if the transaction can not be started or committed.
pub fn in_transaction<T, E>(
    db_connection: &Connection,
    write: impl FnOnce(&Transaction) -> Result<T, E>,
) -> Result<T, E> {
    let db_transaction = db_connection.unchecked_transaction().unwrap();
    let result = write(&db_transaction);
    if result.is_ok() {
        db_transaction.commit().unwrap();
    }
    result
}

#[cfg(test)]
#[path = "test_utils_tests.rs"]
mod test_utils_tests;
