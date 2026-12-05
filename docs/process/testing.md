# Testing

Testing strategy: exact and statistical parity with the Android reference, property and scenario tests.

> Status: draft. Written: continuous integration. To come: parity, property and scenario tests.

## Continuous integration

`.github/workflows/ci.yml` runs on every push to `main` and every pull request against it:

| Step | Command |
| --- | --- |
| Formatting | `cargo fmt --all --check` |
| Lints, warnings denied | `cargo clippy --workspace --all-targets -- -D warnings` |
| Tests | `cargo test --workspace` |
| Build without default features | `cargo build -p if-content --no-default-features` |

The tests include `embedded_content_validates`, which requires `Content::embedded().validate().is_clean()`: the
shipped base content has neither validation errors nor warnings. Run the same four commands locally before
opening a pull request.
