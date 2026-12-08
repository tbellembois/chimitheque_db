use chimitheque_types::error::ParseError;
use chimitheque_types::permission::Permission as PermissionStruct;
use chimitheque_types::permission::PermissionItem;
use chimitheque_types::permission::PermissionName;
use chimitheque_types::person::Person;
use rusqlite::{Connection, Row};
use sea_query::{
    Cond, Expr, ExprTrait, Iden, Query, SelectStatement, SimpleExpr, SqliteQueryBuilder,
};
use sea_query_rusqlite::RusqliteBinder;
use serde::Serialize;
use std::str::FromStr;

use crate::{
    entity::Entity, entitypeople::Entitypeople, person::Admin, personentities::Personentities,
};

/// Table and column names of the `permission` table, for `sea_query`.
#[allow(clippy::enum_variant_names)]
#[derive(Iden)]
pub enum Permission {
    /// The table.
    Table,
    /// The `person` column.
    Person,
    /// The `permission_entity` column.
    PermissionEntity,
    /// The `permission_name` column.
    PermissionName,
    /// The `permission_item` column.
    PermissionItem,
}

/// A permission read from a database row.
#[derive(Debug, Serialize, Default)]
pub struct PermissionWrapper(pub PermissionStruct);

impl TryFrom<&Row<'_>> for PermissionWrapper {
    type Error = ParseError;

    fn try_from(row: &Row<'_>) -> Result<Self, Self::Error> {
        let permission_item_string: String = row.get_unwrap("permission_item");
        let permission_item: PermissionItem = PermissionItem::from_str(&permission_item_string)?;

        let permission_name_string: String = row.get_unwrap("permission_name");
        let permission_name: PermissionName = PermissionName::from_str(&permission_name_string)?;

        let permission_entity: Option<u64> = match row.get("permission_entity") {
            Ok(Some(permission_entity)) => Some(permission_entity),
            _ => None,
        };

        Ok(Self(PermissionStruct {
            permission_item,
            permission_name,
            permission_entity,
            person: Person {
                person_id: row.get_unwrap("person_id"),
                person_email: row.get_unwrap("person_email"),
                ..Default::default()
            },
        }))
    }
}

// The rights of a person come from their role first:
//
// - an admin (the `admin` table) can do everything;
// - a manager (the `entitypeople` table) can write the products, read the
//   restricted products, and write the storages and the store locations of the
//   entities they manage;
// - a member (the `personentities` table) reads the products, and gets the
//   rest from their `permission` rows: `r` or `w` on the `storages` of one of
//   their entities, `w` on the `products`, `r` on the `rproducts`.
//
// A person with no entity, admins aside, has no right. Admins have no
// `permission` row; managers only `storages` rows, on the entities they do not
// manage.

/// The admin row of the person, for `EXISTS`.
fn admin_select(person_id: u64) -> SelectStatement {
    Query::select()
        .expr(Expr::val(1))
        .from(Admin::Table)
        .and_where(Expr::col((Admin::Table, Admin::AdminPersonId)).eq(person_id))
        .take()
}

/// Returns the ids of the entities whose storages the person can read, or
/// write when `write` is set: all the entities for an admin, the managed
/// entities, and the entities of the `storages` permissions.
#[must_use]
pub fn storage_entity_ids(person_id: u64, write: bool) -> SelectStatement {
    let names: &[&str] = if write { &["w"] } else { &["r", "w"] };
    Query::select()
        .column((Entity::Table, Entity::EntityId))
        .from(Entity::Table)
        .cond_where(
            Cond::any()
                .add(Expr::exists(admin_select(person_id)))
                .add(
                    Expr::col((Entity::Table, Entity::EntityId)).in_subquery(
                        Query::select()
                            .column((Entitypeople::Table, Entitypeople::EntitypeopleEntityId))
                            .from(Entitypeople::Table)
                            .and_where(
                                Expr::col((
                                    Entitypeople::Table,
                                    Entitypeople::EntitypeoplePersonId,
                                ))
                                .eq(person_id),
                            )
                            .take(),
                    ),
                )
                .add(
                    Expr::col((Entity::Table, Entity::EntityId)).in_subquery(
                        Query::select()
                            .column((Permission::Table, Permission::PermissionEntity))
                            .from(Permission::Table)
                            .and_where(
                                Expr::col((Permission::Table, Permission::Person)).eq(person_id),
                            )
                            .and_where(
                                Expr::col((Permission::Table, Permission::PermissionItem))
                                    .eq(PermissionItem::Storages.to_string()),
                            )
                            .and_where(
                                Expr::col((Permission::Table, Permission::PermissionName))
                                    .is_in(names.iter().copied()),
                            )
                            .take(),
                    ),
                ),
        )
        .take()
}

/// Returns the ids of the entities the person belongs to: all the entities for
/// an admin, the entities they are a member of, or manage.
#[must_use]
pub fn person_entity_ids(person_id: u64) -> SelectStatement {
    Query::select()
        .column((Entity::Table, Entity::EntityId))
        .from(Entity::Table)
        .cond_where(
            Cond::any()
                .add(Expr::exists(admin_select(person_id)))
                .add(
                    Expr::col((Entity::Table, Entity::EntityId)).in_subquery(
                        Query::select()
                            .column((
                                Personentities::Table,
                                Personentities::PersonentitiesEntityId,
                            ))
                            .from(Personentities::Table)
                            .and_where(
                                Expr::col((
                                    Personentities::Table,
                                    Personentities::PersonentitiesPersonId,
                                ))
                                .eq(person_id),
                            )
                            .take(),
                    ),
                )
                .add(
                    Expr::col((Entity::Table, Entity::EntityId)).in_subquery(
                        Query::select()
                            .column((Entitypeople::Table, Entitypeople::EntitypeopleEntityId))
                            .from(Entitypeople::Table)
                            .and_where(
                                Expr::col((
                                    Entitypeople::Table,
                                    Entitypeople::EntitypeoplePersonId,
                                ))
                                .eq(person_id),
                            )
                            .take(),
                    ),
                ),
        )
        .take()
}

/// Returns the result of a boolean expression.
fn query_bool(
    db_connection: &Connection,
    expression: SimpleExpr,
) -> Result<bool, Box<dyn std::error::Error + Send + Sync>> {
    let (sql, values) = Query::select()
        .expr(expression)
        .build_rusqlite(SqliteQueryBuilder);
    Ok(db_connection.query_row(&sql, &*values.as_params(), |row| row.get(0))?)
}

/// Returns whether the person can read, or write when `write` is set, the
/// storages of the entity, or of any entity when `entity_id` is `None`: an
/// admin always can, even before the first entity is created. See
/// [`storage_entity_ids`].
///
/// # Errors
///
/// Returns an error if the query fails.
pub fn person_can_access_storages(
    db_connection: &Connection,
    person_id: u64,
    write: bool,
    entity_id: Option<u64>,
) -> Result<bool, Box<dyn std::error::Error + Send + Sync>> {
    let storage_entity_ids = storage_entity_ids(person_id, write);
    query_bool(
        db_connection,
        match entity_id {
            Some(entity_id) => Expr::val(entity_id).in_subquery(storage_entity_ids),
            // An admin, even when no entity exists yet.
            None => Expr::exists(admin_select(person_id)).or(Expr::exists(storage_entity_ids)),
        },
    )
}

/// Returns whether the person belongs to the entity, or to any entity when
/// `entity_id` is `None`: an admin always does, even before the first entity
/// is created. See [`person_entity_ids`].
///
/// # Errors
///
/// Returns an error if the query fails.
pub fn person_belongs_to_entity(
    db_connection: &Connection,
    person_id: u64,
    entity_id: Option<u64>,
) -> Result<bool, Box<dyn std::error::Error + Send + Sync>> {
    let person_entity_ids = person_entity_ids(person_id);
    query_bool(
        db_connection,
        match entity_id {
            Some(entity_id) => Expr::val(entity_id).in_subquery(person_entity_ids),
            // An admin, even when no entity exists yet.
            None => Expr::exists(admin_select(person_id)).or(Expr::exists(person_entity_ids)),
        },
    )
}

/// Returns whether the person is an admin, or manages the entity, or any
/// entity when `entity_id` is `None`.
///
/// # Errors
///
/// Returns an error if the query fails.
pub fn person_manages_entity(
    db_connection: &Connection,
    person_id: u64,
    entity_id: Option<u64>,
) -> Result<bool, Box<dyn std::error::Error + Send + Sync>> {
    Ok(db_connection.query_row(
        "SELECT EXISTS (SELECT 1 FROM admin WHERE admin_person_id = ?1)
             OR EXISTS (SELECT 1 FROM entitypeople
                        WHERE entitypeople_person_id = ?1
                          AND (?2 IS NULL OR entitypeople_entity_id = ?2))",
        rusqlite::params![person_id, entity_id],
        |row| row.get(0),
    )?)
}

/// Returns whether the person is an admin, a manager, or has the permission
/// `name` on the `item`, on no entity.
fn person_has_role_or_permission(
    db_connection: &Connection,
    person_id: u64,
    name: PermissionName,
    item: &PermissionItem,
) -> Result<bool, Box<dyn std::error::Error + Send + Sync>> {
    Ok(person_manages_entity(db_connection, person_id, None)?
        || db_connection.query_row(
            "SELECT EXISTS (SELECT 1 FROM permission
               WHERE person = ?1 AND permission_name = ?2 AND permission_item = ?3
                 AND permission_entity IS NULL)",
            (person_id, name.to_string(), item.to_string()),
            |row| row.get(0),
        )?)
}

/// Returns whether the person can read the products: an admin, or a person
/// with an entity.
///
/// # Errors
///
/// Returns an error if the query fails.
pub fn person_can_read_products(
    db_connection: &Connection,
    person_id: u64,
) -> Result<bool, Box<dyn std::error::Error + Send + Sync>> {
    person_belongs_to_entity(db_connection, person_id, None)
}

/// Returns whether the person can write the products: an admin, a manager, or
/// a person with `w` on the `products`.
///
/// # Errors
///
/// Returns an error if the query fails.
pub fn person_can_write_products(
    db_connection: &Connection,
    person_id: u64,
) -> Result<bool, Box<dyn std::error::Error + Send + Sync>> {
    person_has_role_or_permission(
        db_connection,
        person_id,
        PermissionName::Write,
        &PermissionItem::Products,
    )
}

/// Returns whether the person can read the restricted products: an admin, a
/// manager, or a person with `r` on the `rproducts`.
///
/// # Errors
///
/// Returns an error if the query fails.
pub fn person_can_read_restricted_products(
    db_connection: &Connection,
    person_id: u64,
) -> Result<bool, Box<dyn std::error::Error + Send + Sync>> {
    person_has_role_or_permission(
        db_connection,
        person_id,
        PermissionName::Read,
        &PermissionItem::RestrictedProducts,
    )
}

#[cfg(test)]
#[path = "permission_tests.rs"]
mod permission_tests;
