use laravel::config::Env;
use laravel::http::client;
use laravel::testing::prelude::*;
use laravel_rust_klaviyo::{Klaviyo, KlaviyoConfig, KlaviyoError};
use serde_json::{Value, json};

fn klaviyo() -> Klaviyo {
    Klaviyo::new(KlaviyoConfig {
        api_key: "pk_x".into(),
        ..KlaviyoConfig::default()
    })
}

fn app() -> Application {
    Application::configure()
        .replace_env(Env::default())
        .create()
}

#[tokio::test]
async fn calls_the_api() {
    app()
        .scope(async || {
            let http = client::fake().with("*", json!({ "data": { "id": "01H" } }));
            let klaviyo = klaviyo();
            klaviyo
                .profiles()
                .list(&[("filter", "equals(email,\"ann@acme.com\")".into())])
                .await?;
            klaviyo.remove_profiles_from_list("L1", &["P1", "P2"]).await?;
            klaviyo
                .create_event("Placed Order", "ann@acme.com", json!({ "order_id": "42" }), Some(99.9))
                .await?;

            let sent = http.sent();
            assert_eq!(
                sent[0].url(),
                "https://a.klaviyo.com/api/profiles/?filter=equals%28email%2C%22ann%40acme.com%22%29"
            );
            assert_eq!(sent[0].header("authorization"), Some("Klaviyo-API-Key pk_x"));
            assert_eq!(sent[0].header("revision"), Some("2024-10-15"));
            assert_eq!(sent[1].method(), "DELETE");
            assert_eq!(
                sent[1].json::<Value>().unwrap(),
                json!({ "data": [{ "type": "profile", "id": "P1" }, { "type": "profile", "id": "P2" }] })
            );
            let event: Value = sent[2].json().unwrap();
            let attributes = &event["data"]["attributes"];
            assert_eq!(attributes["metric"]["data"]["attributes"]["name"], "Placed Order");
            assert_eq!(attributes["properties"], json!({ "order_id": "42", "value": 99.9 }));
            assert!(attributes["time"].as_str().unwrap().ends_with('Z'));
            Ok::<(), laravel::Error>(())
        })
        .await
        .unwrap();
}

#[tokio::test]
async fn reports_errors() {
    app()
        .scope(async || {
            let _http = client::fake().with(
                "*",
                client::response().status(400).json(
                    json!({ "errors": [{ "code": "invalid", "detail": "Invalid email address" }] }),
                ),
            );
            match klaviyo().create_profile(json!({ "email": "x" })).await {
                Err(KlaviyoError::Api {
                    status, message, ..
                }) => {
                    assert_eq!(
                        (status, message.as_str()),
                        (400, "Klaviyo API error (400): Invalid email address")
                    );
                }
                other => panic!("{other:?}"),
            }
            Ok::<(), laravel::Error>(())
        })
        .await
        .unwrap();
}
