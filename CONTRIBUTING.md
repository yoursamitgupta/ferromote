# Contributing to FerroMote

Thank you for your interest in contributing to **FerroMote (`ferromote`)**!

## Guiding Principles

1. **Zero-Bloat Footprint**: Core compiler and runtime crates should remain dependency-minimal (Rust `std` + audited OS FFI) so compiled edge binaries stay well under 8 MB.
2. **Zero-Egress by Default**: Never introduce telemetry phone-home, remote network calls, or non-loopback defaults.
3. **Compile-Time Safety First**: Prefer catching DSL, schema, tool, and budget errors in `ferromote check` over runtime failures.

## Local Development Workflow

```bash
# Run full unit & integration test suite
cargo test

# Run linter (zero warnings expected)
cargo clippy --all-targets

# Verify end-to-end 60-second demo
cargo run -- demo

# Check and build the example agent
cargo run -- check examples/support.agent
cargo run -- build examples/support.agent --target native
```

## Submitting a Pull Request

1. Fork the repository and create a topic branch (`git checkout -b feat/my-feature`).
2. Add unit/integration tests covering your change in `tests/` or module tests.
3. Ensure `cargo test` and `cargo clippy --all-targets` pass cleanly.
4. Follow the Pull Request template and keep commits focused and atomic.

## Licensing

By contributing to FerroMote, you agree that your contributions will be licensed under the [Apache License, Version 2.0](LICENSE).
