use crate::dsl::lexer::Span;

#[derive(Debug, Clone)]
pub struct AgentSpec {
    pub name: String,
    pub span: Span,
    pub model: Option<ModelConfig>,
    pub guardrails: GuardrailsConfig,
    pub memories: Vec<MemoryConfig>,
    pub tools: Vec<ToolDecl>,
    pub workflow: WorkflowConfig,
    pub output_schema: Option<OutputSchema>,
}

#[derive(Debug, Clone)]
pub struct ModelConfig {
    pub provider: String,
    pub name: String,
    pub path: Option<String>,
    pub endpoint: Option<String>,
    pub context_size: usize,
    pub backend: String,
    pub mmap: bool,
    pub temperature: f64,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct GuardrailsConfig {
    pub redact_pii: Vec<String>,
    pub block_sqli: bool,
    pub block_patterns: Vec<String>,
    pub max_input_tokens: usize,
    pub max_output_tokens: usize,
    pub span: Option<Span>,
}

impl Default for GuardrailsConfig {
    fn default() -> Self {
        Self {
            redact_pii: Vec::new(),
            block_sqli: true,
            block_patterns: Vec::new(),
            max_input_tokens: 1024,
            max_output_tokens: 512,
            span: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct MemoryConfig {
    pub name: String,
    pub engine: String,
    pub db_path: String,
    pub table: String,
    pub top_k: usize,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct ToolDecl {
    pub name: String,
    pub params: Vec<ToolParam>,
    pub return_type: TypeExpr,
    pub binding: String,
    pub timeout_ms: u64,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct ToolParam {
    pub name: String,
    pub ty: TypeExpr,
    pub span: Span,
}

#[derive(Debug, Clone, Default)]
pub struct WorkflowConfig {
    pub system_prompt: String,
    pub retrieves: Vec<RetrieveStep>,
    pub allow_tools: Vec<String>,
    pub enforce_schema: bool,
    pub span: Option<Span>,
}

#[derive(Debug, Clone)]
pub struct RetrieveStep {
    pub memory_name: String,
    pub query_var: String,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct OutputSchema {
    pub name: String,
    pub fields: Vec<SchemaField>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct SchemaField {
    pub name: String,
    pub ty: TypeExpr,
    pub constraint: Option<Constraint>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TypeExpr {
    String,
    Int,
    Float,
    Bool,
    Enum(Vec<String>),
    List(Box<TypeExpr>),
}

impl TypeExpr {
    pub fn display_name(&self) -> String {
        match self {
            TypeExpr::String => "string".into(),
            TypeExpr::Int => "int".into(),
            TypeExpr::Float => "float".into(),
            TypeExpr::Bool => "bool".into(),
            TypeExpr::Enum(vals) => format!("enum({})", vals.join(", ")),
            TypeExpr::List(inner) => format!("list<{}>", inner.display_name()),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Constraint {
    Range(f64, f64),
    MaxLen(usize),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Literal {
    String(String),
    Int(i64),
    Float(f64),
    Bool(bool),
}
