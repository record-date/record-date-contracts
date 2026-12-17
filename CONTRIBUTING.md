# Contributing

1. Pick an issue ([docs/wave-issues.md](docs/wave-issues.md) lists the starter backlog) and say you are on it.
2. Branch from `main`; keep changes focused.
3. Run the checks:

   ```sh
   cargo fmt --all --check
   cargo clippy --all-targets -- -D warnings
   cargo test
   stellar contract build
   cargo test --release -p record-date-distribution --test wasm -- --ignored
   ```

4. Use [Conventional Commits](https://www.conventionalcommits.org) and put `Closes #<issue>` in the
   pull request so Wave points are tracked.

Changing the leaf or action-id encoding breaks the SDK: update `vectors/vectors.json` here and in
record-date-sdk together. Testnet and local networks only; never commit keys or `.env` files.
