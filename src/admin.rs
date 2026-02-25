use async_trait::async_trait;
use reqwest::Method;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::client::MatrixClient;

#[async_trait]
pub trait AdminApis: Send + Sync {
    async fn get_user(&self, user_id: &str) -> anyhow::Result<Value>;
    async fn deactivate_user(&self, user_id: &str) -> anyhow::Result<()>;
    async fn reset_password(&self, user_id: &str, password: &str) -> anyhow::Result<()>;
    async fn list_users(&self, from: Option<&str>, limit: Option<u64>) -> anyhow::Result<UserListResponse>;
    async fn list_rooms(&self, from: Option<&str>, limit: Option<u64>) -> anyhow::Result<RoomListResponse>;
    async fn delete_room(&self, room_id: &str) -> anyhow::Result<()>;
}

#[async_trait]
pub trait UnstableApis: Send + Sync {
    async fn unstable_get(&self, path: &str) -> anyhow::Result<Value>;
}

#[async_trait]
pub trait AppserviceApis: Send + Sync {
    async fn ping(&self, transaction_id: &str) -> anyhow::Result<()>;
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserListResponse {
    pub users: Vec<UserInfo>,
    pub next_token: Option<String>,
    pub total: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserInfo {
    pub name: String,
    #[serde(default)]
    pub displayname: Option<String>,
    #[serde(default)]
    pub avatar_url: Option<String>,
    #[serde(default)]
    pub admin: Option<bool>,
    #[serde(default)]
    pub deactivated: Option<bool>,
    #[serde(default)]
    pub user_type: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoomListResponse {
    pub rooms: Vec<RoomInfo>,
    pub next_batch: Option<String>,
    pub total_rooms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoomInfo {
    pub room_id: String,
    pub name: Option<String>,
    pub canonical_alias: Option<String>,
    pub joined_members: Option<u64>,
    pub joined_local_members: Option<u64>,
    pub version: Option<String>,
    pub creator: Option<String>,
    pub encryption: Option<String>,
    pub federatable: Option<bool>,
    pub public: Option<bool>,
    pub join_rules: Option<String>,
    pub guest_access: Option<String>,
    pub history_visibility: Option<String>,
    pub state_events: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerStatsResponse {
    pub total_users: Option<u64>,
    pub total_nonbridged_users: Option<u64>,
    pub total_room_count: Option<u64>,
    pub daily_active_users: Option<u64>,
    pub monthly_active_users: Option<u64>,
    #[serde(default)]
    pub r30_users: Option<u64>,
    #[serde(default)]
    pub r30v2_users: Option<u64>,
}

#[derive(Clone)]
pub struct SynapseAdminApis {
    client: MatrixClient,
}

impl SynapseAdminApis {
    pub fn new(client: MatrixClient) -> Self {
        Self { client }
    }

    pub async fn get_room_members(&self, room_id: &str) -> anyhow::Result<Value> {
        let encoded = encode_path(room_id);
        let endpoint = format!("/_synapse/admin/v1/rooms/{encoded}/members");
        self.client.raw_json(Method::GET, &endpoint, None).await
    }

    pub async fn get_room_state(&self, room_id: &str) -> anyhow::Result<Value> {
        let encoded = encode_path(room_id);
        let endpoint = format!("/_synapse/admin/v1/rooms/{encoded}/state");
        self.client.raw_json(Method::GET, &endpoint, None).await
    }

    pub async fn make_room_admin(&self, room_id: &str, user_id: Option<&str>) -> anyhow::Result<()> {
        let encoded = encode_path(room_id);
        let endpoint = format!("/_synapse/admin/v1/rooms/{encoded}/make_room_admin");
        let body = if let Some(uid) = user_id {
            json!({ "user_id": uid })
        } else {
            json!({})
        };
        self.client.raw_json(Method::POST, &endpoint, Some(body)).await?;
        Ok(())
    }

    pub async fn get_server_stats(&self) -> anyhow::Result<ServerStatsResponse> {
        let response = self
            .client
            .raw_json(Method::GET, "/_synapse/admin/v1/statistics", None)
            .await?;
        serde_json::from_value(response).map_err(Into::into)
    }

    pub async fn get_room_details(&self, room_id: &str) -> anyhow::Result<Value> {
        let encoded = encode_path(room_id);
        let endpoint = format!("/_synapse/admin/v1/rooms/{encoded}");
        self.client.raw_json(Method::GET, &endpoint, None).await
    }

    pub async fn delete_room(
        &self,
        room_id: &str,
        purge: bool,
        force_purge: bool,
        block: bool,
    ) -> anyhow::Result<String> {
        let encoded = encode_path(room_id);
        let endpoint = format!("/_synapse/admin/v2/rooms/{encoded}/delete");
        let body = json!({
            "purge": purge,
            "force_purge": force_purge,
            "block": block,
        });
        let response = self.client.raw_json(Method::POST, &endpoint, Some(body)).await?;
        response
            .get("delete_id")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned)
            .ok_or_else(|| anyhow::anyhow!("missing delete_id in response"))
    }

    pub async fn get_delete_room_status(&self, delete_id: &str) -> anyhow::Result<Value> {
        let encoded = encode_path(delete_id);
        let endpoint = format!("/_synapse/admin/v2/rooms/delete/{encoded}/status");
        self.client.raw_json(Method::GET, &endpoint, None).await
    }

    pub async fn get_user_media(&self, user_id: &str, limit: Option<u64>, from: Option<&str>) -> anyhow::Result<Value> {
        let encoded = encode_path(user_id);
        let mut endpoint = format!("/_synapse/admin/v1/users/{encoded}/media");
        let mut params = Vec::new();
        if let Some(l) = limit {
            params.push(format!("limit={}", l));
        }
        if let Some(f) = from {
            params.push(format!("from={}", f));
        }
        if !params.is_empty() {
            endpoint.push('?');
            endpoint.push_str(&params.join("&"));
        }
        self.client.raw_json(Method::GET, &endpoint, None).await
    }

    pub async fn get_user_joined_rooms(&self, user_id: &str) -> anyhow::Result<Value> {
        let encoded = encode_path(user_id);
        let endpoint = format!("/_synapse/admin/v1/users/{encoded}/joined_rooms");
        self.client.raw_json(Method::GET, &endpoint, None).await
    }

    pub async fn shadow_ban(&self, user_id: &str) -> anyhow::Result<()> {
        let encoded = encode_path(user_id);
        let endpoint = format!("/_synapse/admin/v1/users/{encoded}/shadow_ban");
        self.client.raw_json(Method::POST, &endpoint, Some(json!({}))).await?;
        Ok(())
    }

    pub async fn unshadow_ban(&self, user_id: &str) -> anyhow::Result<()> {
        let encoded = encode_path(user_id);
        let endpoint = format!("/_synapse/admin/v1/users/{encoded}/shadow_ban/unban");
        self.client.raw_json(Method::POST, &endpoint, Some(json!({}))).await?;
        Ok(())
    }

    pub async fn get_server_version(&self) -> anyhow::Result<Value> {
        self.client.raw_json(Method::GET, "/_synapse/admin/v1/server_version", None).await
    }

    pub async fn purge_history(
        &self,
        room_id: &str,
        purge_up_to_ts: Option<u64>,
        delete_local_events: bool,
    ) -> anyhow::Result<String> {
        let encoded = encode_path(room_id);
        let endpoint = format!("/_synapse/admin/v1/purge_history/{encoded}");
        let mut body = json!({ "delete_local_events": delete_local_events });
        if let Some(ts) = purge_up_to_ts {
            body["purge_up_to_ts"] = json!(ts);
        }
        let response = self.client.raw_json(Method::POST, &endpoint, Some(body)).await?;
        response
            .get("purge_id")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned)
            .ok_or_else(|| anyhow::anyhow!("missing purge_id in response"))
    }

    pub async fn get_purge_status(&self, purge_id: &str) -> anyhow::Result<Value> {
        let encoded = encode_path(purge_id);
        let endpoint = format!("/_synapse/admin/v1/purge_history_status/{encoded}");
        self.client.raw_json(Method::GET, &endpoint, None).await
    }
}

#[async_trait]
impl AdminApis for SynapseAdminApis {
    async fn get_user(&self, user_id: &str) -> anyhow::Result<Value> {
        let encoded = encode_path(user_id);
        let endpoint = format!("/_synapse/admin/v2/users/{encoded}");
        self.client.raw_json(Method::GET, &endpoint, None).await
    }

    async fn deactivate_user(&self, user_id: &str) -> anyhow::Result<()> {
        let encoded = encode_path(user_id);
        let endpoint = format!("/_synapse/admin/v1/deactivate/{encoded}");
        self.client
            .raw_json(
                Method::POST,
                &endpoint,
                Some(json!({
                    "erase": false
                })),
            )
            .await?;
        Ok(())
    }

    async fn reset_password(&self, user_id: &str, password: &str) -> anyhow::Result<()> {
        let encoded = encode_path(user_id);
        let endpoint = format!("/_synapse/admin/v1/reset_password/{encoded}");
        self.client
            .raw_json(
                Method::POST,
                &endpoint,
                Some(json!({
                    "new_password": password,
                    "logout_devices": true,
                })),
            )
            .await?;
        Ok(())
    }

    async fn list_users(&self, from: Option<&str>, limit: Option<u64>) -> anyhow::Result<UserListResponse> {
        let mut endpoint = "/_synapse/admin/v2/users".to_string();
        let mut params = Vec::new();
        if let Some(f) = from {
            params.push(format!("from={}", f));
        }
        if let Some(l) = limit {
            params.push(format!("limit={}", l));
        }
        if !params.is_empty() {
            endpoint.push('?');
            endpoint.push_str(&params.join("&"));
        }
        let response = self.client.raw_json(Method::GET, &endpoint, None).await?;
        serde_json::from_value(response).map_err(Into::into)
    }

    async fn list_rooms(&self, from: Option<&str>, limit: Option<u64>) -> anyhow::Result<RoomListResponse> {
        let mut endpoint = "/_synapse/admin/v1/rooms".to_string();
        let mut params = Vec::new();
        if let Some(f) = from {
            params.push(format!("from={}", f));
        }
        if let Some(l) = limit {
            params.push(format!("limit={}", l));
        }
        if !params.is_empty() {
            endpoint.push('?');
            endpoint.push_str(&params.join("&"));
        }
        let response = self.client.raw_json(Method::GET, &endpoint, None).await?;
        serde_json::from_value(response).map_err(Into::into)
    }

    async fn delete_room(&self, room_id: &str) -> anyhow::Result<()> {
        let encoded = encode_path(room_id);
        let endpoint = format!("/_synapse/admin/v2/rooms/{encoded}/delete");
        self.client
            .raw_json(
                Method::POST,
                &endpoint,
                Some(json!({
                    "purge": true,
                    "force_purge": false,
                    "block": false,
                })),
            )
            .await?;
        Ok(())
    }
}

#[async_trait]
impl UnstableApis for SynapseAdminApis {
    async fn unstable_get(&self, path: &str) -> anyhow::Result<Value> {
        let endpoint = format!("/_matrix/client/unstable/{path}");
        self.client.raw_json(Method::GET, &endpoint, None).await
    }
}

#[async_trait]
impl AppserviceApis for SynapseAdminApis {
    async fn ping(&self, transaction_id: &str) -> anyhow::Result<()> {
        let endpoint = format!("/_matrix/app/v1/transactions/{transaction_id}");
        self.client.raw_json(Method::GET, &endpoint, None).await?;
        Ok(())
    }
}

fn encode_path(value: &str) -> String {
    percent_encoding::utf8_percent_encode(value, percent_encoding::NON_ALPHANUMERIC).to_string()
}
