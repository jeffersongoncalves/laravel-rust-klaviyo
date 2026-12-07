//! Klaviyo API client for Laravel for Rust: profiles, lists and list membership, events,
//! campaigns, flows, metrics, segments and templates (JSON:API, revisioned).

use std::fmt;

use laravel::config::{Config, Env};
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;
use laravel::http::client::{self, PendingRequest};
use laravel::time::Timestamp;
use serde_json::{Value, json};

/// Package config, read from `KLAVIYO_*` env vars.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KlaviyoConfig {
    /// Private API key, `KLAVIYO_API_KEY`.
    pub api_key: String,
    /// `revision` header, `KLAVIYO_API_REVISION`, default `2024-10-15`.
    pub api_revision: String,
    /// `KLAVIYO_BASE_URL`, default `https://a.klaviyo.com/api`.
    pub base_url: String,
}

impl Default for KlaviyoConfig {
    fn default() -> Self {
        Self {
            api_key: String::new(),
            api_revision: "2024-10-15".into(),
            base_url: "https://a.klaviyo.com/api".into(),
        }
    }
}

/// A failed call.
#[derive(Debug)]
pub enum KlaviyoError {
    /// Klaviyo refused the call: `Klaviyo API error (<status>): <first error detail>`, the HTTP
    /// status and the whole body.
    Api {
        status: u16,
        message: String,
        body: Value,
    },
    Http(client::Error),
}

impl fmt::Display for KlaviyoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Api { message, .. } => f.write_str(message),
            Self::Http(error) => write!(f, "Klaviyo request failed: {error}"),
        }
    }
}

impl std::error::Error for KlaviyoError {}

pub type Result<T> = std::result::Result<T, KlaviyoError>;

/// Query parameters (`filter`, `sort`, `page[cursor]`, `fields[profile]`, ...).
pub type Query<'a> = &'a [(&'a str, String)];

fn members(profile_ids: &[&str]) -> Value {
    json!({
        "data": profile_ids
            .iter()
            .map(|id| json!({ "type": "profile", "id": id }))
            .collect::<Vec<_>>(),
    })
}

/// Klaviyo API client.
#[derive(Debug, Clone, Default)]
pub struct Klaviyo {
    config: KlaviyoConfig,
}

#[allow(clippy::missing_errors_doc)]
impl Klaviyo {
    #[must_use]
    pub fn new(config: KlaviyoConfig) -> Self {
        Self { config }
    }

    /// Any call; `body` is sent as JSON when given.
    pub async fn request(
        &self,
        method: &str,
        path: &str,
        query: Query<'_>,
        body: Option<Value>,
    ) -> Result<Value> {
        let http = PendingRequest::new()
            .base_url(self.config.base_url.trim_end_matches('/'))
            .accept_json()
            .header(
                "Authorization",
                format!("Klaviyo-API-Key {}", self.config.api_key),
            )
            .header("revision", &self.config.api_revision);
        let mut request = match method {
            "POST" => http.post(path),
            "PATCH" => http.patch(path),
            "DELETE" => http.delete(path),
            _ => http.get(path),
        }
        .query(query.to_vec());
        if let Some(body) = body {
            request = request.json(body);
        }
        let response = request.send().await.map_err(KlaviyoError::Http)?;
        let body: Value = response.json().unwrap_or(Value::Null);
        if response.failed() {
            let status = response.status().as_u16();
            let detail = body["errors"][0]["detail"]
                .as_str()
                .map_or_else(|| response.text().into_owned(), str::to_owned);
            return Err(KlaviyoError::Api {
                status,
                message: format!("Klaviyo API error ({status}): {detail}"),
                body,
            });
        }
        Ok(body)
    }

    #[must_use]
    pub const fn profiles(&self) -> Resource<'_> {
        Resource(self, "profiles")
    }

    #[must_use]
    pub const fn lists(&self) -> Resource<'_> {
        Resource(self, "lists")
    }

    #[must_use]
    pub const fn events(&self) -> Resource<'_> {
        Resource(self, "events")
    }

    #[must_use]
    pub const fn campaigns(&self) -> Resource<'_> {
        Resource(self, "campaigns")
    }

    #[must_use]
    pub const fn flows(&self) -> Resource<'_> {
        Resource(self, "flows")
    }

    #[must_use]
    pub const fn metrics(&self) -> Resource<'_> {
        Resource(self, "metrics")
    }

    #[must_use]
    pub const fn segments(&self) -> Resource<'_> {
        Resource(self, "segments")
    }

    #[must_use]
    pub const fn templates(&self) -> Resource<'_> {
        Resource(self, "templates")
    }

    /// `attributes`: `{"email": .., "first_name": .., "properties": {..}}`.
    pub async fn create_profile(&self, attributes: Value) -> Result<Value> {
        let body = json!({ "data": { "type": "profile", "attributes": attributes } });
        self.request("POST", "/profiles/", &[], Some(body)).await
    }

    pub async fn update_profile(&self, id: &str, attributes: Value) -> Result<Value> {
        let body = json!({ "data": { "type": "profile", "id": id, "attributes": attributes } });
        self.request("PATCH", &format!("/profiles/{id}/"), &[], Some(body))
            .await
    }

    pub async fn create_list(&self, name: &str) -> Result<Value> {
        let body = json!({ "data": { "type": "list", "attributes": { "name": name } } });
        self.request("POST", "/lists/", &[], Some(body)).await
    }

    pub async fn delete_list(&self, id: &str) -> Result<Value> {
        self.request("DELETE", &format!("/lists/{id}/"), &[], None)
            .await
    }

    pub async fn add_profiles_to_list(&self, list_id: &str, profile_ids: &[&str]) -> Result<Value> {
        self.request(
            "POST",
            &format!("/lists/{list_id}/relationships/profiles/"),
            &[],
            Some(members(profile_ids)),
        )
        .await
    }

    pub async fn remove_profiles_from_list(
        &self,
        list_id: &str,
        profile_ids: &[&str],
    ) -> Result<Value> {
        self.request(
            "DELETE",
            &format!("/lists/{list_id}/relationships/profiles/"),
            &[],
            Some(members(profile_ids)),
        )
        .await
    }

    /// Track `metric` for the profile with `email`, now; `value` (revenue) joins `properties`.
    pub async fn create_event(
        &self,
        metric: &str,
        email: &str,
        properties: Value,
        value: Option<f64>,
    ) -> Result<Value> {
        let mut properties = if properties.is_object() {
            properties
        } else {
            json!({})
        };
        if let Some(value) = value {
            properties["value"] = json!(value);
        }
        let body = json!({
            "data": {
                "type": "event",
                "attributes": {
                    "metric": { "data": { "type": "metric", "attributes": { "name": metric } } },
                    "profile": { "data": { "type": "profile", "attributes": { "email": email } } },
                    "properties": properties,
                    "time": Timestamp::now().to_string(),
                },
            },
        });
        self.request("POST", "/events/", &[], Some(body)).await
    }

    /// `status`: `draft`, `manual` or `live`.
    pub async fn update_flow(&self, id: &str, status: &str) -> Result<Value> {
        let body =
            json!({ "data": { "type": "flow", "id": id, "attributes": { "status": status } } });
        self.request("PATCH", &format!("/flows/{id}/"), &[], Some(body))
            .await
    }
}

/// One collection (`/profiles/`, `/lists/`, ...): list and get.
pub struct Resource<'a>(&'a Klaviyo, &'static str);

#[allow(clippy::missing_errors_doc)]
impl Resource<'_> {
    pub async fn list(&self, query: Query<'_>) -> Result<Value> {
        self.0
            .request("GET", &format!("/{}/", self.1), query, None)
            .await
    }

    pub async fn get(&self, id: &str) -> Result<Value> {
        self.0
            .request("GET", &format!("/{}/{id}/", self.1), &[], None)
            .await
    }
}

/// Reads `KLAVIYO_*` and registers a shared [`Klaviyo`] (`Inject<Klaviyo>`).
pub struct KlaviyoServiceProvider;

impl ServiceProvider for KlaviyoServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        let defaults = KlaviyoConfig::default();
        let filled = |key: &str| env.get::<String>(key).filter(|v| !v.is_empty());
        config.set(KlaviyoConfig {
            api_key: filled("KLAVIYO_API_KEY").unwrap_or_default(),
            api_revision: filled("KLAVIYO_API_REVISION").unwrap_or(defaults.api_revision),
            base_url: filled("KLAVIYO_BASE_URL").unwrap_or(defaults.base_url),
        });
    }

    fn register(&self, app: &mut Registrar) {
        let config = app.config().section::<KlaviyoConfig>().clone();
        app.instance(Klaviyo::new(config));
    }
}
