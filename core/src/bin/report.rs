//! Prints what was read and what we made of it, for testing without the app window.
//! `report open updates` opens one of the listed pages instead.
//! `report setup` prints the Firefox screen, `report on scams,ublock` and `report off scams` change it,
//! and `report signer file.exe` says who signed a file.
use tuneup_core::firefox::Item;
use tuneup_core::setup_system;

fn items(list: &str) -> Vec<Item> { list.split(',').map(|i| Item::from_name(i).expect("not a listed item")).collect() }

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["open", page] => {
            let page = serde_json::from_value((*page).into()).expect("not a listed page");
            tuneup_core::system::open(page).unwrap()
        }
        ["setup"] => println!("{}", serde_json::to_string_pretty(&setup_system::setup()).unwrap()),
        ["on", list] => done(setup_system::turn_on(items(list))),
        ["off", list] => done(setup_system::turn_off(items(list))),
        #[cfg(windows)]
        ["signer", file] => println!("{}", setup_system::signer(file.as_ref()).unwrap_or_else(|e| e)),
        // The tests start this program where the app would start itself.
        ["--admin", ..] => std::process::exit(setup_system::admin(&args.iter().map(|a| a.to_string()).collect::<Vec<_>>()) as i32),
        _ => {
            let facts = tuneup_core::system::read();
            let findings = tuneup_core::evaluate(&facts, tuneup_core::dates::today());
            println!("{}", serde_json::to_string_pretty(&serde_json::json!({ "facts": facts, "findings": findings })).unwrap());
        }
    }
}

fn done(result: Result<(), String>) {
    if let Err(why) = result { println!("{why}"); std::process::exit(1); }
    println!("done");
}
