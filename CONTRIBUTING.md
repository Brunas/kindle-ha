# Contributing

Reports from other Kindles are the most useful contribution: model, firmware, jailbreak, what worked and what broke.
Open an issue or a discussion.

For code:

- Read [AGENTS.md](AGENTS.md) first (conventions, traps). Everything is in English; on-screen texts go in each app's
  `texts.rs`, in every language; nothing specific to one home goes in code.
- Run the checks before a pull request: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo test --workspace` (or the Docker one-liner in AGENTS.md §2).
- Anything that changes the screen: attach a preview (`tools/preview.sh <app>`), and say on which device you tried it.
- Keep the code compatible with Rust 1.78 (the Kindle builds use Alpine 3.20).
