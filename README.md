[![Rust](https://github.com/tbellembois/chimitheque_db/actions/workflows/rust.yml/badge.svg)](https://github.com/tbellembois/chimitheque_db/actions/workflows/rust.yml) [![codecov](https://codecov.io/github/tbellembois/chimitheque_db/graph/badge.svg?token=EC9QVS6900)](https://codecov.io/github/tbellembois/chimitheque_db)

Database layer of [Chimithèque](https://github.com/tbellembois/chimitheque_back), a management application for chemical products, biological reagents and laboratory consumables.

It reads and writes the SQLite database with [sea-query](https://github.com/SeaQL/sea-query). The data is validated by [chimitheque_types](https://github.com/tbellembois/chimitheque_types) and the [chimitheque_back](https://github.com/tbellembois/chimitheque_back) handlers, the only writer, before being saved here: the database schema checks the structure of the data (types, keys, foreign keys, uniqueness, allowed values).

## SQLite regex functions

The barcode generation uses two SQL functions, registered on each connection by `init::register_regex_functions` (`connect` and `connect_test` call it), with the syntax of the [regex](https://docs.rs/regex) crate: `regexp(pattern, text)`, called by `text REGEXP pattern`, and `regex_capture(pattern, text, group)`. No SQLite extension is loaded.

## Resources

In `src/resources`:

- `shema.sql`: the database schema, created by `create_tables`.
- `ghscode_11.txt`: the GHS hazard and precautionary statements. `populate_db_with_base_data` loads them, with the constants of `chimitheque_defines` (units, symbols, CMR substances...), into a new database.
- `test_fixture.sql`: the test data: a few entities, people, store locations, products and storages, described at the top of the file. `test_utils::init_test_with_fixture` loads it on top of the base data, with the foreign keys on: every test starts from it.

## Migration

A database of the previous Chimithèque version is migrated by [chimitheque_migrate](https://github.com/tbellembois/chimitheque_migrate), which also cleans its values with the rules of `chimitheque_types`.
