# 🩺 MedFiles

A terminal application for small healthcare centres: patients, appointments,
ambulances, lab and cabin billing, and PDF prescriptions. Written in Rust with
[ratatui](https://ratatui.rs). Data stays in plain CSV and text files.

![Dashboard](docs/dashboard.png)

![Appointments](docs/appointments.png)

## Install

Download from the [Releases page](https://github.com/Loona6/MedFiles/releases).

| System | File | Then |
|---|---|---|
| Windows | `MedFiles-<version>-windows-x64-setup.exe` | Run it, then open **MedFiles** from the Start menu. A portable `.zip` is also provided. |
| Debian, Ubuntu | `medfiles_<version>_amd64.deb` | `sudo apt install ./medfiles_<version>_amd64.deb` |
| Other Linux | `medfiles-<version>-linux-x64.tar.gz` | Extract and run `./medfiles` |
| macOS | `medfiles-<version>-macos-arm64.tar.gz` (Intel: `macos-x64`) | Extract, then `xattr -d com.apple.quarantine medfiles` and `./medfiles` |

The installers are not code-signed, so Windows SmartScreen and macOS Gatekeeper
will warn on first run.

The first run asks you to create the administrator account. The administrator
then creates doctor and support staff accounts.

## What each role can do

| Role | Pages |
|---|---|
| Admin | Doctors and support staff (add, rename, reset password, remove), ambulances (add, edit, delete) |
| Medical staff | Own patients (add, edit, search, sort, delete), prescriptions, own appointments |
| Support staff | Book, cancel and clear appointments, book and release ambulances, lab and cabin bills, billing history |

## Using it

| Keys | Action |
|---|---|
| `1`–`9`, `↑` `↓` | Choose a page |
| `Enter`, `Esc` | Open a page or row, go back |
| `Tab`, `←` `→` | Move through a form, change a choice |
| `/` | Search a list |
| Letter on a button | Run that action |
| `Ctrl+T` | Dark or light theme |
| `Ctrl+L`, `q` | Sign out, quit |

The mouse works too: click pages, buttons, rows and fields, and scroll lists.
The window needs to be at least 80×22.

## Your data

`medfiles --where` prints the data folder. By default it is:

| System | Folder |
|---|---|
| Windows | `%APPDATA%\MedFiles\data` |
| Linux | `~/.local/share/medfiles` |
| macOS | `~/Library/Application Support/MedFiles` |

Use `--data-dir <folder>` or the `MEDFILES_DATA` variable to keep it somewhere
else. Uninstalling does not delete it. Back up by copying the folder.

### Moving from the C version

```
medfiles --import path/to/old/MedFiles
```

This copies the credential files, CSV files, bills and `Patients/` folder
without overwriting anything. Old passwords keep working and are upgraded to
salted Argon2 hashes at first sign-in, after which the C program can no longer
read them. If there was no admin account, the first run creates one.

## Security

Passwords are hashed with Argon2id and repeated wrong attempts are delayed.
Patient records are **not** encrypted: anyone who can open the data folder can
read them. This is an academic project, not certified for real medical records.

## Build from source

Needs Rust 1.89 or newer.

```
cargo run --release
cargo test
```

```
src/
  model/      record types and validation rules
  storage/    CSV and text files: locking and atomic writes
  services/   business rules
  pdf.rs      prescription PDFs
  ui/         terminal interface (pages/ has one file per screen)
tests/        drives the real interface key by key
packaging/    installer files
```

## Publish a release

1. Set `version` in `Cargo.toml`, run `cargo build`, and commit both `Cargo.toml` and `Cargo.lock`.
2. `git tag v1.0.0 && git push origin main v1.0.0`

GitHub Actions tests and builds every package and attaches them to a release.
To try the build without publishing, run the **Release** workflow by hand.

## Contributors

- [@Loona6](https://github.com/Loona6)
- [@sasasaee](https://github.com/sasasaee)
- [@Rahatut](https://github.com/Rahatut)

## License

For academic purposes only; not intended for commercial use.
