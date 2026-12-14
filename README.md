# FerroMote (`ferromote`)

**Declarative Edge AI Agent DSL & Ahead-of-Time (AOT) Rust Compiler**

Replace heavyweight Python agent frameworks (LangChain/LlamaIndex) with **ultra-lightweight, zero-interpreter native binaries** and **iOS/Android ARM64 FFI libraries** that start in milliseconds, enforce `<1ms` System-1 guardrails, query embedded SQLite FTS5 memory, and guarantee strict JSON schema outputs via compiled GBNF grammars.

## Why FerroMote?

| Metric | Typical Python Agent Stack | FerroMote AOT Native Binary |
| :--- | :--- | :--- |
| **Artifact / Bundle Size** | ~450 MB – 2.5 GB (venv + wheels) | **< 8 MB** (typically ~1–3 MB stripped) |
| **Runtime Overhead (RSS)** | ~1,800 MB (Python + Torch/Pydantic) | **~5 – 25 MB** (excluding `mmap` weights) |
| **Cold-Start Latency** | 2,500 – 6,000 ms | **< 15 ms** |
| **Pre-LLM Guardrails** | 15 – 80 ms (regex/Pydantic/LLM judge) | **< 1 ms** (compiled deterministic System-1) |
| **Malformed JSON Retries** | Common (wasted inference tokens) | **0** (AOT GBNF grammar-constrained output) |
| **External Dependencies** | Python 3.11+, pip, C extensions | **Zero** (single native binary / C-ABI lib) |

## Quickstart

```bash
# 1. Build FerroMote
cargo build --release

# 2. Run the built-in 60-second end-to-end demo
cargo run -- demo

# 3. Type-check a declarative .agent file
cargo run -- check examples/support.agent

# 4. AOT-compile to a standalone native binary (or android-arm64 / ios-arm64)
cargo run -- build examples/support.agent --target native
cargo run -- build examples/support.agent --target android-arm64
cargo run -- build examples/support.agent --target ios-arm64

# 5. Execute a workflow directly with Resource & Latency Telemetry
cargo run -- run examples/support.agent --input "Hi, my email is alice@example.com and I need status for order ORD-4821"
```

## Documentation

- [ARCHITECTURE.md](ARCHITECTURE.md) — Compiler pipeline, AOT lowering, and Mermaid system diagram
- [SECURITY.md](SECURITY.md) — Zero-egress edge threat model and System-1 guardrail guarantees
- [docs/LAUNCH_BLOG_DRAFT.md](docs/LAUNCH_BLOG_DRAFT.md) — *"Rethinking Edge AI: Compiling Declarative Agents into 8 MB Native Binaries Without Python"*
- [benchmarks/compare_footprint.py](benchmarks/compare_footprint.py) — Footprint & latency benchmark comparison script

## License

Licensed under the **Apache License, Version 2.0**. Copyright 2026 Amit Kumar Gupta. See [LICENSE](LICENSE).
