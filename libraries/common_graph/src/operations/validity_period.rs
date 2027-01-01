use std::io;

use bezotcorp_site_common::{CalendarDate, invalid_input};

use crate::TypeqlLiteral;

/// First and last days, both included, during which something applies.
pub struct ValidityPeriod {
    starts_at: CalendarDate,
    ends_at: Option<CalendarDate>,
}

impl ValidityPeriod {
    pub fn new(starts_at: CalendarDate, ends_at: Option<CalendarDate>) -> io::Result<Self> {
        if ends_at.as_ref().is_some_and(|end| *end < starts_at) {
            return Err(invalid_input(
                "A validity period cannot end before it starts",
            ));
        }

        Ok(Self { starts_at, ends_at })
    }

    pub fn starts_at(&self) -> &CalendarDate {
        &self.starts_at
    }

    pub fn ends_at(&self) -> Option<&CalendarDate> {
        self.ends_at.as_ref()
    }

    pub fn require_not_before(&self, date: &CalendarDate) -> io::Result<()> {
        if self.starts_at() < date {
            return Err(invalid_input(
                "A validity period cannot start before its decision",
            ));
        }
        Ok(())
    }

    pub(crate) fn attributes(&self) -> String {
        let start = TypeqlLiteral::date(&self.starts_at);

        match &self.ends_at {
            Some(end) => format!(
                "has starts-at {start}, has ends-at {}",
                TypeqlLiteral::date(end),
            ),
            None => format!("has starts-at {start}"),
        }
    }

    /// Pattern keeping assignments that cover every day of this period.
    pub(crate) fn contained_by(&self, variable: &str) -> String {
        let start = TypeqlLiteral::date(&self.starts_at);
        let boundary = match &self.ends_at {
            Some(end) => {
                let end = TypeqlLiteral::date(end);
                format!(
                    "not {{ ${variable} has ends-at ${variable}-until; ${variable}-until < {end}; }}; \
                     not {{ ${variable} has revoked-at ${variable}-closing; ${variable}-closing <= {end}; }};"
                )
            }
            None => format!(
                "not {{ ${variable} has ends-at ${variable}-until; }}; \
                 not {{ ${variable} has revoked-at ${variable}-closing; }};"
            ),
        };
        format!(
            "${variable} has starts-at ${variable}-from; ${variable}-from <= {start}; {boundary}"
        )
    }

    /// Pattern keeping records of `variable` that effectively share at
    /// least one day with this period.
    pub(crate) fn overlap(&self, variable: &str) -> String {
        let start = TypeqlLiteral::date(&self.starts_at);

        let before_end = match &self.ends_at {
            Some(end) => format!("${variable}-from <= {};", TypeqlLiteral::date(end)),
            None => String::new(),
        };

        format!(
            "${variable} has starts-at ${variable}-from; {before_end} \
             not {{ ${variable} has ends-at ${variable}-until; ${variable}-until < {start}; }}; \
             not {{ ${variable} has revoked-at ${variable}-closing; ${variable}-closing <= {start}; }}; \
             not {{ ${variable} has revoked-at ${variable}-cancelled; ${variable}-cancelled <= ${variable}-from; }};"
        )
    }
}
