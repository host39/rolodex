use serde::Deserialize;
use uuid::Uuid;

use crate::book::Changes;
use crate::error::{Outcome, invalid, require};

/// Longest text of a suggestion.
pub const MAX_PROPOSAL: usize = 8192;
/// What an assistant can suggest to change. Notes, relationships, photos and files are not in it.
const FIELDS: [&str; 11] = [
    "name", "work", "employer", "met", "numbers", "profiles", "likes", "dislikes", "tags", "dates",
    "custom",
];

/// A change that an assistant suggests. Nothing happens before the person confirms it.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Proposal {
    #[serde(rename = "status")]
    _status: Status,
    pub id: Uuid,
    /// The revision that the assistant saw.
    pub revision: i64,
    pub changes: Changes,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Status {
    UnverifiedProposal,
}

pub fn read_proposal(text: &str) -> Outcome<Proposal> {
    require(text.len() <= MAX_PROPOSAL, "This Suggestion Is Too Long")?;
    let proposal: Proposal =
        serde_json::from_str(text).map_err(|_| invalid("This Is Not a Suggestion for Rolodex"))?;
    let is_allowed = |field: &String| FIELDS.contains(&field.as_str());
    require(
        !proposal.changes.is_empty() && proposal.changes.keys().all(is_allowed),
        "This Suggestion Changes Something That an Assistant Cannot Change",
    )?;
    Ok(proposal)
}
