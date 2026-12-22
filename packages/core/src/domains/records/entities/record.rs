/// Shortest envelope the vault stores.
pub const MIN_CIPHERTEXT: usize = 28;

/// A stored record as the vault sees it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Record {
    pub revision: i64,
    pub ciphertext: Vec<u8>,
}
