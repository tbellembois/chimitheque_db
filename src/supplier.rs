use chimitheque_types::{requestfilter::RequestFilter, supplier::Supplier as SupplierStruct};
use log::debug;
use rusqlite::{Connection, Row};
use sea_query::{Expr, ExprTrait, Iden, Order, Query, SqliteQueryBuilder};
use sea_query_rusqlite::RusqliteBinder;
use serde::Serialize;

/// Table and column names of the `supplier` table, for `sea_query`.
#[derive(Iden)]
pub enum Supplier {
    /// The table.
    Table,
    /// The `supplier_id` column.
    SupplierId,
    /// The `supplier_label` column.
    SupplierLabel,
}

/// A supplier read from a database row.
#[derive(Debug, Serialize)]
pub struct SupplierWrapper(pub SupplierStruct);

impl From<&Row<'_>> for SupplierWrapper {
    fn from(row: &Row) -> Self {
        Self({
            SupplierStruct {
                supplier_id: row.get_unwrap("supplier_id"),
                supplier_label: row.get_unwrap("supplier_label"),
                match_exact_search: false,
            }
        })
    }
}

/// Returns the suppliers matching the filter, and their total count without
/// limit and offset.
pub fn get_suppliers(
    db_connection: &Connection,
    filter: &RequestFilter,
) -> Result<(Vec<SupplierStruct>, usize), Box<dyn std::error::Error + Send + Sync>> {
    debug!("filter:{filter:?}");

    // Create common query statement.
    let mut expression = Query::select();
    expression.from(Supplier::Table).conditions(
        filter.search.is_some(),
        |q| {
            q.and_where(
                Expr::col(Supplier::SupplierLabel)
                    .like(format!("%{}%", filter.search.clone().unwrap())),
            );
        },
        |_| {},
    );

    // Create count query.
    let (count_sql, count_values) = expression
        .clone()
        .expr(Expr::col((Supplier::Table, Supplier::SupplierId)).count_distinct())
        .build_rusqlite(SqliteQueryBuilder);

    debug!("count_sql: {}", count_sql.as_str());
    debug!("count_values: {count_values:?}");

    // Create select query.
    let (select_sql, select_values) = expression
        .columns([Supplier::SupplierId, Supplier::SupplierLabel])
        .order_by_expr(
            Expr::cust_with_expr("? COLLATE NOCASE", Expr::col(Supplier::SupplierLabel)),
            Order::Asc,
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
    let rows = stmt.query_map(&*select_values.as_params(), |row| {
        Ok(SupplierWrapper::from(row).0)
    })?;

    // Build result.
    let mut suppliers = Vec::with_capacity(filter.limit.unwrap_or(100).min(1000));
    for maybe_supplier in rows {
        let mut supplier = maybe_supplier?;

        // Set match_exact_search for supplier matching filter.search.
        if filter.search.is_some() && supplier.supplier_label == filter.search.clone().unwrap() {
            supplier.match_exact_search = true;

            // Inserting the supplier at the beginning of the results.
            suppliers.insert(0, supplier);
        } else {
            // Inserting the supplier at the end of the results.
            suppliers.push(supplier);
        }
    }

    debug!("suppliers: {suppliers:#?}");

    Ok((suppliers, count))
}

#[cfg(test)]
#[path = "supplier_tests.rs"]
mod supplier_tests;
