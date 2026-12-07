use chimitheque_types::{
    precautionarystatement::PrecautionaryStatement as PrecautionaryStatementStruct,
    requestfilter::RequestFilter,
};
use log::debug;
use rusqlite::{Connection, Row};
use sea_query::{Expr, ExprTrait, Iden, Order, Query, SqliteQueryBuilder};
use sea_query_rusqlite::RusqliteBinder;
use serde::Serialize;

/// Table and column names of the `precautionary_statement` table, for `sea_query`.
#[allow(clippy::enum_variant_names)]
#[derive(Iden)]
pub enum PrecautionaryStatement {
    /// The table.
    Table,
    /// The `precautionary_statement_id` column.
    PrecautionaryStatementId,
    /// The `precautionary_statement_label` column.
    PrecautionaryStatementLabel,
    /// The `precautionary_statement_reference` column.
    PrecautionaryStatementReference,
}

/// A precautionary statement read from a database row.
#[derive(Debug, Serialize, Default)]
pub struct PrecautionaryStatementWrapper(pub PrecautionaryStatementStruct);

impl From<&Row<'_>> for PrecautionaryStatementWrapper {
    fn from(row: &Row) -> Self {
        Self({
            PrecautionaryStatementStruct {
                match_exact_search: false,
                precautionary_statement_id: row.get_unwrap("precautionary_statement_id"),
                precautionary_statement_label: row.get_unwrap("precautionary_statement_label"),
                precautionary_statement_reference: row
                    .get_unwrap("precautionary_statement_reference"),
            }
        })
    }
}

/// Returns the precautionary statement with the reference `s`, e.g. `P301+P310`,
/// or `None`.
pub fn parse(
    db_connection: &Connection,
    s: &str,
) -> Result<Option<PrecautionaryStatementStruct>, Box<dyn std::error::Error + Send + Sync>> {
    debug!("s:{s:?}");

    let (select_sql, select_values) = Query::select()
        .columns([
            PrecautionaryStatement::PrecautionaryStatementId,
            PrecautionaryStatement::PrecautionaryStatementLabel,
            PrecautionaryStatement::PrecautionaryStatementReference,
        ])
        .from(PrecautionaryStatement::Table)
        .cond_where(Expr::col(PrecautionaryStatement::PrecautionaryStatementReference).eq(s))
        .build_rusqlite(SqliteQueryBuilder);

    debug!("select_sql: {}", select_sql.as_str());
    debug!("select_values: {select_values:?}");

    // Perform select query.
    let mut stmt = db_connection.prepare(&select_sql)?;
    let mayerr_query = stmt.query_row(&*select_values.as_params(), |row| {
        Ok(Some(PrecautionaryStatementStruct {
            match_exact_search: false,
            precautionary_statement_id: row.get_unwrap(0),
            precautionary_statement_label: row.get_unwrap(1),
            precautionary_statement_reference: row.get_unwrap(2),
        }))
    });

    match mayerr_query {
        Ok(precautionary_statement) => Ok(precautionary_statement),
        Err(e) => match e {
            rusqlite::Error::QueryReturnedNoRows => Ok(None),
            _ => Err(Box::new(e)),
        },
    }
}

/// Returns the precautionary statements matching the filter, and their total
/// count without limit and offset. `search` matches the reference.
pub fn get_precautionary_statements(
    db_connection: &Connection,
    filter: &RequestFilter,
) -> Result<(Vec<PrecautionaryStatementStruct>, usize), Box<dyn std::error::Error + Send + Sync>> {
    debug!("filter:{filter:?}");

    // Create common query statement.
    let mut expression = Query::select();
    expression.from(PrecautionaryStatement::Table).conditions(
        filter.search.is_some(),
        |q| {
            q.and_where(
                Expr::col(PrecautionaryStatement::PrecautionaryStatementReference)
                    .like(format!("%{}%", filter.search.clone().unwrap())),
            );
        },
        |_| {},
    );

    // Create count query.
    let (count_sql, count_values) = expression
        .clone()
        .expr(
            Expr::col((
                PrecautionaryStatement::Table,
                PrecautionaryStatement::PrecautionaryStatementId,
            ))
            .count_distinct(),
        )
        .build_rusqlite(SqliteQueryBuilder);

    debug!("count_sql: {}", count_sql.as_str());
    debug!("count_values: {count_values:?}");

    // Create select query.
    let (select_sql, select_values) = expression
        .columns([
            PrecautionaryStatement::PrecautionaryStatementId,
            PrecautionaryStatement::PrecautionaryStatementLabel,
            PrecautionaryStatement::PrecautionaryStatementReference,
        ])
        .order_by(
            PrecautionaryStatement::PrecautionaryStatementReference,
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
        Ok(PrecautionaryStatementWrapper::from(row))
    })?;

    // Build result.
    let mut precautionary_statements = Vec::with_capacity(filter.limit.unwrap_or(100).min(1000));
    for maybe_precautionary_statement in rows {
        let mut precautionary_statement = maybe_precautionary_statement?;

        // Set match_exact_search for statement matching filter.search.
        if filter.search.is_some()
            && precautionary_statement.0.precautionary_statement_reference
                == filter.search.clone().unwrap()
        {
            precautionary_statement.0.match_exact_search = true;

            // Inserting the statement at the beginning of the results.
            precautionary_statements.insert(0, precautionary_statement.0);
        } else {
            // Inserting the statement at the end of the results.
            precautionary_statements.push(precautionary_statement.0);
        }
    }

    debug!("precautionary_statements: {precautionary_statements:#?}");

    Ok((precautionary_statements, count))
}

#[cfg(test)]
#[path = "precautionarystatement_tests.rs"]
mod precautionarystatement_tests;
