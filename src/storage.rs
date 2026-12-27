use std::{
    fmt::{Display, Formatter},
    io::BufWriter,
    str::FromStr,
    time::{SystemTime, UNIX_EPOCH},
};

use crate::product::csv_text;
use crate::reference::Reference;
use chimitheque_types::sortorder::SortOrder;
use chimitheque_types::{
    borrowing::Borrowing as BorrowingStruct, entity::Entity as EntityStruct, error::ParseError,
    name::Name as NameStruct, person::Person as PersonStruct, product::Product as ProductStruct,
    producttype::ProductType, requestfilter::RequestFilter, storage::Storage as StorageStruct,
    storelocation::StoreLocation as StoreLocationStruct, supplier::Supplier as SupplierStruct,
    unit::Unit as UnitStruct,
};
use chrono::{DateTime, Utc};
use csv::WriterBuilder;
use log::debug;
use qrcode_png::{Color, QrCode, QrCodeEcc};
use regex::Regex;
use rusqlite::{Connection, Row, Transaction};
use sea_query::{
    Alias, ColumnRef, Cond, Expr, ExprTrait, Iden, IntoColumnRef, JoinType, Order, Query,
    SimpleExpr, SqliteQueryBuilder, any,
};
use sea_query_rusqlite::{RusqliteBinder, RusqliteValues};
use serde::Serialize;

use crate::{
    bookmark::Bookmark,
    borrowing::Borrowing,
    casnumber::CasNumber,
    category::Category,
    cenumber::CeNumber,
    empiricalformula::EmpiricalFormula,
    entity::Entity,
    hazardstatement::HazardStatement,
    name::Name,
    person::Person,
    producer::Producer,
    producerref::ProducerRef,
    product::Product,
    producthazardstatements::Producthazardstatements,
    productprecautionarystatements::Productprecautionarystatements,
    productsymbols::Productsymbols,
    productsynonyms::Productsynonyms,
    producttags::Producttags,
    searchable,
    signalword::SignalWord,
    storelocation::{StoreLocation, get_store_locations},
    supplier::Supplier,
    unit::Unit,
};

/// Why a storage can not be saved.
#[derive(Debug, PartialEq, Eq)]
pub enum StorageError {
    /// The product has no id.
    MissingProductId,
    /// The person has no id.
    MissingPersonId,
    /// The store location has no id.
    MissingStoreLocationId,
    /// The entity of the store location has no id.
    MissingEntityId,
    /// The store location has no entity.
    MissingEntity,
    /// A unit has no id.
    MissingUnitId,
    /// The storage has no id.
    MissingStorageId,
    /// The supplier has no id.
    MissingSupplierId,

    /// No store location found for the id.
    StoreLocationNotFoundForId(u64),
}

impl Display for StorageError {
    fn fmt(&self, f: &mut Formatter) -> std::fmt::Result {
        match self {
            StorageError::MissingProductId => write!(f, "missing product id"),
            StorageError::MissingStoreLocationId => write!(f, "missing store location id"),
            StorageError::MissingEntityId => write!(f, "missing entity id"),
            StorageError::MissingEntity => write!(f, "missing entity"),
            StorageError::MissingPersonId => write!(f, "missing person id"),
            StorageError::MissingUnitId => write!(f, "missing unit id"),
            StorageError::MissingStorageId => write!(f, "missing storage id"),
            StorageError::MissingSupplierId => write!(f, "missing supplier id"),
            StorageError::StoreLocationNotFoundForId(id) => {
                write!(f, "store location not found for id {id}")
            }
        }
    }
}

impl std::error::Error for StorageError {}

/// Table and column names of the `storage` table, for `sea_query`.
#[allow(clippy::enum_variant_names)]
#[derive(Iden)]
pub enum Storage {
    /// The table.
    Table,
    /// The `storage_id` column.
    StorageId,
    /// The `storage_creation_date` column.
    StorageCreationDate,
    /// The `storage_modification_date` column.
    StorageModificationDate,
    /// The `storage_entry_date` column.
    StorageEntryDate,
    /// The `storage_exit_date` column.
    StorageExitDate,
    /// The `storage_opening_date` column.
    StorageOpeningDate,
    /// The `storage_expiration_date` column.
    StorageExpirationDate,
    /// The `storage_quantity` column.
    StorageQuantity,
    /// The `storage_barecode` column.
    StorageBarecode,
    /// The `storage_comment` column.
    StorageComment,
    /// The `storage_reference` column.
    StorageReference,
    /// The `storage_batch_number` column.
    StorageBatchNumber,
    /// The `storage_to_destroy` column.
    StorageToDestroy,
    /// The `storage_archive` column.
    StorageArchive,
    /// The `storage_qrcode` column.
    StorageQrcode,
    /// The `storage_concentration` column.
    StorageConcentration,
    // StorageNumberOfUnit,
    /// The `storage_number_of_bag` column.
    StorageNumberOfBag,
    /// The `storage_number_of_carton` column.
    StorageNumberOfCarton,
    /// The `person` column.
    Person,
    /// The `product` column.
    Product,
    /// The `store_location` column.
    StoreLocation,
    /// The `unit_concentration` column.
    UnitConcentration,
    /// The `unit_quantity` column.
    UnitQuantity,
    /// The `supplier` column.
    Supplier,
    /// The `storage` column.
    Storage,
}

/// A storage read from a database row.
#[derive(Debug, Serialize)]
pub struct StorageWrapper(pub StorageStruct);

impl TryFrom<&Row<'_>> for StorageWrapper {
    type Error = ParseError;

    fn try_from(row: &Row<'_>) -> Result<Self, Self::Error> {
        let maybe_unit_quantity: Option<u64> = row.get_unwrap("unit_quantity_unit_id");
        let maybe_unit_concentration: Option<u64> = row.get_unwrap("unit_concentration_unit_id");
        let maybe_parent_storage: Option<u64> = row.get_unwrap("parent_storage_id");
        let maybe_borrowing: Option<u64> = row.get_unwrap("borrowing_id");
        let maybe_supplier: Option<u64> = row.get_unwrap("supplier_id");
        let product_type_string: String = row.get_unwrap("product_type");

        let storage_creation_date_string: i64 = row.get_unwrap("storage_creation_date");
        let storage_creation_date = DateTime::from_timestamp(storage_creation_date_string, 0);

        let storage_modification_date_string: i64 = row.get_unwrap("storage_modification_date");
        let storage_modification_date =
            DateTime::from_timestamp(storage_modification_date_string, 0);

        let mut storage_entry_date: Option<DateTime<Utc>> = None;
        if let Some(storage_entry_date_string) =
            row.get_unwrap::<&str, Option<i64>>("storage_entry_date")
        {
            storage_entry_date = DateTime::from_timestamp(storage_entry_date_string, 0);
        }

        let mut storage_exit_date: Option<DateTime<Utc>> = None;
        if let Some(storage_exit_date_string) =
            row.get_unwrap::<&str, Option<i64>>("storage_exit_date")
        {
            storage_exit_date = DateTime::from_timestamp(storage_exit_date_string, 0);
        }

        let mut storage_opening_date: Option<DateTime<Utc>> = None;
        if let Some(storage_opening_date_string) =
            row.get_unwrap::<&str, Option<i64>>("storage_opening_date")
        {
            storage_opening_date = DateTime::from_timestamp(storage_opening_date_string, 0);
        }

        let mut storage_expiration_date: Option<DateTime<Utc>> = None;
        if let Some(storage_expiration_date_string) =
            row.get_unwrap::<&str, Option<i64>>("storage_expiration_date")
        {
            storage_expiration_date = DateTime::from_timestamp(storage_expiration_date_string, 0);
        }

        Ok(Self(StorageStruct {
            storage_id: row.get_unwrap("storage_id"),
            storage_creation_date: storage_creation_date.unwrap(),
            storage_modification_date: storage_modification_date.unwrap(),
            storage_entry_date,
            storage_exit_date,
            storage_opening_date,
            storage_expiration_date,
            storage_comment: row.get_unwrap("storage_comment"),
            storage_reference: row.get_unwrap("storage_reference"),
            storage_batch_number: row.get_unwrap("storage_batch_number"),
            storage_quantity: row.get_unwrap("storage_quantity"),
            storage_barecode: row.get_unwrap("storage_barecode"),
            storage_qrcode: row.get_unwrap("storage_qrcode"),
            storage_to_destroy: row.get_unwrap("storage_to_destroy"),
            storage_archive: row.get_unwrap("storage_archive"),
            storage_concentration: row.get_unwrap("storage_concentration"),
            storage_number_of_bag: row.get_unwrap("storage_number_of_bag"),
            storage_number_of_carton: row.get_unwrap("storage_number_of_carton"),

            person: PersonStruct {
                person_id: row.get_unwrap("person_id"),
                person_email: row.get_unwrap("person_email"),
                ..Default::default()
            },
            product: ProductStruct {
                product_id: row.get_unwrap("product_id"),
                product_type: ProductType::from_str(&product_type_string)?,
                product_specificity: row.get_unwrap("product_specificity"),
                name: NameStruct {
                    name_id: row.get_unwrap("name_id"),
                    name_label: row.get_unwrap("name_label"),
                    ..Default::default()
                },
                ..Default::default()
            },
            store_location: StoreLocationStruct {
                store_location_id: row.get_unwrap("store_location_id"),
                store_location_name: row.get_unwrap("store_location_name"),
                store_location_full_path: row.get_unwrap("store_location_full_path"),
                store_location_color: row.get_unwrap("store_location_color"),
                entity: Some(EntityStruct {
                    entity_id: row.get_unwrap("entity_id"),
                    entity_name: row.get_unwrap("entity_name"),
                    ..Default::default()
                }),
                ..Default::default()
            },
            supplier: maybe_supplier.map(|_| SupplierStruct {
                supplier_id: row.get_unwrap("supplier_id"),
                supplier_label: row.get_unwrap("supplier_label"),
                ..Default::default()
            }),
            unit_quantity: maybe_unit_quantity.map(|_| UnitStruct {
                unit_id: row.get_unwrap("unit_quantity_unit_id"),
                unit_label: row.get_unwrap("unit_quantity_unit_label"),
                ..Default::default()
            }),
            unit_concentration: maybe_unit_concentration.map(|_| UnitStruct {
                unit_id: row.get_unwrap("unit_concentration_unit_id"),
                unit_label: row.get_unwrap("unit_concentration_unit_label"),
                ..Default::default()
            }),
            storage: maybe_parent_storage.map(|_| {
                Box::new(StorageStruct {
                    storage_id: row.get_unwrap("parent_storage_id"),
                    ..Default::default()
                })
            }),
            borrowing: maybe_borrowing.map(|_| BorrowingStruct {
                borrowing_id: row.get_unwrap("borrowing_id"),
                borrowing_comment: row.get_unwrap("borrowing_comment"),
                person: row.get_unwrap("borrowing_person"),
                storage: row.get_unwrap("storage_id"),
                borrower: PersonStruct {
                    person_id: row.get_unwrap("borrower_person_id"),
                    person_email: row.get_unwrap("borrower_person_email"),
                    ..Default::default()
                },
            }),
            storage_borrowed: row.get_unwrap("storage_borrowed"),
            ..Default::default() // storage_hc: row.get_unwrap("storage_hc"),
        }))
    }
}

fn populate_history_count(
    db_connection: &Connection,
    storage: &mut [StorageStruct],
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    for storage in storage.iter_mut() {
        let storage_id = storage.storage_id;

        // Create count query.
        let (count_sql, count_values) = Query::select()
            .expr(Expr::col((Storage::Table, Storage::StorageId)).count_distinct())
            .from(Storage::Table)
            .and_where(Expr::col((Storage::Table, Storage::Storage)).eq(storage_id))
            .build_rusqlite(SqliteQueryBuilder);

        debug!("count_sql: {}", count_sql.as_str());
        debug!("count_values: {count_values:?}");

        // Perform count query.
        let mut stmt = db_connection.prepare(count_sql.as_str())?;
        let mut rows = stmt.query(&*count_values.as_params())?;
        let count: u64 = if let Some(row) = rows.next()? {
            row.get_unwrap(0)
        } else {
            0
        };

        storage.storage_hc = count;
    }

    Ok(())
}

/// Returns the storages matching the filter that the person can see, as CSV.
///
/// Every field is exported, except the QR code image and the history
/// bookkeeping. Dates are in RFC 3339.
pub fn export_storages(
    db_connection: &Connection,
    filter: RequestFilter,
    person_id: u64,
) -> Result<String, Box<dyn std::error::Error + Send + Sync>> {
    debug!("filter:{filter:?}");
    debug!("person_id:{person_id:?}");

    let (storages, _) = query_storages(db_connection, filter, person_id, true)?;

    let vec: Vec<u8> = vec![];
    let buffer = BufWriter::new(vec);

    let mut wtr = WriterBuilder::new().has_headers(false).from_writer(buffer);

    wtr.write_record([
        "PRODUCT_NAME",
        "BARECODE",
        "QUANTITY",
        "UNIT",
        "SUPPLIER",
        "STORE_LOCATION",
        "ID",
        "PRODUCT_ID",
        "PRODUCT_SPECIFICITY",
        "STORE_LOCATION_FULL_PATH",
        "ENTITY",
        "CONCENTRATION",
        "CONCENTRATION_UNIT",
        "NUMBER_OF_BAG",
        "NUMBER_OF_CARTON",
        "BATCH_NUMBER",
        "REFERENCE",
        "ENTRY_DATE",
        "EXIT_DATE",
        "OPENING_DATE",
        "EXPIRATION_DATE",
        "CREATION_DATE",
        "MODIFICATION_DATE",
        "TO_DESTROY",
        "ARCHIVE",
        "BORROWER",
        "BORROWING_COMMENT",
        "COMMENT",
        "PERSON",
    ])?;

    for storage in storages {
        let date = |date: Option<DateTime<Utc>>| csv_text(date.map(|date| date.to_rfc3339()));
        let (borrower, borrowing_comment) = match storage.borrowing {
            Some(borrowing) => (
                borrowing.borrower.person_email,
                csv_text(borrowing.borrowing_comment),
            ),
            None => (String::new(), String::new()),
        };

        wtr.write_record([
            storage.product.name.name_label,
            csv_text(storage.storage_barecode),
            csv_text(storage.storage_quantity),
            csv_text(storage.unit_quantity.map(|unit| unit.unit_label)),
            csv_text(storage.supplier.map(|supplier| supplier.supplier_label)),
            storage.store_location.store_location_name,
            csv_text(storage.storage_id),
            csv_text(storage.product.product_id),
            csv_text(storage.product.product_specificity),
            csv_text(storage.store_location.store_location_full_path),
            csv_text(
                storage
                    .store_location
                    .entity
                    .map(|entity| entity.entity_name),
            ),
            csv_text(storage.storage_concentration),
            csv_text(storage.unit_concentration.map(|unit| unit.unit_label)),
            csv_text(storage.storage_number_of_bag),
            csv_text(storage.storage_number_of_carton),
            csv_text(storage.storage_batch_number),
            csv_text(storage.storage_reference),
            date(storage.storage_entry_date),
            date(storage.storage_exit_date),
            date(storage.storage_opening_date),
            date(storage.storage_expiration_date),
            storage.storage_creation_date.to_rfc3339(),
            storage.storage_modification_date.to_rfc3339(),
            storage.storage_to_destroy.to_string(),
            storage.storage_archive.to_string(),
            borrower,
            borrowing_comment,
            csv_text(storage.storage_comment),
            storage.person.person_email,
        ])?;
    }
    wtr.flush()?;

    let inner_buffer_content = wtr.into_inner()?;

    let csv = String::from_utf8(inner_buffer_content.into_inner()?)?;

    debug!("csv:{csv:?}");

    Ok(csv)
}

/// Returns the storages matching the filter that the person can see, and their
/// total count without limit and offset.
pub fn get_storages(
    db_connection: &Connection,
    filter: RequestFilter,
    person_id: u64,
) -> Result<(Vec<StorageStruct>, usize), Box<dyn std::error::Error + Send + Sync>> {
    query_storages(db_connection, filter, person_id, false)
}

/// The storages of `get_storages`. For the export, the fields it does not
/// write (the QR code image and the history count) are not fetched, nor the
/// count: 0 is returned instead.
fn query_storages(
    db_connection: &Connection,
    filter: RequestFilter,
    person_id: u64,
    export: bool,
) -> Result<(Vec<StorageStruct>, usize), Box<dyn std::error::Error + Send + Sync>> {
    debug!("filter:{filter:?}");
    debug!("person_id:{person_id:?}");
    debug!("export:{export:?}");

    // Can the person read the restricted products?
    let has_rproducts_permission =
        crate::permission::person_can_read_restricted_products(db_connection, person_id)?;

    let order_by: ColumnRef = if let Some(order_by_string) = filter.order_by {
        match order_by_string.as_str() {
            "product" | "product.name.name_label" => {
                (Name::Table, Name::NameLabel).into_column_ref()
            }
            "batch_number" | "storage_batch_number" => {
                (Storage::Table, Storage::StorageBatchNumber).into_column_ref()
            }
            "store_location" | "store_location.store_location_full_path" => {
                (StoreLocation::Table, StoreLocation::StoreLocationFullPath).into_column_ref()
            }
            "modification_date" | "storage_modification_date" => {
                (Storage::Table, Storage::StorageModificationDate).into_column_ref()
            }
            _ => (Storage::Table, Storage::StorageId).into_column_ref(),
        }
    } else {
        (Storage::Table, Storage::StorageId).into_column_ref()
    };

    let order = match filter.order {
        SortOrder::Asc => Order::Asc,
        SortOrder::Desc => Order::Desc,
    };

    // The storages of the entities whose storages the person can read.
    let permission_subquery = Query::select()
        .expr(Expr::col((Storage::Table, Storage::StorageId)))
        .from(Storage::Table)
        .join(
            // storelocation
            JoinType::LeftJoin,
            StoreLocation::Table,
            Expr::col((Storage::Table, Storage::StoreLocation))
                .equals((StoreLocation::Table, StoreLocation::StoreLocationId)),
        )
        .join(
            // entity
            JoinType::LeftJoin,
            Entity::Table,
            Expr::col((StoreLocation::Table, StoreLocation::Entity))
                .equals((Entity::Table, Entity::EntityId)),
        )
        .and_where(
            Expr::col((StoreLocation::Table, StoreLocation::Entity))
                .in_subquery(crate::permission::storage_entity_ids(person_id, false)),
        )
        .to_owned();

    // Create common query statement.
    let mut expression = Query::select();
    expression
        .from(Storage::Table)
        //
        // product
        //
        .join(
            JoinType::LeftJoin,
            Product::Table,
            Expr::col((Storage::Table, Storage::Product)).equals((Product::Table, Product::ProductId)),
        )
        //
        // parent storage
        //
        .join_as(
            JoinType::LeftJoin,
            Storage::Table,
            Alias::new("parent"),
            Expr::col((Storage::Table, Storage::Storage))
                .equals((Alias::new("parent"), Alias::new("storage_id"))),
        )
        .join(
            // storelocation
            JoinType::LeftJoin,
            StoreLocation::Table,
            Expr::col((Storage::Table, Storage::StoreLocation))
                .equals((StoreLocation::Table, StoreLocation::StoreLocationId)),
        )
        .join(
            // entity
            JoinType::LeftJoin,
            Entity::Table,
            Expr::col((StoreLocation::Table, StoreLocation::Entity))
                .equals((Entity::Table, Entity::EntityId)),
        )
        //
        // name
        //
        .join(
            JoinType::LeftJoin,
            Name::Table,
            Expr::col((Product::Table, Product::Name)).equals((Name::Table, Name::NameId)),
        )
        //
        // person
        //
        .join(
            JoinType::LeftJoin,
            Person::Table,
            Expr::col((Storage::Table, Storage::Person)).equals((Person::Table, Person::PersonId)),
        )
        //
        // cas number
        //
        .join(
            JoinType::LeftJoin,
            CasNumber::Table,
            Expr::col((Product::Table, Product::CasNumber))
                .equals((CasNumber::Table, CasNumber::CasNumberId)),
        )
        //
        // ce number
        //
        .join(
            JoinType::LeftJoin,
            CeNumber::Table,
            Expr::col((Product::Table, Product::CeNumber))
                .equals((CeNumber::Table, CeNumber::CeNumberId)),
        )
        //
        // empirical formula
        //
        .join(
            JoinType::LeftJoin,
            EmpiricalFormula::Table,
            Expr::col((Product::Table, Product::EmpiricalFormula)).equals((
                EmpiricalFormula::Table,
                EmpiricalFormula::EmpiricalFormulaId,
            )),
        )
        //
        // signal word
        //
        .join(
            JoinType::LeftJoin,
            SignalWord::Table,
            Expr::col((Product::Table, Product::SignalWord))
                .equals((SignalWord::Table, SignalWord::SignalWordId)),
        )
        //
        // category
        //
        .join(
            JoinType::LeftJoin,
            Category::Table,
            Expr::col((Product::Table, Product::Category))
                .equals((Category::Table, Category::CategoryId)),
        )
        //
        // producerref
        //
        .join(
            JoinType::LeftJoin,
            ProducerRef::Table,
            Expr::col((Product::Table, Product::ProducerRef))
                .equals((ProducerRef::Table, ProducerRef::ProducerRefId)),
        )
        .join(
            JoinType::LeftJoin,
            Producer::Table,
            Expr::col((ProducerRef::Table, ProducerRef::Producer))
                .equals((Producer::Table, Producer::ProducerId)),
        )
        //
        // supplier
        //
        .join(
            JoinType::LeftJoin,
            Supplier::Table,
            Expr::col((Storage::Table, Storage::Supplier))
                .equals((
                    Supplier::Table,
                    Supplier::SupplierId,
                )),
        )
        //
        // unit quantity
        //
        .join_as(
            JoinType::LeftJoin,
            Unit::Table,
            Alias::new("unit_quantity"),
            Expr::col((Storage::Table, Storage::UnitQuantity))
                .equals((Alias::new("unit_quantity"), Unit::UnitId)),
        )
        //
        // unit concentration
        //
        .join_as(
            JoinType::LeftJoin,
            Unit::Table,
            Alias::new("unit_concentration"),
            Expr::col((Storage::Table, Storage::UnitConcentration))
                .equals((Alias::new("unit_concentration"), Unit::UnitId)),
        )
        //
        // borrowing, borrower
        //
        .join(
            JoinType::LeftJoin,
            Borrowing::Table,
            Expr::col((Borrowing::Table, Borrowing::Storage)).equals((
                Storage::Table,
                Storage::StorageId,
            )).and(Expr::col((Borrowing::Table, Borrowing::Person)).eq(person_id)),
        )
        .join_as(
            JoinType::LeftJoin,
            Person::Table,
            Alias::new("borrower"),
            Expr::col((Alias::new("borrower"), Person::PersonId))
        .equals((Borrowing::Table, Borrowing::Borrower)))
        //
        // Apply permission subquery as a filter.
        .and_where(Expr::col((Storage::Table, Storage::StorageId)).in_subquery(permission_subquery))
        //
        // restricted products?
        //
        .conditions(
            !has_rproducts_permission,
            |q| {
            q.and_where(
                Expr::col((Product::Table, Product::ProductRestricted))
                .eq(false),
            );
        },
        |_| {},
        )
        .conditions(
            filter.show_chem,
            |q| {
            q.and_where(
                Expr::col((Product::Table, Product::ProductType))
                .eq("chem"),
            );
        },
        |_| {},
        )
        .conditions(
            filter.show_bio,
            |q| {
                q.and_where(
                    Expr::col((Product::Table, Product::ProductType))
                    .eq("bio"),
                );
            },
            |_| {},
        )
        .conditions(
            filter.show_consu,
            |q| {
                q.and_where(
                    Expr::col((Product::Table, Product::ProductType))
                    .eq("cons"),
                );
            },
            |_| {},
        )
        .conditions(
            !filter.history,
            |q| {
            q.and_where(
                Expr::col((Storage::Table, Storage::Storage))
                .is_null(),
            );
        },
        |_| {},
        )
        .conditions(
            filter.id.is_some() && filter.history,
                    |q| {
                        q.and_where(
                            Expr::col((Storage::Table, Storage::StorageId))
                            .eq(filter.id.unwrap()).or(
                                Expr::col((Storage::Table, Storage::Storage))
                                .eq(filter.id.unwrap())
                            ),
                        );
                    },
                    |_| {},
        )
        .conditions(
            // getting storages with identical barecode
            filter.id.is_some() && !filter.history,
                    |q| {
                        q.and_where(
                            Expr::col((Storage::Table, Storage::StorageId))
                            .eq(filter.id.unwrap()).or(
                                Expr::col((Storage::Table, Storage::StorageBarecode))
                                .in_subquery(
                                    Query::select()
                                        .from(Storage::Table)
                                        .expr(Expr::col((Storage::Table, Storage::StorageBarecode)))
                                        .and_where(Expr::col((Storage::Table, Storage::StorageId))
                                        .eq(filter.id.unwrap())).take())
                            ),
                        );
                    },
                    |_| {},
        )
        .conditions(
            filter.product.is_some(),
                    |q| {
                        q.and_where(
                            Expr::col((Storage::Table, Storage::Product))
                            .eq(filter.product.unwrap()),
                        );
                    },
                    |_| {},
        )
        .conditions(
            filter.storages.is_some(),
            |q| {
                q.and_where(
                    Expr::col((Storage::Table, Storage::StorageId))
                        .is_in(filter.storages.clone().unwrap()),
                );
            },
            |_| {},
        )
        .conditions(
            filter.custom_name_part_of.is_some(),
            |q| {
                q.and_where(
                    Expr::col((Name::Table, Name::NameLabel))
                        .like(format!("%{}%", filter.custom_name_part_of.clone().unwrap())),
                );
            },
            |_| {},
        )
        .conditions(
            filter.product_specificity.is_some(),
            |q| {
                q.and_where(
                    Expr::col((Product::Table, Product::ProductSpecificity))
                        .like(format!("%{}%", filter.product_specificity.clone().unwrap())),
                );
            },
            |_| {},
        )
        .conditions(
            filter.cas_number.is_some(),
            |q| {
                q.and_where(Expr::col(Product::CasNumber).eq(filter.cas_number.unwrap()));
            },
            |_| {},
        )
        .conditions(
            filter.cas_number_string.is_some(),
                    |q| {
                        q.and_where(Expr::col(CasNumber::CasNumberLabel).eq(filter.cas_number_string.unwrap()));
                    },
                    |_| {},
        )
        .conditions(
            filter.empirical_formula.is_some(),
                    |q| {
                        q.and_where(Expr::col(Product::EmpiricalFormula).eq(filter.empirical_formula.unwrap()));
                    },
                    |_| {},
        )
        .conditions(
            filter.is_cmr,
            |q| {
                // A CMR CAS number, or a CMR hazard statement.
                //
                // Here and in the link filters below, `product_id IN (SELECT ...)`,
                // not `EXISTS`: SQLite 3.51.1 (bundled by rusqlite) returns a row once
                // per matching link with `EXISTS (... AND item IN (...))`.
                q.cond_where(any![
                    Expr::col((CasNumber::Table, CasNumber::CasNumberCmr)).is_not_null(),
                    Expr::col((Product::Table, Product::ProductId)).in_subquery(
                        Query::select()
                            .column((
                                Producthazardstatements::Table,
                                Producthazardstatements::ProducthazardstatementsProductId,
                            ))
                            .from(Producthazardstatements::Table)
                            .join(
                                JoinType::Join,
                                HazardStatement::Table,
                                Expr::col((HazardStatement::Table, HazardStatement::HazardStatementId))
                                    .equals((
                                        Producthazardstatements::Table,
                                        Producthazardstatements::ProducthazardstatementsHazardStatementId,
                                    )),
                            )
                            .and_where(
                                Expr::col((HazardStatement::Table, HazardStatement::HazardStatementCmr))
                                    .is_not_null(),
                            )
                            .take(),
                    ),
                ]);
            },
            |_| {},
        )
        .conditions(
            filter.name.is_some(),
            |q| {
                // By name, or by synonym.
                q.cond_where(any![
                    Expr::col((Product::Table, Product::Name)).eq(filter.name.unwrap()),
                    Expr::col((Product::Table, Product::ProductId)).in_subquery(
                        Query::select()
                            .column((Productsynonyms::Table, Productsynonyms::ProductsynonymsProductId))
                            .from(Productsynonyms::Table)
                            .and_where(
                                Expr::col((Productsynonyms::Table, Productsynonyms::ProductsynonymsNameId))
                                    .eq(filter.name.unwrap()),
                            )
                            .take(),
                    ),
                ]);
            },
            |_| {},
        )
        .conditions(
            filter.store_location.is_some(),
            |q| {
                q.and_where(
                    Expr::col(StoreLocation::StoreLocationId).eq(filter.store_location.unwrap()),
                );
            },
            |_| {},
        )
        .conditions(
            filter.entity.is_some(),
                    |q| {
                        q.and_where(
                            Expr::col(Entity::EntityId).eq(filter.entity.unwrap()),
                        );
                    },
                    |_| {},
        )
        .conditions(
            filter.storage_to_destroy,
            |q| {
                q.and_where(Expr::col((Storage::Table,Storage::StorageToDestroy)).eq(filter.storage_to_destroy));
            },
            |_| {},
        )
        .conditions(
            filter.storage_barecode.is_some(),
            |q| {
                q.and_where(
                    Expr::col((Storage::Table,Storage::StorageBarecode)).like(format!("%{}%",filter.storage_barecode.unwrap())),
                );
            },
            |_| {},
        )
        .conditions(
            filter.storage_batch_number.is_some(),
            |q| {
                q.and_where(
                    Expr::col((Storage::Table,Storage::StorageBatchNumber)).like(format!("%{}%",filter.storage_batch_number.unwrap())),
                );
            },
            |_| {},
        )
        .conditions(
            filter.storage_archive.is_some_and(|x| x),
            |q| {
                q.and_where(
                    Expr::col((Storage::Table,Storage::StorageArchive)).eq(true),
                );
            },
            |_| {},
        )
        .conditions(
            filter.storage_archive.is_some_and(|x| !x),
            |q| {
                q.and_where(
                    Expr::col((Storage::Table,Storage::StorageArchive)).eq(false),
                );
            },
            |_| {},
        )
        .conditions(
            filter.borrowing,
            |q| {
                // The storages the person borrowed. EXISTS, not a join: the
                // borrowings are already joined, to show them.
                q.and_where(Expr::exists(
                    Query::select()
                        .expr(Expr::val(1))
                        .from(Borrowing::Table)
                        .and_where(
                            Expr::col((Borrowing::Table, Borrowing::Storage))
                                .equals((Storage::Table, Storage::StorageId)),
                        )
                        .and_where(Expr::col((Borrowing::Table, Borrowing::Borrower)).eq(person_id))
                        .take(),
                ));
            },
            |_| {},)
        .conditions(
            filter.producer_ref.is_some(),
            |q| {
                q.and_where(
                    Expr::col(Product::ProducerRef).eq(filter.producer_ref.unwrap()),
                );
            },
            |_| {},)
        .conditions(
            filter.bookmark,
            |q| {
                // The storages of the products the person bookmarked.
                q.and_where(Expr::exists(
                    Query::select()
                        .expr(Expr::val(1))
                        .from(Bookmark::Table)
                        .and_where(
                            Expr::col((Bookmark::Table, Bookmark::Product))
                                .equals((Product::Table, Product::ProductId)),
                        )
                        .and_where(Expr::col((Bookmark::Table, Bookmark::Person)).eq(person_id))
                        .take(),
                ));
            },
            |_| {},)
        .conditions(
            filter.tags.is_some(),
            |q| {
                q.and_where(
                    Expr::col((Product::Table, Product::ProductId)).in_subquery(
                        Query::select()
                            .column((Producttags::Table, Producttags::ProducttagsProductId))
                            .from(Producttags::Table)
                            .and_where(Expr::col((Producttags::Table, Producttags::ProducttagsTagId)).is_in(filter.tags.unwrap()))
                            .take(),
                    ),
                );
            },
            |_| {},
        )
        .conditions(
            filter.symbols.is_some(),
            |q| {
                q.and_where(
                    Expr::col((Product::Table, Product::ProductId)).in_subquery(
                        Query::select()
                            .column((Productsymbols::Table, Productsymbols::ProductsymbolsProductId))
                            .from(Productsymbols::Table)
                            .and_where(Expr::col((Productsymbols::Table, Productsymbols::ProductsymbolsSymbolId)).is_in(filter.symbols.unwrap()))
                            .take(),
                    ),
                );
            },
            |_| {},
        )
        .conditions(
            filter.hazard_statements.is_some(),
            |q| {
                q.and_where(
                    Expr::col((Product::Table, Product::ProductId)).in_subquery(
                        Query::select()
                            .column((Producthazardstatements::Table, Producthazardstatements::ProducthazardstatementsProductId))
                            .from(Producthazardstatements::Table)
                            .and_where(Expr::col((Producthazardstatements::Table, Producthazardstatements::ProducthazardstatementsHazardStatementId)).is_in(filter.hazard_statements.unwrap()))
                            .take(),
                    ),
                );
            },
            |_| {},
        )
        .conditions(
            filter.precautionary_statements.is_some(),
            |q| {
                q.and_where(
                    Expr::col((Product::Table, Product::ProductId)).in_subquery(
                        Query::select()
                            .column((Productprecautionarystatements::Table, Productprecautionarystatements::ProductprecautionarystatementsProductId))
                            .from(Productprecautionarystatements::Table)
                            .and_where(Expr::col((Productprecautionarystatements::Table, Productprecautionarystatements::ProductprecautionarystatementsPrecautionaryStatementId)).is_in(filter.precautionary_statements.unwrap()))
                            .take(),
                    ),
                );
            },
            |_| {},
        )
        .conditions(
            filter.category.is_some(),
            |q| {
                q.and_where(Expr::col(Product::Category).eq(filter.category.unwrap()));
            },
            |_| {},
        )
        .conditions(
            filter.signal_word.is_some(),
            |q| {
                q.and_where(Expr::col(Product::SignalWord).eq(filter.signal_word.unwrap()));
            },
            |_| {},
            );

    // Create count query.
    let (count_sql, count_values) = expression
        .clone()
        .expr(Expr::col((Storage::Table, Storage::StorageId)).count_distinct())
        .build_rusqlite(SqliteQueryBuilder);

    debug!("count_sql: {}", count_sql.as_str());
    debug!("count_values: {count_values:?}");

    // Create select query.
    let (select_sql, select_values) = expression
        .expr(Expr::col((Storage::Table, Storage::StorageId)))
        .expr(Expr::col((Storage::Table, Storage::StorageCreationDate)))
        .expr(Expr::col((
            Storage::Table,
            Storage::StorageModificationDate,
        )))
        .expr(Expr::col((Storage::Table, Storage::StorageEntryDate)))
        .expr(Expr::col((Storage::Table, Storage::StorageExitDate)))
        .expr(Expr::col((Storage::Table, Storage::StorageOpeningDate)))
        .expr(Expr::col((Storage::Table, Storage::StorageExpirationDate)))
        .expr(Expr::col((Storage::Table, Storage::StorageComment)))
        .expr(Expr::col((Storage::Table, Storage::StorageReference)))
        .expr(Expr::col((Storage::Table, Storage::StorageBatchNumber)))
        .expr(Expr::col((Storage::Table, Storage::StorageQuantity)))
        .expr(Expr::col((Storage::Table, Storage::StorageBarecode)))
        //
        // QR code image: not exported
        //
        .conditions(
            export,
            |q| {
                q.expr_as(Expr::cust("NULL"), Alias::new("storage_qrcode"));
            },
            |q| {
                q.expr(Expr::col((Storage::Table, Storage::StorageQrcode)));
            },
        )
        .expr(Expr::col((Storage::Table, Storage::StorageToDestroy)))
        .expr(Expr::col((Storage::Table, Storage::StorageArchive)))
        .expr(Expr::col((Storage::Table, Storage::StorageConcentration)))
        .expr(Expr::col((Storage::Table, Storage::StorageNumberOfBag)))
        .expr(Expr::col((Storage::Table, Storage::StorageNumberOfCarton)))
        .expr(Expr::col((Person::Table, Person::PersonId)))
        .expr(Expr::col((Person::Table, Person::PersonEmail)))
        .expr(Expr::col((Product::Table, Product::ProductId)))
        .expr(Expr::col((Product::Table, Product::ProductSpecificity)))
        .expr(Expr::col((Product::Table, Product::ProductType)))
        .expr(Expr::col((Name::Table, Name::NameId)))
        .expr(Expr::col((Name::Table, Name::NameLabel)))
        .expr(Expr::col((
            StoreLocation::Table,
            StoreLocation::StoreLocationId,
        )))
        .expr(Expr::col((
            StoreLocation::Table,
            StoreLocation::StoreLocationName,
        )))
        .expr(Expr::col((
            StoreLocation::Table,
            StoreLocation::StoreLocationFullPath,
        )))
        .expr(Expr::col((
            StoreLocation::Table,
            StoreLocation::StoreLocationColor,
        )))
        .expr(Expr::col((Entity::Table, Entity::EntityId)))
        .expr(Expr::col((Entity::Table, Entity::EntityName)))
        .expr(Expr::col((Supplier::Table, Supplier::SupplierId)))
        .expr(Expr::col((Supplier::Table, Supplier::SupplierLabel)))
        .expr_as(
            Expr::col((Alias::new("unit_quantity"), Alias::new("unit_id"))),
            Alias::new("unit_quantity_unit_id"),
        )
        .expr_as(
            Expr::col((Alias::new("unit_quantity"), Alias::new("unit_label"))),
            Alias::new("unit_quantity_unit_label"),
        )
        .expr_as(
            Expr::col((Alias::new("unit_concentration"), Alias::new("unit_id"))),
            Alias::new("unit_concentration_unit_id"),
        )
        .expr_as(
            Expr::col((Alias::new("unit_concentration"), Alias::new("unit_label"))),
            Alias::new("unit_concentration_unit_label"),
        )
        .expr_as(
            Expr::col((Alias::new("parent"), Alias::new("storage_id"))),
            Alias::new("parent_storage_id"),
        )
        .expr_as(
            Expr::col((Alias::new("borrower"), Alias::new("person_id"))),
            Alias::new("borrower_person_id"),
        )
        .expr_as(
            Expr::col((Alias::new("borrower"), Alias::new("person_email"))),
            Alias::new("borrower_person_email"),
        )
        .expr(Expr::col((Borrowing::Table, Borrowing::BorrowingId)))
        .expr(Expr::col((Borrowing::Table, Borrowing::BorrowingComment)))
        .expr_as(
            Expr::col((Borrowing::Table, Borrowing::Person)),
            Alias::new("borrowing_person"),
        )
        // Borrowed by anyone: the joined borrowing is the person's only.
        .expr_as(
            Expr::exists(
                Query::select()
                    .expr(Expr::val(1))
                    .from_as(Borrowing::Table, Alias::new("any_borrowing"))
                    .and_where(
                        Expr::col((Alias::new("any_borrowing"), Borrowing::Storage))
                            .equals((Storage::Table, Storage::StorageId)),
                    )
                    .take(),
            ),
            Alias::new("storage_borrowed"),
        )
        .order_by_expr(
            Expr::cust_with_expr("? COLLATE NOCASE", Expr::col(order_by)),
            order,
        )
        .conditions(
            filter.limit.is_some(),
            |q| {
                q.limit(filter.limit.unwrap() as u64);
            },
            |_| {},
        )
        .conditions(
            filter.offset.is_some(),
            |q| {
                // SQLite has no OFFSET without LIMIT: no limit is the largest.
                if filter.limit.is_none() {
                    q.limit(i64::MAX as u64);
                }
                q.offset(filter.offset.unwrap() as u64);
            },
            |_| {},
        )
        .build_rusqlite(SqliteQueryBuilder);

    debug!("select_sql: {}", select_sql.as_str());
    debug!("select_values: {select_values:?}");

    // Perform count query: the export does not need it.
    let count: usize = if export {
        0
    } else {
        let mut stmt = db_connection.prepare(count_sql.as_str())?;
        let mut rows = stmt.query(&*count_values.as_params())?;
        if let Some(row) = rows.next()? {
            row.get_unwrap(0)
        } else {
            0
        }
    };

    // Perform select query.
    let mut stmt = db_connection.prepare(select_sql.as_str())?;
    let mut storages = Vec::with_capacity(filter.limit.unwrap_or(100).min(1000));
    let mut rows = stmt.query(&*select_values.as_params())?;
    while let Some(row) = rows.next()? {
        let storage = StorageWrapper::try_from(row)?;
        storages.push(storage.0);
    }

    // The history count: not exported.
    if !export {
        populate_history_count(db_connection, &mut storages)?;
    }

    debug!("storages: {storages:#?}");

    Ok((storages, count))
}

fn create_storage_qrcode(
    db_transaction: &Transaction,
    storage_id: u64,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let mut qrcode = QrCode::new(storage_id.to_string(), QrCodeEcc::Medium)?;

    qrcode.margin(10);
    qrcode.zoom(10);

    let buffer = qrcode.generate(Color::Grayscale(0, 255))?;

    let (update_sql, update_values) = Query::update()
        .table(Storage::Table)
        .values([(Storage::StorageQrcode, buffer.into())])
        .and_where(Expr::col(Storage::StorageId).eq(storage_id))
        .build_rusqlite(SqliteQueryBuilder);

    debug!("update_sql: {}", update_sql.as_str());
    debug!("update_values: {update_values:?}");

    _ = db_transaction.execute(update_sql.as_str(), &*update_values.as_params())?;

    Ok(())
}

fn create_storage_history(
    db_transaction: &Transaction,
    storage: &StorageStruct,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let Some(storage_id) = storage.storage_id else {
        return Err(Box::new(StorageError::MissingStorageId));
    };

    db_transaction.execute(
        "INSERT into storage (storage_creation_date,
		storage_modification_date,
		storage_entry_date,
		storage_exit_date,
		storage_opening_date,
		storage_expiration_date,
		storage_comment,
		storage_reference,
		storage_batch_number,
		storage_quantity,
		storage_barecode,
		storage_to_destroy,
		storage_archive,
		storage_concentration,
		storage_number_of_bag,
		storage_number_of_carton,
		person,
		product,
		store_location,
		unit_quantity,
		unit_concentration,
		supplier,
		storage) SELECT storage_creation_date,
				storage_modification_date,
				storage_entry_date,
				storage_exit_date,
				storage_opening_date,
				storage_expiration_date,
				storage_comment,
				storage_reference,
				storage_batch_number,
				storage_quantity,
				storage_barecode,
				storage_to_destroy,
				storage_archive,
				storage_concentration,
				storage_number_of_bag,
				storage_number_of_carton,
				person,
				product,
				store_location,
				unit_quantity,
				unit_concentration,
				supplier,
				?1 FROM storage WHERE storage_id = (?1)",
        [storage_id],
    )?;

    Ok(())
}

fn compute_storage_barecode_parts(
    db_transaction: &Transaction,
    storage: &StorageStruct,
    product_id: u64,
    person_id: u64,
) -> Result<(String, u64, u64), Box<dyn std::error::Error + Send + Sync>> {
    let Some(store_location_id) = storage.store_location.store_location_id else {
        return Err(Box::new(StorageError::MissingStoreLocationId));
    };

    // Getting the store location and its full path.
    let (store_locations, nb_results) = get_store_locations(
        db_transaction,
        &RequestFilter {
            id: Some(store_location_id),
            ..Default::default()
        },
        person_id,
    )?;

    if nb_results == 0 {
        return Err(format!("no store location found for id {store_location_id}").into());
    }

    let Some(store_location) = store_locations.first() else {
        return Err(Box::new(StorageError::StoreLocationNotFoundForId(
            store_location_id,
        )));
    };
    let store_location_full_path = store_location
        .clone()
        .store_location_full_path
        .unwrap_or(store_location.store_location_name.clone());

    // Getting the entity id.
    let entity_id = match store_location.entity.clone() {
        Some(entity) => match entity.entity_id {
            Some(entity_id) => entity_id,
            None => return Err(Box::new(StorageError::MissingEntityId)),
        },
        None => return Err(Box::new(StorageError::MissingEntity)),
    };

    debug!("store_location_id: {store_location_id}");
    debug!("store_location_full_path: {store_location_full_path}");
    debug!("product_id: {product_id}");
    debug!("entity_id: {entity_id}");

    // Capture the most right match.
    let re = Regex::new(r"\[(?P<groupone>[_a-zA-Z]+)\]")?;
    let barecode_string = match re.captures_iter(&store_location_full_path).last() {
        Some(caps) => caps["groupone"].to_string(),
        None => "_".to_string(),
    };

    debug!("barecode_string: {barecode_string:#?}");

    let (maybe_barecode_major, maybe_barecode_minor): (Option<u64>, Option<u64>) = db_transaction
        .query_row(
        r"
        SELECT
          MAX(
            CAST(regex_capture(
              '^[_a-zA-Z]+(?P<barecode_major>[0-9]+)\.[0-9]+$',
              storage_barecode,
              'barecode_major'
            ) AS INTEGER)
          ) AS barecode_major,
          MAX(
            CAST(substr(
              storage_barecode,
              instr(storage_barecode, '.') + 1
            ) AS INTEGER)
          ) AS barecode_minor
        FROM storage
        JOIN store_location
          ON storage.store_location = store_location.store_location_id
        WHERE product = (?1)
          AND store_location.entity = (?2)
          AND storage.storage IS NULL
          AND regexp(
            '^[_a-zA-Z]+[0-9]+\.[0-9]+$',
            storage_barecode
          );
		",
        [product_id, entity_id],
        |row| {
            let barecode_major = row
                .get::<_, Option<i64>>("barecode_major")?
                .map(i64::cast_unsigned);

            let barecode_minor = row
                .get::<_, Option<i64>>("barecode_minor")?
                .map(i64::cast_unsigned);

            Ok((barecode_major, barecode_minor))
        },
    )?;

    debug!("maybe_barecode_major: {maybe_barecode_major:#?}");
    debug!("maybe_barecode_minor: {maybe_barecode_minor:#?}");

    let barecode_major = maybe_barecode_major.unwrap_or(product_id);
    let barecode_minor = maybe_barecode_minor.unwrap_or(0);

    Ok((barecode_string, barecode_major, barecode_minor + 1))
}

/// Creates `nb_items` copies of the storage, or updates it if it has an id.
/// Returns their ids.
///
/// Without barcode, one is generated. With `identical_barecode`, the copies
/// share it; otherwise each copy gets the next number. An update keeps the
/// previous version in the history. The `storage` field (history link) of the
/// request is ignored.
pub fn create_update_storage(
    db_transaction: &Transaction,
    mut storage: StorageStruct,
    nb_items: u64,
    identical_barecode: bool,
) -> Result<Vec<u64>, Box<dyn std::error::Error + Send + Sync>> {
    debug!("create_update_storage: {storage:#?}");

    //
    // supplier
    //
    if let Some(supplier) = storage.supplier.clone()
        && supplier.supplier_id.is_none()
    {
        let supplier_id = searchable::create_update(
            &SupplierStruct {
                ..Default::default()
            },
            None,
            db_transaction,
            supplier.supplier_label.as_str(),
        )?;
        storage.supplier = Some(SupplierStruct {
            supplier_id: Some(supplier_id),
            supplier_label: supplier.supplier_label,
            ..Default::default()
        });
    }

    // Created storage ids
    let mut storage_ids = vec![];

    let Some(product_id) = storage.product.product_id else {
        return Err(Box::new(StorageError::MissingProductId));
    };

    let Some(person_id) = storage.person.person_id else {
        return Err(Box::new(StorageError::MissingPersonId));
    };

    let Some(store_location_id) = storage.store_location.store_location_id else {
        return Err(Box::new(StorageError::MissingStoreLocationId));
    };

    //
    // Create history on update.
    //
    if storage.storage_id.is_some() {
        create_storage_history(db_transaction, &storage)?;
    }

    //
    // Generate barcode if empty.
    //
    let mut barecode_string = String::new();
    let mut barecode_major: u64 = product_id;
    let mut barecode_minor: u64 = 1;
    if storage.storage_barecode.is_none() {
        (barecode_string, barecode_major, barecode_minor) =
            compute_storage_barecode_parts(db_transaction, &storage, product_id, person_id)?;

        storage.storage_barecode = Some(format!(
            "{barecode_string}{barecode_major}.{barecode_minor}"
        ));
    }

    debug!("barecode_minor: {barecode_minor:#?}");

    // Create nb_items storages.
    let mut nb_items_created = 0;
    while nb_items_created < nb_items {
        // Update request: list of (columns, values) pairs to insert.
        // We suppose that nb_items = 1.
        let mut columns_values = vec![
            (Storage::Product, SimpleExpr::Value(product_id.into())),
            (Storage::Person, SimpleExpr::Value(person_id.into())),
            (
                Storage::StoreLocation,
                SimpleExpr::Value(store_location_id.into()),
            ),
            (
                Storage::StorageQrcode,
                SimpleExpr::Value(storage.storage_qrcode.clone().into()),
            ),
            (
                Storage::StorageToDestroy,
                SimpleExpr::Value(storage.storage_to_destroy.into()),
            ),
            (
                Storage::StorageArchive,
                SimpleExpr::Value(storage.storage_archive.into()),
            ),
        ];

        // Create request: list of columns and values to insert.
        let mut columns = vec![
            Storage::Product,
            Storage::Person,
            Storage::StoreLocation,
            Storage::StorageQrcode,
            Storage::StorageToDestroy,
            Storage::StorageArchive,
        ];
        let mut values = vec![
            SimpleExpr::Value(product_id.into()),
            SimpleExpr::Value(person_id.into()),
            SimpleExpr::Value(store_location_id.into()),
            SimpleExpr::Value(storage.storage_qrcode.clone().into()),
            SimpleExpr::Value(storage.storage_to_destroy.into()),
            SimpleExpr::Value(storage.storage_archive.into()),
        ];

        if let Some(storage_entry_date) = &storage.storage_entry_date {
            columns_values.push((
                Storage::StorageEntryDate,
                SimpleExpr::Value(storage_entry_date.timestamp().into()),
            ));

            columns.push(Storage::StorageEntryDate);
            values.push(SimpleExpr::Value(storage_entry_date.timestamp().into()));
        } else {
            columns_values.push((Storage::StorageEntryDate, Expr::cust("NULL")));
        }

        if let Some(storage_exit_date) = &storage.storage_exit_date {
            columns_values.push((
                Storage::StorageExitDate,
                SimpleExpr::Value(storage_exit_date.timestamp().into()),
            ));

            columns.push(Storage::StorageExitDate);
            values.push(SimpleExpr::Value(storage_exit_date.timestamp().into()));
        } else {
            columns_values.push((Storage::StorageExitDate, Expr::cust("NULL")));
        }

        if let Some(storage_opening_date) = &storage.storage_opening_date {
            columns_values.push((
                Storage::StorageOpeningDate,
                SimpleExpr::Value(storage_opening_date.timestamp().into()),
            ));

            columns.push(Storage::StorageOpeningDate);
            values.push(SimpleExpr::Value(storage_opening_date.timestamp().into()));
        } else {
            columns_values.push((Storage::StorageOpeningDate, Expr::cust("NULL")));
        }

        if let Some(storage_expiration_date) = &storage.storage_expiration_date {
            columns_values.push((
                Storage::StorageExpirationDate,
                SimpleExpr::Value(storage_expiration_date.timestamp().into()),
            ));

            columns.push(Storage::StorageExpirationDate);
            values.push(SimpleExpr::Value(
                storage_expiration_date.timestamp().into(),
            ));
        } else {
            columns_values.push((Storage::StorageExpirationDate, Expr::cust("NULL")));
        }

        if let Some(storage_comment) = &storage.storage_comment {
            columns_values.push((
                Storage::StorageComment,
                SimpleExpr::Value(storage_comment.into()),
            ));

            columns.push(Storage::StorageComment);
            values.push(SimpleExpr::Value(storage_comment.into()));
        } else {
            columns_values.push((Storage::StorageComment, Expr::cust("NULL")));
        }

        if let Some(storage_reference) = &storage.storage_reference {
            columns_values.push((
                Storage::StorageReference,
                SimpleExpr::Value(storage_reference.into()),
            ));

            columns.push(Storage::StorageReference);
            values.push(SimpleExpr::Value(storage_reference.into()));
        } else {
            columns_values.push((Storage::StorageReference, Expr::cust("NULL")));
        }

        if let Some(storage_batch_number) = &storage.storage_batch_number {
            columns_values.push((
                Storage::StorageBatchNumber,
                SimpleExpr::Value(storage_batch_number.into()),
            ));

            columns.push(Storage::StorageBatchNumber);
            values.push(SimpleExpr::Value(storage_batch_number.into()));
        } else {
            columns_values.push((Storage::StorageBatchNumber, Expr::cust("NULL")));
        }

        if let Some(storage_quantity) = storage.storage_quantity {
            columns_values.push((
                Storage::StorageQuantity,
                SimpleExpr::Value(storage_quantity.into()),
            ));

            columns.push(Storage::StorageQuantity);
            values.push(SimpleExpr::Value(storage_quantity.into()));
        } else {
            columns_values.push((Storage::StorageQuantity, Expr::cust("NULL")));
        }

        if let Some(storage_barecode) = &storage.storage_barecode {
            columns_values.push((
                Storage::StorageBarecode,
                SimpleExpr::Value(storage_barecode.into()),
            ));

            columns.push(Storage::StorageBarecode);
            values.push(SimpleExpr::Value(storage_barecode.into()));
        } else {
            columns_values.push((Storage::StorageBarecode, Expr::cust("NULL")));
        }

        if let Some(storage_concentration) = storage.storage_concentration {
            columns_values.push((
                Storage::StorageConcentration,
                SimpleExpr::Value(storage_concentration.into()),
            ));

            columns.push(Storage::StorageConcentration);
            values.push(SimpleExpr::Value(storage_concentration.into()));
        } else {
            columns_values.push((Storage::StorageConcentration, Expr::cust("NULL")));
        }

        if let Some(storage_number_of_bag) = storage.storage_number_of_bag {
            columns_values.push((
                Storage::StorageNumberOfBag,
                SimpleExpr::Value(storage_number_of_bag.into()),
            ));

            columns.push(Storage::StorageNumberOfBag);
            values.push(SimpleExpr::Value(storage_number_of_bag.into()));
        } else {
            columns_values.push((Storage::StorageNumberOfBag, Expr::cust("NULL")));
        }

        if let Some(storage_number_of_carton) = storage.storage_number_of_carton {
            columns_values.push((
                Storage::StorageNumberOfCarton,
                SimpleExpr::Value(storage_number_of_carton.into()),
            ));

            columns.push(Storage::StorageNumberOfCarton);
            values.push(SimpleExpr::Value(storage_number_of_carton.into()));
        } else {
            columns_values.push((Storage::StorageNumberOfCarton, Expr::cust("NULL")));
        }

        if let Some(supplier) = &storage.supplier {
            let Some(supplier_id) = supplier.supplier_id else {
                return Err(Box::new(StorageError::MissingSupplierId));
            };

            columns_values.push((Storage::Supplier, SimpleExpr::Value(supplier_id.into())));

            columns.push(Storage::Supplier);
            values.push(SimpleExpr::Value(supplier_id.into()));
        } else {
            columns_values.push((Storage::Supplier, Expr::cust("NULL")));
        }

        if let Some(unit_quantity) = storage.unit_quantity.clone() {
            let Some(unit_id) = unit_quantity.unit_id else {
                return Err(Box::new(StorageError::MissingUnitId));
            };

            columns_values.push((Storage::UnitQuantity, SimpleExpr::Value(unit_id.into())));

            columns.push(Storage::UnitQuantity);
            values.push(SimpleExpr::Value(unit_id.into()));
        } else {
            columns_values.push((Storage::UnitQuantity, Expr::cust("NULL")));
        }

        if let Some(unit_concentration) = storage.unit_concentration.clone() {
            let Some(unit_id) = unit_concentration.unit_id else {
                return Err(Box::new(StorageError::MissingUnitId));
            };

            columns_values.push((
                Storage::UnitConcentration,
                SimpleExpr::Value(unit_id.into()),
            ));

            columns.push(Storage::UnitConcentration);
            values.push(SimpleExpr::Value(unit_id.into()));
        } else {
            columns_values.push((Storage::UnitConcentration, Expr::cust("NULL")));
        }

        // The history link (`storage` column) is not written from the request:
        // only `create_storage_history` sets it.

        let sql_query: String;
        let sql_values: RusqliteValues = RusqliteValues(vec![]);

        if let Some(storage_id) = storage.storage_id {
            // Update query - nb_items is supposed to be == 1.
            columns_values.push((
                Storage::StorageModificationDate,
                SimpleExpr::Value(
                    SystemTime::now()
                        .duration_since(UNIX_EPOCH)?
                        .as_secs()
                        .into(),
                ),
            ));

            sql_query = Query::update()
                .table(Storage::Table)
                .values(columns_values)
                .and_where(Expr::col(Storage::StorageId).eq(storage_id))
                .to_string(SqliteQueryBuilder);
        } else {
            // Insert query.
            // Storage creation date is set by database default.
            sql_query = Query::insert()
                .into_table(Storage::Table)
                .columns(columns)
                .values(values)?
                .to_string(SqliteQueryBuilder);
        }

        debug!("sql_query: {}", sql_query.as_str());
        debug!("sql_values: {sql_values:?}");

        _ = db_transaction.execute(&sql_query, &*sql_values.as_params())?;

        let last_insert_update_id: u64;

        if let Some(storage_id) = storage.storage_id {
            last_insert_update_id = storage_id;
        } else {
            last_insert_update_id = db_transaction.last_insert_rowid().try_into()?;

            create_storage_qrcode(db_transaction, last_insert_update_id)?;
        }

        debug!("last_insert_update_id: {last_insert_update_id}");

        storage_ids.push(last_insert_update_id);

        create_storage_qrcode(db_transaction, last_insert_update_id)?;

        if !identical_barecode {
            barecode_minor += 1;

            storage.storage_barecode = Some(format!(
                "{barecode_string}{barecode_major}.{barecode_minor}"
            ));
        }

        nb_items_created += 1;
    }

    Ok(storage_ids)
}

/// Deletes the storage, and its history.
pub fn delete_storage(
    db_transaction: &Transaction,
    storage_id: u64,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    debug!("delete_storage: {storage_id:#?}");

    // History deletion managed by ON DELETE CASCADE.
    let (delete_sql, delete_values) = Query::delete()
        .from_table(Storage::Table)
        .and_where(Expr::col(Storage::StorageId).eq(storage_id))
        .build_rusqlite(SqliteQueryBuilder);

    _ = db_transaction.execute(delete_sql.as_str(), &*delete_values.as_params())?;

    Ok(())
}

/// Archives the storage: it is not counted in the stock anymore.
pub fn archive_storage(
    db_transaction: &Transaction,
    storage_id: u64,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    debug!("archive_storage: {storage_id:#?}");

    // Update request: list of (columns, values) pairs to insert.
    let columns_values = vec![(Storage::StorageArchive, true.into())];

    let (sql_query, sql_values) = Query::update()
        .table(Storage::Table)
        .values(columns_values)
        .cond_where(
            Cond::any()
                .add(Expr::col(Storage::StorageId).eq(storage_id))
                .add(Expr::col(Storage::Storage).eq(storage_id)),
        )
        .build_rusqlite(SqliteQueryBuilder);

    debug!("sql_query: {}", sql_query.as_str());
    debug!("sql_values: {sql_values:?}");

    _ = db_transaction.execute(&sql_query, &*sql_values.as_params())?;

    Ok(())
}

/// Restores an archived storage.
pub fn unarchive_storage(
    db_transaction: &Transaction,
    storage_id: u64,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    debug!("unarchive_storage: {storage_id:#?}");

    // Update request: list of (columns, values) pairs to insert.
    let columns_values = vec![(Storage::StorageArchive, false.into())];

    let (sql_query, sql_values) = Query::update()
        .table(Storage::Table)
        .values(columns_values)
        .cond_where(
            Cond::any()
                .add(Expr::col(Storage::StorageId).eq(storage_id))
                .add(Expr::col(Storage::Storage).eq(storage_id)),
        )
        .build_rusqlite(SqliteQueryBuilder);

    debug!("sql_query: {}", sql_query.as_str());
    debug!("sql_values: {sql_values:?}");

    _ = db_transaction.execute(&sql_query, &*sql_values.as_params())?;

    Ok(())
}

/// Returns whether the storage is a history row: an earlier version of
/// another storage. History rows can not be changed.
///
/// # Errors
///
/// Returns an error if the query fails.
pub fn storage_is_history(
    db_connection: &Connection,
    storage_id: u64,
) -> Result<bool, Box<dyn std::error::Error + Send + Sync>> {
    Ok(db_connection.query_row(
        "SELECT EXISTS (SELECT 1 FROM storage WHERE storage_id = ?1 AND storage IS NOT NULL)",
        [storage_id],
        |row| row.get(0),
    )?)
}

/// Returns whether the storage is archived; false for an unknown storage.
///
/// # Errors
///
/// Returns an error if the query fails.
pub fn storage_is_archived(
    db_connection: &Connection,
    storage_id: u64,
) -> Result<bool, Box<dyn std::error::Error + Send + Sync>> {
    Ok(db_connection.query_row(
        "SELECT EXISTS (SELECT 1 FROM storage WHERE storage_id = ?1 AND storage_archive = 1)",
        [storage_id],
        |row| row.get(0),
    )?)
}

/// Returns the entity id of the store location of the storage, or `None` for
/// an unknown storage.
///
/// # Errors
///
/// Returns an error if the query fails.
pub fn storage_entity_id(
    db_connection: &Connection,
    storage_id: u64,
) -> Result<Option<u64>, Box<dyn std::error::Error + Send + Sync>> {
    match db_connection.query_row(
        "SELECT store_location.entity FROM storage
         JOIN store_location ON store_location.store_location_id = storage.store_location
         WHERE storage.storage_id = ?1",
        [storage_id],
        |row| row.get(0),
    ) {
        Ok(entity_id) => Ok(Some(entity_id)),
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
        Err(err) => Err(Box::new(err)),
    }
}

/// Returns the store location id of the storage, or `None` for an unknown
/// storage.
///
/// # Errors
///
/// Returns an error if the query fails.
pub fn storage_store_location_id(
    db_connection: &Connection,
    storage_id: u64,
) -> Result<Option<u64>, Box<dyn std::error::Error + Send + Sync>> {
    match db_connection.query_row(
        "SELECT store_location FROM storage WHERE storage_id = ?1",
        [storage_id],
        |row| row.get(0),
    ) {
        Ok(store_location_id) => Ok(Some(store_location_id)),
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
        Err(err) => Err(Box::new(err)),
    }
}

/// Returns whether the product of the storage is restricted; false for an
/// unknown storage.
///
/// # Errors
///
/// Returns an error if the query fails.
pub fn storage_product_is_restricted(
    db_connection: &Connection,
    storage_id: u64,
) -> Result<bool, Box<dyn std::error::Error + Send + Sync>> {
    Ok(db_connection.query_row(
        "SELECT EXISTS (SELECT 1 FROM storage JOIN product ON product.product_id = storage.product
                        WHERE storage.storage_id = ?1 AND product.product_restricted = 1)",
        [storage_id],
        |row| row.get(0),
    )?)
}

/// Lists the ids a storage save writes, for
/// [`find_missing_reference`](crate::reference::find_missing_reference).
///
/// The product and the store location must have an id, as must the parent
/// storage, if any. A supplier without an id is created by the save. The
/// person and the units are not listed: the person comes from the request
/// headers, and the units are checked with `Storage::validate_unit_types`.
#[must_use]
pub fn storage_references(storage: &StorageStruct) -> Vec<Reference> {
    let mut references = vec![];

    if storage.storage_id.is_some() {
        references.push(Reference::new("storage", "storage", storage.storage_id));
    }
    references.push(Reference::new(
        "product",
        "product",
        storage.product.product_id,
    ));
    references.push(Reference::new(
        "store_location",
        "store_location",
        storage.store_location.store_location_id,
    ));
    if let Some(supplier) = &storage.supplier
        && supplier.supplier_id.is_some()
    {
        references.push(Reference::new("supplier", "supplier", supplier.supplier_id));
    }
    if let Some(parent) = &storage.storage {
        references.push(Reference::new("storage", "storage", parent.storage_id));
    }

    references
}

#[cfg(test)]
#[path = "storage_tests.rs"]
mod storage_tests;
