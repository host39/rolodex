//! The sessions of an account, and what an administrator does with the accounts of a server.

use rolodex_contracts::DetailsResponse;
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use crate::device::{Device, Method};
use crate::error::Outcome;
use crate::state::{Client, read};

/// A place where the account is signed in.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SignedInDevice {
    pub id: Uuid,
    /// This one.
    pub current: bool,
    pub last_used_at: String,
    pub user_agent: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Person {
    pub id: Uuid,
    pub username: String,
    pub role: String,
    /// Waits for an administrator.
    pub pending: bool,
}

#[derive(Deserialize)]
struct List<T> {
    items: Vec<T>,
    #[serde(default)]
    total: usize,
}

#[derive(Deserialize)]
struct Invited {
    enrollment: String,
}

const PAGE: usize = 100;

impl<D: Device> Client<D> {
    pub async fn list_devices(&self) -> Outcome<Vec<SignedInDevice>> {
        let list: List<SignedInDevice> = self.get("/api/auth/sessions").await?;
        Ok(list.items)
    }

    pub async fn end_device(&self, id: Uuid) -> Outcome<()> {
        self.act(Method::Delete, &format!("/api/auth/sessions/{id}"))
            .await
            .map(drop)
    }

    pub async fn list_people(&self) -> Outcome<Vec<Person>> {
        let mut people = Vec::new();
        loop {
            let offset = people.len();
            let path = format!("/api/admin/users?offset={offset}&limit={PAGE}");
            let list: List<Person> = self.get(&path).await?;
            let is_last = list.items.is_empty();
            people.extend(list.items);
            if is_last || people.len() >= list.total {
                return Ok(people);
            }
        }
    }

    /// Makes an account. Returns the enrollment with which the person chooses a password.
    pub async fn invite(&self, username: &str) -> Outcome<String> {
        let person = json!({ "username": username, "displayName": username, "role": "user" });
        let answer = self
            .write(Method::Post, "/api/admin/users/invite", &person)
            .await?;
        Ok(read::<DetailsResponse<Invited>>(&answer)?.data.enrollment)
    }

    /// Ends the password of somebody who forgot it. Returns the enrollment for a new one. The
    /// contacts then only open with the recovery key or another way that the person has.
    pub async fn reset_password(&self, id: Uuid) -> Outcome<String> {
        let answer = self
            .act(Method::Post, &format!("/api/admin/users/{id}/enroll"))
            .await?;
        Ok(read::<DetailsResponse<Invited>>(&answer)?.data.enrollment)
    }

    pub async fn approve_person(&self, id: Uuid) -> Outcome<()> {
        self.act(Method::Post, &format!("/api/admin/users/{id}/approve"))
            .await
            .map(drop)
    }

    /// Deletes the account with everything in it.
    pub async fn delete_person(&self, id: Uuid) -> Outcome<()> {
        self.act(Method::Delete, &format!("/api/admin/users/{id}"))
            .await
            .map(drop)
    }

    async fn act(&self, method: Method, path: &str) -> Outcome<Vec<u8>> {
        let answer = self.request(method, path, true, None, Vec::new()).await?;
        Ok(answer.body)
    }
}
