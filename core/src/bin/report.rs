//! Prints what was read and what we made of it, for testing without the app window.
//! `report open updates` opens one of the listed pages instead.
//! `report setup` prints the Firefox screen, `report on scams,ublock` and `report off scams` change it,
//! and `report signer file.exe` says who signed a file.
//! `report pick` opens the window for choosing a file. `report passwords file.csv` checks a password file. `report move file.csv` also deletes it, with any
//! copies nearby, and puts every site on a to-do page on the desktop.
use tuneup_core::firefox::Item;
use tuneup_core::moving::Moving;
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
        ["pick"] => println!("{:?}", tuneup_core::passwords_system::pick(0)),
        ["passwords", file] => print(&chosen(file).1),
        ["move", file] => {
            let (mut m, _) = chosen(file);
            let gone = m.delete().unwrap();
            m.delete_others().unwrap();
            let page = m.save(&gone.sites.iter().map(|s| s.name.clone()).collect::<Vec<_>>()).unwrap();
            print(&serde_json::json!({ "deleted": gone, "page": page }));
        }
        // The tests start this program where the app would start itself.
        ["--admin", ..] => std::process::exit(setup_system::admin(&args.iter().map(|a| a.to_string()).collect::<Vec<_>>()) as i32),
        _ => {
            let facts = tuneup_core::system::read();
            let findings = tuneup_core::evaluate(&facts, tuneup_core::dates::today());
            println!("{}", serde_json::to_string_pretty(&serde_json::json!({ "facts": facts, "findings": findings })).unwrap());
        }
    }
}

fn print(what: &impl serde::Serialize) { println!("{}", serde_json::to_string_pretty(what).unwrap()); }

fn chosen(file: &str) -> (Moving, tuneup_core::moving::Chosen) {
    let mut m = Moving::default();
    m.choose(file.into());
    let c = m.read().unwrap_or_else(|why| { println!("{why}"); std::process::exit(1) });
    (m, c)
}

fn done(result: Result<(), String>) {
    if let Err(why) = result { println!("{why}"); std::process::exit(1); }
    println!("done");
}
