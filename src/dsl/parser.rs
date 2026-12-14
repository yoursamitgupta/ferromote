use std::fmt;

use crate::dsl::ast::*;
use crate::dsl::lexer::{tokenize, Span, Token, TokenKind};

#[derive(Debug, Clone)]
pub struct ParseError {
    pub message: String,
    pub span: Span,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Parse error at {}: {}", self.span, self.message)
    }
}

impl std::error::Error for ParseError {}

pub fn parse_agent(source: &str) -> Result<AgentSpec, ParseError> {
    let tokens = tokenize(source).map_err(|e| ParseError {
        message: e.message,
        span: e.span,
    })?;
    let mut parser = Parser { tokens, pos: 0 };
    parser.parse_agent_file()
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    fn peek(&self) -> &Token {
        &self.tokens[self.pos.min(self.tokens.len() - 1)]
    }

    fn advance(&mut self) -> Token {
        let tok = self.peek().clone();
        if self.pos + 1 < self.tokens.len() {
            self.pos += 1;
        }
        tok
    }

    fn expect_ident_value(&mut self, expected: &str) -> Result<Span, ParseError> {
        let tok = self.advance();
        match tok.kind {
            TokenKind::Ident(ref s) if s == expected => Ok(tok.span),
            _ => Err(ParseError {
                message: format!("Expected keyword '{expected}', found {:?}", tok.kind),
                span: tok.span,
            }),
        }
    }

    fn expect_ident(&mut self) -> Result<(String, Span), ParseError> {
        let tok = self.advance();
        match tok.kind {
            TokenKind::Ident(s) => Ok((s, tok.span)),
            _ => Err(ParseError {
                message: format!("Expected identifier, found {:?}", tok.kind),
                span: tok.span,
            }),
        }
    }

    fn expect_kind(&mut self, expected: TokenKind, label: &str) -> Result<Span, ParseError> {
        let tok = self.advance();
        if tok.kind == expected {
            Ok(tok.span)
        } else {
            Err(ParseError {
                message: format!("Expected {label}, found {:?}", tok.kind),
                span: tok.span,
            })
        }
    }

    fn expect_string(&mut self) -> Result<String, ParseError> {
        let tok = self.advance();
        match tok.kind {
            TokenKind::StringLit(s) => Ok(s),
            _ => Err(ParseError {
                message: format!("Expected string literal, found {:?}", tok.kind),
                span: tok.span,
            }),
        }
    }

    fn expect_int(&mut self) -> Result<i64, ParseError> {
        let tok = self.advance();
        match tok.kind {
            TokenKind::IntLit(v) => Ok(v),
            _ => Err(ParseError {
                message: format!("Expected integer literal, found {:?}", tok.kind),
                span: tok.span,
            }),
        }
    }

    fn expect_number(&mut self) -> Result<f64, ParseError> {
        let tok = self.advance();
        match tok.kind {
            TokenKind::FloatLit(v) => Ok(v),
            TokenKind::IntLit(v) => Ok(v as f64),
            _ => Err(ParseError {
                message: format!("Expected numeric literal, found {:?}", tok.kind),
                span: tok.span,
            }),
        }
    }

    fn expect_bool(&mut self) -> Result<bool, ParseError> {
        let tok = self.advance();
        match tok.kind {
            TokenKind::BoolLit(v) => Ok(v),
            _ => Err(ParseError {
                message: format!("Expected boolean literal, found {:?}", tok.kind),
                span: tok.span,
            }),
        }
    }

    fn parse_string_array(&mut self) -> Result<Vec<String>, ParseError> {
        self.expect_kind(TokenKind::LBracket, "'['")?;
        let mut items = Vec::new();
        while self.peek().kind != TokenKind::RBracket {
            items.push(self.expect_string()?);
            if self.peek().kind == TokenKind::Comma {
                self.advance();
            } else {
                break;
            }
        }
        self.expect_kind(TokenKind::RBracket, "']'")?;
        Ok(items)
    }

    fn parse_ident_array(&mut self) -> Result<Vec<String>, ParseError> {
        self.expect_kind(TokenKind::LBracket, "'['")?;
        let mut items = Vec::new();
        while self.peek().kind != TokenKind::RBracket {
            let (id, _) = self.expect_ident()?;
            items.push(id);
            if self.peek().kind == TokenKind::Comma {
                self.advance();
            } else {
                break;
            }
        }
        self.expect_kind(TokenKind::RBracket, "']'")?;
        Ok(items)
    }

    fn parse_agent_file(&mut self) -> Result<AgentSpec, ParseError> {
        let span = self.expect_ident_value("agent")?;
        let (name, _) = self.expect_ident()?;
        self.expect_kind(TokenKind::LBrace, "'{'")?;

        let mut spec = AgentSpec {
            name,
            span,
            model: None,
            guardrails: GuardrailsConfig::default(),
            memories: Vec::new(),
            tools: Vec::new(),
            workflow: WorkflowConfig::default(),
            output_schema: None,
        };

        while self.peek().kind != TokenKind::RBrace && self.peek().kind != TokenKind::Eof {
            let (block_kw, block_span) = self.expect_ident()?;
            match block_kw.as_str() {
                "model" => {
                    spec.model = Some(self.parse_model_block(block_span)?);
                }
                "guardrails" => {
                    spec.guardrails = self.parse_guardrails_block(block_span)?;
                }
                "memory" => {
                    spec.memories.push(self.parse_memory_block(block_span)?);
                }
                "tools" => {
                    spec.tools.extend(self.parse_tools_block()?);
                }
                "workflow" => {
                    spec.workflow = self.parse_workflow_block(block_span)?;
                }
                "output_schema" => {
                    spec.output_schema = Some(self.parse_output_schema_block(block_span)?);
                }
                other => {
                    return Err(ParseError {
                        message: format!("Unknown top-level block '{other}'"),
                        span: block_span,
                    });
                }
            }
        }

        self.expect_kind(TokenKind::RBrace, "'}'")?;
        if self.peek().kind != TokenKind::Eof {
            let extra = self.peek();
            return Err(ParseError {
                message: format!("Unexpected trailing token {:?}", extra.kind),
                span: extra.span,
            });
        }
        Ok(spec)
    }

    fn parse_model_block(&mut self, span: Span) -> Result<ModelConfig, ParseError> {
        self.expect_kind(TokenKind::LBrace, "'{'")?;
        let mut cfg = ModelConfig {
            provider: "mock".into(),
            name: "unnamed".into(),
            path: None,
            endpoint: None,
            context_size: 4096,
            backend: "cpu".into(),
            mmap: true,
            temperature: 0.1,
            span,
        };

        while self.peek().kind != TokenKind::RBrace {
            let (key, kspan) = self.expect_ident()?;
            self.expect_kind(TokenKind::Colon, "':'")?;
            match key.as_str() {
                "provider" => cfg.provider = self.expect_string()?,
                "name" => cfg.name = self.expect_string()?,
                "path" => cfg.path = Some(self.expect_string()?),
                "endpoint" => cfg.endpoint = Some(self.expect_string()?),
                "context_size" => {
                    let v = self.expect_int()?;
                    if v < 0 {
                        return Err(ParseError {
                            message: "context_size must be non-negative".into(),
                            span: kspan,
                        });
                    }
                    cfg.context_size = v as usize;
                }
                "backend" => cfg.backend = self.expect_string()?,
                "mmap" => cfg.mmap = self.expect_bool()?,
                "temperature" => cfg.temperature = self.expect_number()?,
                other => {
                    return Err(ParseError {
                        message: format!("Unknown key '{other}' in model block"),
                        span: kspan,
                    });
                }
            }
        }
        self.expect_kind(TokenKind::RBrace, "'}'")?;
        Ok(cfg)
    }

    fn parse_guardrails_block(&mut self, span: Span) -> Result<GuardrailsConfig, ParseError> {
        self.expect_kind(TokenKind::LBrace, "'{'")?;
        let mut cfg = GuardrailsConfig {
            span: Some(span),
            ..GuardrailsConfig::default()
        };

        while self.peek().kind != TokenKind::RBrace {
            let (key, kspan) = self.expect_ident()?;
            self.expect_kind(TokenKind::Colon, "':'")?;
            match key.as_str() {
                "redact_pii" => cfg.redact_pii = self.parse_string_array()?,
                "block_sqli" => cfg.block_sqli = self.expect_bool()?,
                "block_patterns" => cfg.block_patterns = self.parse_string_array()?,
                "max_input_tokens" => {
                    let v = self.expect_int()?;
                    if v < 0 {
                        return Err(ParseError {
                            message: "max_input_tokens must be non-negative".into(),
                            span: kspan,
                        });
                    }
                    cfg.max_input_tokens = v as usize;
                }
                "max_output_tokens" => {
                    let v = self.expect_int()?;
                    if v < 0 {
                        return Err(ParseError {
                            message: "max_output_tokens must be non-negative".into(),
                            span: kspan,
                        });
                    }
                    cfg.max_output_tokens = v as usize;
                }
                other => {
                    return Err(ParseError {
                        message: format!("Unknown key '{other}' in guardrails block"),
                        span: kspan,
                    });
                }
            }
        }
        self.expect_kind(TokenKind::RBrace, "'}'")?;
        Ok(cfg)
    }

    fn parse_memory_block(&mut self, span: Span) -> Result<MemoryConfig, ParseError> {
        let (name, _) = self.expect_ident()?;
        self.expect_kind(TokenKind::LBrace, "'{'")?;
        let mut cfg = MemoryConfig {
            name,
            engine: "sqlite_fts5".into(),
            db_path: String::new(),
            table: String::new(),
            top_k: 3,
            span,
        };

        while self.peek().kind != TokenKind::RBrace {
            let (key, kspan) = self.expect_ident()?;
            self.expect_kind(TokenKind::Colon, "':'")?;
            match key.as_str() {
                "engine" => cfg.engine = self.expect_string()?,
                "db_path" => cfg.db_path = self.expect_string()?,
                "table" => cfg.table = self.expect_string()?,
                "top_k" => {
                    let v = self.expect_int()?;
                    if v < 0 {
                        return Err(ParseError {
                            message: "top_k must be non-negative".into(),
                            span: kspan,
                        });
                    }
                    cfg.top_k = v as usize;
                }
                other => {
                    return Err(ParseError {
                        message: format!("Unknown key '{other}' in memory block"),
                        span: kspan,
                    });
                }
            }
        }
        self.expect_kind(TokenKind::RBrace, "'}'")?;
        Ok(cfg)
    }

    fn parse_tools_block(&mut self) -> Result<Vec<ToolDecl>, ParseError> {
        self.expect_kind(TokenKind::LBrace, "'{'")?;
        let mut tools = Vec::new();
        while self.peek().kind != TokenKind::RBrace {
            let fn_span = self.expect_ident_value("fn")?;
            let (name, _) = self.expect_ident()?;
            self.expect_kind(TokenKind::LParen, "'('")?;
            let mut params = Vec::new();
            while self.peek().kind != TokenKind::RParen {
                let (pname, pspan) = self.expect_ident()?;
                self.expect_kind(TokenKind::Colon, "':'")?;
                let ty = self.parse_type_expr()?;
                params.push(ToolParam {
                    name: pname,
                    ty,
                    span: pspan,
                });
                if self.peek().kind == TokenKind::Comma {
                    self.advance();
                } else {
                    break;
                }
            }
            self.expect_kind(TokenKind::RParen, "')'")?;
            self.expect_kind(TokenKind::Arrow, "'->'")?;
            let return_type = self.parse_type_expr()?;
            self.expect_kind(TokenKind::LBrace, "'{'")?;

            let mut binding = String::new();
            let mut timeout_ms = 100u64;
            while self.peek().kind != TokenKind::RBrace {
                let (key, kspan) = self.expect_ident()?;
                self.expect_kind(TokenKind::Colon, "':'")?;
                match key.as_str() {
                    "binding" => binding = self.expect_string()?,
                    "timeout_ms" => {
                        let v = self.expect_int()?;
                        if v < 0 {
                            return Err(ParseError {
                                message: "timeout_ms must be non-negative".into(),
                                span: kspan,
                            });
                        }
                        timeout_ms = v as u64;
                    }
                    other => {
                        return Err(ParseError {
                            message: format!("Unknown key '{other}' in tool declaration"),
                            span: kspan,
                        });
                    }
                }
            }
            self.expect_kind(TokenKind::RBrace, "'}'")?;

            tools.push(ToolDecl {
                name,
                params,
                return_type,
                binding,
                timeout_ms,
                span: fn_span,
            });
        }
        self.expect_kind(TokenKind::RBrace, "'}'")?;
        Ok(tools)
    }

    fn parse_workflow_block(&mut self, span: Span) -> Result<WorkflowConfig, ParseError> {
        self.expect_kind(TokenKind::LBrace, "'{'")?;
        let mut wf = WorkflowConfig {
            span: Some(span),
            ..WorkflowConfig::default()
        };

        while self.peek().kind != TokenKind::RBrace {
            let (kw, kspan) = self.expect_ident()?;
            match kw.as_str() {
                "system_prompt" => {
                    self.expect_kind(TokenKind::Colon, "':'")?;
                    wf.system_prompt = self.expect_string()?;
                }
                "retrieve" => {
                    let (memory_name, _) = self.expect_ident()?;
                    self.expect_kind(TokenKind::LParen, "'('")?;
                    let (query_var, _) = self.expect_ident()?;
                    self.expect_kind(TokenKind::RParen, "')'")?;
                    wf.retrieves.push(RetrieveStep {
                        memory_name,
                        query_var,
                        span: kspan,
                    });
                }
                "allow_tools" => {
                    self.expect_kind(TokenKind::Colon, "':'")?;
                    wf.allow_tools = self.parse_ident_array()?;
                }
                "enforce_schema" => {
                    self.expect_kind(TokenKind::Colon, "':'")?;
                    wf.enforce_schema = self.expect_bool()?;
                }
                other => {
                    return Err(ParseError {
                        message: format!("Unknown statement '{other}' in workflow block"),
                        span: kspan,
                    });
                }
            }
        }
        self.expect_kind(TokenKind::RBrace, "'}'")?;
        Ok(wf)
    }

    fn parse_output_schema_block(&mut self, span: Span) -> Result<OutputSchema, ParseError> {
        let (name, _) = self.expect_ident()?;
        self.expect_kind(TokenKind::LBrace, "'{'")?;
        let mut fields = Vec::new();
        while self.peek().kind != TokenKind::RBrace {
            let (fname, fspan) = self.expect_ident()?;
            self.expect_kind(TokenKind::Colon, "':'")?;
            let ty = self.parse_type_expr()?;
            let constraint = if self.peek().kind == TokenKind::At {
                Some(self.parse_constraint()?)
            } else {
                None
            };
            fields.push(SchemaField {
                name: fname,
                ty,
                constraint,
                span: fspan,
            });
        }
        self.expect_kind(TokenKind::RBrace, "'}'")?;
        Ok(OutputSchema { name, fields, span })
    }

    fn parse_type_expr(&mut self) -> Result<TypeExpr, ParseError> {
        let (ty_name, span) = self.expect_ident()?;
        match ty_name.as_str() {
            "string" => Ok(TypeExpr::String),
            "int" => Ok(TypeExpr::Int),
            "float" => Ok(TypeExpr::Float),
            "bool" => Ok(TypeExpr::Bool),
            "enum" => {
                self.expect_kind(TokenKind::LParen, "'('")?;
                let mut variants = Vec::new();
                while self.peek().kind != TokenKind::RParen {
                    variants.push(self.expect_string()?);
                    if self.peek().kind == TokenKind::Comma {
                        self.advance();
                    } else {
                        break;
                    }
                }
                self.expect_kind(TokenKind::RParen, "')'")?;
                Ok(TypeExpr::Enum(variants))
            }
            "list" => {
                self.expect_kind(TokenKind::LAngle, "'<'")?;
                let inner = self.parse_type_expr()?;
                self.expect_kind(TokenKind::RAngle, "'>'")?;
                Ok(TypeExpr::List(Box::new(inner)))
            }
            other => Err(ParseError {
                message: format!("Unknown type '{other}'"),
                span,
            }),
        }
    }

    fn parse_constraint(&mut self) -> Result<Constraint, ParseError> {
        let at_span = self.expect_kind(TokenKind::At, "'@'")?;
        let (cname, _) = self.expect_ident()?;
        self.expect_kind(TokenKind::LParen, "'('")?;
        let constraint = match cname.as_str() {
            "range" => {
                let min = self.expect_number()?;
                self.expect_kind(TokenKind::Comma, "','")?;
                let max = self.expect_number()?;
                Constraint::Range(min, max)
            }
            "max_len" => {
                let n = self.expect_int()?;
                if n < 0 {
                    return Err(ParseError {
                        message: "@max_len must be positive".into(),
                        span: at_span,
                    });
                }
                Constraint::MaxLen(n as usize)
            }
            other => {
                return Err(ParseError {
                    message: format!("Unknown constraint '@{other}'"),
                    span: at_span,
                });
            }
        };
        self.expect_kind(TokenKind::RParen, "')'")?;
        Ok(constraint)
    }
}
