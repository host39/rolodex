use serde::{Deserialize, Serialize};

/// The answer with one thing: `{ data }`.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct DetailsResponse<T> {
    pub data: T,
}
