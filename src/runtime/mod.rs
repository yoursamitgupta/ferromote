pub mod guardrails;
pub mod inference;
pub mod memory;
pub mod schema_validate;
pub mod telemetry;

use std::time::Instant;

use crate::dsl::AgentSpec;
use crate::runtime::guardrails::{evaluate_guardrails, GuardrailOutcome};
use crate::runtime::inference::{run_inference, InferenceResult};
use crate::runtime::memory::{query_fts5, seed_default_support_kb, MemoryHit};
use crate::runtime::schema_validate::validate_output_json;
use crate::runtime::telemetry::{peak_rss_mb, TelemetryReport};

#[derive(Debug, Clone)]
pub struct ExecutionResult {
    pub guardrails: GuardrailOutcome,
    pub memory_hits: Vec<MemoryHit>,
    pub inference: Option<InferenceResult>,
    pub schema_valid: bool,
    pub telemetry: TelemetryReport,
}

pub fn execute_agent(spec: &AgentSpec, user_input: &str, cold_start_ms: f64) -> Result<ExecutionResult, String> {
    // 1. System-1 Deterministic Guardrails (<1ms)
    let t_guard = Instant::now();
    let guard_outcome = evaluate_guardrails(&spec.guardrails, user_input);
    let guard_ms = t_guard.elapsed().as_secs_f64() * 1000.0;

    if !guard_outcome.allowed {
        let telemetry = TelemetryReport {
            peak_rss_mb: peak_rss_mb(),
            cold_start_ms,
            guard_ms,
            memory_ms: 0.0,
            inference_ms: 0.0,
            total_ms: cold_start_ms + guard_ms,
        };
        return Ok(ExecutionResult {
            guardrails: guard_outcome,
            memory_hits: Vec::new(),
            inference: None,
            schema_valid: false,
            telemetry,
        });
    }

    // 2. Embedded SQLite + FTS5 Local Memory Retrieval
    let t_mem = Instant::now();
    let mut all_hits = Vec::new();
    for mem in &spec.memories {
        let _ = seed_default_support_kb(&mem.db_path, &mem.table);
        if let Ok(hits) = query_fts5(&mem.db_path, &mem.table, &guard_outcome.sanitized_input, mem.top_k) {
            all_hits.extend(hits);
        }
    }
    let memory_ms = t_mem.elapsed().as_secs_f64() * 1000.0;

    // 3. Local Inference (mmap GGUF / Loopback Ollama / Offline Mock)
    let t_inf = Instant::now();
    let inf = run_inference(spec, &guard_outcome.sanitized_input, &all_hits)?;
    let inference_ms = t_inf.elapsed().as_secs_f64() * 1000.0;

    // 4. Grammar-Constrained Output Verification
    let schema_valid = match &spec.output_schema {
        Some(schema) => validate_output_json(schema, &inf.output_json).is_ok(),
        None => true,
    };

    let telemetry = TelemetryReport {
        peak_rss_mb: peak_rss_mb(),
        cold_start_ms,
        guard_ms,
        memory_ms,
        inference_ms,
        total_ms: cold_start_ms + guard_ms + memory_ms + inference_ms,
    };

    Ok(ExecutionResult {
        guardrails: guard_outcome,
        memory_hits: all_hits,
        inference: Some(inf),
        schema_valid,
        telemetry,
    })
}
