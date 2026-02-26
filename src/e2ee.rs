use std::collections::HashMap;
use std::sync::Arc;

use async_trait::async_trait;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::RwLock;

use crate::client::MatrixClient;

/// Fallback encryption engine using XOR cipher
/// For production E2EE, use matrix-sdk directly
#[derive(Debug, Clone, Default)]
pub struct CryptoEngine {
    shared_secret: Arc<RwLock<Vec<u8>>>,
}

impl CryptoEngine {
    pub fn new(shared_secret: Vec<u8>) -> Self {
        Self {
            shared_secret: Arc::new(RwLock::new(shared_secret)),
        }
    }

    pub async fn encrypt(&self, plaintext: &[u8]) -> Vec<u8> {
        let key = self.shared_secret.read().await;
        xor_cipher(plaintext, &key)
    }

    pub async fn decrypt(&self, ciphertext: &[u8]) -> Vec<u8> {
        let key = self.shared_secret.read().await;
        xor_cipher(ciphertext, &key)
    }

    pub async fn encrypt_message(&self, plaintext: &str) -> String {
        STANDARD.encode(self.encrypt(plaintext.as_bytes()).await)
    }

    pub async fn decrypt_message(&self, ciphertext: &str) -> anyhow::Result<String> {
        let bytes = STANDARD.decode(ciphertext)?;
        let decrypted = self.decrypt(&bytes).await;
        Ok(String::from_utf8(decrypted)?)
    }
}

fn xor_cipher(data: &[u8], key: &[u8]) -> Vec<u8> {
    if key.is_empty() {
        return data.to_vec();
    }
    data.iter()
        .enumerate()
        .map(|(idx, byte)| byte ^ key[idx % key.len()])
        .collect()
}

#[derive(Clone)]
pub struct CryptoClient {
    engine: CryptoEngine,
    client: Option<MatrixClient>,
    device_id: Arc<RwLock<Option<String>>>,
}

impl CryptoClient {
    pub fn new(engine: CryptoEngine) -> Self {
        Self {
            engine,
            client: None,
            device_id: Arc::new(RwLock::new(None)),
        }
    }

    pub fn with_client(mut self, client: MatrixClient) -> Self {
        self.client = Some(client);
        self
    }

    pub async fn set_device_id(&self, device_id: impl Into<String>) {
        *self.device_id.write().await = Some(device_id.into());
    }

    pub async fn device_id(&self) -> Option<String> {
        self.device_id.read().await.clone()
    }

    pub async fn encrypt_message(&self, _room_id: &str, plaintext: &str) -> anyhow::Result<String> {
        Ok(self.engine.encrypt_message(plaintext).await)
    }

    pub async fn decrypt_message(
        &self,
        _room_id: &str,
        ciphertext: &Value,
    ) -> anyhow::Result<Value> {
        if let Some(str) = ciphertext.as_str() {
            let decrypted = self.engine.decrypt_message(str).await?;
            Ok(Value::String(decrypted))
        } else {
            Ok(ciphertext.clone())
        }
    }

    pub async fn is_room_encrypted(&self, room_id: &str) -> anyhow::Result<bool> {
        if let Some(client) = &self.client {
            let state = client
                .get_room_state_event(room_id, "m.room.encryption", "")
                .await;
            Ok(state.is_ok())
        } else {
            Ok(false)
        }
    }

    pub async fn get_encryption_info(
        &self,
        room_id: &str,
    ) -> anyhow::Result<Option<EncryptionInfo>> {
        if let Some(client) = &self.client {
            match client
                .get_room_state_event(room_id, "m.room.encryption", "")
                .await
            {
                Ok(value) => {
                    let info: EncryptionInfo = serde_json::from_value(value)?;
                    Ok(Some(info))
                }
                Err(_) => Ok(None),
            }
        } else {
            Ok(None)
        }
    }

    pub async fn trust_device(&self, _user_id: &str, _device_id: &str) -> anyhow::Result<()> {
        // Placeholder - real implementation needs matrix-sdk-crypto
        Ok(())
    }

    pub async fn untrust_device(&self, _user_id: &str, _device_id: &str) -> anyhow::Result<()> {
        // Placeholder - real implementation needs matrix-sdk-crypto
        Ok(())
    }

    pub async fn get_user_devices(&self, user_id: &str) -> anyhow::Result<Vec<DeviceInfo>> {
        if let Some(client) = &self.client {
            let response = client.get_user_devices(&[user_id]).await?;
            let devices = response
                .get("device_keys")
                .and_then(|d| d.get(user_id))
                .and_then(|d| d.as_object())
                .map(|obj| {
                    obj.iter()
                        .map(|(device_id, _)| DeviceInfo {
                            device_id: device_id.clone(),
                            display_name: None,
                            last_seen_ts: None,
                            trusted: false,
                        })
                        .collect()
                })
                .unwrap_or_default();
            Ok(devices)
        } else {
            Ok(Vec::new())
        }
    }

    pub async fn has_unverified_devices(&self, room_id: &str) -> anyhow::Result<bool> {
        if let Some(client) = &self.client {
            let members = client.get_joined_room_members(room_id).await?;
            for user_id in members {
                let devices = self.get_user_devices(&user_id).await?;
                if devices.iter().any(|d| !d.trusted) {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    pub async fn export_room_keys(&self, _passphrase: &str) -> anyhow::Result<Vec<u8>> {
        // Placeholder - real implementation needs matrix-sdk-crypto
        Ok(Vec::new())
    }

    pub async fn import_room_keys(
        &self,
        _encrypted_keys: &[u8],
        _passphrase: &str,
    ) -> anyhow::Result<RoomKeyImportResult> {
        // Placeholder - real implementation needs matrix-sdk-crypto
        Ok(RoomKeyImportResult {
            imported_count: 0,
            total_count: 0,
            keys: HashMap::new(),
        })
    }

    pub fn engine(&self) -> &CryptoEngine {
        &self.engine
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoomKeyImportResult {
    pub imported_count: usize,
    pub total_count: usize,
    pub keys: HashMap<String, HashMap<String, Vec<String>>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EncryptionInfo {
    pub algorithm: String,
    #[serde(default)]
    pub rotation_period_ms: Option<u64>,
    #[serde(default)]
    pub rotation_period_msgs: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceInfo {
    pub device_id: String,
    #[serde(default)]
    pub display_name: Option<String>,
    #[serde(default)]
    pub last_seen_ts: Option<u64>,
    #[serde(default)]
    pub trusted: bool,
}

#[async_trait]
pub trait ICryptoRoomInformation: Send + Sync {
    async fn is_room_encrypted(&self, room_id: &str) -> bool;
}

#[derive(Default, Clone)]
pub struct RoomTracker {
    rooms: Arc<RwLock<HashMap<String, bool>>>,
}

impl RoomTracker {
    pub fn new() -> Self {
        Self::default()
    }

    pub async fn set_encrypted(&self, room_id: &str, encrypted: bool) {
        self.rooms
            .write()
            .await
            .insert(room_id.to_owned(), encrypted);
    }
}

#[async_trait]
impl ICryptoRoomInformation for RoomTracker {
    async fn is_room_encrypted(&self, room_id: &str) -> bool {
        self.rooms
            .read()
            .await
            .get(room_id)
            .copied()
            .unwrap_or(false)
    }
}

pub mod decorators {
    use super::CryptoClient;

    pub async fn encrypt_before_send(
        crypto: &CryptoClient,
        room_id: &str,
        plaintext: &str,
        room_encrypted: bool,
    ) -> anyhow::Result<String> {
        if room_encrypted {
            crypto.encrypt_message(room_id, plaintext).await
        } else {
            Ok(plaintext.to_owned())
        }
    }
}

#[derive(Clone)]
pub struct UnstableApis {
    client: MatrixClient,
}

impl UnstableApis {
    pub fn new(client: MatrixClient) -> Self {
        Self { client }
    }

    pub async fn get_room_aliases(&self, room_id: &str) -> anyhow::Result<Vec<String>> {
        let encoded = crate::client::encode_path_component(room_id);
        let response = self
            .client
            .raw_json(
                reqwest::Method::GET,
                &format!("/_matrix/client/unstable/org.matrix.msc2432/rooms/{encoded}/aliases"),
                None,
            )
            .await?;
        Ok(response
            .get("aliases")
            .and_then(Value::as_array)
            .map(|aliases| {
                aliases
                    .iter()
                    .filter_map(|v| v.as_str().map(ToOwned::to_owned))
                    .collect()
            })
            .unwrap_or_default())
    }

    pub async fn add_reaction_to_event(
        &self,
        room_id: &str,
        event_id: &str,
        emoji: &str,
    ) -> anyhow::Result<String> {
        let content = serde_json::json!({
            "m.relates_to": {
                "event_id": event_id,
                "key": emoji,
                "rel_type": "m.annotation",
            },
        });
        self.client
            .send_raw_event(room_id, "m.reaction", &content, None)
            .await
    }

    pub async fn get_room_hierarchy(&self, room_id: &str) -> anyhow::Result<Value> {
        let encoded = crate::client::encode_path_component(room_id);
        self.client
            .raw_json(
                reqwest::Method::GET,
                &format!("/_matrix/client/unstable/org.matrix.msc3266/rooms/{encoded}/hierarchy"),
                None,
            )
            .await
    }

    pub async fn knock_room(
        &self,
        room_id_or_alias: &str,
        reason: Option<&str>,
    ) -> anyhow::Result<Value> {
        let encoded = crate::client::encode_path_component(room_id_or_alias);
        let body = reason
            .map(|r| serde_json::json!({ "reason": r }))
            .unwrap_or_default();
        self.client
            .raw_json(
                reqwest::Method::POST,
                &format!("/_matrix/client/unstable/knock/{encoded}"),
                Some(body),
            )
            .await
    }

    pub async fn get_threads(&self, room_id: &str, include: Option<&str>) -> anyhow::Result<Value> {
        let encoded = crate::client::encode_path_component(room_id);
        let mut endpoint =
            format!("/_matrix/client/unstable/org.matrix.msc3440/rooms/{encoded}/threads");
        if let Some(inc) = include {
            endpoint.push_str(&format!("?include={}", inc));
        }
        self.client
            .raw_json(reqwest::Method::GET, &endpoint, None)
            .await
    }

    pub async fn get_relations_for_event(
        &self,
        room_id: &str,
        event_id: &str,
        relation_type: Option<&str>,
        event_type: Option<&str>,
    ) -> anyhow::Result<Value> {
        let room_enc = crate::client::encode_path_component(room_id);
        let event_enc = crate::client::encode_path_component(event_id);

        let mut endpoint =
            format!("/_matrix/client/unstable/rooms/{room_enc}/relations/{event_enc}");
        if let Some(rel_type) = relation_type {
            endpoint.push('/');
            endpoint.push_str(&crate::client::encode_path_component(rel_type));
        }
        if let Some(kind) = event_type {
            endpoint.push('/');
            endpoint.push_str(&crate::client::encode_path_component(kind));
        }

        self.client
            .raw_json(reqwest::Method::GET, &endpoint, None)
            .await
    }

    pub async fn get_related_events(&self, room_id: &str, event_id: &str) -> anyhow::Result<Value> {
        let room_enc = crate::client::encode_path_component(room_id);
        let event_enc = crate::client::encode_path_component(event_id);
        self.client
            .raw_json(
                reqwest::Method::GET,
                &format!("/_matrix/client/unstable/org.matrix.msc2675/rooms/{room_enc}/relations/{event_enc}"),
                None,
            )
            .await
    }

    pub async fn space_summary(
        &self,
        room_id: &str,
        max_rooms_per_space: Option<u32>,
    ) -> anyhow::Result<Value> {
        let encoded = crate::client::encode_path_component(room_id);
        let mut endpoint =
            format!("/_matrix/client/unstable/org.matrix.msc2946/rooms/{encoded}/hierarchy");
        if let Some(max) = max_rooms_per_space {
            endpoint.push_str(&format!("?max_rooms_per_space={}", max));
        }
        self.client
            .raw_json(reqwest::Method::GET, &endpoint, None)
            .await
    }

    pub async fn get_media_info(
        &self,
        mxc_url: &str,
    ) -> anyhow::Result<crate::models::unstable::MSC2380MediaInfo> {
        let stripped = mxc_url
            .strip_prefix("mxc://")
            .or_else(|| mxc_url.strip_prefix("MXC://"))
            .ok_or_else(|| anyhow::anyhow!("'mxc_url' does not begin with mxc://"))?;
        let (domain, media_id) = stripped
            .split_once('/')
            .ok_or_else(|| anyhow::anyhow!("missing domain or media ID"))?;
        if domain.is_empty() || media_id.is_empty() {
            anyhow::bail!("missing domain or media ID");
        }

        let endpoint = format!(
            "/_matrix/media/unstable/info/{}/{}",
            crate::client::encode_path_component(domain),
            crate::client::encode_path_component(media_id)
        );
        let response = self
            .client
            .raw_json(reqwest::Method::GET, &endpoint, None)
            .await?;
        Ok(serde_json::from_value(response)?)
    }

    pub async fn get_media_config(&self) -> anyhow::Result<Value> {
        self.client
            .raw_json(reqwest::Method::GET, "/_matrix/media/unstable/config", None)
            .await
    }
}
