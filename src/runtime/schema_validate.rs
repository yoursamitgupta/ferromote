use crate::dsl::{Constraint, OutputSchema, TypeExpr};

/// Verifies that a JSON object string conforms strictly to the compiled `OutputSchema`.
pub fn validate_output_json(schema: &OutputSchema, json: &str) -> Result<(), Vec<String>> {
    let trimmed = json.trim();
    if !trimmed.starts_with('{') || !trimmed.ends_with('}') {
        return Err(vec!["Output is not a JSON object".into()]);
    }

    let mut errors = Vec::new();
    for field in &schema.fields {
        let key_needle = format!("\"{}\":", field.name);
        let Some(pos) = trimmed.find(&key_needle) else {
            errors.push(format!("Missing required schema field '{}'", field.name));
            continue;
        };

        let val_slice = trimmed[pos + key_needle.len()..].trim_start();
        match &field.ty {
            TypeExpr::String => {
                if let Some(s) = extract_json_string(val_slice) {
                    if let Some(Constraint::MaxLen(max)) = field.constraint {
                        if s.len() > max {
                            errors.push(format!(
                                "Field '{}' length {} exceeds @max_len({})",
                                field.name,
                                s.len(),
                                max
                            ));
                        }
                    }
                } else {
                    errors.push(format!("Field '{}' must be a JSON string", field.name));
                }
            }
            TypeExpr::Enum(variants) => {
                if let Some(s) = extract_json_string(val_slice) {
                    if !variants.contains(&s) {
                        errors.push(format!(
                            "Field '{}' value '{}' not in enum({:?})",
                            field.name, s, variants
                        ));
                    }
                } else {
                    errors.push(format!("Field '{}' must be a string enum", field.name));
                }
            }
            TypeExpr::Int => {
                if let Some(n) = extract_json_number(val_slice) {
                    if n.fract() != 0.0 {
                        errors.push(format!("Field '{}' must be an integer", field.name));
                    }
                    if let Some(Constraint::Range(min, max)) = field.constraint {
                        if n < min || n > max {
                            errors.push(format!("Field '{}' value {} outside @range({}, {})", field.name, n, min, max));
                        }
                    }
                } else {
                    errors.push(format!("Field '{}' must be an integer", field.name));
                }
            }
            TypeExpr::Float => {
                if let Some(n) = extract_json_number(val_slice) {
                    if let Some(Constraint::Range(min, max)) = field.constraint {
                        if n < min || n > max {
                            errors.push(format!("Field '{}' value {} outside @range({}, {})", field.name, n, min, max));
                        }
                    }
                } else {
                    errors.push(format!("Field '{}' must be a number", field.name));
                }
            }
            TypeExpr::Bool => {
                if !(val_slice.starts_with("true") || val_slice.starts_with("false")) {
                    errors.push(format!("Field '{}' must be a boolean", field.name));
                }
            }
            TypeExpr::List(_) => {
                if !val_slice.starts_with('[') {
                    errors.push(format!("Field '{}' must be a JSON array", field.name));
                }
            }
        }
    }

    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

fn extract_json_string(s: &str) -> Option<String> {
    let mut chars = s.chars();
    if chars.next()? != '"' {
        return None;
    }
    let mut out = String::new();
    let mut escaped = false;
    for ch in chars {
        if escaped {
            out.push(ch);
            escaped = false;
        } else if ch == '\\' {
            escaped = true;
        } else if ch == '"' {
            return Some(out);
        } else {
            out.push(ch);
        }
    }
    None
}

fn extract_json_number(s: &str) -> Option<f64> {
    let end = s
        .find(|c: char| !c.is_ascii_digit() && c != '.' && c != '-' && c != '+')
        .unwrap_or(s.len());
    s[..end].parse::<f64>().ok()
}
