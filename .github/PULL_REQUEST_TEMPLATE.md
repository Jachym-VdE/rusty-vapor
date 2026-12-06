## What this changes

<!-- What and why. Link the issue if there is one: "Fixes #123". -->

## Checklist

- [ ] `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings` are clean
- [ ] `cargo test --workspace` passes
- [ ] Ran the live tests (`cargo test --workspace -- --ignored`) if this touches networking, login or protocol code
- [ ] Added a line under "Unreleased" in `CHANGELOG.md` if users will notice the change
