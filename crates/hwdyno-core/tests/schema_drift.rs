//! Fails when the checked-in JSON Schema differs from the generated one.
#![cfg(feature = "schemars")]

use std::path::Path;

#[test]
fn schema_matches_checked_in_file() {
    let schema = schemars::schema_for!(hwdyno_core::HardwareProfile);
    let mut generated = serde_json::to_string_pretty(&schema).unwrap();
    generated.push('\n');
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schema/hwdyno-profile.v1.json");
    check_or_bless(&path, &generated);
}

fn check_or_bless(path: &std::path::Path, generated: &str) {
    if std::env::var_os("HWDYNO_BLESS").is_some() {
        if let Err(e) = std::fs::write(path, generated) {
            panic!("cannot write {}: {e}", path.display());
        }
        return;
    }
    // A missing file counts as drift: the fix is the same bless command.
    let on_disk = std::fs::read_to_string(path).unwrap_or_default();
    // assert! instead of assert_eq!: printing two ~800-line schemas buries the hint.
    assert!(
        on_disk == generated,
        "{} is out of date with the hwdyno-core types.\n\
         Regenerate it, then review the diff:\n  \
         HWDYNO_BLESS=1 cargo test -p hwdyno-core --features schemars",
        path.display()
    );
}
