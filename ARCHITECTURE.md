# FerroMote Architecture

FerroMote compiles declarative `.agent` specifications ahead of time (AOT) into self-contained, zero-interpreter Rust binaries and mobile ARM64 FFI libraries.

## Compilation & Execution Pipeline

```mermaid
flowchart TD
    DSL[".agent DSL File<br/>(model, guardrails, memory, tools, schema)"]
    LEX["Lexer & Recursive-Descent Parser<br/>(src/dsl/lexer.rs, parser.rs)"]
    TC["Compile-Time Type Checker<br/>(src/dsl/typecheck.rs)<br/>Zero-egress, tool signatures, schema bounds"]
    GBNF["GBNF & JSON Schema Compiler<br/>(src/codegen/gbnf.rs)"]
    EMIT["AOT Rust Code Emitter<br/>(src/codegen/rust_emitter.rs)<br/>Fixed buffers + static guardrail tables"]

    DSL --> LEX --> TC
    TC --> GBNF
    TC --> EMIT
    GBNF --> EMIT

    EMIT -->|"--target native"| NATIVE["Native Standalone Binary<br/>(macOS / Linux x86_64 & ARM64)<br/>~1-8 MB stripped"]
    EMIT -->|"--target android-arm64"| ANDROID["Android ARM64 cdylib (.so)<br/>+ JNI C-ABI Header"]
    EMIT -->|"--target ios-arm64"| IOS["iOS ARM64 staticlib (.a)<br/>+ ferromote.h + Swift Wrapper"]

    subgraph Runtime["Zero-Overhead Edge Execution Pipeline"]
        direction LR
        IN["User Input"] --> G1["System-1 Guardrails<br/>(<1ms PII / SQLi / Budget)"]
        G1 -->|"Blocked"| REJ["Immediate Reject<br/>(0 LLM cycles)"]
        G1 -->|"Sanitized"| MEM["SQLite + FTS5<br/>Local KB Retrieval"]
        MEM --> INF["Local Inference<br/>(mmap GGUF / Loopback Ollama)"]
        INF --> VAL["Grammar-Constrained<br/>JSON Schema Output"]
        VAL --> TEL["Telemetry Report<br/>(Peak RSS, Cold-Start, Latencies)"]
    end

    NATIVE --> Runtime
```

## Core Design Principles

1. **Ahead-of-Time Verification**: Tool signatures, memory bindings, zero-egress URLs, and output schema constraints (`@range`, `@max_len`, `enum`) are validated at compile time (`ferromote check`), eliminating runtime configuration crashes.
2. **System-1 Before System-2**: Deterministic Rust filters redact PII and reject SQLi/prompt-injection/over-budget inputs in microseconds before allocating inference context.
3. **Grammar-Constrained Decoding**: The `output_schema` block compiles into a static GBNF grammar and JSON Schema embedded directly in the binary so `llama.cpp` / Ollama emits valid JSON on the first pass with zero retry loops.
4. **Fixed-Buffer & `mmap` Memory Discipline**: Prompt assembly respects compile-time token/byte caps derived from the DSL, and GGUF weights are mapped read-only via `mmap` rather than copied into heap RAM.
5. **Cross-Platform Mobile ARM64 FFI**: Both `android-arm64` and `ios-arm64` targets emit C-ABI entrypoints (`ferromote_run_agent`, `ferromote_free_string`) with generated headers/wrappers for JNI and Swift integration.
