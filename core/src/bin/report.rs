//! Prints what was read and what we made of it, for testing without the app window.
/// `report open updates` opens one of the listed pages instead.
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let [first, page] = args.as_slice() {
        if first == "open" {
            let page = serde_json::from_value(page.clone().into()).expect("not a listed page");
            return tuneup_core::system::open(page).unwrap();
        }
    }
    let facts = tuneup_core::system::read();
    let findings = tuneup_core::evaluate(&facts, tuneup_core::dates::today());
    println!("{}", serde_json::to_string_pretty(&serde_json::json!({ "facts": facts, "findings": findings })).unwrap());
}
