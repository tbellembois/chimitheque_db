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
use log::{debug, error, info};
use rusqlite::{
    Connection, OptionalExtension, Row, params_from_iter,
    types::{Type, Value},
};
use std::collections::HashMap;
use std::str::FromStr;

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
/// Only the rules of `chimitheque_types` are checked. The other rules of the
/// schema, e.g. between rows (the roles and permissions of the people, the
/// parents of the store locations, the borrowings), are enforced by the
/// backend handlers for the new data, and by `migration.sql` for the data of
/// the previous version.
///
/// With `skip_errors`, an invalid row is logged and left unchanged, and the
/// next row is processed. Without, the first invalid row stops the
/// sanitization and nothing is saved.
pub fn sanitize(
    db_connection: &mut Connection,
    skip_errors: bool,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let tx = db_connection.transaction()?;

    sanitize_references(&tx, skip_errors)?;
    sanitize_people(&tx, skip_errors)?;
    sanitize_products_and_storages(&tx, skip_errors)?;

    tx.commit()?;

    Ok(())
}

/// Sanitizes the references: CAS and CE numbers, names, formulas,
/// categories, classes of compounds, physical states, signal words, symbols,
/// tags, producers, suppliers, hazard and precautionary statements, producer
/// and supplier references, and units.
fn sanitize_references(
    db: &Connection,
    skip_errors: bool,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    sanitize_table(db, skip_errors, CasNumber::sanitize_and_validate)?;
    sanitize_table(db, skip_errors, CeNumber::sanitize_and_validate)?;
    sanitize_table(db, skip_errors, Name::sanitize_and_validate)?;
    sanitize_table(db, skip_errors, EmpiricalFormula::sanitize_and_validate)?;
    sanitize_table(db, skip_errors, LinearFormula::sanitize_and_validate)?;
    sanitize_table(db, skip_errors, Category::sanitize_and_validate)?;
    sanitize_table(db, skip_errors, ClassOfCompound::sanitize_and_validate)?;
    sanitize_table(db, skip_errors, PhysicalState::sanitize_and_validate)?;
    sanitize_table(db, skip_errors, SignalWord::sanitize_and_validate)?;
    sanitize_table(db, skip_errors, Symbol::sanitize_and_validate)?;
    sanitize_table(db, skip_errors, Tag::sanitize_and_validate)?;
    sanitize_table(db, skip_errors, Producer::sanitize_and_validate)?;
    sanitize_table(db, skip_errors, Supplier::sanitize_and_validate)?;
    sanitize_table(db, skip_errors, HazardStatement::sanitize_and_validate)?;
    sanitize_table(
        db,
        skip_errors,
        PrecautionaryStatement::sanitize_and_validate,
    )?;
    sanitize_table(db, skip_errors, ProducerRef::sanitize_and_validate)?;
    sanitize_table(db, skip_errors, SupplierRef::sanitize_and_validate)?;
    sanitize_table(db, skip_errors, Unit::sanitize_and_validate)?;

    Ok(())
}

/// Sanitizes the entities and the people, and validates the permissions.
fn sanitize_people(
    db: &Connection,
    skip_errors: bool,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    sanitize_table(db, skip_errors, Entity::sanitize_and_validate)?;
    sanitize_table(db, skip_errors, Person::sanitize_and_validate)?;

    // A permission is only validated: it has nothing to clean.
    sanitize_table(db, skip_errors, |permission: &mut Permission| {
        permission.validate()
    })?;

    Ok(())
}

/// Sanitizes the store locations, the products, the storages and the
/// borrowings. The units of the products and the storages must be of the
/// expected type.
fn sanitize_products_and_storages(
    db: &Connection,
    skip_errors: bool,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    // The types of the units, for the units of the products and the storages.
    let unit_types: HashMap<u64, UnitType> = db
        .prepare("SELECT unit_id, unit_type FROM unit")?
        .query_map([], |row| Ok((row.get(0)?, parsed(row, 1)?)))?
        .collect::<Result<_, _>>()?;

    sanitize_table(db, skip_errors, StoreLocation::sanitize_and_validate)?;

    // The related rows of a product (name, CAS number, producer reference…)
    // have an id: they are checked in their own table.
    sanitize_table(db, skip_errors, |product: &mut Product| {
        product.sanitize_and_validate()?;
        product.validate_unit_types(|unit_id| unit_types.get(&unit_id).copied())
    })?;

    // The supplier of a storage has an id: it is checked in its own table, and
    // the borrowings below.
    sanitize_table(db, skip_errors, |storage: &mut Storage| {
        storage.sanitize_and_validate()?;
        storage.validate_unit_types(|unit_id| unit_types.get(&unit_id).copied())
    })?;

    sanitize_table(db, skip_errors, Borrowing::sanitize_and_validate)?;

    Ok(())
}

// How each table is read, and the helpers of the steps above: `sanitize_table`
// reads the rows of a table into its `chimitheque_types` type (see
// `TableRow`), sanitizes them and writes the changes back; `with_id`, `unit`,
// `date` and `parsed` read the columns.

/// A `chimitheque_types` type stored in a table, sanitized by
/// [`sanitize_table`]: how its rows are read, and the columns its sanitizer
/// can change.
trait TableRow: Clone + std::fmt::Debug {
    /// The table.
    const TABLE: &'static str;
    /// The id column, `rowid` for a table without one.
    const ID: &'static str;
    /// The columns read by [`TableRow::from_row`], the id first.
    const SELECT: &'static str;
    /// The columns the sanitizer can change, in the order of
    /// [`TableRow::written_values`].
    const WRITTEN: &'static [&'static str];
    /// The columns of the UNIQUE constraints with a written column.
    const UNIQUE: &'static [&'static [&'static str]] = &[];

    /// Reads a row of the [`TableRow::SELECT`] columns.
    fn from_row(row: &Row) -> rusqlite::Result<Self>;

    /// The values of the [`TableRow::WRITTEN`] columns.
    fn written_values(&self) -> Vec<Value>;
}

/// Implements [`TableRow`] for a table with an id and a single UNIQUE label.
macro_rules! label_table_row {
    ($type:ident, $table:literal, $id:ident, $label:ident) => {
        impl TableRow for $type {
            const TABLE: &'static str = $table;
            const ID: &'static str = stringify!($id);
            const SELECT: &'static str = concat!(stringify!($id), ", ", stringify!($label));
            const WRITTEN: &'static [&'static str] = &[stringify!($label)];
            const UNIQUE: &'static [&'static [&'static str]] = &[&[stringify!($label)]];

            fn from_row(row: &Row) -> rusqlite::Result<Self> {
                Ok($type {
                    $id: Some(row.get(0)?),
                    $label: row.get(1)?,
                    ..Default::default()
                })
            }

            fn written_values(&self) -> Vec<Value> {
                vec![Value::from(self.$label.clone())]
            }
        }
    };
}

label_table_row!(CeNumber, "ce_number", ce_number_id, ce_number_label);
label_table_row!(Name, "name", name_id, name_label);
label_table_row!(
    EmpiricalFormula,
    "empirical_formula",
    empirical_formula_id,
    empirical_formula_label
);
label_table_row!(
    LinearFormula,
    "linear_formula",
    linear_formula_id,
    linear_formula_label
);
label_table_row!(Category, "category", category_id, category_label);
label_table_row!(
    ClassOfCompound,
    "class_of_compound",
    class_of_compound_id,
    class_of_compound_label
);
label_table_row!(
    PhysicalState,
    "physical_state",
    physical_state_id,
    physical_state_label
);
label_table_row!(SignalWord, "signal_word", signal_word_id, signal_word_label);
label_table_row!(Symbol, "symbol", symbol_id, symbol_label);
label_table_row!(Tag, "tag", tag_id, tag_label);
label_table_row!(Producer, "producer", producer_id, producer_label);
label_table_row!(Supplier, "supplier", supplier_id, supplier_label);

impl TableRow for CasNumber {
    const TABLE: &'static str = "cas_number";
    const ID: &'static str = "cas_number_id";
    const SELECT: &'static str = "cas_number_id, cas_number_label, cas_number_cmr";
    const WRITTEN: &'static [&'static str] = &["cas_number_label", "cas_number_cmr"];
    const UNIQUE: &'static [&'static [&'static str]] = &[&["cas_number_label"]];

    fn from_row(row: &Row) -> rusqlite::Result<Self> {
        Ok(CasNumber {
            cas_number_id: Some(row.get(0)?),
            cas_number_label: row.get(1)?,
            cas_number_cmr: row.get(2)?,
            ..Default::default()
        })
    }

    fn written_values(&self) -> Vec<Value> {
        vec![
            Value::from(self.cas_number_label.clone()),
            Value::from(self.cas_number_cmr.clone()),
        ]
    }
}

impl TableRow for HazardStatement {
    const TABLE: &'static str = "hazard_statement";
    const ID: &'static str = "hazard_statement_id";
    const SELECT: &'static str = "hazard_statement_id, hazard_statement_label, \
                                  hazard_statement_reference, hazard_statement_cmr";
    const WRITTEN: &'static [&'static str] = &[
        "hazard_statement_label",
        "hazard_statement_reference",
        "hazard_statement_cmr",
    ];
    const UNIQUE: &'static [&'static [&'static str]] = &[&["hazard_statement_reference"]];

    fn from_row(row: &Row) -> rusqlite::Result<Self> {
        Ok(HazardStatement {
            hazard_statement_id: Some(row.get(0)?),
            hazard_statement_label: row.get(1)?,
            hazard_statement_reference: row.get(2)?,
            hazard_statement_cmr: row.get(3)?,
            ..Default::default()
        })
    }

    fn written_values(&self) -> Vec<Value> {
        vec![
            Value::from(self.hazard_statement_label.clone()),
            Value::from(self.hazard_statement_reference.clone()),
            Value::from(self.hazard_statement_cmr.clone()),
        ]
    }
}

impl TableRow for PrecautionaryStatement {
    const TABLE: &'static str = "precautionary_statement";
    const ID: &'static str = "precautionary_statement_id";
    const SELECT: &'static str = "precautionary_statement_id, precautionary_statement_label, \
                                  precautionary_statement_reference";
    const WRITTEN: &'static [&'static str] = &[
        "precautionary_statement_label",
        "precautionary_statement_reference",
    ];
    const UNIQUE: &'static [&'static [&'static str]] = &[&["precautionary_statement_reference"]];

    fn from_row(row: &Row) -> rusqlite::Result<Self> {
        Ok(PrecautionaryStatement {
            precautionary_statement_id: Some(row.get(0)?),
            precautionary_statement_label: row.get(1)?,
            precautionary_statement_reference: row.get(2)?,
            ..Default::default()
        })
    }

    fn written_values(&self) -> Vec<Value> {
        vec![
            Value::from(self.precautionary_statement_label.clone()),
            Value::from(self.precautionary_statement_reference.clone()),
        ]
    }
}

impl TableRow for ProducerRef {
    const TABLE: &'static str = "producer_ref";
    const ID: &'static str = "producer_ref_id";
    const SELECT: &'static str = "producer_ref_id, producer_ref_label, producer";
    const WRITTEN: &'static [&'static str] = &["producer_ref_label"];
    const UNIQUE: &'static [&'static [&'static str]] = &[&["producer", "producer_ref_label"]];

    fn from_row(row: &Row) -> rusqlite::Result<Self> {
        Ok(ProducerRef {
            producer_ref_id: Some(row.get(0)?),
            producer_ref_label: row.get(1)?,
            producer: Producer {
                producer_id: Some(row.get(2)?),
                ..Default::default()
            },
            ..Default::default()
        })
    }

    fn written_values(&self) -> Vec<Value> {
        vec![Value::from(self.producer_ref_label.clone())]
    }
}

impl TableRow for SupplierRef {
    const TABLE: &'static str = "supplier_ref";
    const ID: &'static str = "supplier_ref_id";
    const SELECT: &'static str = "supplier_ref_id, supplier_ref_label, supplier";
    const WRITTEN: &'static [&'static str] = &["supplier_ref_label"];
    const UNIQUE: &'static [&'static [&'static str]] = &[&["supplier", "supplier_ref_label"]];

    fn from_row(row: &Row) -> rusqlite::Result<Self> {
        Ok(SupplierRef {
            supplier_ref_id: Some(row.get(0)?),
            supplier_ref_label: row.get(1)?,
            supplier: Supplier {
                supplier_id: Some(row.get(2)?),
                ..Default::default()
            },
            ..Default::default()
        })
    }

    fn written_values(&self) -> Vec<Value> {
        vec![Value::from(self.supplier_ref_label.clone())]
    }
}

impl TableRow for Unit {
    const TABLE: &'static str = "unit";
    const ID: &'static str = "unit_id";
    const SELECT: &'static str = "unit_id, unit_label, unit_multiplier";
    const WRITTEN: &'static [&'static str] = &["unit_label"];
    const UNIQUE: &'static [&'static [&'static str]] = &[&["unit_label"]];

    fn from_row(row: &Row) -> rusqlite::Result<Self> {
        Ok(Unit {
            unit_id: Some(row.get(0)?),
            unit_label: row.get(1)?,
            unit_multiplier: row.get(2)?,
            ..Default::default()
        })
    }

    fn written_values(&self) -> Vec<Value> {
        vec![Value::from(self.unit_label.clone())]
    }
}

impl TableRow for Entity {
    const TABLE: &'static str = "entity";
    const ID: &'static str = "entity_id";
    const SELECT: &'static str = "entity_id, entity_name, entity_description";
    const WRITTEN: &'static [&'static str] = &["entity_name", "entity_description"];
    const UNIQUE: &'static [&'static [&'static str]] = &[&["entity_name"]];

    fn from_row(row: &Row) -> rusqlite::Result<Self> {
        Ok(Entity {
            entity_id: Some(row.get(0)?),
            entity_name: row.get(1)?,
            entity_description: row.get(2)?,
            ..Default::default()
        })
    }

    fn written_values(&self) -> Vec<Value> {
        vec![
            Value::from(self.entity_name.clone()),
            Value::from(self.entity_description.clone()),
        ]
    }
}

impl TableRow for Person {
    const TABLE: &'static str = "person";
    const ID: &'static str = "person_id";
    const SELECT: &'static str = "person_id, person_email";
    const WRITTEN: &'static [&'static str] = &["person_email"];
    const UNIQUE: &'static [&'static [&'static str]] = &[&["person_email"]];

    fn from_row(row: &Row) -> rusqlite::Result<Self> {
        Ok(Person {
            person_id: Some(row.get(0)?),
            person_email: row.get(1)?,
            ..Default::default()
        })
    }

    fn written_values(&self) -> Vec<Value> {
        vec![Value::from(self.person_email.clone())]
    }
}

impl TableRow for Permission {
    const TABLE: &'static str = "permission";
    const ID: &'static str = "rowid";
    const SELECT: &'static str =
        "rowid, person, permission_name, permission_item, permission_entity";
    const WRITTEN: &'static [&'static str] = &[];

    fn from_row(row: &Row) -> rusqlite::Result<Self> {
        Ok(Permission {
            person: Person {
                person_id: Some(row.get(1)?),
                ..Default::default()
            },
            permission_name: parsed(row, 2)?,
            permission_item: parsed(row, 3)?,
            permission_entity: row.get(4)?,
        })
    }

    fn written_values(&self) -> Vec<Value> {
        vec![]
    }
}

impl TableRow for StoreLocation {
    const TABLE: &'static str = "store_location";
    const ID: &'static str = "store_location_id";
    const SELECT: &'static str =
        "store_location_id, store_location_name, store_location_color, store_location";
    const WRITTEN: &'static [&'static str] = &["store_location_name", "store_location_color"];

    fn from_row(row: &Row) -> rusqlite::Result<Self> {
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
    }

    fn written_values(&self) -> Vec<Value> {
        vec![
            Value::from(self.store_location_name.clone()),
            Value::from(self.store_location_color.clone()),
        ]
    }
}

impl TableRow for Product {
    const TABLE: &'static str = "product";
    const ID: &'static str = "product_id";
    const SELECT: &'static str = "product_id, product_type, product_inchi, product_inchikey, \
                                  product_canonical_smiles, product_specificity, product_msds, \
                                  product_twod_formula, product_threed_formula, \
                                  product_disposal_comment, product_remark, product_sheet, \
                                  product_molecular_weight, product_temperature, \
                                  product_concentration, product_number_per_carton, \
                                  product_number_per_bag, unit_molecular_weight, \
                                  unit_temperature, unit_concentration, producer_ref, name";
    const WRITTEN: &'static [&'static str] = &[
        "product_inchi",
        "product_inchikey",
        "product_canonical_smiles",
        "product_specificity",
        "product_msds",
        "product_twod_formula",
        "product_threed_formula",
        "product_disposal_comment",
        "product_remark",
        "product_sheet",
    ];

    fn from_row(row: &Row) -> rusqlite::Result<Self> {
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
            unit_molecular_weight: unit(row, 17)?,
            unit_temperature: unit(row, 18)?,
            unit_concentration: unit(row, 19)?,
            producer_ref: with_id(row.get(20)?, |producer_ref: &mut ProducerRef, id| {
                producer_ref.producer_ref_id = Some(id);
            }),
            name: Name {
                name_id: Some(row.get(21)?),
                ..Default::default()
            },
            ..Default::default()
        })
    }

    fn written_values(&self) -> Vec<Value> {
        vec![
            Value::from(self.product_inchi.clone()),
            Value::from(self.product_inchikey.clone()),
            Value::from(self.product_canonical_smiles.clone()),
            Value::from(self.product_specificity.clone()),
            Value::from(self.product_msds.clone()),
            Value::from(self.product_twod_formula.clone()),
            Value::from(self.product_threed_formula.clone()),
            Value::from(self.product_disposal_comment.clone()),
            Value::from(self.product_remark.clone()),
            Value::from(self.product_sheet.clone()),
        ]
    }
}

impl TableRow for Storage {
    const TABLE: &'static str = "storage";
    const ID: &'static str = "storage_id";
    const SELECT: &'static str = "storage_id, storage_entry_date, storage_exit_date, \
                                  storage_opening_date, storage_expiration_date, \
                                  storage_comment, storage_reference, storage_batch_number, \
                                  storage_barecode, storage_quantity, storage_concentration, \
                                  storage_number_of_bag, storage_number_of_carton, \
                                  unit_quantity, unit_concentration";
    const WRITTEN: &'static [&'static str] = &[
        "storage_comment",
        "storage_reference",
        "storage_batch_number",
        "storage_barecode",
    ];

    fn from_row(row: &Row) -> rusqlite::Result<Self> {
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
            unit_quantity: unit(row, 13)?,
            unit_concentration: unit(row, 14)?,
            ..Default::default()
        })
    }

    fn written_values(&self) -> Vec<Value> {
        vec![
            Value::from(self.storage_comment.clone()),
            Value::from(self.storage_reference.clone()),
            Value::from(self.storage_batch_number.clone()),
            Value::from(self.storage_barecode.clone()),
        ]
    }
}

impl TableRow for Borrowing {
    const TABLE: &'static str = "borrowing";
    const ID: &'static str = "borrowing_id";
    const SELECT: &'static str = "borrowing_id, borrowing_comment, person, storage";
    const WRITTEN: &'static [&'static str] = &["borrowing_comment"];

    fn from_row(row: &Row) -> rusqlite::Result<Self> {
        Ok(Borrowing {
            borrowing_id: Some(row.get(0)?),
            borrowing_comment: row.get(1)?,
            person: row.get(2)?,
            storage: row.get(3)?,
            ..Default::default()
        })
    }

    fn written_values(&self) -> Vec<Value> {
        vec![Value::from(self.borrowing_comment.clone())]
    }
}

/// Sanitizes and validates the rows of the table of `T` with `sanitize`, and
/// writes back the columns it changed: see [`sanitize`].
fn sanitize_table<T: TableRow>(
    db_connection: &Connection,
    skip_errors: bool,
    sanitize: impl Fn(&mut T) -> Result<(), ValidationError>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let (table, id) = (T::TABLE, T::ID);

    info!("- sanitizing {table}");

    let rows: Vec<(u64, T)> = db_connection
        .prepare(&format!("SELECT {} FROM {table}", T::SELECT))?
        .query_map([], |row| Ok((row.get(0)?, T::from_row(row)?)))?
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

        let values = row.written_values();
        debug_assert_eq!(values.len(), T::WRITTEN.len(), "{table}: WRITTEN");
        let changed: Vec<(&str, Value)> = T::WRITTEN
            .iter()
            .zip(values.into_iter().zip(sanitized_row.written_values()))
            .filter(|(_, (value, sanitized_value))| value != sanitized_value)
            .map(|(column, (_, sanitized_value))| (*column, sanitized_value))
            .collect();
        if changed.is_empty() {
            continue;
        }

        // A sanitized value can be the one of another row, e.g. "ethanol " and
        // "ETHANOL": the row is then left unchanged.
        if let Some(duplicate_id) = find_duplicate::<T>(db_connection, row_id, &changed)? {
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

/// The id of another row of the table of `T` that has the values of a UNIQUE
/// constraint of the row `row_id` once its `changed` columns are written.
fn find_duplicate<T: TableRow>(
    db_connection: &Connection,
    row_id: u64,
    changed: &[(&str, Value)],
) -> Result<Option<u64>, Box<dyn std::error::Error + Send + Sync>> {
    let (table, id) = (T::TABLE, T::ID);

    for constraint in T::UNIQUE {
        let changed_value = |column: &str| {
            changed
                .iter()
                .find(|(changed_column, _)| *changed_column == column)
                .map(|(_, value)| value)
        };
        if !constraint
            .iter()
            .any(|column| changed_value(column).is_some())
        {
            continue;
        }

        // A changed column has its sanitized value, the others their stored
        // one.
        let mut conditions = Vec::new();
        let mut values = vec![Value::from(i64::try_from(row_id)?)];
        for column in *constraint {
            if let Some(value) = changed_value(column) {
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
        let duplicate = db_connection
            .query_row(&query, params_from_iter(values), |row| row.get::<_, u64>(0))
            .optional()?;
        if duplicate.is_some() {
            return Ok(duplicate);
        }
    }

    Ok(None)
}

/// A unit column: the unit with only its id.
fn unit(row: &Row, index: usize) -> rusqlite::Result<Option<Unit>> {
    Ok(with_id(row.get(index)?, |unit: &mut Unit, id| {
        unit.unit_id = Some(id);
    }))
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

#[cfg(test)]
#[path = "sanitize_tests.rs"]
mod sanitize_tests;
