use crate::error::Result;
use crate::model::{BillRecord, CABINS, LAB_TESTS};
use crate::services::{cabin_total, lab_total};
use crate::ui::form::{Field, Form};
use crate::ui::form_page::FormSource;
use crate::ui::page::{Context, Dialog, Notice, Outcome};
use crate::ui::table::TableSource;

fn patient_fields() -> Vec<Field> {
    vec![
        Field::text("Patient name").max(60),
        Field::text("Contact").max(20),
    ]
}

fn header(form: &Form) -> Vec<String> {
    vec![
        format!("Patient: {}", form.value(0)),
        format!("Contact: {}", form.value(1)),
        String::new(),
    ]
}

fn ticked(form: &Form) -> Vec<bool> {
    (0..LAB_TESTS.len()).map(|i| form.checked(i + 2)).collect()
}

fn days(form: &Form) -> Vec<u32> {
    (0..CABINS.len()).map(|i| form.number(i + 2)).collect()
}

pub struct LabBill;

impl FormSource for LabBill {
    fn name(&self) -> &'static str {
        "Lab bill"
    }

    fn blank_form(&self) -> Form {
        let mut fields = patient_fields();
        fields.extend(
            LAB_TESTS
                .iter()
                .map(|t| Field::toggle(format!("{:<12}{:>6} tk", t.name, t.price))),
        );
        Form::new("Lab test bill", "Save bill", fields)
    }

    fn summary(&self, form: &Form) -> Vec<String> {
        let chosen = ticked(form);
        let mut lines = header(form);
        for (test, _) in LAB_TESTS.iter().zip(&chosen).filter(|(_, c)| **c) {
            lines.push(format!("{:<12}{:>7}", test.name, test.price));
        }
        lines.push("───────────────────".into());
        lines.push(format!("{:<12}{:>7}", "Total (tk)", lab_total(&chosen)));
        lines
    }

    fn submit(&mut self, form: &Form, context: &Context) -> Result<Notice> {
        let total =
            context
                .services
                .billing
                .lab_bill(form.value(0), form.value(1), &ticked(form))?;
        Ok(Notice::success(format!("Bill saved: {total} taka.")))
    }
}

pub struct CabinBill;

impl FormSource for CabinBill {
    fn name(&self) -> &'static str {
        "Cabin bill"
    }

    fn blank_form(&self) -> Form {
        let mut fields = patient_fields();
        fields.extend(
            CABINS
                .iter()
                .map(|c| Field::digits(format!("{} days", c.name)).max(3)),
        );
        Form::new("Cabin bill", "Save bill", fields)
    }

    fn summary(&self, form: &Form) -> Vec<String> {
        let days = days(form);
        let mut lines = header(form);
        for (cabin, days) in CABINS.iter().zip(&days) {
            lines.push(format!("{}: {days} × {} tk", cabin.name, cabin.daily_rate));
        }
        lines.push("───────────────────".into());
        lines.push(format!("Total: {} tk", cabin_total(&days)));
        lines
    }

    fn submit(&mut self, form: &Form, context: &Context) -> Result<Notice> {
        let total =
            context
                .services
                .billing
                .cabin_bill(form.value(0), form.value(1), &days(form))?;
        Ok(Notice::success(format!("Bill saved: {total} taka.")))
    }
}

#[derive(Default)]
pub struct History {
    bills: Vec<BillRecord>,
}

impl TableSource for History {
    fn name(&self) -> &'static str {
        "Billing history"
    }

    fn columns(&self) -> &'static [(&'static str, u16)] {
        &[
            ("Date", 4),
            ("Type", 2),
            ("Patient", 6),
            ("Contact", 5),
            ("Total (tk)", 3),
        ]
    }

    fn actions(&self) -> &'static [(char, &'static str)] {
        &[]
    }

    fn empty_message(&self) -> &'static str {
        "No bills yet."
    }

    fn rows(&mut self, context: &Context) -> Result<Vec<Vec<String>>> {
        self.bills = context.services.billing.history()?;
        Ok(self
            .bills
            .iter()
            .map(|b| {
                let date = if b.date.is_empty() { "—" } else { &b.date };
                vec![
                    date.to_string(),
                    b.kind.label().to_string(),
                    b.patient.clone(),
                    b.contact.clone(),
                    b.total.to_string(),
                ]
            })
            .collect())
    }

    fn act(&mut self, key: char, selected: Option<usize>, _context: &Context) -> Result<Outcome> {
        let Some(bill) = selected
            .and_then(|i| self.bills.get(i))
            .filter(|_| key == '\n')
        else {
            return Ok(Outcome::Handled);
        };
        let mut lines = vec![
            format!("Patient: {}", bill.patient),
            format!("Contact: {}", bill.contact),
        ];
        lines.push(String::new());
        lines.extend(bill.items.clone());
        lines.push(String::new());
        lines.push(format!("Total: {} taka", bill.total));
        Ok(Outcome::Open(Dialog::Info {
            title: format!("{} bill", bill.kind.label()),
            lines,
        }))
    }
}
