/// Why something cannot be done with a contact, in words for the person.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum ContactError {
    #[error("{0}")]
    Invalid(String),
    #[error("This Contact No Longer Exists")]
    Missing,
    #[error("This Contact Changed Meanwhile. Review It Before Saving Again.")]
    Stale,
}

pub type Outcome<T> = Result<T, ContactError>;

pub(crate) fn invalid(message: impl Into<String>) -> ContactError {
    ContactError::Invalid(message.into())
}

pub(crate) fn require(condition: bool, message: &str) -> Outcome<()> {
    if condition {
        Ok(())
    } else {
        Err(invalid(message))
    }
}
