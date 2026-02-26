use matrix_bot_sdk::client::{MatrixAuth, MatrixClient};
use matrix_bot_sdk::models::events::EventKind;
use serde_json::json;
use url::Url;
use wiremock::matchers::{method, path, path_regex};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[tokio::test]
async fn send_message_hits_matrix_endpoint() {
    let server = MockServer::start().await;
    Mock::given(method("PUT"))
        .and(path_regex(
            r"^/_matrix/client/v3/rooms/.*!room%3Aexample\.org.*/send/m\.room\.message/.*$",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "event_id": "$ok"
        })))
        .mount(&server)
        .await;

    let client = MatrixClient::new(
        Url::parse(&server.uri()).expect("mock server url"),
        MatrixAuth::new("token"),
    );

    client
        .send_message("!room:example.org", "hello")
        .await
        .expect("send succeeds");
}

#[tokio::test]
async fn sync_once_parses_timeline_events() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/_matrix/client/v3/sync"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "next_batch": "s123",
            "rooms": {
                "join": {
                    "!room:example.org": {
                        "timeline": {
                            "events": [
                                {
                                    "event_id": "$e1",
                                    "type": "m.room.message",
                                    "sender": "@alice:example.org",
                                    "origin_server_ts": 1,
                                    "content": {
                                        "msgtype": "m.text",
                                        "body": "hello"
                                    }
                                }
                            ]
                        }
                    }
                }
            }
        })))
        .mount(&server)
        .await;

    let client = MatrixClient::new(
        Url::parse(&server.uri()).expect("mock server url"),
        MatrixAuth::new("token"),
    );

    let events = client.sync_once(None).await.expect("sync succeeds");
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].event.kind, EventKind::RoomMessage);
}
