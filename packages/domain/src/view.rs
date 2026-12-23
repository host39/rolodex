use jiff::Timestamp;
use jiff::civil::Date;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::book::{Book, Entry, Item, Write};
use crate::error::{ContactError, Outcome, require};
use crate::filters::{Filters, Matcher};
use crate::text::{check_text, fold, key};

/// Most views of an account. They stand in one row over the list.
const MAX_VIEWS: usize = 50;

/// Filters that the person saved under a name.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct View {
    pub name: String,
    pub filters: Filters,
}

impl View {
    fn validate(&self) -> Outcome<()> {
        check_text("The Name of a View", &self.name, 64)?;
        Matcher::new(&self.filters, Timestamp::UNIX_EPOCH, Date::MIN, 1)?;
        require(
            self.filters != Filters::default() && !self.filters.archived,
            "Choose at Least One Filter for a View",
        )
    }
}

impl Book {
    /// The saved views by name.
    pub fn views(&self) -> Vec<(Uuid, &View)> {
        let mut views: Vec<_> = self
            .items()
            .filter_map(|(id, entry)| match &entry.item {
                Item::View(view) => Some((id, view)),
                Item::Contact(_) => None,
            })
            .collect();
        views.sort_by_cached_key(|(id, view)| (fold(&view.name), *id));
        views
    }

    /// Saves a view. It takes the place of one with the same name or the same filters, and gets
    /// `new_id` if there is none.
    pub fn save_view(&self, new_id: Uuid, view: View) -> Outcome<Write> {
        view.validate()?;
        let views = self.views();
        let find = |is_same: &dyn Fn(&View) -> bool| {
            views
                .iter()
                .find(|(_, other)| is_same(other))
                .map(|(id, _)| *id)
        };
        let same = find(&|other| key(&other.name) == key(&view.name))
            .or_else(|| find(&|other| other.filters == view.filters));
        require(
            same.is_some() || views.len() < MAX_VIEWS,
            "You Can Save Up to 50 Views",
        )?;
        let id = same.unwrap_or(new_id);
        let revision = self.item(id).map_or(0, |entry| entry.revision);
        Ok(Write {
            id,
            revision,
            item: Some(Item::View(view)),
        })
    }

    pub fn delete_view(&self, id: Uuid) -> Outcome<Write> {
        let entry = self.item(id).filter(|entry| entry.contact().is_none());
        let Entry { revision, .. } = entry.ok_or(ContactError::Missing)?;
        Ok(Write {
            id,
            revision: *revision,
            item: None,
        })
    }
}
