use crate::dsl::{Constraint, OutputSchema, TypeExpr};

/// Compiles an `output_schema` AST node into a llama.cpp-compatible GBNF grammar
/// for zero-retry, grammar-constrained decoding.
pub fn compile_gbnf(schema: &OutputSchema) -> String {
    let mut out = String::new();
    out.push_str(&format!("# Auto-generated GBNF grammar for {}\n", schema.name));
    out.push_str("root ::= \"{\" ws ");

    let mut field_rules = Vec::new();
    for (idx, field) in schema.fields.iter().enumerate() {
        let rule_name = format!("field_{}", field.name);
        if idx > 0 {
            out.push_str("\",\" ws ");
        }
        out.push_str(&format!("\\\"{}\\\" ws \":\" ws {} ws ", field.name, rule_name));
        field_rules.push(format!("{} ::= {}", rule_name, type_to_gbnf(&field.ty)));
    }
    out.push_str("\"}\"\n\n");

    for rule in field_rules {
        out.push_str(&rule);
        out.push('\n');
    }

    out.push_str("\n# Primitive JSON grammar productions\n");
    out.push_str("string ::= \"\\\"\" ([^\"\\\\] | \"\\\\\" [\"\\\\/bfnrt])* \"\\\"\"\n");
    out.push_str("integer ::= \"-\"? ([0-9] | [1-9] [0-9]*)\n");
    out.push_str("number ::= integer (\".\" [0-9]+)?\n");
    out.push_str("boolean ::= \"true\" | \"false\"\n");
    out.push_str("ws ::= [ \\t\\n]*\n");
    out
}

fn type_to_gbnf(ty: &TypeExpr) -> String {
    match ty {
        TypeExpr::String => "string".into(),
        TypeExpr::Int => "integer".into(),
        TypeExpr::Float => "number".into(),
        TypeExpr::Bool => "boolean".into(),
        TypeExpr::Enum(variants) => {
            let alts: Vec<String> = variants
                .iter()
                .map(|v| format!("\"\\\"{}\\\"\"", escape_gbnf(v)))
                .collect();
            format!("({})", alts.join(" | "))
        }
        TypeExpr::List(inner) => {
            let inner_rule = type_to_gbnf(inner);
            format!(
                "\"[\" ws ({inner_rule} (ws \",\" ws {inner_rule})*)? ws \"]\""
            )
        }
    }
}

fn escape_gbnf(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

/// Compiles an `output_schema` AST node into a strict JSON Schema (Draft 2020-12)
/// suitable for Ollama `format` or OpenAI-compatible structured output enforcement.
pub fn compile_json_schema(schema: &OutputSchema) -> String {
    let mut props = Vec::new();
    let mut required = Vec::new();

    for field in &schema.fields {
        required.push(format!("\"{}\"", field.name));
        let mut attrs = Vec::new();
        match &field.ty {
            TypeExpr::String => attrs.push("\"type\": \"string\"".into()),
            TypeExpr::Int => attrs.push("\"type\": \"integer\"".into()),
            TypeExpr::Float => attrs.push("\"type\": \"number\"".into()),
            TypeExpr::Bool => attrs.push("\"type\": \"boolean\"".into()),
            TypeExpr::Enum(vals) => {
                attrs.push("\"type\": \"string\"".into());
                let quoted: Vec<String> = vals.iter().map(|v| format!("\"{}\"", escape_json(v))).collect();
                attrs.push(format!("\"enum\": [{}]", quoted.join(", ")));
            }
            TypeExpr::List(inner) => {
                attrs.push("\"type\": \"array\"".into());
                attrs.push(format!("\"items\": {}", type_to_json_schema_obj(inner)));
            }
        }
        if let Some(ref c) = field.constraint {
            match c {
                Constraint::Range(min, max) => {
                    attrs.push(format!("\"minimum\": {min}"));
                    attrs.push(format!("\"maximum\": {max}"));
                }
                Constraint::MaxLen(n) => match field.ty {
                    TypeExpr::String => attrs.push(format!("\"maxLength\": {n}")),
                    TypeExpr::List(_) => attrs.push(format!("\"maxItems\": {n}")),
                    _ => {}
                },
            }
        }
        props.push(format!("    \"{}\": {{ {} }}", field.name, attrs.join(", ")));
    }

    format!(
        "{{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"title\": \"{}\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [{}],\n  \"properties\": {{\n{}\n  }}\n}}",
        schema.name,
        required.join(", "),
        props.join(",\n")
    )
}

fn type_to_json_schema_obj(ty: &TypeExpr) -> String {
    match ty {
        TypeExpr::String => "{\"type\": \"string\"}".into(),
        TypeExpr::Int => "{\"type\": \"integer\"}".into(),
        TypeExpr::Float => "{\"type\": \"number\"}".into(),
        TypeExpr::Bool => "{\"type\": \"boolean\"}".into(),
        TypeExpr::Enum(vals) => {
            let quoted: Vec<String> = vals.iter().map(|v| format!("\"{}\"", escape_json(v))).collect();
            format!("{{\"type\": \"string\", \"enum\": [{}]}}", quoted.join(", "))
        }
        TypeExpr::List(inner) => {
            format!("{{\"type\": \"array\", \"items\": {}}}", type_to_json_schema_obj(inner))
        }
    }
}

fn escape_json(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}
