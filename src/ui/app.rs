//! The application window: sign-in, sidebar, dialogs and notices.

use std::io;
use std::time::{Duration, Instant};

use ratatui::crossterm::event::{
    self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEvent, KeyEventKind,
    KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::crossterm::execute;
use ratatui::layout::{Alignment, Constraint, Layout, Margin, Position, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::Line;
use ratatui::widgets::{Block, Clear, Padding, Paragraph, Wrap};
use ratatui::{DefaultTerminal, Frame};

use crate::model::{Role, Session};
use crate::services::Services;

use super::form::{Field, Form, FormEvent};
use super::page::{Context, Dialog, Notice, Outcome, Page};
use super::pages;
use super::theme::Theme;

const MIN_WIDTH: u16 = 80;
const MIN_HEIGHT: u16 = 22;
const NOTICE_TIME: Duration = Duration::from_secs(5);

/// The signed-in view.
struct Workspace {
    session: Session,
    pages: Vec<Box<dyn Page>>,
    current: usize,
    /// Whether keys go to the page rather than the sidebar.
    in_page: bool,
    dialog: Option<Dialog>,
    nav_hits: Vec<Rect>,
    page_area: Rect,
}

enum View {
    /// Sign-in, or creation of the first administrator.
    Gate {
        form: Form,
        setup: bool,
    },
    Workspace(Box<Workspace>),
}

pub struct App {
    services: Services,
    view: View,
    notice: Option<(Notice, Instant)>,
    theme: Theme,
    running: bool,
}

fn login_form() -> Form {
    let roles = Role::ALL.iter().map(|r| r.label().to_string()).collect();
    let mut form = Form::new(
        "Sign in",
        "Sign in",
        vec![
            Field::choice("Role", roles),
            Field::text("Username").max(19),
            Field::password("Password"),
        ],
    );
    form.focus_on(1);
    form
}

fn setup_form() -> Form {
    Form::new(
        "First run: create the administrator",
        "Create",
        vec![
            Field::text("Username").max(19),
            Field::password("Password (8+)"),
            Field::password("Repeat password"),
        ],
    )
}

impl App {
    pub fn new(services: Services) -> crate::error::Result<Self> {
        let setup = services.auth.needs_setup()?;
        let form = if setup { setup_form() } else { login_form() };
        Ok(App {
            services,
            view: View::Gate { form, setup },
            notice: None,
            theme: Theme::dark(),
            running: true,
        })
    }

    pub fn is_running(&self) -> bool {
        self.running
    }

    fn notify(&mut self, notice: Notice) {
        self.notice = Some((notice, Instant::now()));
    }

    // ----- input ---------------------------------------------------------

    pub fn handle(&mut self, event: Event) {
        match event {
            Event::Key(key) if key.kind != KeyEventKind::Release => self.key(key),
            Event::Mouse(mouse) => self.mouse(mouse),
            _ => {}
        }
    }

    fn key(&mut self, key: KeyEvent) {
        let control = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            KeyCode::Char('c') if control => self.running = false,
            KeyCode::Char('t') if control => {
                self.theme = if self.theme.dark {
                    Theme::light()
                } else {
                    Theme::dark()
                };
            }
            KeyCode::Char('l') if control => {
                if matches!(self.view, View::Workspace(_)) {
                    self.view = View::Gate {
                        form: login_form(),
                        setup: false,
                    };
                    self.notice = None;
                }
            }
            _ => match &mut self.view {
                View::Gate { form, .. } => {
                    let event = form.key(key);
                    self.gate(event);
                }
                View::Workspace(_) => self.workspace_key(key),
            },
        }
    }

    fn mouse(&mut self, mouse: MouseEvent) {
        let position = Position {
            x: mouse.column,
            y: mouse.row,
        };
        match mouse.kind {
            MouseEventKind::Down(MouseButton::Left) => self.click(position),
            MouseEventKind::ScrollDown | MouseEventKind::ScrollUp => {
                if let View::Workspace(w) = &mut self.view
                    && w.dialog.is_none()
                {
                    w.pages[w.current].scroll(mouse.kind == MouseEventKind::ScrollDown);
                }
            }
            _ => {}
        }
    }

    fn gate(&mut self, event: FormEvent) {
        let View::Gate { form, setup } = &mut self.view else {
            return;
        };
        match event {
            FormEvent::None => {}
            FormEvent::Cancel => self.running = false,
            FormEvent::Submit if *setup => {
                let auth = &self.services.auth;
                let created = if form.value(1) != form.value(2) {
                    Err(crate::error::Error::invalid("The passwords do not match."))
                } else {
                    auth.create(Role::Admin, form.value(0), form.value(1))
                };
                match created {
                    Ok(()) => {
                        self.view = View::Gate {
                            form: login_form(),
                            setup: false,
                        };
                        self.notify(Notice::success("Administrator created. Sign in."));
                    }
                    Err(error) => form.error = Some(error.to_string()),
                }
            }
            FormEvent::Submit => {
                let role = Role::ALL[form.selected(0).min(2)];
                match self.services.auth.login(role, form.value(1), form.value(2)) {
                    Ok(session) => self.enter(session),
                    Err(error) => form.error = Some(error.to_string()),
                }
            }
        }
    }

    fn enter(&mut self, session: Session) {
        let pages = pages::for_session(&session);
        self.view = View::Workspace(Box::new(Workspace {
            session,
            pages,
            current: 0,
            in_page: false,
            dialog: None,
            nav_hits: Vec::new(),
            page_area: Rect::default(),
        }));
        self.notice = None;
        self.open_page(0);
    }

    fn open_page(&mut self, index: usize) {
        let View::Workspace(w) = &mut self.view else {
            return;
        };
        w.current = index.min(w.pages.len() - 1);
        let context = Context {
            services: &self.services,
            session: &w.session,
        };
        if let Err(error) = w.pages[w.current].refresh(&context) {
            self.notify(Notice::error(error));
        }
    }

    fn workspace_key(&mut self, key: KeyEvent) {
        let View::Workspace(w) = &mut self.view else {
            return;
        };
        if w.dialog.is_some() {
            self.dialog_key(key);
            return;
        }

        let count = w.pages.len();
        let current = w.current;
        let page = &w.pages[current];
        let typing = page.captures_text() && (w.in_page || !page.is_form());

        if !typing {
            match key.code {
                KeyCode::Char('q') => {
                    self.running = false;
                    return;
                }
                KeyCode::Char(c @ '1'..='9') if (c as usize - '1' as usize) < count => {
                    w.in_page = false;
                    self.open_page(c as usize - '1' as usize);
                    return;
                }
                _ => {}
            }
        }

        if !w.in_page {
            match key.code {
                KeyCode::Up => return self.open_page((current + count - 1) % count),
                KeyCode::Down => return self.open_page((current + 1) % count),
                KeyCode::Enter | KeyCode::Right | KeyCode::Tab => {
                    w.in_page = true;
                    return;
                }
                _ => {}
            }
            // A table's shortcuts work from the menu too; a form's fields do not.
            if page.is_form() {
                return;
            }
        }

        let context = Context {
            services: &self.services,
            session: &w.session,
        };
        let was_form = w.pages[current].is_form();
        match w.pages[current].key(key, &context) {
            Ok(Outcome::Ignored) => {
                let back = matches!(key.code, KeyCode::Esc | KeyCode::Left)
                    || (!was_form && matches!(key.code, KeyCode::Tab | KeyCode::BackTab));
                if back {
                    w.in_page = false;
                }
            }
            result => self.apply(result),
        }
    }

    fn apply(&mut self, result: crate::error::Result<Outcome>) {
        let View::Workspace(w) = &mut self.view else {
            return;
        };
        match result {
            Ok(Outcome::Open(dialog)) => {
                w.in_page = true;
                w.dialog = Some(dialog);
            }
            Ok(Outcome::Notify(notice)) => self.notify(notice),
            Ok(Outcome::Handled | Outcome::Ignored) => {}
            Err(error) => {
                // The file may have changed under us, so reload.
                let current = w.current;
                self.open_page(current);
                self.notify(Notice::error(error));
            }
        }
    }

    fn dialog_key(&mut self, key: KeyEvent) {
        let View::Workspace(w) = &mut self.view else {
            return;
        };
        match &mut w.dialog {
            Some(Dialog::Form { form, .. }) => {
                let event = form.key(key);
                self.dialog_event(event);
            }
            Some(Dialog::Confirm { .. }) => match key.code {
                KeyCode::Char('y') | KeyCode::Enter => self.dialog_event(FormEvent::Submit),
                KeyCode::Char('n') | KeyCode::Esc => self.dialog_event(FormEvent::Cancel),
                _ => {}
            },
            Some(Dialog::Info { .. }) => {
                if matches!(key.code, KeyCode::Esc | KeyCode::Enter) {
                    w.dialog = None;
                }
            }
            None => {}
        }
    }

    fn dialog_event(&mut self, event: FormEvent) {
        let View::Workspace(w) = &mut self.view else {
            return;
        };
        match event {
            FormEvent::None => {}
            FormEvent::Cancel => w.dialog = None,
            FormEvent::Submit => {
                let context = Context {
                    services: &self.services,
                    session: &w.session,
                };
                let page = &mut w.pages[w.current];
                let result = match &w.dialog {
                    Some(Dialog::Form { id, form }) => page.submit(id, Some(form), &context),
                    Some(Dialog::Confirm { id, .. }) => page.submit(id, None, &context),
                    _ => return,
                };
                match result {
                    Ok(notice) => {
                        w.dialog = None;
                        let current = w.current;
                        self.open_page(current);
                        self.notify(notice);
                    }
                    Err(error) => match &mut w.dialog {
                        Some(Dialog::Form { form, .. }) => form.error = Some(error.to_string()),
                        _ => {
                            w.dialog = None;
                            self.notify(Notice::error(error));
                        }
                    },
                }
            }
        }
    }

    fn click(&mut self, position: Position) {
        match &mut self.view {
            View::Gate { form, .. } => {
                let event = form.click(position);
                self.gate(event);
            }
            View::Workspace(w) => {
                if let Some(Dialog::Form { form, .. }) = &mut w.dialog {
                    let event = form.click(position);
                    self.dialog_event(event);
                    return;
                }
                // Yes/no and information boxes are answered from the keyboard.
                if w.dialog.is_some() {
                    return;
                }
                if let Some(index) = w.nav_hits.iter().position(|r| r.contains(position)) {
                    w.in_page = false;
                    self.open_page(index);
                } else if w.page_area.contains(position) {
                    w.in_page = true;
                    let context = Context {
                        services: &self.services,
                        session: &w.session,
                    };
                    let result = w.pages[w.current].click(position, &context);
                    self.apply(result);
                }
            }
        }
    }

    // ----- drawing -------------------------------------------------------

    pub fn draw(&mut self, frame: &mut Frame) {
        let area = frame.area();
        frame.render_widget(Block::new().style(self.theme.base()), area);
        if area.width < MIN_WIDTH || area.height < MIN_HEIGHT {
            let message = format!(
                "Please enlarge the window to at least {MIN_WIDTH}×{MIN_HEIGHT}.\nIt is {}×{}.",
                area.width, area.height
            );
            frame.render_widget(Paragraph::new(message).wrap(Wrap { trim: true }), area);
            return;
        }
        if self
            .notice
            .as_ref()
            .is_some_and(|n| n.1.elapsed() > NOTICE_TIME)
        {
            self.notice = None;
        }

        let [main, status, footer] = Layout::vertical([
            Constraint::Min(1),
            Constraint::Length(1),
            Constraint::Length(1),
        ])
        .areas(area);
        let theme = self.theme.fit_to(area.width, area.height);
        // A margin around everything once the window is generous.
        let margin = u16::from(area.width >= 100 && area.height >= 30);
        let main = main.inner(Margin::new(margin, 0));

        let hints = match &mut self.view {
            View::Gate { form, .. } => {
                draw_gate(frame, main, &theme, form);
                "Tab next · ←→ role · Enter confirm · Esc quit · Ctrl+T theme".to_string()
            }
            View::Workspace(w) => draw_workspace(frame, main, &theme, w),
        };

        if let Some((notice, _)) = &self.notice {
            let (mark, color) = if notice.is_error {
                ("✖", theme.error)
            } else {
                ("✔", theme.success)
            };
            frame.render_widget(
                Paragraph::new(format!(" {mark} {}", notice.text)).style(Style::new().fg(color)),
                status,
            );
        }
        frame.render_widget(
            Paragraph::new(format!(" {hints}")).style(theme.muted().bg(theme.panel)),
            footer,
        );
    }
}

fn centered(area: Rect, width: u16, height: u16) -> Rect {
    let width = width.min(area.width);
    let height = height.min(area.height);
    Rect {
        x: area.x + (area.width - width) / 2,
        y: area.y + (area.height - height) / 2,
        width,
        height,
    }
}

fn draw_gate(frame: &mut Frame, area: Rect, theme: &Theme, form: &mut Form) {
    let (_, around) = theme.frame_size();
    let height = form.height_within(area.height.saturating_sub(around + 3)) + around;
    let column = centered(area, 64, height + 3);
    let [title, _, panel] = Layout::vertical([
        Constraint::Length(2),
        Constraint::Length(1),
        Constraint::Min(height),
    ])
    .areas(column);
    let lines = vec![
        Line::styled("MedFiles", theme.accent().add_modifier(Modifier::BOLD)),
        Line::styled("Healthcare records, in your terminal", theme.muted()),
    ];
    frame.render_widget(Paragraph::new(lines).alignment(Alignment::Center), title);

    let block = theme.block(form.title.clone(), true);
    let inner = block.inner(panel);
    frame.render_widget(block, panel);
    form.render(frame, inner, theme, true);
}

/// Draws the sidebar, the page and any dialog. Returns the key hints.
fn draw_workspace(frame: &mut Frame, area: Rect, theme: &Theme, w: &mut Workspace) -> String {
    let wide = theme.pad_x > 1;
    let [side, body] = Layout::horizontal([
        Constraint::Length(if wide { 24 } else { 20 }),
        Constraint::Min(1),
    ])
    .spacing(theme.gap)
    .areas(area);

    // Menu entries carry their own side padding, so a narrow bar needs none.
    let block = theme.block("MedFiles", !w.in_page).padding(Padding::new(
        u16::from(wide),
        u16::from(wide),
        theme.pad_y,
        theme.pad_y,
    ));
    let inner = block.inner(side);
    frame.render_widget(block, side);

    let mut who = vec![
        Line::styled(format!(" {}", w.session.username), theme.accent()),
        Line::styled(format!(" {}", w.session.role.label()), theme.muted()),
        Line::styled(" Ctrl+L sign out", theme.muted()),
        Line::styled(" Ctrl+T theme", theme.muted()),
        Line::styled(" q      quit", theme.muted()),
    ];
    let count = w.pages.len() as u16;
    let spaced = count * 2 + (who.len() as u16) < inner.height;
    if spaced {
        who.insert(2, Line::default());
    }

    w.nav_hits.clear();
    for (index, page) in w.pages.iter().enumerate() {
        let row = Rect {
            y: inner.y + index as u16 * (1 + u16::from(spaced)),
            height: 1,
            ..inner
        };
        if row.bottom() > inner.bottom() {
            break;
        }
        let style = if index == w.current {
            theme.highlight()
        } else {
            theme.base()
        };
        frame.render_widget(
            Paragraph::new(format!(" {} {}", index + 1, page.name())).style(style),
            row,
        );
        w.nav_hits.push(row);
    }
    if inner.height > count + who.len() as u16 {
        let bottom = Rect {
            y: inner.bottom() - who.len() as u16,
            height: who.len() as u16,
            ..inner
        };
        frame.render_widget(Paragraph::new(who), bottom);
    }

    w.page_area = body;
    let focused = w.in_page && w.dialog.is_none();
    w.pages[w.current].render(frame, body, theme, focused);

    match &mut w.dialog {
        None => w.pages[w.current].hints().to_string(),
        Some(Dialog::Form { form, .. }) => {
            let (_, around) = theme.frame_size();
            let height = form.height_within(area.height.saturating_sub(around)) + around;
            let window = centered(area, 74, height);
            let block = theme.block(form.title.clone(), true);
            let inner = block.inner(window);
            frame.render_widget(Clear, window);
            frame.render_widget(block, window);
            form.render(frame, inner, theme, true);
            "Tab next · ←→ choose · Enter confirm · Esc cancel · Ctrl+U clear field".into()
        }
        Some(Dialog::Confirm { message, .. }) => {
            let window = centered(area, 60, 5 + theme.frame_size().1);
            frame.render_widget(Clear, window);
            frame.render_widget(
                Paragraph::new(format!("{message}\n\n[y] Yes    [n] No"))
                    .wrap(Wrap { trim: true })
                    .block(theme.block("Please confirm", true)),
                window,
            );
            "y yes · n no".into()
        }
        Some(Dialog::Info { title, lines }) => {
            let window = centered(area, 70, lines.len() as u16 + theme.frame_size().1);
            frame.render_widget(Clear, window);
            frame.render_widget(
                Paragraph::new(lines.join("\n"))
                    .wrap(Wrap { trim: false })
                    .block(theme.block(title.clone(), true)),
                window,
            );
            "Enter or Esc close".into()
        }
    }
}

fn event_loop(terminal: &mut DefaultTerminal, app: &mut App) -> io::Result<()> {
    while app.is_running() {
        terminal.draw(|frame| app.draw(frame))?;
        // Wake regularly so that notices disappear on their own.
        if event::poll(Duration::from_millis(250))? {
            app.handle(event::read()?);
        }
    }
    Ok(())
}

/// Takes over the terminal until the user quits, then restores it.
pub fn run(mut app: App) -> io::Result<()> {
    let mut terminal = ratatui::try_init()?;
    // `try_init` restores the screen on a panic; mouse capture needs the same.
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = execute!(io::stdout(), DisableMouseCapture);
        previous(info);
    }));
    let result = execute!(io::stdout(), EnableMouseCapture)
        .and_then(|()| event_loop(&mut terminal, &mut app));
    let _ = execute!(io::stdout(), DisableMouseCapture);
    ratatui::restore();
    result
}
