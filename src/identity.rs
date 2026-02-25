use std::sync::Arc;

use reqwest::Url;
use serde_json::Value;

use crate::client::MatrixClient;
use crate::metrics::Metrics;

/// A way to access an Identity Server using the Identity Service API from a `MatrixClient`.
#[derive(Clone)]
pub struct IdentityClient {
    pub metrics: Arc<Metrics>,
    pub brand: Option<String>,
    pub access_token: String,
    pub server_url: Url,
    pub matrix_client: Arc<MatrixClient>,
}

impl IdentityClient {
    pub fn new(access_token: &str, server_url: Url, matrix_client: Arc<MatrixClient>) -> Self {
        Self {
            metrics: Arc::new(Metrics::default()),
            brand: None,
            access_token: access_token.to_string(),
            server_url,
            matrix_client,
        }
    }

    /// Performs a web request to the server, applying appropriate authorization headers for this
    /// client.
    pub async fn do_request(
        &self,
        method: reqwest::Method,
        endpoint: &str,
        qs: Option<&[(&str, &str)]>,
        body: Option<Value>,
    ) -> reqwest::Result<reqwest::Response> {
        let mut url = self.server_url.join(endpoint).unwrap();

        if let Some(qs) = qs {
            let mut serializer = url.query_pairs_mut();
            for (key, val) in qs {
                serializer.append_pair(key, val);
            }
        }

        let client = reqwest::Client::new();
        let mut req = client
            .request(method, url)
            .header("Authorization", format!("Bearer {}", self.access_token));

        if let Some(body) = body {
            req = req.json(&body);
        }

        req.send().await
    }

    /// Gets account information for the logged in user.
    pub async fn get_account(&self) -> reqwest::Result<Value> {
        let resp = self
            .do_request(
                reqwest::Method::GET,
                "/_matrix/identity/v2/account",
                None,
                None,
            )
            .await?;
        resp.json().await
    }

    /// Gets the terms of service for which the identity server has.
    pub async fn get_terms_of_service(&self) -> reqwest::Result<Value> {
        let resp = self
            .do_request(
                reqwest::Method::GET,
                "/_matrix/identity/v2/terms",
                None,
                None,
            )
            .await?;
        resp.json().await
    }

    /// Accepts a given set of URLs from Policy objects returned by the server.
    pub async fn accept_terms(&self, terms_urls: Vec<String>) -> reqwest::Result<()> {
        let body = serde_json::json!({
            "user_accepts": terms_urls
        });
        self.do_request(
            reqwest::Method::POST,
            "/_matrix/identity/v2/terms",
            None,
            Some(body),
        )
        .await?;
        Ok(())
    }

    /// Looks up a series of third party identifiers.
    pub async fn lookup(
        &self,
        addresses: Vec<String>,
        algorithm: &str,
        pepper: &str,
    ) -> reqwest::Result<Value> {
        let body = serde_json::json!({
            "algorithm": algorithm,
            "pepper": pepper,
            "addresses": addresses
        });
        let resp = self
            .do_request(
                reqwest::Method::POST,
                "/_matrix/identity/v2/lookup",
                None,
                Some(body),
            )
            .await?;
        resp.json().await
    }

    /// Creates a third party email invite.
    pub async fn make_email_invite(
        &self,
        email_address: &str,
        room_id: &str,
    ) -> reqwest::Result<Value> {
        let sender = self.matrix_client.get_user_id().await.unwrap_or_default();

        let body = serde_json::json!({
            "address": email_address,
            "room_id": room_id,
            "medium": "email",
            "sender": sender,
        });

        let mut qs = Vec::new();
        if let Some(brand) = &self.brand {
            qs.push(("brand", brand.as_str()));
        }

        let qs_slice = if qs.is_empty() {
            None
        } else {
            Some(qs.as_slice())
        };

        let resp = self
            .do_request(
                reqwest::Method::POST,
                "/_matrix/identity/v2/store-invite",
                qs_slice,
                Some(body),
            )
            .await?;

        resp.json().await
    }
}
