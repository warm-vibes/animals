//! The written music against the rules it was composed by: read from its trace, not from its sound.

mod common;

#[test]
fn the_score_keeps_its_rules() {
    let failed: Vec<String> = common::checks().into_iter().filter(|c| !c.ok).map(|c| c.said).collect();
    assert!(failed.is_empty(), "\n{}", failed.join("\n"));
}
