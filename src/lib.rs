//! Database layer of Chimithèque, a management application for chemical
//! products, biological reagents and laboratory consumables.
//!
//! It reads and writes the `SQLite` database. The data is validated by
//! `chimitheque_types` and the `chimitheque_back` handlers, the only writer,
//! before being saved here: the database schema checks the structure of the
//! data (types, keys, foreign keys, uniqueness, allowed values).
//!
//! The write functions take the transaction of their caller, who commits it:
//! `chimitheque_back` runs the checks of a request and its write in the same
//! `IMMEDIATE` transaction, so that no other write comes in between.
#![warn(missing_docs)]

/// Product bookmarks of a person.
pub mod bookmark;
/// Storage borrowings.
pub mod borrowing;
/// CAS numbers.
pub mod casnumber;
/// Product categories.
pub mod category;
/// CE numbers.
pub mod cenumber;
/// Classes of compounds.
pub mod classofcompound;
/// Empirical formulas.
pub mod empiricalformula;
/// Entities and their managers.
pub mod entity;
/// Entity managers table.
pub mod entitypeople;
/// GHS hazard statements.
pub mod hazardstatement;
/// Database connection, creation and base data.
pub mod init;
/// Linear formulas.
pub mod linearformula;
/// Product names.
pub mod name;
/// The rights of people: roles and permissions.
pub mod permission;
/// People, their entities, managed entities and permissions.
pub mod person;
/// Entity members table.
pub mod personentities;
/// Physical states.
pub mod physicalstate;
/// GHS precautionary statements.
pub mod precautionarystatement;
/// Producers.
pub mod producer;
/// Producer references.
pub mod producerref;
/// Products.
pub mod product;
/// Product classes of compounds table.
pub mod productclassesofcompounds;
/// Product hazard statements table.
pub mod producthazardstatements;
/// Product precautionary statements table.
pub mod productprecautionarystatements;
/// Product supplier references table.
pub mod productsupplierrefs;
/// Product symbols table.
pub mod productsymbols;
/// Product synonyms table.
pub mod productsynonyms;
/// Product tags table.
pub mod producttags;
pub mod pubchemproduct;
pub mod reference;
/// The regex SQL functions: `regexp` and `regex_capture`.
pub mod regex;
/// Sanitization and validation of the stored rows.
pub mod sanitize;
/// Generic functions for the types with only an id and a text.
pub mod searchable;
/// GHS signal words.
pub mod signalword;
/// Product stocks.
pub mod stock;
/// Storages.
pub mod storage;
/// Store locations.
pub mod storelocation;
/// Suppliers.
pub mod supplier;
/// Supplier references.
pub mod supplierref;
/// GHS symbols.
pub mod symbol;
/// Product tags.
pub mod tag;
/// Test helpers: an in-memory database with the test fixture, and its
/// profiles. Compiled for the tests, and for the tests of the other crates
/// with the `test-utils` feature.
#[cfg(any(test, feature = "test-utils"))]
pub mod test_utils;
/// Units.
pub mod unit;
