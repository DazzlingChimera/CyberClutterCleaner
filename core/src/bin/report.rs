//! Prints what was read and what we made of it, for testing without the app window.
fn main() {
    let facts = tuneup_core::system::read();
    let findings = tuneup_core::evaluate(&facts, tuneup_core::dates::today());
    println!("{}", serde_json::to_string_pretty(&serde_json::json!({ "facts": facts, "findings": findings })).unwrap());
}
