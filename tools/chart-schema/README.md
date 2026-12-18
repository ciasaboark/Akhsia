# chart-schema

Prints the options the `charts-rs` crate accepts, as JSON, read from the library's own source
(its `schema.rs`) and not from its documentation.

```text
CHARTS_RS_SRC=$(ls -d ~/.cargo/registry/src/*/charts-rs-2.3.0) cargo run --manifest-path tools/chart-schema/Cargo.toml > src/chart_schema.json
```

`src/chart_schema.json` is what the application's tests compare the chart style options against
(`src/chart_style.rs`). Run this again after upgrading `charts-rs` and commit the result; a test
fails if an option the application uses is no longer there or has changed type.
