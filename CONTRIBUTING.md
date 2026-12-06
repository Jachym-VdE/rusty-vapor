# Contributing to rusty-vapor

Thanks for your interest! Bug reports, fixes and features are all welcome.
For anything bigger than a small fix, open an issue first so we can agree on
the approach before you spend time on it.

## Getting started

You need Rust 1.90 or newer (`rust-version` in [`Cargo.toml`](Cargo.toml)).
No system `protoc` or other native libraries are required.

The minimum Rust version may go up in any release while the project is pre-1.0;
when it does, CHANGELOG.md says so.

```sh
cargo run -p app --release        # the desktop app
cargo test --workspace            # offline tests
```

Set `RUST_LOG` to see more, e.g. `RUST_LOG=steam_net=debug,steam_auth=debug`.

## Project layout

| Crate | What it does |
|---|---|
| `steam-proto` | Message types generated from the vendored `.proto` files |
| `steam-net` | Server discovery, packet framing, connection, request/response matching |
| `steam-auth` | Login flow and token storage |
| `steam-core` | Background client task (sign-in, reconnects), library loading, VDF parser |
| `app` | The iced desktop app (binary `rusty-vapor`) |

## Ground rules

- **Efficiency is the point.** The project exists to use less CPU and memory
  than the official client. Avoid busy loops and polling, unnecessary
  allocations in hot paths, and heavy dependencies. No embedded web engine.
- **The protocol code is our own.** Please don't add third-party Steam protocol
  crates (`steam-vent` and similar). Reading them, SteamKit or
  node-steam-user for reference is fine. The `.proto` schemas are vendored from
  SteamDatabase/Protobufs; see
  [`crates/steam-proto/proto/SOURCE.md`](crates/steam-proto/proto/SOURCE.md)
  for how to update them.
- **Never log secrets.** Passwords, refresh/access tokens, Steam Guard codes
  and machine auth data must not appear in logs, errors or panics.
- **Don't use "Steam" in product names.** Crate names that describe the
  protocol (like `steam-net`) are fine; the app itself is rusty-vapor.

## Out of scope

These won't be accepted, however they're implemented:

- Bypassing DRM, ownership or license checks, or family-sharing limits
- Anything that touches anti-cheat (VAC or others)
- Automation that abuses the network: mass account creation, spam, botting
  trades or the market, faking playtime or achievements

## Issues

Search the existing issues before opening a new one. If yours is already
there, add a 👍 reaction instead of a "+1" comment; reactions are how
popularity gets measured.

## Before you open a pull request

CI runs these, so running them locally saves a round trip:

```sh
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

### Live tests

Tests that talk to real Steam servers are `#[ignore]`d so the normal test run
works offline. They connect anonymously and need no account:

```sh
cargo test --workspace -- --ignored --nocapture
```

Run them if you touch networking, login or message handling. They also run
weekly in CI to catch changes on Valve's side.

### Testing with a real account

`cargo run -p steam-auth --example login` walks through a full interactive
login. Third-party clients go against the Steam Subscriber Agreement, so use an
account you can afford to lose, and never commit or paste its credentials.

## Commits and branches

Work on a short-lived branch (in your fork, or here for maintainers) and open
a pull request against `main`. Any branch name is fine.

Pull requests are squash-merged, so each one lands as a single commit titled
after the PR. Write the **PR title** as `area: summary`, where the area is the
crate or part of the repo you changed and the summary is imperative and
lowercase:

```
steam-net: reconnect after heartbeat timeout
steam-auth: support QR login refresh
app: show install size in the library
ci: cache cargo registry on Windows
docs: explain live tests
```

Commits inside your branch can be messy; they disappear in the squash.

## Changelog

If users will notice your change, add a line under "Unreleased" in
[`CHANGELOG.md`](CHANGELOG.md).

## License

Unless you explicitly state otherwise, any contribution intentionally submitted
for inclusion in this project by you, as defined in the Apache-2.0 license,
shall be dual licensed as below, without any additional terms or conditions:
[Apache License 2.0](LICENSE-APACHE) or [MIT](LICENSE-MIT), at your option.
