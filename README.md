# FerroMote (`ferromote`)

**Compile declarative AI agents into 300 KB – 8 MB native binaries. Zero Python. Zero external crates. Zero egress.**

[![CI](https://github.com/yoursamitgupta/ferromote/actions/workflows/ci.yml/badge.svg)](https://github.com/yoursamitgupta/ferromote/actions/workflows/ci.yml)
[![Security Audit](https://github.com/yoursamitgupta/ferromote/actions/workflows/security.yml/badge.svg)](https://github.com/yoursamitgupta/ferromote/actions/workflows/security.yml)
[![License: Apache-2.0](https://img.shields.io/badge/License-Apache_2.0-blue.svg)](LICENSE)
[![Dependencies: Zero](https://img.shields.io/badge/Rust_Crates-0_External-brightgreen.svg)](Cargo.toml)
[![Open in GitHub Codespaces](https://github.com/codespaces/badge.svg)](https://codespaces.new/yoursamitgupta/ferromote?quickstart=1)

---

## The Problem

Shipping an AI agent to an edge device, kiosk, laptop, or mobile app today usually means packing a 1.5 GB Python virtual environment, praying nobody breaks a transitive wheel, waiting 4 seconds for cold start, and hoping your prompt doesn't return broken JSON at 2 AM.

And if you're in a regulated or air-gapped environment? One stray cloud SDK call in a dependency tree is an instant InfoSec incident.

## The Solution

**FerroMote** is a declarative `.agent` DSL and Ahead-of-Time (AOT) Rust compiler built with **zero external crates** (pure Rust `std` + direct POSIX/`libsqlite3` FFI). It type-checks your model endpoints, token budgets, guardrails, SQLite FTS5 memory, and output schemas at compile time—enforcing loopback-only zero-egress URLs—and compiles straight into a tiny native binary, Android ARM64 `.so` + Kotlin JNI bridge, or iOS ARM64 `.a` + Swift wrapper.

---

## Try It in 1 Click or 1 Command

**In your browser (zero local setup):** click **Open in GitHub Codespaces** above, then run `cargo run -- demo`.

**On your machine (macOS / Linux with Rust):**
```bash
git clone https://github.com/yoursamitgupta/ferromote.git && cd ferromote && cargo run -- demo
```

Or install the `ferromote` CLI globally:
```bash
cargo install --git https://github.com/yoursamitgupta/ferromote.git
ferromote demo
```

---

## Real Measured Footprint (Apple Silicon / Linux)

Measured directly via `ferromote demo` and [benchmarks/compare_footprint.py](benchmarks/compare_footprint.py):

| Metric | Typical Python Agent Stack | FerroMote AOT Binary (Measured) |
| :--- | :--- | :--- |
| **Distributable Size** | 650 MB – 2.5 GB (venv + wheels) | **0.30 MB** (312 KB stripped) |
| **Runtime Peak RSS** | ~1,800 MB (Python + Torch/Pydantic) | **3.41 MB** (**99.8% reduction**) |
| **Cold-Start Latency** | 2,500 – 6,000 ms | **0.15 ms** |
| **System-1 Guardrails (PII / SQLi)** | 15 – 80 ms | **0.05 – 0.12 ms** (SQLi blocked in **0.006 ms**) |
| **Malformed JSON Retries** | Common (wasted tokens) | **0** (compiled GBNF grammar) |
| **Python / Cloud Dependencies** | Required | **Zero** (loopback-only, offline-first) |

---

## Build Your Own Edge Agent in 3 Steps

### Step 1: Write a tiny `.agent` file (`my_agent.agent`)
```text
agent order_bot {
    model {
        provider: "ollama"                                      // "gguf", "ollama", or "mock"
        name: "qwen2.5:3b"
        endpoint: "http://127.0.0.1:11434/v1/chat/completions"  // loopback-only enforced at compile time
        context_size: 4096
        backend: "metal"                                        // "metal", "vulkan", or "cpu"
        mmap: true
    }

    guardrails {
        redact_pii: ["email", "ssn", "phone", "credit_card"]
        block_sqli: true
        max_input_tokens: 1024
        max_output_tokens: 512
    }

    memory kb {
        engine: "sqlite_fts5"
        db_path: "./data/kb.db"
        table: "articles_fts"
        top_k: 3
    }

    output_schema Reply {
        intent: enum("order_status", "warranty", "escalate")
        confidence: float @range(0.0, 1.0)
        summary: string @max_len(280)
        requires_human: bool
    }
}
```

### Step 2: Type-check & AOT-compile to a standalone binary
```bash
# Validate types, token budgets, schemas, and zero-egress URLs at compile time
ferromote check my_agent.agent

# Compile to a standalone native binary (no Rust or Python needed on target machine)
ferromote build my_agent.agent --target native
```

### Step 3: Run the compiled binary directly
```bash
./target/ferromote/order_bot_native/order_bot \
  --input "Hi, my email is alice@example.com — where is order ORD-4821?"
```

**Actual output:**
```json
{
  "intent": "order_status",
  "confidence": 0.94,
  "summary": "Processed offline via AOT binary (9us guard): Hi, my email is [REDACTED_EMAIL] — where is order ORD-4821?",
  "requires_human": false
}
```

---

## Run with Full Telemetry or Ship to Mobile (iOS / Android)

Inspect every microsecond locally, or cross-emit mobile C-ABI targets with generated Kotlin/Swift bindings:

```bash
# Run directly with Peak RSS & stage-by-stage latency telemetry
ferromote run examples/support.agent --input "Check warranty for serial SN-9001"

# Emit Android ARM64 C-ABI cdylib + Kotlin JNI bridge
ferromote build examples/support.agent --target android-arm64

# Emit iOS ARM64 C-ABI staticlib + ferromote.h + Swift wrapper
ferromote build examples/support.agent --target ios-arm64
```

<details>
<summary><strong>Sample Telemetry Output (click to expand)</strong></summary>

```text
┌────────────────────────────────────────────────────┐
│      FerroMote Resource & Latency Telemetry        │
├────────────────────────────────┬───────────────────┤
│ Peak RSS Memory                │           3.41 MB │
│ Cold-Start Overhead            │          0.153 ms │
│ System-1 Guardrails (<1ms)     │          0.116 ms │
│ SQLite FTS5 Memory Lookup      │          2.274 ms │
│ Local Inference + Schema Check │          0.046 ms │
├────────────────────────────────┼───────────────────┤
│ End-to-End Execution Time      │          2.589 ms │
└────────────────────────────────┴───────────────────┘
```
</details>

---

## How It Works

```text
.agent DSL ──▶ Type-Checker (Zero-Egress + Budgets) ──▶ AOT Rust + GBNF Codegen
                                                              │
               ┌──────────────────────────────────────────────┼──────────────────────────────┐
               ▼                                              ▼                              ▼
      Native Binary (0.3 MB)                       Android ARM64 (.so + JNI)      iOS ARM64 (.a + Swift)
```

- [ARCHITECTURE.md](ARCHITECTURE.md) — Compiler pipeline & Mermaid architecture diagram
- [SECURITY.md](SECURITY.md) — Zero-egress threat model & System-1 guardrail guarantees
- [CONTRIBUTING.md](CONTRIBUTING.md) — How to contribute & run local checks
- [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) — Community standards
- [docs/LAUNCH_BLOG_DRAFT.md](docs/LAUNCH_BLOG_DRAFT.md) — *"Rethinking Edge AI: Compiling Declarative Agents into 8 MB Native Binaries Without Python"*

## License

Licensed under the **Apache License, Version 2.0**. Copyright 2026 Amit Kumar Gupta. See [LICENSE](LICENSE).
