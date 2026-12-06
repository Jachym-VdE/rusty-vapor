# rusty-vapor

A lightweight desktop client for the Steam network, written in Rust.

The goal is the same features as the official client with far less CPU and memory:
a native GPU-drawn UI (iced) and no embedded web browser.

> Not affiliated with or endorsed by Valve Corporation. "Steam" is a trademark of Valve.
> Third-party clients go against the letter of the Steam Subscriber Agreement:
> test with an account you can afford to lose.

## Status

Early. Working today:

- Connecting to Steam's CM servers over WebSocket, with heartbeats
- Login with password + Steam Guard (email or mobile code, mobile approval) or QR code
- Remembering the login in the OS keyring
- Desktop app (`cargo run -p app --release`): sign-in screens and a searchable game library

Next: caching the library between starts, then installing games.

## Layout

| Crate | What it does |
|---|---|
| `steam-proto` | Message types generated from the vendored `.proto` files |
| `steam-net` | Server discovery, packet framing, connection, request/response matching |
| `steam-auth` | Login flow and token storage |
| `steam-core` | Background client task (sign-in, reconnects), library loading, VDF parser |
| `app` | The iced desktop app (binary `rusty-vapor`) |

## Building and testing

Needs a recent stable Rust (edition 2024). No system `protoc` is required.

```sh
cargo test --workspace                 # offline tests
cargo test --workspace -- --ignored    # also the live tests against Steam (no account needed)
cargo run -p steam-auth --example login          # interactive login
cargo run -p steam-auth --example login -- --qr  # login by QR code
```

## License

Licensed under either of [Apache License 2.0](LICENSE-APACHE) or [MIT](LICENSE-MIT), at your option.

The vendored protobuf definitions in `crates/steam-proto/proto` come from
[SteamDatabase/Protobufs](https://github.com/SteamDatabase/Protobufs) and are public domain.
