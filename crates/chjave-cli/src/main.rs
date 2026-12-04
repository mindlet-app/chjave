use std::path::PathBuf;
use std::process::ExitCode;

use chjave_core::store;

fn main() -> ExitCode {
    let home = std::env::var("HOME").expect("HOME is not set");
    let root = PathBuf::from(home).join(".password-store");

    match store::list_entries(&root) {
        Ok(entries) => {
            for entry in entries {
                println!("{}", entry.path);
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("chjave: cannot read {}: {error}", root.display());
            ExitCode::FAILURE
        }
    }
}
