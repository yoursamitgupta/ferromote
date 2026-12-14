# Security Policy — Zero-Egress Edge Execution

## Threat Model & Architectural Guarantees

FerroMote (`ferromote`) is engineered for **Zero-Egress, Air-Gapped Edge AI** deployments (laptops, headless Linux appliances, industrial gateways, and iOS/Android ARM64 devices).

### 1. Zero-Egress Enforcement
- **Loopback-Only Endpoints**: When configured with an OpenAI-compatible local runtime (e.g. Ollama or `llama-server`), the FerroMote compile-time type-checker rejects non-loopback URLs by default. Only `127.0.0.1`, `localhost`, and `[::1]` are permitted.
- **Direct `mmap` Weight Loading**: Local `.gguf` models are mapped directly from disk via POSIX `mmap` with read-only (`PROT_READ | MAP_PRIVATE`) flags. No network socket is opened during `gguf` or `mock` execution.
- **No Telemetry Phone-Home**: All resource and latency telemetry (Peak RSS, Cold-Start, Guardrail, Memory, and Inference timings) is collected locally via OS syscalls (`getrusage`) and printed to stdout only.

### 2. Deterministic System-1 Guardrails (`<1ms` Pre-LLM)
Before any user payload reaches local memory retrieval or the LLM context window, FerroMote executes compiled, deterministic System-1 filters:
- **PII Redaction**: Emails, phone numbers, SSNs, and Luhn-like credit card patterns are redacted in-place (`[REDACTED_EMAIL]`, `[REDACTED_SSN]`, etc.) before touching SQLite or model inference.
- **SQL Injection & Prompt Injection Blocking**: Known SQLi payloads (`UNION SELECT`, `' OR '1'='1`, `; DROP TABLE`, etc.) and configured prompt-injection patterns are blocked with zero LLM cycles spent.
- **Hard Token & Byte Budgets**: Fixed-buffer input limits prevent memory exhaustion and context-stuffing DoS attacks on constrained edge devices.

### 3. Memory Safety & Supply-Chain Hardening
- **Zero Python / Zero Interpreter**: Eliminates Python runtime CVEs, `pickle` deserialization attacks, and transitive PyPI supply-chain exposure.
- **Zero External Rust Crates**: Core compiler and runtime rely solely on Rust `std` and audited OS FFI (`libsqlite3` + POSIX `mmap`/`getrusage`), minimizing the trusted computing base (TCB).
- **Parameterized SQLite FTS5 Queries**: User queries are sanitized before FTS5 `MATCH` execution, preventing query syntax injection.

## Reporting a Vulnerability

If you discover a security vulnerability in FerroMote:
1. **Do not** open a public GitHub issue with exploit details.
2. Email the maintainers privately or use GitHub Security Advisories with:
   - Affected version and target architecture (`native`, `android-arm64`, `ios-arm64`).
   - Minimal `.agent` file and input payload reproducing the issue.
   - Expected vs. actual security boundary behavior.
3. We target acknowledgment within 48 hours and a verified patch within 7 days for critical issues.
