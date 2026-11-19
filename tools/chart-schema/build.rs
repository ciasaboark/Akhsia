// Copies the option tables out of the pinned charts-rs source: everything in schema.rs before the
// validation code. The tables are plain data; the validation code needs the rest of the library.
use std::{env, fs, path::Path};
fn main() {
    let dir = env::var("CHARTS_RS_SRC").expect("set CHARTS_RS_SRC to the charts-rs crate directory");
    let text = fs::read_to_string(Path::new(&dir).join("src/charts/schema.rs")).unwrap();
    let marker = "pub(crate) fn validate(";
    let at = text.find(marker).expect("schema.rs no longer has the validate function: the generator needs updating");
    // Back up over the doc comment that belongs to the function.
    let head = &text[..at];
    let keep = head.rfind("\n\n").map(|i| i + 2).unwrap_or(at);
    let tables = text[..keep]
        .lines()
        .filter(|l| !l.starts_with("use super::") && !l.starts_with("//!"))
        .collect::<Vec<_>>()
        .join("\n");
    fs::create_dir_all("src/charts").unwrap();
    fs::write("src/charts/schema.rs", tables).unwrap();
    println!("cargo:rerun-if-env-changed=CHARTS_RS_SRC");
    println!("cargo:rerun-if-changed=build.rs");
}
