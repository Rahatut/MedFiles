/// A lab test on the price list.
pub struct LabTest {
    pub name: &'static str,
    /// Wording used in bill.txt.
    pub bill_name: &'static str,
    /// Taka.
    pub price: u64,
}

pub const LAB_TESTS: [LabTest; 5] = [
    LabTest {
        name: "Blood Test",
        bill_name: "Blood Test(s)",
        price: 500,
    },
    LabTest {
        name: "X-Ray",
        bill_name: "X-Ray(s)",
        price: 1000,
    },
    LabTest {
        name: "MRI",
        bill_name: "MRI(s)",
        price: 3000,
    },
    LabTest {
        name: "Ultrasound",
        bill_name: "Ultrasound(s)",
        price: 2000,
    },
    LabTest {
        name: "CT Scan",
        bill_name: "CT Scan(s)",
        price: 3000,
    },
];

/// A kind of bed, charged per day.
pub struct Cabin {
    pub name: &'static str,
    pub daily_rate: u64,
}

pub const CABINS: [Cabin; 3] = [
    Cabin {
        name: "VIP Cabin",
        daily_rate: 5000,
    },
    Cabin {
        name: "General Ward",
        daily_rate: 500,
    },
    Cabin {
        name: "Normal Cabin",
        daily_rate: 1500,
    },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BillKind {
    Lab,
    Cabin,
}

impl BillKind {
    pub fn label(self) -> &'static str {
        match self {
            BillKind::Lab => "Lab",
            BillKind::Cabin => "Cabin",
        }
    }

    pub fn file(self) -> &'static str {
        match self {
            BillKind::Lab => "bill.txt",
            BillKind::Cabin => "cabin_bill.txt",
        }
    }
}

/// One bill read back from a text file.
#[derive(Debug, Clone)]
pub struct BillRecord {
    pub kind: BillKind,
    pub patient: String,
    pub contact: String,
    /// Empty for bills written by the C version, which did not record a date.
    pub date: String,
    pub total: u64,
    pub items: Vec<String>,
}
