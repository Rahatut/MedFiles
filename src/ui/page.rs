use ratatui::Frame;
use ratatui::crossterm::event::KeyEvent;
use ratatui::layout::{Position, Rect};

use crate::error::Result;
use crate::model::Session;
use crate::services::Services;

use super::form::Form;
use super::theme::Theme;

/// What a page needs to do its work.
pub struct Context<'a> {
    pub services: &'a Services,
    pub session: &'a Session,
}

pub struct Notice {
    pub text: String,
    pub is_error: bool,
}

impl Notice {
    pub fn success(text: impl Into<String>) -> Self {
        Notice {
            text: text.into(),
            is_error: false,
        }
    }

    pub fn error(text: impl ToString) -> Self {
        Notice {
            text: text.to_string(),
            is_error: true,
        }
    }
}

/// A pop-up window over the current page.
pub enum Dialog {
    Form { id: &'static str, form: Form },
    Confirm { id: &'static str, message: String },
    Info { title: String, lines: Vec<String> },
}

pub enum Outcome {
    /// The page did not use the event.
    Ignored,
    Handled,
    Open(Dialog),
    Notify(Notice),
}

/// One entry in the sidebar.
pub trait Page {
    fn name(&self) -> &'static str;

    /// Reloads data from disk.
    fn refresh(&mut self, context: &Context) -> Result<()>;

    fn render(&mut self, frame: &mut Frame, area: Rect, theme: &Theme, focused: bool);

    fn key(&mut self, _key: KeyEvent, _context: &Context) -> Result<Outcome> {
        Ok(Outcome::Ignored)
    }

    fn click(&mut self, _position: Position, _context: &Context) -> Result<Outcome> {
        Ok(Outcome::Ignored)
    }

    fn scroll(&mut self, _down: bool) {}

    /// Called when a dialog opened by this page is confirmed. `form` is `None`
    /// for a yes/no question. An error keeps a form open with the message.
    fn submit(&mut self, _id: &str, _form: Option<&Form>, _context: &Context) -> Result<Notice> {
        Ok(Notice::success("Done."))
    }

    /// True while typed characters belong to the page, not to shortcuts.
    fn captures_text(&self) -> bool {
        false
    }

    /// True if the page is a form that needs Tab and the arrows for itself.
    fn is_form(&self) -> bool {
        false
    }

    fn hints(&self) -> &'static str;
}
