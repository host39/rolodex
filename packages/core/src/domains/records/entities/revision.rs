/// The revision a change expects to replace. Zero expects no record yet.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ExpectedRevision(i64);

impl ExpectedRevision {
    /// Reads the canonical decimal form: no sign, padding, or leading zeros, and small enough
    /// that the next revision still fits.
    pub fn parse(text: &str) -> Option<Self> {
        let number = text.parse::<i64>().ok()?;
        ((0..i64::MAX).contains(&number) && number.to_string() == text).then_some(Self(number))
    }

    pub fn is_new(self) -> bool {
        self.0 == 0
    }

    pub fn value(self) -> i64 {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_canonical_revisions() {
        for number in [0, 1, 42, i64::MAX - 1] {
            let revision = ExpectedRevision::parse(&number.to_string()).expect("canonical");
            assert_eq!(revision.value(), number);
            assert_eq!(revision.is_new(), number == 0);
        }
    }

    #[test]
    fn refuses_other_forms() {
        let largest = i64::MAX.to_string();
        for text in ["", "*", "-1", "-0", "+1", "01", " 1", "1 ", "1.0", &largest] {
            assert_eq!(ExpectedRevision::parse(text), None, "{text}");
        }
    }
}
