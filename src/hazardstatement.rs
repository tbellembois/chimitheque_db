use chimitheque_types::{
    hazardstatement::HazardStatement as HazardStatementStruct, requestfilter::RequestFilter,
};
use log::debug;
use rusqlite::{Connection, Row};
use sea_query::{Expr, ExprTrait, Iden, Order, Query, SqliteQueryBuilder};
use sea_query_rusqlite::RusqliteBinder;
use serde::Serialize;

/// Table and column names of the `hazard_statement` table, for `sea_query`.
#[allow(clippy::enum_variant_names)]
#[derive(Iden)]
pub enum HazardStatement {
    /// The table.
    Table,
    /// The `hazard_statement_id` column.
    HazardStatementId,
    /// The `hazard_statement_label` column.
    HazardStatementLabel,
    /// The `hazard_statement_reference` column.
    HazardStatementReference,
    /// The `hazard_statement_cmr` column.
    HazardStatementCmr,
}

/// A hazard statement read from a database row.
#[derive(Debug, Serialize, Default)]
pub struct HazardStatementWrapper(pub HazardStatementStruct);

impl From<&Row<'_>> for HazardStatementWrapper {
    fn from(row: &Row) -> Self {
        Self({
            HazardStatementStruct {
                match_exact_search: false,
                hazard_statement_id: row.get_unwrap("hazard_statement_id"),
                hazard_statement_label: row.get_unwrap("hazard_statement_label"),
                hazard_statement_reference: row.get_unwrap("hazard_statement_reference"),
                hazard_statement_cmr: row.get_unwrap("hazard_statement_cmr"),
            }
        })
    }
}

/// Returns the hazard statement with the reference `s`, e.g. `H350i`, or
/// `None`.
pub fn parse(
    db_connection: &Connection,
    s: &str,
) -> Result<Option<HazardStatementStruct>, Box<dyn std::error::Error + Send + Sync>> {
    debug!("s:{s:?}");

    let (select_sql, select_values) = Query::select()
        .columns([
            HazardStatement::HazardStatementId,
            HazardStatement::HazardStatementLabel,
            HazardStatement::HazardStatementReference,
            HazardStatement::HazardStatementCmr,
        ])
        .from(HazardStatement::Table)
        .cond_where(Expr::col(HazardStatement::HazardStatementReference).eq(s))
        .build_rusqlite(SqliteQueryBuilder);

    debug!("select_sql: {}", select_sql.as_str());
    debug!("select_values: {select_values:?}");

    // Perform select query.
    let mut stmt = db_connection.prepare(&select_sql)?;
    let mayerr_query = stmt.query_row(&*select_values.as_params(), |row| {
        Ok(Some(HazardStatementStruct {
            match_exact_search: false,
            hazard_statement_id: row.get_unwrap(0),
            hazard_statement_label: row.get_unwrap(1),
            hazard_statement_reference: row.get_unwrap(2),
            hazard_statement_cmr: row.get_unwrap(3),
        }))
    });

    match mayerr_query {
        Ok(hazard_statement) => Ok(hazard_statement),
        Err(e) => match e {
            rusqlite::Error::QueryReturnedNoRows => Ok(None),
            _ => Err(Box::new(e)),
        },
    }
}

/// Returns the hazard statements matching the filter, and their total count
/// without limit and offset. `search` matches the reference.
pub fn get_hazard_statements(
    db_connection: &Connection,
    filter: &RequestFilter,
) -> Result<(Vec<HazardStatementStruct>, usize), Box<dyn std::error::Error + Send + Sync>> {
    debug!("filter:{filter:?}");

    // Create common query statement.
    let mut expression = Query::select();
    expression.from(HazardStatement::Table).conditions(
        filter.search.is_some(),
        |q| {
            q.and_where(
                Expr::col(HazardStatement::HazardStatementReference)
                    .like(format!("%{}%", filter.search.clone().unwrap())),
            );
        },
        |_| {},
    );

    // Create count query.
    let (count_sql, count_values) = expression
        .clone()
        .expr(
            Expr::col((HazardStatement::Table, HazardStatement::HazardStatementId))
                .count_distinct(),
        )
        .build_rusqlite(SqliteQueryBuilder);

    debug!("count_sql: {}", count_sql.as_str());
    debug!("count_values: {count_values:?}");

    // Create select query.
    let (select_sql, select_values) = expression
        .columns([
            HazardStatement::HazardStatementId,
            HazardStatement::HazardStatementLabel,
            HazardStatement::HazardStatementReference,
            HazardStatement::HazardStatementCmr,
        ])
        .order_by(HazardStatement::HazardStatementReference, Order::Asc)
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
        Ok(HazardStatementWrapper::from(row))
    })?;

    // Build result.
    let mut hazard_statements = Vec::with_capacity(filter.limit.unwrap_or(100).min(1000));
    for maybe_hazard_statement in rows {
        let mut hazard_statement = maybe_hazard_statement?;

        // Set match_exact_search for statement matching filter.search.
        if filter.search.is_some()
            && hazard_statement.0.hazard_statement_reference == filter.search.clone().unwrap()
        {
            hazard_statement.0.match_exact_search = true;

            // Inserting the statement at the beginning of the results.
            hazard_statements.insert(0, hazard_statement.0);
        } else {
            // Inserting the statement at the end of the results.
            hazard_statements.push(hazard_statement.0);
        }
    }

    debug!("hazard_statements: {hazard_statements:#?}");

    Ok((hazard_statements, count))
}

#[cfg(test)]
#[path = "hazardstatement_tests.rs"]
mod hazardstatement_tests;
