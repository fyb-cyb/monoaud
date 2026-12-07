# Contributing

Thanks for helping! Quick start:

1. Install Rust (`rustup`), then `rustup target add wasm32-unknown-unknown` and `cargo install wasm-bindgen-cli`.
2. Read [AGENTS.md](AGENTS.md) — project map and hard rules (they apply to humans too).
3. Pick a task from [docs/TASKS.md](docs/TASKS.md) or an open issue.
4. Before opening a PR:
   ```sh
   cargo fmt --all
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   cargo xtask build   # then test manually via "Load unpacked"
   ```
5. Use [Conventional Commits](https://www.conventionalcommits.org/) (`feat(dsp): ...`).

By contributing, you agree that your contributions will be licensed under the [MIT License](LICENSE) (maintained by [@fyb-cyb](https://github.com/fyb-cyb)).
