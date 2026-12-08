use chimitheque_defines::{
    CATEGORIES, CLASSES_OF_COMPOUNDS, CMR_CAS, HAZARD_STATEMENT_RE, PHYSICAL_STATES,
    PRECAUTIONARY_STATEMENT_RE, PRODUCERS, SIGNAL_WORDS, SUPPLIERS, SYMBOLS, TAGS, UNITS,
};
use chimitheque_types::{
    casnumber::CasNumber, cenumber::CeNumber, empiricalformula::EmpiricalFormula,
    linearformula::LinearFormula, name::Name, requestfilter::RequestFilter,
};
use log::{debug, error, info};
use rusqlite::{
    Batch, Connection, OpenFlags, Transaction, config::DbConfig,
    fallible_iterator::FallibleIterator, params,
};
use std::env;
use std::path::Path;

use crate::searchable::{create_update, get_many};

/// Opens an in-memory database with the regex extension and the foreign keys
/// enforced, for the tests.
///
/// The extension is read from the `SQLITE_EXTENSION_DIR` directory.
#[must_use]
pub fn connect_test() -> Connection {
    let sql_extension_dir = env::var("SQLITE_EXTENSION_DIR")
        .expect("Missing SQLITE_EXTENSION_DIR environment variable.");
    let sql_extension_regex = Path::new(sql_extension_dir.as_str()).join("regex0.so");

    let db_connection = Connection::open_in_memory().unwrap();
    reject_double_quoted_strings(&db_connection).unwrap();
    unsafe {
        db_connection
            .load_extension(sql_extension_regex, None::<&str>)
            .expect("Unable to load regexp extension.");
    };

    // As `connect`: a test breaking a foreign key fails as in production.
    db_connection
        .execute("PRAGMA foreign_keys = ON", [])
        .expect("Failed to enable foreign keys");

    db_connection
}

/// Rejects the double-quoted strings: SQLite would read an unknown
/// double-quoted column, e.g. of a table missing from a query, as a string, and
/// silently return no row instead of an error. The strings are single-quoted.
fn reject_double_quoted_strings(db_connection: &Connection) -> Result<(), rusqlite::Error> {
    db_connection.set_db_config(DbConfig::SQLITE_DBCONFIG_DQS_DML, false)?;
    db_connection.set_db_config(DbConfig::SQLITE_DBCONFIG_DQS_DDL, false)?;
    Ok(())
}

/// Opens or creates the database at `db_path`, loads the regex extension and
/// sets up the connection (WAL mode, foreign keys).
///
/// The extension is read from the `SQLITE_EXTENSION_DIR` directory.
pub fn connect(db_path: &str) -> Result<Connection, rusqlite::Error> {
    let sql_extension_dir = env::var("SQLITE_EXTENSION_DIR")
        .expect("Missing SQLITE_EXTENSION_DIR environment variable.");
    let sql_extension_regex = Path::new(sql_extension_dir.as_str()).join("regex0.so");

    let db_connection = Connection::open_with_flags(
        db_path,
        OpenFlags::SQLITE_OPEN_READ_WRITE
            | OpenFlags::SQLITE_OPEN_CREATE
            | OpenFlags::SQLITE_OPEN_FULL_MUTEX,
    )?;
    reject_double_quoted_strings(&db_connection)?;
    unsafe {
        db_connection
            .load_extension(sql_extension_regex, None::<&str>)
            .expect("Unable to load regexp extension.");
    };

    // Set journal mode to WAL and verify the change.
    db_connection
        .pragma_update_and_check(None, "journal_mode", "WAL", |mode| {
            if mode.get::<_, String>(0) == Ok("wal".to_string()) {
                Ok(())
            } else {
                Err(rusqlite::Error::SqliteFailure(
                    rusqlite::ffi::Error {
                        code: rusqlite::ffi::ErrorCode::Unknown,
                        extended_code: 0,
                    },
                    Some(format!("Failed to set WAL mode, got: {mode:?}")),
                ))
            }
        })
        .expect("Failed to set WAL mode");

    // Enable foreign keys.
    db_connection
        .execute("PRAGMA foreign_keys = ON", [])
        .expect("Failed to enable foreign keys");

    // Set synchronous mode to NORMAL.
    db_connection
        .execute("PRAGMA synchronous = NORMAL", [])
        .expect("Failed to set synchronous mode");

    // Set cache size to -65536 (64MB).
    db_connection
        .execute("PRAGMA cache_size = -65536", [])
        .expect("Failed to set cache size");

    // Set temp store to MEMORY to avoid disk I/O.
    db_connection
        .execute("PRAGMA temp_store = MEMORY", [])
        .expect("Failed to set temp store to MEMORY");

    Ok(db_connection)
}

/// Sanitizes and validates the stored CAS numbers, CE numbers, names and
/// formulas, and saves the sanitized values.
///
/// With `skip_errors`, an invalid value is logged and the next one is processed.
pub fn sanitize(
    db_connection: &mut Connection,
    skip_errors: bool,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    // CAS numbers.
    match get_many(
        &CasNumber {
            ..Default::default()
        },
        db_connection,
        &RequestFilter::default(),
    ) {
        Ok((cas_numbers, _count)) => {
            for mut cas_number in cas_numbers {
                let mayerr = cas_number.sanitize_and_validate();

                if let Err(err) = mayerr {
                    if !skip_errors {
                        return Err(err.into());
                    }

                    error!("skipping error: {err} for {cas_number:?}");
                    debug!("create_update {cas_number:?}");

                    // Even on error, we still want to update the database will sanitized entry.
                    create_update(
                        &CasNumber::default(),
                        cas_number.cas_number_id,
                        db_connection,
                        &cas_number.cas_number_label,
                    )?;
                }
            }
        }
        Err(err) => {
            if !skip_errors {
                return Err(err);
            }

            error!("skipping error: {err}");
        }
    }

    // CE numbers.
    match get_many(
        &CeNumber {
            ..Default::default()
        },
        db_connection,
        &RequestFilter::default(),
    ) {
        Ok((ce_numbers, _count)) => {
            for mut ce_number in ce_numbers {
                let mayerr = ce_number.sanitize_and_validate();

                if let Err(err) = mayerr {
                    if !skip_errors {
                        return Err(err.into());
                    }

                    error!("skipping error: {err} for {ce_number:?}");
                    debug!("create_update {ce_number:?}");

                    // Even on error, we still want to update the database will sanitized entry.
                    create_update(
                        &CeNumber::default(),
                        ce_number.ce_number_id,
                        db_connection,
                        &ce_number.ce_number_label,
                    )?;
                }
            }
        }
        Err(err) => {
            if !skip_errors {
                return Err(err);
            }

            error!("skipping error: {err}");
        }
    }

    // Names.
    match get_many(
        &Name {
            ..Default::default()
        },
        db_connection,
        &RequestFilter::default(),
    ) {
        Ok((names, _count)) => {
            for mut name in names {
                let mayerr = name.sanitize_and_validate();

                if let Err(err) = mayerr {
                    if !skip_errors {
                        return Err(err.into());
                    }

                    error!("skipping error: {err} for {name:?}");
                    debug!("create_update {name:?}");

                    // Even on error, we still want to update the database will sanitized entry.
                    create_update(
                        &Name::default(),
                        name.name_id,
                        db_connection,
                        &name.name_label,
                    )?;
                }
            }
        }
        Err(err) => {
            if !skip_errors {
                return Err(err);
            }

            error!("skipping error: {err}");
        }
    }

    // Empirical formulas.
    match get_many(
        &EmpiricalFormula {
            ..Default::default()
        },
        db_connection,
        &RequestFilter::default(),
    ) {
        Ok((empirical_formulas, _count)) => {
            for mut empirical_formula in empirical_formulas {
                let mayerr = empirical_formula.sanitize_and_validate();

                if let Err(err) = mayerr {
                    if !skip_errors {
                        return Err(err.into());
                    }

                    error!("skipping error: {err} for {empirical_formula:?}");
                    debug!("create_update {empirical_formula:?}");

                    // Even on error, we still want to update the database will sanitized entry.
                    create_update(
                        &EmpiricalFormula::default(),
                        empirical_formula.empirical_formula_id,
                        db_connection,
                        &empirical_formula.empirical_formula_label,
                    )?;
                }
            }
        }
        Err(err) => {
            if !skip_errors {
                return Err(err);
            }

            error!("skipping error: {err}");
        }
    }

    // Linear formulas.
    match get_many(
        &LinearFormula {
            ..Default::default()
        },
        db_connection,
        &RequestFilter::default(),
    ) {
        Ok((linear_formulas, _count)) => {
            for mut linear_formula in linear_formulas {
                let mayerr = linear_formula.sanitize_and_validate();

                if let Err(err) = mayerr {
                    if !skip_errors {
                        return Err(err.into());
                    }

                    error!("skipping error: {err} for {linear_formula:?}");
                    debug!("create_update {linear_formula:?}");

                    // Even on error, we still want to update the database will sanitized entry.
                    create_update(
                        &LinearFormula::default(),
                        linear_formula.linear_formula_id,
                        db_connection,
                        &linear_formula.linear_formula_label,
                    )?;
                }
            }
        }
        Err(err) => {
            if !skip_errors {
                return Err(err);
            }

            error!("skipping error: {err}");
        }
    }

    Ok(())
}

/// Creates the tables, if they do not exist.
pub fn create_tables(
    db_connection: &mut Connection,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    // https://sqlite.org/stricttables.html
    // INTEGER
    // REAL
    // TEXT
    // BLOB
    // ANY

    let sql = include_str!("resources/shema.sql");

    info!("creating database structure");

    let mut batch = Batch::new(db_connection, sql);
    while let Some(mut stmt) = batch.next()? {
        stmt.execute([])?;
    }

    Ok(())
}

/// Inserts the reference data of a new database: tags, categories, units,
/// symbols, GHS statements, CMR substances... Existing rows are kept.
pub fn populate_db_with_base_data(
    db_connection: &mut Connection,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let tx = db_connection.transaction()?;

    info!("- adding tags");
    for tag in TAGS {
        tx.execute("INSERT OR IGNORE INTO tag (tag_label) VALUES (?1)", [tag])?;
    }

    info!("- adding categories");
    for category in CATEGORIES {
        tx.execute(
            "INSERT OR IGNORE INTO category (category_label) VALUES (?1)",
            [category],
        )?;
    }

    info!("- adding suppliers");
    for supplier in SUPPLIERS {
        tx.execute(
            "INSERT OR IGNORE INTO supplier (supplier_label) VALUES (?1)",
            [supplier],
        )?;
    }

    info!("- adding producers");
    for producer in PRODUCERS {
        tx.execute(
            "INSERT OR IGNORE INTO producer (producer_label) VALUES (?1)",
            [producer],
        )?;
    }

    info!("- adding signal words");
    for signal_word in SIGNAL_WORDS {
        tx.execute(
            "INSERT OR IGNORE INTO signal_word (signal_word_label) VALUES (?1)",
            [signal_word],
        )?;
    }

    info!("- adding symbols");
    for symbol in SYMBOLS {
        tx.execute(
            "INSERT OR IGNORE INTO symbol (symbol_label) VALUES (?1)",
            [symbol],
        )?;
    }

    info!("- adding physical states");
    for physical_state in PHYSICAL_STATES {
        tx.execute(
            "INSERT OR IGNORE INTO physical_state (physical_state_label) VALUES (?1)",
            [physical_state],
        )?;
    }

    info!("- adding classes of compounds");
    for class_of_compound in CLASSES_OF_COMPOUNDS {
        tx.execute(
            "INSERT OR IGNORE INTO class_of_compound (class_of_compound_label) VALUES (?1)",
            [class_of_compound],
        )?;
    }

    info!("- adding CMR CAS numbers");
    for cmr_cas in CMR_CAS {
        let (cas, cmr) = cmr_cas;
        tx.execute(
            "INSERT OR IGNORE INTO cas_number (cas_number_label, cas_number_cmr) VALUES (?1, ?2)",
            [cas, cmr],
        )?;
    }

    info!("- adding units");
    for unit in UNITS {
        let (unit_id, unit_label, unit_multiplier, unit_type, unit) = unit;
        tx.execute(
            "INSERT OR IGNORE INTO unit (unit_id, unit_label, unit_multiplier, unit_type, unit) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![unit_id, unit_label, unit_multiplier, unit_type, unit],
        )?;
    }

    info!("- adding chimitheque admin");
    tx.execute(
        "INSERT OR IGNORE INTO person (person_id, person_email) VALUES (1, 'admin@chimitheque.fr')",
        (),
    )?;
    tx.execute(
        "INSERT OR IGNORE INTO admin (admin_person_id) VALUES (1)",
        (),
    )?;

    info!("- adding GHS statements");
    update_ghs_statements(&tx)?;

    tx.commit()?;

    Ok(())
}

// https://pubchem.ncbi.nlm.nih.gov/ghs/
fn update_ghs_statements(
    db_transaction: &Transaction,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let file = include_str!("resources/ghscode_11.txt");
    for line in file.lines() {
        if let Some(captures) = HAZARD_STATEMENT_RE.captures(line) {
            let reference = captures.name("reference").unwrap().as_str();
            let label = captures.name("label").unwrap().as_str();

            debug!("reference: {reference}");
            debug!("label: {label}");

            db_transaction.execute(
                "INSERT INTO hazard_statement (hazard_statement_label, hazard_statement_reference)
            VALUES (?1, ?2)
            ON CONFLICT(hazard_statement_reference) DO UPDATE
            SET hazard_statement_reference = ?2;",
                (&label, &reference),
            )?;
        } else if let Some(captures) = PRECAUTIONARY_STATEMENT_RE.captures(line) {
            let reference = captures.name("reference").unwrap().as_str();
            let label = captures.name("label").unwrap().as_str();

            debug!("reference: {reference}");
            debug!("label: {label}");

            db_transaction.execute(
                "INSERT INTO precautionary_statement (precautionary_statement_label, precautionary_statement_reference)
            VALUES (?1, ?2)
            ON CONFLICT(precautionary_statement_reference) DO UPDATE
            SET precautionary_statement_reference = ?2;",
            (&label, &reference),
            )?;
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn init_test() {
        let _ = env_logger::builder().is_test(true).try_init();
        unsafe {
            std::env::set_var("SQLITE_EXTENSION_DIR", "src/extensions");
        };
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
                "UPDATE product SET product_restricted = 1, product_molecular_weight = 46.07,
                    product_number_per_carton = NULL, product_concentration = 0 WHERE product_id = 1;
                 INSERT INTO store_location (store_location_id, store_location_name, entity, store_location_can_store)
                    VALUES (1, 'shelf', 1, 1);
                 INSERT INTO store_location (store_location_name, entity, store_location) VALUES ('box', 1, 1);
                 INSERT INTO permission (person, permission_name, permission_item, permission_entity)
                    VALUES (1, 'w', 'products', NULL), (1, 'r', 'rproducts', NULL), (1, 'r', 'storages', 1);
                 INSERT INTO admin (admin_person_id) VALUES (1);",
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
    ///   carton, and storages with quantities and concentrations.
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
            (7, '2024-01-01', '2024-01-01', '2024-01-01', 2, 3, 2, 1, 1, NULL, NULL, 0, 0, 'R3.1');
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

        // The units of a new database, and the unit added by hand.
        assert_eq!(
            rows("SELECT COUNT(*) || '' FROM unit"),
            [(UNITS.len() + 1).to_string()]
        );
        assert_eq!(
            rows("SELECT unit_label || ' ' || unit_type FROM unit WHERE unit_id > 24"),
            ["mmol quantity"]
        );

        // The products, with their type and the new unit of their temperature.
        assert_eq!(
            rows(
                "SELECT product_id || ' ' || product_type || ' ' || IFNULL(unit_label, '-')
                 FROM product LEFT JOIN unit ON unit_id = unit_temperature ORDER BY product_id"
            ),
            ["1 chem °C", "2 chem K", "3 chem -", "4 bio -", "5 cons -"]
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
            ["1 -", "2 -", "3 -", "4 REF of P", "5 unknown of unknown"]
        );

        // The storages, with the new units; the unit with no type is lost.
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
                "6 - -",
                // In a store location that can not store: kept.
                "7 L -"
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
}
