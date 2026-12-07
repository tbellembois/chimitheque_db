use chimitheque_types::{
    error::ParseError, requestfilter::RequestFilter, unit::Unit as UnitStruct, unittype::UnitType,
};
use log::debug;
use rusqlite::{Connection, Row};
use sea_query::{Alias, Expr, ExprTrait, Iden, JoinType, Order, Query, SqliteQueryBuilder};
use sea_query_rusqlite::RusqliteBinder;
use serde::Serialize;
use std::str::FromStr;

/// Table and column names of the `unit` table, for `sea_query`.
#[allow(clippy::enum_variant_names)]
#[derive(Iden)]
pub enum Unit {
    /// The table.
    Table,
    /// The `unit_id` column.
    UnitId,
    /// The `unit_label` column.
    UnitLabel,
    /// The `unit_multiplier` column.
    UnitMultiplier,
    /// The `unit_type` column.
    UnitType,
    /// The `unit` column.
    Unit,
}

/// A unit read from a database row.
#[derive(Debug, Serialize)]
pub struct UnitWrapper(pub UnitStruct);

impl TryFrom<&Row<'_>> for UnitWrapper {
    type Error = ParseError;

    fn try_from(row: &Row<'_>) -> Result<Self, Self::Error> {
        let unit_type_string: String = row.get_unwrap("unit_type");
        let unit_type = UnitType::from_str(&unit_type_string)?;

        // Test if there is a parent unit.
        let maybe_parent_unit: Option<u64> = row.get_unwrap("parent_unit_id");

        // We assume that the unit_type is the same for the parent.
        Ok(Self({
            UnitStruct {
                unit_id: row.get_unwrap("unit_id"),
                unit_label: row.get_unwrap("unit_label"),
                unit_multiplier: row.get_unwrap("unit_multiplier"),
                unit_type,
                unit: maybe_parent_unit.map(|_| {
                    Box::new(UnitStruct {
                        unit_id: row.get_unwrap("parent_unit_id"),
                        unit_label: row.get_unwrap("parent_unit_label"),
                        unit_multiplier: row.get_unwrap("parent_unit_multiplier"),
                        unit_type,
                        unit: None,
                    })
                }),
            }
        }))
    }
}

/// Returns the unit with the label `s`, e.g. `mL`, or `None`.
pub fn parse(
    db_connection: &Connection,
    s: &str,
) -> Result<Option<UnitStruct>, Box<dyn std::error::Error + Send + Sync>> {
    debug!("s:{s:?}");

    let (select_sql, select_values) = Query::select()
        .expr(Expr::col((Unit::Table, Unit::UnitId)))
        .expr(Expr::col((Unit::Table, Unit::UnitLabel)))
        .expr(Expr::col((Unit::Table, Unit::UnitMultiplier)))
        .expr(Expr::col((Unit::Table, Unit::UnitType)))
        .expr_as(
            Expr::col((Alias::new("parent"), Alias::new("unit_id"))),
            Alias::new("parent_unit_id"),
        )
        .expr_as(
            Expr::col((Alias::new("parent"), Alias::new("unit_label"))),
            Alias::new("parent_unit_label"),
        )
        .expr_as(
            Expr::col((Alias::new("parent"), Alias::new("unit_multiplier"))),
            Alias::new("parent_unit_multiplier"),
        )
        .from(Unit::Table)
        .join_as(
            JoinType::LeftJoin,
            Unit::Table,
            Alias::new("parent"),
            Expr::col((Unit::Table, Unit::Unit))
                .equals((Alias::new("parent"), Alias::new("unit_id"))),
        )
        .cond_where(Expr::col((Unit::Table, Unit::UnitLabel)).eq(s))
        .build_rusqlite(SqliteQueryBuilder);

    debug!("select_sql: {}", select_sql.as_str());
    debug!("select_values: {select_values:?}");

    // Perform select query.
    let mut stmt = db_connection.prepare(&select_sql)?;
    let mayerr_query = stmt.query_row(&*select_values.as_params(), |row| {
        Ok({
            match UnitWrapper::try_from(row) {
                Ok(unit) => unit.0,
                Err(e) => return Err(rusqlite::Error::ToSqlConversionFailure(Box::new(e))),
            }
        })
    });

    match mayerr_query {
        Ok(unit) => Ok(Some(unit)),
        Err(e) => match e {
            rusqlite::Error::QueryReturnedNoRows => Ok(None),
            _ => Err(Box::new(e)),
        },
    }
}

/// Returns the units matching the filter, and their total count without limit
/// and offset.
pub fn get_units(
    db_connection: &Connection,
    filter: RequestFilter,
) -> Result<(Vec<UnitStruct>, usize), Box<dyn std::error::Error + Send + Sync>> {
    debug!("filter:{filter:?}");

    // Create common query statement.
    let mut expression = Query::select();
    expression
        .from(Unit::Table)
        .join_as(
            JoinType::LeftJoin,
            Unit::Table,
            Alias::new("parent"),
            Expr::col((Unit::Table, Unit::Unit))
                .equals((Alias::new("parent"), Alias::new("unit_id"))),
        )
        .conditions(
            filter.search.is_some(),
            |q| {
                q.and_where(
                    Expr::col((Unit::Table, Unit::UnitLabel))
                        .like(format!("%{}%", filter.search.clone().unwrap())),
                );
            },
            |_| {},
        )
        .conditions(
            filter.unit_type.is_some(),
            |q| {
                q.and_where(Expr::col((Unit::Table, Unit::UnitType)).eq(filter.unit_type.unwrap()));
            },
            |_| {},
        );

    // Create count query.
    let (count_sql, count_values) = expression
        .clone()
        .expr(Expr::col((Unit::Table, Unit::UnitId)).count_distinct())
        .build_rusqlite(SqliteQueryBuilder);

    debug!("count_sql: {}", count_sql.as_str());
    debug!("count_values: {count_values:?}");

    // Create select query.
    let (select_sql, select_values) = expression
        .expr(Expr::col((Unit::Table, Unit::UnitId)))
        .expr(Expr::col((Unit::Table, Unit::UnitLabel)))
        .expr(Expr::col((Unit::Table, Unit::UnitMultiplier)))
        .expr(Expr::col((Unit::Table, Unit::UnitType)))
        .expr_as(
            Expr::col((Alias::new("parent"), Alias::new("unit_id"))),
            Alias::new("parent_unit_id"),
        )
        .expr_as(
            Expr::col((Alias::new("parent"), Alias::new("unit_label"))),
            Alias::new("parent_unit_label"),
        )
        .expr_as(
            Expr::col((Alias::new("parent"), Alias::new("unit_multiplier"))),
            Alias::new("parent_unit_multiplier"),
        )
        .order_by_columns([
            ((Unit::Table, Unit::UnitType), Order::Asc),
            ((Unit::Table, Unit::UnitLabel), Order::Asc),
        ])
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

    // Perform count query.
    let mut stmt = db_connection.prepare(count_sql.as_str())?;
    let mut rows = stmt.query(&*count_values.as_params())?;
    let count: usize = if let Some(row) = rows.next()? {
        row.get_unwrap(0)
    } else {
        0
    };

    // Perform select query.
    let mut stmt = db_connection.prepare(select_sql.as_str())?;
    let mut units = Vec::with_capacity(filter.limit.unwrap_or(100).min(1000));
    let mut rows = stmt.query(&*select_values.as_params())?;
    while let Some(row) = rows.next()? {
        let unit = UnitWrapper::try_from(row)?;
        units.push(unit.0);
    }

    debug!("units: {units:#?}");

    Ok((units, count))
}

#[cfg(test)]
#[path = "unit_tests.rs"]
mod unit_tests;
