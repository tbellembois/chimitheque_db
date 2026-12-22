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
#[path = "init_tests.rs"]
mod init_tests;
