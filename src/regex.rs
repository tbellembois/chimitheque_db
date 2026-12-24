use rusqlite::{
    Connection,
    functions::{Context, FunctionFlags},
    types::ValueRef,
};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use ::regex::Regex;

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
    static REGEX_CACHE: RefCell<HashMap<String, Arc<Regex>>> =
        RefCell::new(HashMap::new());
}

/// The compiled pattern, the first argument of the function. The compiled
/// patterns are cached by thread, as `SQLite` does not keep its auxiliary data
/// from one row to the next in a CHECK constraint: the schema compiles each of
/// its patterns once.
fn cached_regex(ctx: &Context<'_>) -> Result<Arc<Regex>, rusqlite::Error> {
    let pattern = ctx.get_raw(0).as_str().map_err(|error| {
        rusqlite::Error::UserFunctionError(format!("the pattern is not a text: {error}").into())
    })?;
    REGEX_CACHE.with_borrow_mut(|cache| {
        if let Some(regex) = cache.get(pattern) {
            return Ok(regex.clone());
        }
        let regex = Arc::new(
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

#[cfg(test)]
#[path = "regex_tests.rs"]
mod regex_tests;
