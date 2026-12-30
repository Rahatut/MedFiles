use std::ffi::OsString;
use std::io::{IsTerminal, stdin, stdout};
use std::path::PathBuf;
use std::process::ExitCode;

use directories::ProjectDirs;
use medfiles::services::{Services, import_data};
use medfiles::storage::Store;
use medfiles::ui::{App, run};

const HELP: &str = "MedFiles: healthcare records in your terminal

Usage: medfiles [OPTIONS]

Options:
  --data-dir <FOLDER>  Keep data in FOLDER (or set MEDFILES_DATA)
  --import <FOLDER>    Copy data from an older MedFiles folder, then exit
  --where              Print the data folder, then exit
  -V, --version        Print the version
  -h, --help           Print this help";

#[derive(Default)]
struct Options {
    data_dir: Option<PathBuf>,
    import: Option<PathBuf>,
    show_location: bool,
}

/// `None` means there is nothing left to do.
fn parse(mut args: impl Iterator<Item = OsString>) -> Result<Option<Options>, String> {
    let mut options = Options::default();
    while let Some(arg) = args.next() {
        let mut folder = |name: &str| {
            args.next()
                .map(PathBuf::from)
                .ok_or(format!("{name} needs a folder"))
        };
        match arg.to_str() {
            Some("--data-dir") => options.data_dir = Some(folder("--data-dir")?),
            Some("--import") => options.import = Some(folder("--import")?),
            Some("--where") => options.show_location = true,
            Some("-V" | "--version") => {
                println!("medfiles {}", env!("CARGO_PKG_VERSION"));
                return Ok(None);
            }
            Some("-h" | "--help") => {
                println!("{HELP}");
                return Ok(None);
            }
            _ => return Err(format!("Unknown option {arg:?}. Try --help.")),
        }
    }
    Ok(Some(options))
}

fn start() -> Result<(), String> {
    let Some(options) = parse(std::env::args_os().skip(1))? else {
        return Ok(());
    };
    let data_dir = options
        .data_dir
        .or_else(|| std::env::var_os("MEDFILES_DATA").map(PathBuf::from))
        .or_else(|| ProjectDirs::from("", "", "MedFiles").map(|d| d.data_dir().to_path_buf()))
        .ok_or("Could not find a home folder. Use --data-dir.")?;

    if options.show_location {
        println!("{}", data_dir.display());
        return Ok(());
    }
    if let Some(from) = options.import {
        let copied = import_data(&from, &data_dir).map_err(|e| e.to_string())?;
        println!(
            "Copied {} file(s) into {}",
            copied.len(),
            data_dir.display()
        );
        return Ok(());
    }
    if !stdin().is_terminal() || !stdout().is_terminal() {
        return Err("MedFiles must be run in a terminal window.".into());
    }
    let store = Store::open(data_dir).map_err(|e| e.to_string())?;
    let app = App::new(Services::new(store)).map_err(|e| e.to_string())?;
    run(app).map_err(|e| e.to_string())
}

fn main() -> ExitCode {
    match start() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("medfiles: {message}");
            ExitCode::FAILURE
        }
    }
}
