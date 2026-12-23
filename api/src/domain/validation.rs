//! Small, dependency-free input validation that collects every problem at once
//! so the API can return field-level errors in a single response.

use std::collections::BTreeMap;

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct FieldErrors(BTreeMap<String, String>);

impl FieldErrors {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add(&mut self, field: &str, message: impl Into<String>) {
        self.0
            .entry(field.to_owned())
            .or_insert_with(|| message.into());
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn into_map(self) -> BTreeMap<String, String> {
        self.0
    }

    /// `Ok(())` when nothing was added, otherwise the collected errors.
    pub fn finish(self) -> Result<(), FieldErrors> {
        if self.is_empty() { Ok(()) } else { Err(self) }
    }

    /// Trims `value` and checks its length in characters; returns the trimmed text.
    pub fn text(&mut self, field: &str, value: &str, min: usize, max: usize) -> String {
        let trimmed = value.trim();
        let len = trimmed.chars().count();
        if len < min {
            if min <= 1 {
                self.add(field, "is required");
            } else {
                self.add(field, format!("must be at least {min} characters"));
            }
        } else if len > max {
            self.add(field, format!("must be at most {max} characters"));
        }
        trimmed.to_owned()
    }

    /// Like [`text`](Self::text) but an empty value becomes `None`.
    pub fn optional_text(
        &mut self,
        field: &str,
        value: Option<&str>,
        max: usize,
    ) -> Option<String> {
        let trimmed = value.map(str::trim).filter(|v| !v.is_empty())?;
        if trimmed.chars().count() > max {
            self.add(field, format!("must be at most {max} characters"));
        }
        Some(trimmed.to_owned())
    }

    /// Normalises an email address to lower case and checks its basic shape.
    pub fn email(&mut self, field: &str, value: &str) -> String {
        let email = value.trim().to_lowercase();
        if !is_plausible_email(&email) {
            self.add(field, "must be a valid email address");
        }
        email
    }

    pub fn password(&mut self, field: &str, value: &str) {
        let len = value.chars().count();
        if len < 10 {
            self.add(field, "must be at least 10 characters");
        } else if len > 200 {
            self.add(field, "must be at most 200 characters");
        }
    }

    pub fn range(&mut self, field: &str, value: i64, min: i64, max: i64) {
        if value < min || value > max {
            self.add(field, format!("must be between {min} and {max}"));
        }
    }
}

/// A deliberately simple check: one `@`, something before it, a dot in the
/// domain, no whitespace. Real verification happens when someone replies.
pub fn is_plausible_email(email: &str) -> bool {
    if email.len() > 254 || email.chars().any(char::is_whitespace) {
        return false;
    }
    let Some((local, domain)) = email.split_once('@') else {
        return false;
    };
    !local.is_empty()
        && !domain.contains('@')
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && !domain.contains("..")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_ordinary_addresses() {
        for e in [
            "ana@example.com",
            "first.last+tag@sub.example.co.uk",
            "a@b.io",
        ] {
            assert!(is_plausible_email(e), "{e}");
        }
    }

    #[test]
    fn rejects_malformed_addresses() {
        for e in [
            "",
            "plain",
            "@example.com",
            "a@",
            "a@b",
            "a@@b.com",
            "a b@c.com",
            "a@.com",
            "a@b.",
            "a@b..com",
        ] {
            assert!(!is_plausible_email(e), "{e}");
        }
    }

    #[test]
    fn email_is_trimmed_and_lowercased() {
        let mut errs = FieldErrors::new();
        assert_eq!(errs.email("email", "  Ana@Example.COM "), "ana@example.com");
        assert!(errs.is_empty());
    }

    #[test]
    fn text_reports_required_and_bounds() {
        let mut errs = FieldErrors::new();
        errs.text("name", "   ", 1, 10);
        errs.text("subject", "hi", 3, 10);
        errs.text("title", "a very long title", 1, 5);
        let map = errs.into_map();
        assert_eq!(map["name"], "is required");
        assert_eq!(map["subject"], "must be at least 3 characters");
        assert_eq!(map["title"], "must be at most 5 characters");
    }

    #[test]
    fn text_counts_characters_not_bytes() {
        let mut errs = FieldErrors::new();
        errs.text("name", "Zoë Ångström", 1, 12);
        assert!(errs.is_empty());
    }

    #[test]
    fn optional_text_maps_blank_to_none() {
        let mut errs = FieldErrors::new();
        assert_eq!(errs.optional_text("company", Some("  "), 10), None);
        assert_eq!(errs.optional_text("company", None, 10), None);
        assert_eq!(
            errs.optional_text("company", Some(" Acme "), 10),
            Some("Acme".into())
        );
    }

    #[test]
    fn first_error_per_field_wins() {
        let mut errs = FieldErrors::new();
        errs.add("x", "first");
        errs.add("x", "second");
        assert_eq!(errs.into_map()["x"], "first");
    }

    #[test]
    fn password_length_rules() {
        let mut errs = FieldErrors::new();
        errs.password("password", "short");
        assert!(!errs.is_empty());
        let mut ok = FieldErrors::new();
        ok.password("password", "long enough pass");
        assert!(ok.finish().is_ok());
    }
}
