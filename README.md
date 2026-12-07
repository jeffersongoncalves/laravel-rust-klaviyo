![Laravel Rust Klaviyo](banners/laravel-rust-klaviyo.png)

# Laravel Rust Klaviyo

[![Release](https://img.shields.io/github/v/release/jeffersongoncalves/laravel-rust-klaviyo?style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-klaviyo/releases)
[![Tests](https://img.shields.io/github/actions/workflow/status/jeffersongoncalves/laravel-rust-klaviyo/tests.yml?branch=main&label=tests&style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-klaviyo/actions/workflows/tests.yml)
[![License](https://img.shields.io/github/license/jeffersongoncalves/laravel-rust-klaviyo?style=flat-square)](LICENSE.md)

[Klaviyo](https://www.klaviyo.com/) API client for [Laravel for Rust](https://laravel.com/rust): profiles, lists and list membership, events, campaigns, flows, metrics, segments and templates. Sends the `revision` header Klaviyo's JSON:API needs.

Rust port of [jeffersongoncalves/laravel-klaviyo](https://github.com/jeffersongoncalves/laravel-klaviyo). Collections share one `Resource` type (`list`, `get`); writes sit on the client.

> Laravel for Rust is in beta (0.x). This crate follows it and may break with it until 1.0.

## Installation

```toml
[dependencies]
laravel-rust-klaviyo = { git = "https://github.com/jeffersongoncalves/laravel-rust-klaviyo" }
```

```rust
providers.add(laravel_rust_klaviyo::KlaviyoServiceProvider);
```

| Env | Default | |
|---|---|---|
| `KLAVIYO_API_KEY` | empty | Private API key (`Klaviyo-API-Key` auth) |
| `KLAVIYO_API_REVISION` | `2024-10-15` | `revision` header |
| `KLAVIYO_BASE_URL` | `https://a.klaviyo.com/api` | |

## Usage

```rust
use laravel::container::Inject;
use laravel_rust_klaviyo::Klaviyo;
use serde_json::json;

async fn order_placed(klaviyo: Inject<Klaviyo>) -> laravel::Result<()> {
    let profile = klaviyo.create_profile(json!({ "email": "ann@acme.com", "first_name": "Ann" })).await?;
    let id = profile["data"]["id"].as_str().unwrap_or_default();
    klaviyo.add_profiles_to_list("LIST_ID", &[id]).await?;
    klaviyo
        .create_event("Placed Order", "ann@acme.com", json!({ "order_id": "42" }), Some(99.90))
        .await?;
    let found = klaviyo.profiles().list(&[("filter", r#"equals(email,"ann@acme.com")"#.into())]).await?;
    Ok(())
}
```

| Call | |
|---|---|
| `profiles()`, `lists()`, `events()`, `campaigns()`, `flows()`, `metrics()`, `segments()`, `templates()` | `list(query)`, `get(id)` |
| `create_profile(attrs)`, `update_profile(id, attrs)` | |
| `create_list(name)`, `delete_list(id)`, `add_profiles_to_list(list, ids)`, `remove_profiles_from_list(list, ids)` | |
| `create_event(metric, email, properties, value)` | timestamped now |
| `update_flow(id, status)` | `draft`, `manual`, `live` |

Every call returns the API's JSON as `serde_json::Value`; `request(method, path, query, body)` reaches any other endpoint.

## Errors

`Result<Value, KlaviyoError>`: `Api { status, message, body }` (message `Klaviyo API error (<status>): <detail>`), `Http(..)`.

## Testing

```bash
cargo test
```

## License

The MIT License (MIT). See [LICENSE](LICENSE.md).
