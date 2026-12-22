use uuid::Uuid;

/// Shortest envelope the vault stores.
pub const MIN_CIPHERTEXT: usize = 28;

/// Names a stored record and its current revision without its content.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RecordVersion {
    pub id: Uuid,
    pub revision: i64,
}

/// A stored record as the vault sees it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Record {
    pub revision: i64,
    pub ciphertext: Vec<u8>,
}
