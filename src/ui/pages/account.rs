use crate::error::{Error, Result};
use crate::model::Session;
use crate::ui::form::{Field, Form};
use crate::ui::form_page::FormSource;
use crate::ui::page::{Context, Notice};

pub struct ChangePassword {
    username: String,
    role: &'static str,
}

impl ChangePassword {
    pub fn new(session: &Session) -> Self {
        ChangePassword {
            username: session.username.clone(),
            role: session.role.label(),
        }
    }
}

impl FormSource for ChangePassword {
    fn name(&self) -> &'static str {
        "My account"
    }

    fn blank_form(&self) -> Form {
        Form::new(
            "Change password",
            "Change",
            vec![
                Field::password("Current password"),
                Field::password("New password"),
                Field::password("Repeat new"),
            ],
        )
    }

    fn summary(&self, _form: &Form) -> Vec<String> {
        vec![
            format!("Signed in as {}", self.username),
            self.role.to_string(),
            String::new(),
            "Use 8 characters or more.".into(),
        ]
    }

    fn submit(&mut self, form: &Form, context: &Context) -> Result<Notice> {
        if form.value(1) != form.value(2) {
            return Err(Error::invalid("The new passwords do not match."));
        }
        context
            .services
            .auth
            .change_password(context.session, form.value(0), form.value(1))?;
        Ok(Notice::success("Password changed."))
    }
}
