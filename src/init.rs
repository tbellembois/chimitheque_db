use chimitheque_defines::{
    CATEGORIES, CLASSES_OF_COMPOUNDS, CMR_CAS, HAZARD_STATEMENT_RE, PHYSICAL_STATES,
    PRECAUTIONARY_STATEMENT_RE, PRODUCERS, SIGNAL_WORDS, SUPPLIERS, SYMBOLS, TAGS, UNITS,
};
use chimitheque_types::{
    borrowing::Borrowing,
    casnumber::CasNumber,
    category::Category,
    cenumber::CeNumber,
    classofcompound::ClassOfCompound,
    empiricalformula::EmpiricalFormula,
    entity::Entity,
    error::{ParseError, ValidationError},
    hazardstatement::HazardStatement,
    linearformula::LinearFormula,
    name::Name,
    permission::Permission,
    person::Person,
    physicalstate::PhysicalState,
    precautionarystatement::PrecautionaryStatement,
    producer::Producer,
    producerref::ProducerRef,
    product::Product,
    signalword::SignalWord,
    storage::Storage,
    storelocation::StoreLocation,
    supplier::Supplier,
    supplierref::SupplierRef,
    symbol::Symbol,
    tag::Tag,
    unit::Unit,
    unittype::UnitType,
};
use chrono::{DateTime, Utc};
use log::{debug, error, info, warn};
use regex::Regex;
use rusqlite::{
    Batch, Connection, OpenFlags, OptionalExtension, Row, Transaction,
    config::DbConfig,
    fallible_iterator::FallibleIterator,
    functions::FunctionFlags,
    params, params_from_iter,
    types::{Type, Value, ValueRef},
};
use std::collections::HashMap;
use std::str::FromStr;

/// Opens an in-memory database with the regex functions and the foreign keys
/// enforced, for the tests.
#[must_use]
pub fn connect_test() -> Connection {
    let db_connection = Connection::open_in_memory().unwrap();
    reject_double_quoted_strings(&db_connection).unwrap();
    register_regex_functions(&db_connection).unwrap();

    // As `connect`: a test breaking a foreign key fails as in production.
    db_connection
        .execute("PRAGMA foreign_keys = ON", [])
        .expect("Failed to enable foreign keys");

    db_connection
}

/// Registers the regex SQL functions, with the syntax of the `regex` crate:
///
/// - `regexp(pattern, text)`, called by `text REGEXP pattern`: whether `text`
///   matches `pattern`;
/// - `regex_capture(pattern, text, group)`: the text of the capture `group`,
///   a name or an index, of the first match of `pattern` in `text`, NULL
///   without one.
///
/// A NULL `text` gives NULL. The compiled pattern is cached by `SQLite` for
/// the statement. The functions are deterministic and innocuous: the schema
/// can use them in its CHECK constraints.
///
/// # Errors
///
/// Returns an error if a function can not be registered. Calling a function
/// with an invalid pattern, or a text or group of another type, is an SQL
/// error.
pub fn register_regex_functions(db_connection: &Connection) -> Result<(), rusqlite::Error> {
    let flags = FunctionFlags::SQLITE_UTF8
        | FunctionFlags::SQLITE_DETERMINISTIC
        | FunctionFlags::SQLITE_INNOCUOUS;

    db_connection.create_scalar_function("regexp", 2, flags, |ctx| {
        let regex = cached_regex(ctx)?;
        let text: Option<String> = ctx.get(1)?;
        Ok(text.map(|text| regex.is_match(&text)))
    })?;

    db_connection.create_scalar_function("regex_capture", 3, flags, |ctx| {
        let regex = cached_regex(ctx)?;
        let Some(text) = ctx.get::<Option<String>>(1)? else {
            return Ok(None);
        };
        let Some(captures) = regex.captures(&text) else {
            return Ok(None);
        };
        let capture = match ctx.get_raw(2) {
            ValueRef::Integer(index) => usize::try_from(index)
                .ok()
                .and_then(|index| captures.get(index)),
            ValueRef::Text(name) => captures.name(
                std::str::from_utf8(name)
                    .map_err(|error| rusqlite::Error::UserFunctionError(error.into()))?,
            ),
            _ => {
                return Err(rusqlite::Error::UserFunctionError(
                    "regex_capture: the group is a name or an index".into(),
                ));
            }
        };
        Ok(capture.map(|capture| capture.as_str().to_string()))
    })?;

    Ok(())
}

/// The most patterns kept compiled by [`cached_regex`], per thread.
const REGEX_CACHE_SIZE: usize = 64;

thread_local! {
    static REGEX_CACHE: std::cell::RefCell<HashMap<String, std::sync::Arc<Regex>>> =
        std::cell::RefCell::new(HashMap::new());
}

/// The compiled pattern, the first argument of the function. The compiled
/// patterns are cached by thread, as `SQLite` does not keep its auxiliary data
/// from one row to the next in a CHECK constraint: the schema compiles each of
/// its patterns once.
fn cached_regex(
    ctx: &rusqlite::functions::Context<'_>,
) -> Result<std::sync::Arc<Regex>, rusqlite::Error> {
    let pattern = ctx.get_raw(0).as_str().map_err(|error| {
        rusqlite::Error::UserFunctionError(format!("the pattern is not a text: {error}").into())
    })?;
    REGEX_CACHE.with_borrow_mut(|cache| {
        if let Some(regex) = cache.get(pattern) {
            return Ok(regex.clone());
        }
        let regex = std::sync::Arc::new(
            Regex::new(pattern)
                .map_err(|error| rusqlite::Error::UserFunctionError(error.into()))?,
        );
        if cache.len() >= REGEX_CACHE_SIZE {
            cache.clear();
        }
        cache.insert(pattern.to_string(), regex.clone());
        Ok(regex)
    })
}

/// Rejects the double-quoted strings: SQLite would read an unknown
/// double-quoted column, e.g. of a table missing from a query, as a string, and
/// silently return no row instead of an error. The strings are single-quoted.
fn reject_double_quoted_strings(db_connection: &Connection) -> Result<(), rusqlite::Error> {
    db_connection.set_db_config(DbConfig::SQLITE_DBCONFIG_DQS_DML, false)?;
    db_connection.set_db_config(DbConfig::SQLITE_DBCONFIG_DQS_DDL, false)?;
    Ok(())
}

/// Opens or creates the database at `db_path`, registers the regex functions
/// (see [`register_regex_functions`]) and sets up the connection (WAL mode,
/// foreign keys).
pub fn connect(db_path: &str) -> Result<Connection, rusqlite::Error> {
    let db_connection = Connection::open_with_flags(
        db_path,
        OpenFlags::SQLITE_OPEN_READ_WRITE
            | OpenFlags::SQLITE_OPEN_CREATE
            | OpenFlags::SQLITE_OPEN_FULL_MUTEX,
    )?;
    reject_double_quoted_strings(&db_connection)?;
    register_regex_functions(&db_connection)?;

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

/// A column written back by [`sanitize`], and its value in a row.
type WrittenColumn<T> = (&'static str, fn(&T) -> Value);

/// A table checked by [`sanitize`]: its rows are read into a
/// `chimitheque_types` type, sanitized and validated by the type, and the
/// columns the type changed are written back.
struct SanitizedTable<'a, T> {
    table: &'static str,
    /// The id column, `rowid` for a table without one.
    id: &'static str,
    /// The columns read by `from_row`, the id first.
    select: &'static str,
    from_row: fn(&Row) -> rusqlite::Result<T>,
    sanitize: &'a dyn Fn(&mut T) -> Result<(), ValidationError>,
    /// The columns the sanitizer can change, and their value in a row.
    written: &'a [WrittenColumn<T>],
    /// The columns of the UNIQUE constraints with a written column.
    unique: &'a [&'a [&'static str]],
}

/// Sanitizes and validates the rows of a table: see [`sanitize`].
fn sanitize_table<T: Clone + std::fmt::Debug>(
    db_connection: &Connection,
    skip_errors: bool,
    sanitized_table: &SanitizedTable<T>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let SanitizedTable {
        table,
        id,
        select,
        from_row,
        sanitize,
        written,
        unique,
    } = sanitized_table;

    info!("- sanitizing {table}");

    let rows: Vec<(u64, T)> = db_connection
        .prepare(&format!("SELECT {select} FROM {table}"))?
        .query_map([], |row| Ok((row.get(0)?, from_row(row)?)))?
        .collect::<Result<_, _>>()?;

    for (row_id, row) in rows {
        let mut sanitized_row = row.clone();

        if let Err(err) = sanitize(&mut sanitized_row) {
            if !skip_errors {
                return Err(format!("{table} {row_id}: {err}").into());
            }
            // The invalid row is left unchanged: its values cleaned before the
            // error can still be refused by the schema.
            error!("skipping error: {err} for {table} {row_id}: {row:?}");
            continue;
        }

        let changed: Vec<(&str, Value)> = written
            .iter()
            .filter(|(_, value)| value(&sanitized_row) != value(&row))
            .map(|(column, value)| (*column, value(&sanitized_row)))
            .collect();
        if changed.is_empty() {
            continue;
        }

        // A sanitized value can be the one of another row, e.g. "ethanol " and
        // "ETHANOL": the row is then left unchanged.
        let mut duplicate = None;
        for constraint in *unique {
            if !constraint.iter().any(|column| {
                changed
                    .iter()
                    .any(|(changed_column, _)| changed_column == column)
            }) {
                continue;
            }

            let mut conditions = Vec::new();
            let mut values = vec![Value::from(i64::try_from(row_id)?)];
            for column in *constraint {
                if let Some((_, value)) = changed
                    .iter()
                    .find(|(changed_column, _)| changed_column == column)
                {
                    values.push(value.clone());
                    conditions.push(format!("{column} = ?{}", values.len()));
                } else {
                    conditions.push(format!(
                        "{column} = (SELECT {column} FROM {table} WHERE {id} = ?1)"
                    ));
                }
            }
            let query = format!(
                "SELECT {id} FROM {table} WHERE {} AND {id} <> ?1 LIMIT 1",
                conditions.join(" AND ")
            );
            duplicate = db_connection
                .query_row(&query, params_from_iter(values), |row| row.get::<_, u64>(0))
                .optional()?;
            if duplicate.is_some() {
                break;
            }
        }

        if let Some(duplicate_id) = duplicate {
            let err = format!(
                "{table} {row_id}: the sanitized {changed:?} is the one of {table} {duplicate_id}"
            );
            if !skip_errors {
                return Err(err.into());
            }
            error!("skipping error: {err}");
            continue;
        }

        debug!("{table} {row_id}: {changed:?}");

        let set = changed
            .iter()
            .enumerate()
            .map(|(index, (column, _))| format!("{column} = ?{}", index + 2))
            .collect::<Vec<_>>()
            .join(", ");
        let mut values = vec![Value::from(i64::try_from(row_id)?)];
        values.extend(changed.into_iter().map(|(_, value)| value));
        db_connection.execute(
            &format!("UPDATE {table} SET {set} WHERE {id} = ?1"),
            params_from_iter(values),
        )?;
    }

    Ok(())
}

/// A `chimitheque_types` value with only its id, for the references of a row.
fn with_id<T: Default>(id: Option<u64>, set_id: fn(&mut T, u64)) -> Option<T> {
    id.map(|id| {
        let mut item = T::default();
        set_id(&mut item, id);
        item
    })
}

/// A timestamp column as a date.
fn date(row: &Row, index: usize) -> rusqlite::Result<Option<DateTime<Utc>>> {
    Ok(row
        .get::<_, Option<i64>>(index)?
        .and_then(|timestamp| DateTime::from_timestamp(timestamp, 0)))
}

/// A text column parsed into a `chimitheque_types` enum.
fn parsed<T: FromStr<Err = ParseError>>(row: &Row, index: usize) -> rusqlite::Result<T> {
    T::from_str(&row.get::<_, String>(index)?)
        .map_err(|err| rusqlite::Error::FromSqlConversionFailure(index, Type::Text, Box::new(err)))
}

/// Applies a fix of [`sanitize`]: `sql` changes the rows breaking `rule` and
/// returns a description of each of them, which is logged.
fn fix_rows(
    db_connection: &Connection,
    rule: &str,
    sql: &str,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let fixed_rows: Vec<String> = db_connection
        .prepare(sql)?
        .query_map([], |row| row.get(0))?
        .collect::<Result<_, _>>()?;
    for fixed_row in fixed_rows {
        warn!("fixed: {rule}: {fixed_row}");
    }
    Ok(())
}

/// Checks a rule of [`sanitize`] that can not be fixed: `sql` returns a
/// description of each row breaking `rule`.
fn check_rows(
    db_connection: &Connection,
    skip_errors: bool,
    rule: &str,
    sql: &str,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let invalid_rows: Vec<String> = db_connection
        .prepare(sql)?
        .query_map([], |row| row.get(0))?
        .collect::<Result<_, _>>()?;
    for invalid_row in invalid_rows {
        if !skip_errors {
            return Err(format!("{rule}: {invalid_row}").into());
        }
        error!("skipping error: {rule}: {invalid_row}");
    }
    Ok(())
}

/// Sanitizes and validates a table with an id and a single UNIQUE label.
macro_rules! sanitize_label_table {
    ($db_connection:expr, $skip_errors:expr, $type:ident, $table:literal, $id:ident, $label:ident) => {
        sanitize_table(
            $db_connection,
            $skip_errors,
            &SanitizedTable {
                table: $table,
                id: stringify!($id),
                select: concat!(stringify!($id), ", ", stringify!($label)),
                from_row: |row| {
                    Ok($type {
                        $id: Some(row.get(0)?),
                        $label: row.get(1)?,
                        ..Default::default()
                    })
                },
                sanitize: &$type::sanitize_and_validate,
                written: &[(stringify!($label), |item: &$type| {
                    Value::from(item.$label.clone())
                })],
                unique: &[&[stringify!($label)]],
            },
        )
    };
}

/// Sanitizes and validates the stored rows with the `chimitheque_types`
/// types, and saves the sanitized values.
///
/// Each type of `chimitheque_types` stored in a table is checked: the
/// references (CAS and CE numbers, names, formulas, categories, classes of
/// compounds, physical states, signal words, symbols, tags, hazard and
/// precautionary statements, producers and suppliers and their references,
/// units), the people and their permissions, the entities, the store
/// locations, the products (with the types of their units), the storages
/// (with the types of their units) and the borrowings. A row is written only
/// if its sanitized values changed, and not if they are the ones of another
/// row.
///
/// The rules of the saves between rows are checked too:
/// - the roles, memberships and permissions of the people are fixed, as the
///   functions setting them do: an admin has no entity and no permission, a
///   manager is a member of the entities they manage and has only storages
///   permissions on their other entities, and a person has no permission
///   outside their entities. Each fix is logged;
/// - a store location in another entity than its parent, a store location
///   inside itself, and a borrowed storage history row can not be fixed: they
///   are invalid rows.
///
/// With `skip_errors`, an invalid row is logged and left unchanged, and the
/// next row is processed. Without, the first
/// invalid row stops the sanitization and nothing is saved.
pub fn sanitize(
    db_connection: &mut Connection,
    skip_errors: bool,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let tx = db_connection.transaction()?;

    // The types of the units, for the units of the products and the storages.
    let unit_types: HashMap<u64, UnitType> = tx
        .prepare("SELECT unit_id, unit_type FROM unit")?
        .query_map([], |row| Ok((row.get(0)?, parsed(row, 1)?)))?
        .collect::<Result<_, _>>()?;

    sanitize_table(
        &tx,
        skip_errors,
        &SanitizedTable {
            table: "cas_number",
            id: "cas_number_id",
            select: "cas_number_id, cas_number_label, cas_number_cmr",
            from_row: |row| {
                Ok(CasNumber {
                    cas_number_id: Some(row.get(0)?),
                    cas_number_label: row.get(1)?,
                    cas_number_cmr: row.get(2)?,
                    ..Default::default()
                })
            },
            sanitize: &CasNumber::sanitize_and_validate,
            written: &[
                ("cas_number_label", |item: &CasNumber| {
                    Value::from(item.cas_number_label.clone())
                }),
                ("cas_number_cmr", |item: &CasNumber| {
                    Value::from(item.cas_number_cmr.clone())
                }),
            ],
            unique: &[&["cas_number_label"]],
        },
    )?;

    sanitize_label_table!(
        &tx,
        skip_errors,
        CeNumber,
        "ce_number",
        ce_number_id,
        ce_number_label
    )?;
    sanitize_label_table!(&tx, skip_errors, Name, "name", name_id, name_label)?;
    sanitize_label_table!(
        &tx,
        skip_errors,
        EmpiricalFormula,
        "empirical_formula",
        empirical_formula_id,
        empirical_formula_label
    )?;
    sanitize_label_table!(
        &tx,
        skip_errors,
        LinearFormula,
        "linear_formula",
        linear_formula_id,
        linear_formula_label
    )?;
    sanitize_label_table!(
        &tx,
        skip_errors,
        Category,
        "category",
        category_id,
        category_label
    )?;
    sanitize_label_table!(
        &tx,
        skip_errors,
        ClassOfCompound,
        "class_of_compound",
        class_of_compound_id,
        class_of_compound_label
    )?;
    sanitize_label_table!(
        &tx,
        skip_errors,
        PhysicalState,
        "physical_state",
        physical_state_id,
        physical_state_label
    )?;
    sanitize_label_table!(
        &tx,
        skip_errors,
        SignalWord,
        "signal_word",
        signal_word_id,
        signal_word_label
    )?;
    sanitize_label_table!(&tx, skip_errors, Symbol, "symbol", symbol_id, symbol_label)?;
    sanitize_label_table!(&tx, skip_errors, Tag, "tag", tag_id, tag_label)?;
    sanitize_label_table!(
        &tx,
        skip_errors,
        Producer,
        "producer",
        producer_id,
        producer_label
    )?;
    sanitize_label_table!(
        &tx,
        skip_errors,
        Supplier,
        "supplier",
        supplier_id,
        supplier_label
    )?;

    sanitize_table(
        &tx,
        skip_errors,
        &SanitizedTable {
            table: "hazard_statement",
            id: "hazard_statement_id",
            select: "hazard_statement_id, hazard_statement_label, hazard_statement_reference, hazard_statement_cmr",
            from_row: |row| {
                Ok(HazardStatement {
                    hazard_statement_id: Some(row.get(0)?),
                    hazard_statement_label: row.get(1)?,
                    hazard_statement_reference: row.get(2)?,
                    hazard_statement_cmr: row.get(3)?,
                    ..Default::default()
                })
            },
            sanitize: &HazardStatement::sanitize_and_validate,
            written: &[
                ("hazard_statement_label", |item: &HazardStatement| {
                    Value::from(item.hazard_statement_label.clone())
                }),
                ("hazard_statement_reference", |item: &HazardStatement| {
                    Value::from(item.hazard_statement_reference.clone())
                }),
                ("hazard_statement_cmr", |item: &HazardStatement| {
                    Value::from(item.hazard_statement_cmr.clone())
                }),
            ],
            unique: &[&["hazard_statement_reference"]],
        },
    )?;

    sanitize_table(
        &tx,
        skip_errors,
        &SanitizedTable {
            table: "precautionary_statement",
            id: "precautionary_statement_id",
            select: "precautionary_statement_id, precautionary_statement_label, precautionary_statement_reference",
            from_row: |row| {
                Ok(PrecautionaryStatement {
                    precautionary_statement_id: Some(row.get(0)?),
                    precautionary_statement_label: row.get(1)?,
                    precautionary_statement_reference: row.get(2)?,
                    ..Default::default()
                })
            },
            sanitize: &PrecautionaryStatement::sanitize_and_validate,
            written: &[
                (
                    "precautionary_statement_label",
                    |item: &PrecautionaryStatement| {
                        Value::from(item.precautionary_statement_label.clone())
                    },
                ),
                (
                    "precautionary_statement_reference",
                    |item: &PrecautionaryStatement| {
                        Value::from(item.precautionary_statement_reference.clone())
                    },
                ),
            ],
            unique: &[&["precautionary_statement_reference"]],
        },
    )?;

    sanitize_table(
        &tx,
        skip_errors,
        &SanitizedTable {
            table: "producer_ref",
            id: "producer_ref_id",
            select: "producer_ref_id, producer_ref_label, producer",
            from_row: |row| {
                Ok(ProducerRef {
                    producer_ref_id: Some(row.get(0)?),
                    producer_ref_label: row.get(1)?,
                    producer: Producer {
                        producer_id: Some(row.get(2)?),
                        ..Default::default()
                    },
                    ..Default::default()
                })
            },
            sanitize: &ProducerRef::sanitize_and_validate,
            written: &[("producer_ref_label", |item: &ProducerRef| {
                Value::from(item.producer_ref_label.clone())
            })],
            unique: &[&["producer", "producer_ref_label"]],
        },
    )?;

    sanitize_table(
        &tx,
        skip_errors,
        &SanitizedTable {
            table: "supplier_ref",
            id: "supplier_ref_id",
            select: "supplier_ref_id, supplier_ref_label, supplier",
            from_row: |row| {
                Ok(SupplierRef {
                    supplier_ref_id: Some(row.get(0)?),
                    supplier_ref_label: row.get(1)?,
                    supplier: Supplier {
                        supplier_id: Some(row.get(2)?),
                        ..Default::default()
                    },
                    ..Default::default()
                })
            },
            sanitize: &SupplierRef::sanitize_and_validate,
            written: &[("supplier_ref_label", |item: &SupplierRef| {
                Value::from(item.supplier_ref_label.clone())
            })],
            unique: &[&["supplier", "supplier_ref_label"]],
        },
    )?;

    sanitize_table(
        &tx,
        skip_errors,
        &SanitizedTable {
            table: "unit",
            id: "unit_id",
            select: "unit_id, unit_label, unit_multiplier",
            from_row: |row| {
                Ok(Unit {
                    unit_id: Some(row.get(0)?),
                    unit_label: row.get(1)?,
                    unit_multiplier: row.get(2)?,
                    ..Default::default()
                })
            },
            sanitize: &Unit::sanitize_and_validate,
            written: &[("unit_label", |item: &Unit| {
                Value::from(item.unit_label.clone())
            })],
            unique: &[&["unit_label"]],
        },
    )?;

    sanitize_table(
        &tx,
        skip_errors,
        &SanitizedTable {
            table: "entity",
            id: "entity_id",
            select: "entity_id, entity_name, entity_description",
            from_row: |row| {
                Ok(Entity {
                    entity_id: Some(row.get(0)?),
                    entity_name: row.get(1)?,
                    entity_description: row.get(2)?,
                    ..Default::default()
                })
            },
            sanitize: &Entity::sanitize_and_validate,
            written: &[
                ("entity_name", |item: &Entity| {
                    Value::from(item.entity_name.clone())
                }),
                ("entity_description", |item: &Entity| {
                    Value::from(item.entity_description.clone())
                }),
            ],
            unique: &[&["entity_name"]],
        },
    )?;

    // The roles, memberships and permissions of the people are fixed below.
    sanitize_table(
        &tx,
        skip_errors,
        &SanitizedTable {
            table: "person",
            id: "person_id",
            select: "person_id, person_email",
            from_row: |row| {
                Ok(Person {
                    person_id: Some(row.get(0)?),
                    person_email: row.get(1)?,
                    ..Default::default()
                })
            },
            sanitize: &Person::sanitize_and_validate,
            written: &[("person_email", |item: &Person| {
                Value::from(item.person_email.clone())
            })],
            unique: &[&["person_email"]],
        },
    )?;

    // The roles, memberships and permissions of the people, fixed as the
    // functions setting them do (`set_person_admin`, `set_person_manager` and
    // the person save). See PERMISSIONS.md.
    info!("- fixing the roles, memberships and permissions of the people");

    // An admin has no entity and no permission: their rights come from their
    // role.
    fix_rows(
        &tx,
        "an admin has no permission",
        "DELETE FROM permission
         WHERE person IN (SELECT admin_person_id FROM admin)
         RETURNING 'person ' || person || ', ' || permission_name || ' ' || permission_item || ' ' || IFNULL(permission_entity, '')",
    )?;

    fix_rows(
        &tx,
        "an admin manages no entity",
        "DELETE FROM entitypeople
         WHERE entitypeople_person_id IN (SELECT admin_person_id FROM admin)
         RETURNING 'person ' || entitypeople_person_id || ', entity ' || entitypeople_entity_id",
    )?;
    fix_rows(
        &tx,
        "an admin is a member of no entity",
        "DELETE FROM personentities
         WHERE personentities_person_id IN (SELECT admin_person_id FROM admin)
         RETURNING 'person ' || personentities_person_id || ', entity ' || personentities_entity_id",
    )?;
    // A manager is a member of the entities they manage, and has no permission
    // on the products nor on the storages of those entities: their role gives
    // them.
    fix_rows(
        &tx,
        "a manager is a member of the entities they manage",
        "INSERT INTO personentities (personentities_person_id, personentities_entity_id)
         SELECT entitypeople_person_id, entitypeople_entity_id FROM entitypeople
         WHERE NOT EXISTS (SELECT 1 FROM personentities
             WHERE personentities_person_id = entitypeople_person_id
                 AND personentities_entity_id = entitypeople_entity_id)
         RETURNING 'person ' || personentities_person_id || ', entity ' || personentities_entity_id",
    )?;
    fix_rows(
        &tx,
        "a manager has no permission on the products, nor on the storages of the entities they manage",
        "DELETE FROM permission
         WHERE person IN (SELECT entitypeople_person_id FROM entitypeople)
             AND (permission_entity IS NULL
                 OR EXISTS (SELECT 1 FROM entitypeople
                     WHERE entitypeople_person_id = person
                         AND entitypeople_entity_id = permission_entity))
         RETURNING 'person ' || person || ', ' || permission_name || ' ' || permission_item || ' ' || IFNULL(permission_entity, '')",
    )?;

    // A person has permissions only on the storages of their entities, and
    // none without an entity. There is one permission per item and entity:
    // idx_permission_unique refuses the others.
    fix_rows(
        &tx,
        "no permission outside the entities of the person",
        "DELETE FROM permission
         WHERE (permission_entity IS NOT NULL
                 AND NOT EXISTS (SELECT 1 FROM personentities
                     WHERE personentities_person_id = person
                         AND personentities_entity_id = permission_entity))
             OR (permission_entity IS NULL
                 AND NOT EXISTS (SELECT 1 FROM personentities
                     WHERE personentities_person_id = person))
         RETURNING 'person ' || person || ', ' || permission_name || ' ' || permission_item || ' ' || IFNULL(permission_entity, '')",
    )?;

    // A permission is only validated: it has nothing to clean.
    sanitize_table(
        &tx,
        skip_errors,
        &SanitizedTable {
            table: "permission",
            id: "rowid",
            select: "rowid, person, permission_name, permission_item, permission_entity",
            from_row: |row| {
                Ok(Permission {
                    person: Person {
                        person_id: Some(row.get(1)?),
                        ..Default::default()
                    },
                    permission_name: parsed(row, 2)?,
                    permission_item: parsed(row, 3)?,
                    permission_entity: row.get(4)?,
                })
            },
            sanitize: &|permission: &mut Permission| permission.validate(),
            written: &[],
            unique: &[],
        },
    )?;

    sanitize_table(
        &tx,
        skip_errors,
        &SanitizedTable {
            table: "store_location",
            id: "store_location_id",
            select: "store_location_id, store_location_name, store_location_color, store_location",
            from_row: |row| {
                Ok(StoreLocation {
                    store_location_id: Some(row.get(0)?),
                    store_location_name: row.get(1)?,
                    store_location_color: row.get(2)?,
                    store_location: with_id(row.get(3)?, |parent: &mut StoreLocation, id| {
                        parent.store_location_id = Some(id);
                    })
                    .map(Box::new),
                    ..Default::default()
                })
            },
            sanitize: &StoreLocation::sanitize_and_validate,
            written: &[
                ("store_location_name", |item: &StoreLocation| {
                    Value::from(item.store_location_name.clone())
                }),
                ("store_location_color", |item: &StoreLocation| {
                    Value::from(item.store_location_color.clone())
                }),
            ],
            unique: &[],
        },
    )?;

    // The related rows of a product (name, CAS number, producer reference…)
    // have an id: they are checked in their own table.
    sanitize_table(
        &tx,
        skip_errors,
        &SanitizedTable {
            table: "product",
            id: "product_id",
            select: "product_id, product_type, product_inchi, product_inchikey, \
                     product_canonical_smiles, product_specificity, product_msds, \
                     product_twod_formula, product_threed_formula, product_disposal_comment, \
                     product_remark, product_sheet, product_molecular_weight, \
                     product_temperature, product_concentration, product_number_per_carton, \
                     product_number_per_bag, unit_molecular_weight, unit_temperature, \
                     unit_concentration, producer_ref, name",
            from_row: |row| {
                let unit = |index| -> rusqlite::Result<Option<Unit>> {
                    Ok(with_id(row.get(index)?, |unit: &mut Unit, id| {
                        unit.unit_id = Some(id);
                    }))
                };
                Ok(Product {
                    product_id: Some(row.get(0)?),
                    product_type: parsed(row, 1)?,
                    product_inchi: row.get(2)?,
                    product_inchikey: row.get(3)?,
                    product_canonical_smiles: row.get(4)?,
                    product_specificity: row.get(5)?,
                    product_msds: row.get(6)?,
                    product_twod_formula: row.get(7)?,
                    product_threed_formula: row.get(8)?,
                    product_disposal_comment: row.get(9)?,
                    product_remark: row.get(10)?,
                    product_sheet: row.get(11)?,
                    product_molecular_weight: row.get(12)?,
                    product_temperature: row.get(13)?,
                    product_concentration: row.get(14)?,
                    product_number_per_carton: row.get(15)?,
                    product_number_per_bag: row.get(16)?,
                    unit_molecular_weight: unit(17)?,
                    unit_temperature: unit(18)?,
                    unit_concentration: unit(19)?,
                    producer_ref: with_id(row.get(20)?, |producer_ref: &mut ProducerRef, id| {
                        producer_ref.producer_ref_id = Some(id);
                    }),
                    name: Name {
                        name_id: Some(row.get(21)?),
                        ..Default::default()
                    },
                    ..Default::default()
                })
            },
            sanitize: &|product: &mut Product| {
                product.sanitize_and_validate()?;
                product.validate_unit_types(|unit_id| unit_types.get(&unit_id).copied())
            },
            written: &[
                ("product_inchi", |item: &Product| {
                    Value::from(item.product_inchi.clone())
                }),
                ("product_inchikey", |item: &Product| {
                    Value::from(item.product_inchikey.clone())
                }),
                ("product_canonical_smiles", |item: &Product| {
                    Value::from(item.product_canonical_smiles.clone())
                }),
                ("product_specificity", |item: &Product| {
                    Value::from(item.product_specificity.clone())
                }),
                ("product_msds", |item: &Product| {
                    Value::from(item.product_msds.clone())
                }),
                ("product_twod_formula", |item: &Product| {
                    Value::from(item.product_twod_formula.clone())
                }),
                ("product_threed_formula", |item: &Product| {
                    Value::from(item.product_threed_formula.clone())
                }),
                ("product_disposal_comment", |item: &Product| {
                    Value::from(item.product_disposal_comment.clone())
                }),
                ("product_remark", |item: &Product| {
                    Value::from(item.product_remark.clone())
                }),
                ("product_sheet", |item: &Product| {
                    Value::from(item.product_sheet.clone())
                }),
            ],
            unique: &[],
        },
    )?;

    // The supplier of a storage has an id: it is checked in its own table, and
    // the borrowings below.
    sanitize_table(
        &tx,
        skip_errors,
        &SanitizedTable {
            table: "storage",
            id: "storage_id",
            select: "storage_id, storage_entry_date, storage_exit_date, storage_opening_date, \
                     storage_expiration_date, storage_comment, storage_reference, \
                     storage_batch_number, storage_barecode, storage_quantity, \
                     storage_concentration, storage_number_of_bag, storage_number_of_carton, \
                     unit_quantity, unit_concentration",
            from_row: |row| {
                let unit = |index| -> rusqlite::Result<Option<Unit>> {
                    Ok(with_id(row.get(index)?, |unit: &mut Unit, id| {
                        unit.unit_id = Some(id);
                    }))
                };
                Ok(Storage {
                    storage_id: Some(row.get(0)?),
                    storage_entry_date: date(row, 1)?,
                    storage_exit_date: date(row, 2)?,
                    storage_opening_date: date(row, 3)?,
                    storage_expiration_date: date(row, 4)?,
                    storage_comment: row.get(5)?,
                    storage_reference: row.get(6)?,
                    storage_batch_number: row.get(7)?,
                    storage_barecode: row.get(8)?,
                    storage_quantity: row.get(9)?,
                    storage_concentration: row.get(10)?,
                    storage_number_of_bag: row.get(11)?,
                    storage_number_of_carton: row.get(12)?,
                    unit_quantity: unit(13)?,
                    unit_concentration: unit(14)?,
                    ..Default::default()
                })
            },
            sanitize: &|storage: &mut Storage| {
                storage.sanitize_and_validate()?;
                storage.validate_unit_types(|unit_id| unit_types.get(&unit_id).copied())
            },
            written: &[
                ("storage_comment", |item: &Storage| {
                    Value::from(item.storage_comment.clone())
                }),
                ("storage_reference", |item: &Storage| {
                    Value::from(item.storage_reference.clone())
                }),
                ("storage_batch_number", |item: &Storage| {
                    Value::from(item.storage_batch_number.clone())
                }),
                ("storage_barecode", |item: &Storage| {
                    Value::from(item.storage_barecode.clone())
                }),
            ],
            unique: &[],
        },
    )?;

    sanitize_table(
        &tx,
        skip_errors,
        &SanitizedTable {
            table: "borrowing",
            id: "borrowing_id",
            select: "borrowing_id, borrowing_comment, person, storage",
            from_row: |row| {
                Ok(Borrowing {
                    borrowing_id: Some(row.get(0)?),
                    borrowing_comment: row.get(1)?,
                    person: row.get(2)?,
                    storage: row.get(3)?,
                    ..Default::default()
                })
            },
            sanitize: &Borrowing::sanitize_and_validate,
            written: &[("borrowing_comment", |item: &Borrowing| {
                Value::from(item.borrowing_comment.clone())
            })],
            unique: &[],
        },
    )?;

    // The rules of the saves between rows that can not be fixed.
    info!("- checking the store locations and the borrowings");

    check_rows(
        &tx,
        skip_errors,
        "the parent store location must be in the same entity",
        "SELECT 'store_location ' || child.store_location_id || ' of entity ' || child.entity
             || ', parent ' || parent.store_location_id || ' of entity ' || parent.entity
         FROM store_location child
         JOIN store_location parent ON parent.store_location_id = child.store_location
         WHERE parent.entity <> child.entity",
    )?;
    check_rows(
        &tx,
        skip_errors,
        "a store location can not be inside itself",
        "WITH RECURSIVE ancestor(id, ancestor_id) AS (
             SELECT store_location_id, store_location FROM store_location
             WHERE store_location IS NOT NULL
             UNION
             SELECT ancestor.id, store_location.store_location FROM ancestor
             JOIN store_location ON store_location.store_location_id = ancestor.ancestor_id
             WHERE store_location.store_location IS NOT NULL
         )
         SELECT 'store_location ' || id FROM ancestor WHERE id = ancestor_id",
    )?;
    check_rows(
        &tx,
        skip_errors,
        "a storage history row can not be borrowed",
        "SELECT 'borrowing ' || borrowing_id || ', storage ' || borrowing.storage FROM borrowing
         JOIN storage ON storage.storage_id = borrowing.storage
         WHERE storage.storage IS NOT NULL",
    )?;

    tx.commit()?;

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
    // Person 1 is an admin: made one again if needed, without the entities
    // and permissions an admin can not have. The trigger checking a new admin
    // runs before a conflict is ignored: nothing is inserted if it is one.
    let is_admin: bool = tx.query_row(
        "SELECT EXISTS (SELECT 1 FROM admin WHERE admin_person_id = 1)",
        [],
        |row| row.get(0),
    )?;
    if !is_admin {
        tx.execute_batch(
            "DELETE FROM permission WHERE person = 1;
             DELETE FROM entitypeople WHERE entitypeople_person_id = 1;
             DELETE FROM personentities WHERE personentities_person_id = 1;
             INSERT INTO admin (admin_person_id) VALUES (1);",
        )?;
    }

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
