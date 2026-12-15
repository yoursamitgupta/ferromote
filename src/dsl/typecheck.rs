use std::collections::HashSet;
use std::fmt;

use crate::dsl::ast::*;
use crate::dsl::lexer::Span;

#[derive(Debug, Clone)]
pub struct TypeCheckError {
    pub message: String,
    pub span: Span,
}

impl fmt::Display for TypeCheckError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Type error at {}: {}", self.span, self.message)
    }
}

impl std::error::Error for TypeCheckError {}

#[derive(Debug, Clone)]
pub struct TypeCheckReport {
    pub agent_name: String,
    pub model_summary: String,
    pub guardrail_count: usize,
    pub memory_count: usize,
    pub tool_count: usize,
    pub schema_fields: usize,
}

pub fn typecheck_agent(spec: &AgentSpec) -> Result<TypeCheckReport, Vec<TypeCheckError>> {
    let mut errors = Vec::new();

    // 1. Validate model block
    let model = match &spec.model {
        Some(m) => m,
        None => {
            errors.push(TypeCheckError {
                message: "Missing required 'model { ... }' block".into(),
                span: spec.span,
            });
            return Err(errors);
        }
    };

    const VALID_PROVIDERS: &[&str] = &["gguf", "ollama", "localfoundry", "mock"];
    if !VALID_PROVIDERS.contains(&model.provider.as_str()) {
        errors.push(TypeCheckError {
            message: format!(
                "Unsupported model provider '{}'. Allowed: {}",
                model.provider,
                VALID_PROVIDERS.join(", ")
            ),
            span: model.span,
        });
    }

    const VALID_BACKENDS: &[&str] = &["metal", "vulkan", "cpu"];
    if !VALID_BACKENDS.contains(&model.backend.as_str()) {
        errors.push(TypeCheckError {
            message: format!(
                "Unsupported accelerator backend '{}'. Allowed: {}",
                model.backend,
                VALID_BACKENDS.join(", ")
            ),
            span: model.span,
        });
    }

    if model.context_size < 256 || model.context_size > 131_072 {
        errors.push(TypeCheckError {
            message: format!(
                "model.context_size ({}) must be between 256 and 131072",
                model.context_size
            ),
            span: model.span,
        });
    }

    if !(0.0..=2.0).contains(&model.temperature) {
        errors.push(TypeCheckError {
            message: format!(
                "model.temperature ({}) must be in [0.0, 2.0]",
                model.temperature
            ),
            span: model.span,
        });
    }

    if let Some(ref endpoint) = model.endpoint {
        if !is_loopback_endpoint(endpoint) {
            errors.push(TypeCheckError {
                message: format!(
                    "Zero-egress policy violation: model.endpoint '{}' must target loopback (127.0.0.1, localhost, or [::1])",
                    endpoint
                ),
                span: model.span,
            });
        }
    }

    if model.provider == "gguf" && model.path.is_none() {
        errors.push(TypeCheckError {
            message: "model.provider is 'gguf' but 'path' is not specified".into(),
            span: model.span,
        });
    }

    // 2. Validate guardrails
    let g_span = spec.guardrails.span.unwrap_or(spec.span);
    const VALID_PII: &[&str] = &["email", "phone", "ssn", "credit_card", "ip_address"];
    for cat in &spec.guardrails.redact_pii {
        if !VALID_PII.contains(&cat.as_str()) {
            errors.push(TypeCheckError {
                message: format!(
                    "Unknown PII category '{cat}'. Supported: {}",
                    VALID_PII.join(", ")
                ),
                span: g_span,
            });
        }
    }
    if spec.guardrails.max_input_tokens == 0 || spec.guardrails.max_output_tokens == 0 {
        errors.push(TypeCheckError {
            message: "guardrails.max_input_tokens and max_output_tokens must be > 0".into(),
            span: g_span,
        });
    }
    if spec.guardrails.max_input_tokens + spec.guardrails.max_output_tokens > model.context_size {
        errors.push(TypeCheckError {
            message: format!(
                "Token budget ({} input + {} output) exceeds model.context_size ({})",
                spec.guardrails.max_input_tokens,
                spec.guardrails.max_output_tokens,
                model.context_size
            ),
            span: g_span,
        });
    }

    // 3. Validate memory blocks
    let mut memory_names = HashSet::new();
    for mem in &spec.memories {
        if !memory_names.insert(mem.name.clone()) {
            errors.push(TypeCheckError {
                message: format!("Duplicate memory block '{}'", mem.name),
                span: mem.span,
            });
        }
        if mem.engine != "sqlite_fts5" {
            errors.push(TypeCheckError {
                message: format!(
                    "Unsupported memory engine '{}' (only 'sqlite_fts5' is supported)",
                    mem.engine
                ),
                span: mem.span,
            });
        }
        if mem.db_path.is_empty() || mem.table.is_empty() {
            errors.push(TypeCheckError {
                message: format!("Memory '{}' must declare non-empty db_path and table", mem.name),
                span: mem.span,
            });
        }
        if mem.top_k == 0 || mem.top_k > 50 {
            errors.push(TypeCheckError {
                message: format!("Memory '{}' top_k ({}) must be in 1..=50", mem.name, mem.top_k),
                span: mem.span,
            });
        }
    }

    // 4. Validate tools
    let mut tool_names = HashSet::new();
    for tool in &spec.tools {
        if !tool_names.insert(tool.name.clone()) {
            errors.push(TypeCheckError {
                message: format!("Duplicate tool declaration '{}'", tool.name),
                span: tool.span,
            });
        }
        let mut param_names = HashSet::new();
        for p in &tool.params {
            if !param_names.insert(p.name.clone()) {
                errors.push(TypeCheckError {
                    message: format!(
                        "Duplicate parameter '{}' in tool '{}'",
                        p.name, tool.name
                    ),
                    span: p.span,
                });
            }
        }
        if tool.binding.is_empty() {
            errors.push(TypeCheckError {
                message: format!("Tool '{}' is missing a local binding path", tool.name),
                span: tool.span,
            });
        }
        if tool.timeout_ms == 0 {
            errors.push(TypeCheckError {
                message: format!("Tool '{}' timeout_ms must be > 0", tool.name),
                span: tool.span,
            });
        }
    }

    // 5. Validate workflow references
    let wf_span = spec.workflow.span.unwrap_or(spec.span);
    for ret in &spec.workflow.retrieves {
        if !memory_names.contains(&ret.memory_name) {
            errors.push(TypeCheckError {
                message: format!(
                    "Workflow references undeclared memory block '{}'",
                    ret.memory_name
                ),
                span: ret.span,
            });
        }
    }
    for allowed in &spec.workflow.allow_tools {
        if !tool_names.contains(allowed) {
            errors.push(TypeCheckError {
                message: format!("Workflow allow_tools references undeclared tool '{allowed}'"),
                span: wf_span,
            });
        }
    }

    // 6. Validate output schema
    let schema_fields = match &spec.output_schema {
        Some(schema) => {
            if schema.fields.is_empty() {
                errors.push(TypeCheckError {
                    message: format!("output_schema '{}' must declare at least one field", schema.name),
                    span: schema.span,
                });
            }
            let mut seen_fields = HashSet::new();
            for field in &schema.fields {
                if !seen_fields.insert(field.name.clone()) {
                    errors.push(TypeCheckError {
                        message: format!(
                            "Duplicate field '{}' in output_schema '{}'",
                            field.name, schema.name
                        ),
                        span: field.span,
                    });
                }
                if let TypeExpr::Enum(ref variants) = field.ty {
                    if variants.is_empty() {
                        errors.push(TypeCheckError {
                            message: format!("Field '{}' enum must have at least one variant", field.name),
                            span: field.span,
                        });
                    }
                }
                if let Some(ref c) = field.constraint {
                    match (c, &field.ty) {
                        (Constraint::Range(min, max), TypeExpr::Int | TypeExpr::Float) => {
                            if min > max {
                                errors.push(TypeCheckError {
                                    message: format!(
                                        "Invalid @range({min}, {max}) on field '{}': min > max",
                                        field.name
                                    ),
                                    span: field.span,
                                });
                            }
                        }
                        (Constraint::Range(_, _), other) => {
                            errors.push(TypeCheckError {
                                message: format!(
                                    "@range constraint is only valid on int/float, not {}",
                                    other.display_name()
                                ),
                                span: field.span,
                            });
                        }
                        (Constraint::MaxLen(n), TypeExpr::String | TypeExpr::List(_)) => {
                            if *n == 0 {
                                errors.push(TypeCheckError {
                                    message: format!("@max_len on field '{}' must be > 0", field.name),
                                    span: field.span,
                                });
                            }
                        }
                        (Constraint::MaxLen(_), other) => {
                            errors.push(TypeCheckError {
                                message: format!(
                                    "@max_len constraint is only valid on string/list, not {}",
                                    other.display_name()
                                ),
                                span: field.span,
                            });
                        }
                    }
                }
            }
            schema.fields.len()
        }
        None => {
            if spec.workflow.enforce_schema {
                errors.push(TypeCheckError {
                    message: "workflow.enforce_schema is true, but no output_schema block is defined".into(),
                    span: wf_span,
                });
            }
            0
        }
    };

    if !errors.is_empty() {
        return Err(errors);
    }

    Ok(TypeCheckReport {
        agent_name: spec.name.clone(),
        model_summary: format!("{} ({}, ctx={}, mmap={})", model.name, model.backend, model.context_size, model.mmap),
        guardrail_count: spec.guardrails.redact_pii.len()
            + spec.guardrails.block_patterns.len()
            + usize::from(spec.guardrails.block_sqli),
        memory_count: spec.memories.len(),
        tool_count: spec.tools.len(),
        schema_fields,
    })
}

fn is_loopback_endpoint(url: &str) -> bool {
    let stripped = url
        .strip_prefix("http://")
        .or_else(|| url.strip_prefix("https://"))
        .unwrap_or(url);
    stripped.starts_with("127.0.0.1")
        || stripped.starts_with("localhost")
        || stripped.starts_with("[::1]")
}
