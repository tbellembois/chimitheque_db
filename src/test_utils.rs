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

/// Runs `sql` as in a database saved before the rules of the schema, to test
/// the rows the rules refuse now: the triggers dropped and the CHECK
/// constraints ignored, then restored.
pub fn execute_before_the_rules(db_connection: &Connection, sql: &str) {
    let triggers: Vec<String> = db_connection
        .prepare("SELECT name FROM sqlite_master WHERE type = 'trigger'")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    for trigger in triggers {
        db_connection
            .execute_batch(&format!("DROP TRIGGER \"{trigger}\""))
            .unwrap();
    }
    db_connection
        .execute_batch("PRAGMA ignore_check_constraints = ON")
        .unwrap();
    db_connection.execute_batch(sql).unwrap();
    db_connection
        .execute_batch("PRAGMA ignore_check_constraints = OFF")
        .unwrap();
    db_connection
        .execute_batch(include_str!("resources/shema.sql"))
        .unwrap();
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
