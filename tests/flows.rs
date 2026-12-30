//! Drives the real interface with key presses, as a user would.

use std::fs;
use std::path::PathBuf;

use medfiles::model::{Role, StaffMember};
use medfiles::services::{Services, import_data};
use medfiles::storage::Store;
use medfiles::ui::App;
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};

fn temp(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("medfiles-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

struct Driver {
    app: App,
    terminal: Terminal<TestBackend>,
}

impl Driver {
    fn new(data: &PathBuf) -> Self {
        let services = Services::new(Store::open(data).unwrap());
        Driver {
            app: App::new(services).unwrap(),
            terminal: Terminal::new(TestBackend::new(100, 30)).unwrap(),
        }
    }

    fn screen(&mut self) -> String {
        self.terminal.draw(|frame| self.app.draw(frame)).unwrap();
        let buffer = self.terminal.backend().buffer();
        let width = usize::from(buffer.area.width);
        buffer
            .content()
            .chunks(width)
            .map(|row| row.iter().map(|c| c.symbol()).collect::<String>() + "\n")
            .collect()
    }

    fn key(&mut self, code: KeyCode) {
        self.app
            .handle(Event::Key(KeyEvent::new(code, KeyModifiers::NONE)));
        self.screen();
    }

    fn control(&mut self, c: char) {
        let key = KeyEvent::new(KeyCode::Char(c), KeyModifiers::CONTROL);
        self.app.handle(Event::Key(key));
        self.screen();
    }

    /// Types each value, pressing Tab between them.
    fn fill(&mut self, values: &[&str]) {
        for (i, value) in values.iter().enumerate() {
            if i > 0 {
                self.key(KeyCode::Tab);
            }
            value.chars().for_each(|c| self.key(KeyCode::Char(c)));
        }
    }

    fn expect(&mut self, text: &str) {
        let screen = self.screen();
        assert!(screen.contains(text), "expected {text:?} on:\n{screen}");
    }

    /// From the sign-in screen, which starts with the username focused.
    fn sign_in(&mut self, role: usize, user: &str, password: &str) {
        self.key(KeyCode::Up);
        (0..role).for_each(|_| self.key(KeyCode::Right));
        self.key(KeyCode::Down);
        self.fill(&[user, password]);
        self.key(KeyCode::Enter);
        self.expect("Dashboard");
    }
}

#[test]
fn every_role_can_do_its_work() {
    let data = temp("flow");
    let mut d = Driver::new(&data);

    d.expect("First run");
    d.fill(&["boss", "password123", "password123"]);
    d.key(KeyCode::Enter);
    d.expect("Administrator created");

    d.sign_in(0, "boss", "password123");
    d.key(KeyCode::Char('2'));
    d.key(KeyCode::Char('a'));
    d.fill(&["Sam", "Lee", "sam", "password123"]);
    d.key(KeyCode::Enter);
    d.expect("Account created");
    d.key(KeyCode::Char('a'));
    d.fill(&["Other", "Sam", "SAM", "password123"]);
    d.key(KeyCode::Enter);
    d.expect("already taken");
    d.key(KeyCode::Esc);
    d.key(KeyCode::Char('3'));
    d.key(KeyCode::Char('a'));
    d.fill(&["Amy", "Khan", "amy", "password123"]);
    d.key(KeyCode::Enter);
    d.expect("Account created");
    d.key(KeyCode::Char('4'));
    d.key(KeyCode::Char('a'));
    d.fill(&["AMB-1", "01700000000"]);
    d.key(KeyCode::Enter);
    d.expect("Ambulance added");

    d.control('l');
    d.sign_in(2, "amy", "password123");
    d.key(KeyCode::Char('2'));
    d.key(KeyCode::Char('b'));
    d.key(KeyCode::Tab);
    d.fill(&["Bob Roy", "01800000000"]);
    d.key(KeyCode::Tab);
    d.control('u');
    d.fill(&["2099/01/02", "10:30", "fever, cough"]);
    d.key(KeyCode::Enter);
    d.expect("Appointment booked");
    d.expect("Bob Roy");

    d.key(KeyCode::Char('3'));
    d.key(KeyCode::Char('b'));
    d.expect("Booked AMB-1");
    d.key(KeyCode::Char('b'));
    d.expect("already booked");

    d.key(KeyCode::Char('4'));
    d.key(KeyCode::Enter);
    d.fill(&["Bob Roy", "01800000000", " "]);
    (0..5).for_each(|_| d.key(KeyCode::Tab));
    d.key(KeyCode::Enter);
    d.expect("Bill saved: 500 taka");
    d.key(KeyCode::Esc);
    d.key(KeyCode::Char('6'));
    d.expect("Bob Roy");

    d.control('l');
    d.sign_in(1, "sam", "password123");
    d.key(KeyCode::Char('3'));
    d.expect("fever");
    d.key(KeyCode::Char('2'));
    d.key(KeyCode::Char('a'));
    d.fill(&["Cara Das", "34", "", "01900000000"]);
    d.key(KeyCode::Enter);
    d.expect("as P0001");
    d.key(KeyCode::Char('p'));
    d.fill(&["Headache for two days"]);
    (0..7).for_each(|_| d.key(KeyCode::Tab));
    d.key(KeyCode::Enter);
    d.expect("Saved P0001_");

    let pdfs = fs::read_dir(data.join("Patients/P0001")).unwrap().count();
    assert_eq!(pdfs, 1);
    let patients = fs::read_to_string(data.join("sam_patient.csv")).unwrap();
    assert!(patients.starts_with("Name,Age,Gender,Contact,Date,ID\nCara Das,34,Female,"));
    let bill = fs::read_to_string(data.join("bill.txt")).unwrap();
    assert!(bill.contains("Blood Test(s): 1 x 500 = 500 taka\nTotal Bill: 500 taka"));
    fs::remove_dir_all(data).unwrap();
}

#[test]
fn reads_and_upgrades_data_from_the_c_version() {
    let old = temp("old");
    let data = temp("imported");
    // SHA-256 of "abc123", unsalted, as the C program stored it.
    let hash = "6ca13d52ca70c883e0f0bb101e425a89e8624de51db2d2392593af6a84118090";
    fs::write(
        old.join("Medical_credentials.txt"),
        format!("doc1,{hash}\n"),
    )
    .unwrap();
    fs::write(
        old.join("doc1_patient.csv"),
        "Name,Age,Gender,Contact,Date\nAlice,34,female,01711111111,05/01/2025\n",
    )
    .unwrap();
    fs::write(old.join("ambulance_services.csv"), "AMB1,999,Booked\r\n").unwrap();
    fs::write(old.join("unrelated.exe"), "no").unwrap();

    assert_eq!(import_data(&old, &data).unwrap().len(), 3);
    assert!(
        import_data(&old, &data).unwrap().is_empty(),
        "never overwrites"
    );

    let services = Services::new(Store::open(&data).unwrap());
    assert!(services.auth.login(Role::Medical, "doc1", "wrong").is_err());
    services
        .auth
        .login(Role::Medical, "doc1", "abc123")
        .unwrap();
    let upgraded = fs::read_to_string(data.join("Medical_credentials.txt")).unwrap();
    assert!(upgraded.starts_with("doc1,$argon2id$"), "{upgraded}");
    services
        .auth
        .login(Role::Medical, "doc1", "abc123")
        .unwrap();

    let patients = services.patients.list("doc1").unwrap();
    assert_eq!(
        (patients[0].name.as_str(), patients[0].id.as_str()),
        ("Alice", "P0001")
    );
    assert_eq!(services.ambulances.list().unwrap()[0].number, "AMB1");

    let doctor = StaffMember {
        first_name: "New".into(),
        last_name: "Doctor".into(),
        user_id: "doc1".into(),
    };
    assert!(
        services
            .staff
            .add(Role::Medical, doctor, "password123")
            .is_err()
    );
    fs::remove_dir_all(old).unwrap();
    fs::remove_dir_all(data).unwrap();
}

#[test]
fn locks_out_repeated_wrong_passwords() {
    let data = temp("lockout");
    let services = Services::new(Store::open(&data).unwrap());
    services
        .auth
        .create(Role::Admin, "boss", "password123")
        .unwrap();
    for _ in 0..5 {
        assert!(services.auth.login(Role::Admin, "boss", "nope").is_err());
    }
    let error = services
        .auth
        .login(Role::Admin, "boss", "password123")
        .unwrap_err();
    assert!(error.to_string().contains("Too many attempts"));
    fs::remove_dir_all(data).unwrap();
}

/// Spacing changes with the window, so clicks must still land on the right row.
#[test]
fn clicking_a_spaced_out_row_selects_it() {
    use ratatui::crossterm::event::{MouseButton, MouseEvent, MouseEventKind};

    for (width, height) in [(80, 22), (80, 24), (130, 40)] {
        let data = temp(&format!("click-{width}-{height}"));
        let services = Services::new(Store::open(&data).unwrap());
        services
            .auth
            .create(Role::Admin, "boss", "password123")
            .unwrap();
        for number in ["AMB-1", "AMB-2", "AMB-3"] {
            services.ambulances.add(number, "01700000000").unwrap();
        }

        let mut d = Driver::new(&data);
        d.terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        d.screen();
        d.fill(&["boss", "password123"]);
        d.key(KeyCode::Enter);
        d.key(KeyCode::Char('4'));

        let screen = d.screen();
        let (row, line) = screen
            .lines()
            .enumerate()
            .find(|(_, l)| l.contains("AMB-3"))
            .unwrap();
        let column = line[..line.find("AMB-3").unwrap()].chars().count();
        let click = Event::Mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: column as u16,
            row: row as u16,
            modifiers: KeyModifiers::NONE,
        });
        // Clicking selects the row, so editing opens that ambulance.
        d.app.handle(click);
        d.key(KeyCode::Char('e'));
        d.expect("Ambulance AMB-3");
        fs::remove_dir_all(data).unwrap();
    }
}
