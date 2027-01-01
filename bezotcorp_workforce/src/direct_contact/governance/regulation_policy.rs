use std::collections::BTreeSet;
use std::io;

use bezotcorp_site_common::invalid_data;
use serde::{Deserialize, Serialize};

use crate::direct_contact::governance::{regulation_rule::RegulationRule, sanction::Sanction};

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RegulationPolicy {
    title: String,
    rules: Vec<RegulationRule>,
    sanctions: Vec<Sanction>,
}

impl RegulationPolicy {
    pub(crate) fn validate(&self) -> io::Result<()> {
        if !Self::valid_text(&self.title, 256)
            || self.rules.is_empty()
            || self.rules.len() > 128
            || self.sanctions.len() > 32
        {
            return Err(invalid_data("Invalid regulation policy"));
        }
        let mut sanctions = BTreeSet::new();
        for sanction in &self.sanctions {
            if !Self::valid_code(&sanction.code)
                || !Self::valid_text(&sanction.description, 2048)
                || !sanctions.insert(sanction.code.as_str())
            {
                return Err(invalid_data("Invalid or duplicate sanction"));
            }
        }
        let mut rules = BTreeSet::new();
        for rule in &self.rules {
            if !Self::valid_code(&rule.code)
                || !Self::valid_text(&rule.text, 4096)
                || !rules.insert(rule.code.as_str())
            {
                return Err(invalid_data("Invalid or duplicate regulation rule"));
            }
            let mut allowed = BTreeSet::new();
            for sanction in &rule.sanctions {
                if !sanctions.contains(sanction.as_str()) || !allowed.insert(sanction.as_str()) {
                    return Err(invalid_data("Invalid sanction for regulation rule"));
                }
            }
        }
        Ok(())
    }

    pub(crate) fn has_rule(&self, code: &str) -> bool {
        self.rules.iter().any(|rule| rule.code == code)
    }

    pub(crate) fn allows(&self, code: &str, sanction: Option<&str>) -> bool {
        self.rules
            .iter()
            .find(|rule| rule.code == code)
            .is_some_and(|rule| {
                sanction
                    .is_none_or(|sanction| rule.sanctions.iter().any(|allowed| allowed == sanction))
            })
    }

    pub(crate) fn severity(&self, sanction: Option<&str>) -> Option<usize> {
        match sanction {
            None => Some(0),
            Some(code) => self
                .sanctions
                .iter()
                .position(|sanction| sanction.code == code)
                .map(|index| index + 1),
        }
    }

    pub(crate) fn valid_text(value: &str, maximum: usize) -> bool {
        !value.trim().is_empty() && value.len() <= maximum
    }

    fn valid_code(value: &str) -> bool {
        !value.is_empty()
            && value.len() <= 64
            && value
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    }
}
