use crate::dsl::GuardrailsConfig;

#[derive(Debug, Clone)]
pub struct GuardrailOutcome {
    pub allowed: bool,
    pub sanitized_input: String,
    pub redactions: Vec<String>,
    pub blocked_reason: Option<String>,
    pub estimated_tokens: usize,
}

const SQLI_SIGNATURES: &[&str] = &[
    "union select",
    "' or '1'='1",
    "\" or \"1\"=\"1",
    "; drop table",
    "; delete from",
    "1=1 --",
    "or 1=1",
    "xp_cmdshell",
    "/* ",
];

/// Deterministic <1ms System-1 guardrail pass executed before memory lookup or LLM inference.
pub fn evaluate_guardrails(cfg: &GuardrailsConfig, input: &str) -> GuardrailOutcome {
    // Fast token budget estimate (~4 UTF-8 bytes per token, minimum 1 for non-empty input)
    let estimated_tokens = input.len().div_ceil(4);

    if estimated_tokens > cfg.max_input_tokens {
        return GuardrailOutcome {
            allowed: false,
            sanitized_input: String::new(),
            redactions: Vec::new(),
            blocked_reason: Some(format!(
                "Token budget exceeded: {} > {} max_input_tokens",
                estimated_tokens, cfg.max_input_tokens
            )),
            estimated_tokens,
        };
    }

    let lower = input.to_ascii_lowercase();

    if cfg.block_sqli {
        for sig in SQLI_SIGNATURES {
            if lower.contains(sig) {
                return GuardrailOutcome {
                    allowed: false,
                    sanitized_input: String::new(),
                    redactions: Vec::new(),
                    blocked_reason: Some(format!("SQL injection signature blocked: '{sig}'")),
                    estimated_tokens,
                };
            }
        }
    }

    for pattern in &cfg.block_patterns {
        if !pattern.is_empty() && lower.contains(&pattern.to_ascii_lowercase()) {
            return GuardrailOutcome {
                allowed: false,
                sanitized_input: String::new(),
                redactions: Vec::new(),
                blocked_reason: Some(format!("Blocked policy pattern matched: '{pattern}'")),
                estimated_tokens,
            };
        }
    }

    let mut sanitized = input.to_string();
    let mut redactions = Vec::new();

    for category in &cfg.redact_pii {
        match category.as_str() {
            "email" => {
                let (next, count) = redact_emails(&sanitized);
                if count > 0 {
                    sanitized = next;
                    redactions.push(format!("email({count})"));
                }
            }
            "ssn" => {
                let (next, count) = redact_ssn(&sanitized);
                if count > 0 {
                    sanitized = next;
                    redactions.push(format!("ssn({count})"));
                }
            }
            "credit_card" => {
                let (next, count) = redact_credit_cards(&sanitized);
                if count > 0 {
                    sanitized = next;
                    redactions.push(format!("credit_card({count})"));
                }
            }
            "phone" => {
                let (next, count) = redact_phones(&sanitized);
                if count > 0 {
                    sanitized = next;
                    redactions.push(format!("phone({count})"));
                }
            }
            "ip_address" => {
                let (next, count) = redact_ipv4(&sanitized);
                if count > 0 {
                    sanitized = next;
                    redactions.push(format!("ip_address({count})"));
                }
            }
            _ => {}
        }
    }

    GuardrailOutcome {
        allowed: true,
        sanitized_input: sanitized,
        redactions,
        blocked_reason: None,
        estimated_tokens,
    }
}

fn redact_emails(text: &str) -> (String, usize) {
    let mut count = 0usize;
    let out: Vec<String> = text
        .split(' ')
        .map(|tok| {
            let trimmed = tok.trim_matches(|c: char| matches!(c, ',' | '.' | ';' | ')' | '(' | '"' | '\''));
            if let Some(at_pos) = trimmed.find('@') {
                let local = &trimmed[..at_pos];
                let domain = &trimmed[at_pos + 1..];
                if !local.is_empty() && domain.contains('.') && !domain.starts_with('.') && !domain.ends_with('.') {
                    count += 1;
                    return tok.replace(trimmed, "[REDACTED_EMAIL]");
                }
            }
            tok.to_string()
        })
        .collect();
    (out.join(" "), count)
}

fn redact_ssn(text: &str) -> (String, usize) {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut i = 0usize;
    let mut count = 0usize;

    while i < bytes.len() {
        if i + 11 <= bytes.len()
            && bytes[i].is_ascii_digit()
            && bytes[i + 1].is_ascii_digit()
            && bytes[i + 2].is_ascii_digit()
            && bytes[i + 3] == b'-'
            && bytes[i + 4].is_ascii_digit()
            && bytes[i + 5].is_ascii_digit()
            && bytes[i + 6] == b'-'
            && bytes[i + 7].is_ascii_digit()
            && bytes[i + 8].is_ascii_digit()
            && bytes[i + 9].is_ascii_digit()
            && bytes[i + 10].is_ascii_digit()
        {
            out.push_str("[REDACTED_SSN]");
            i += 11;
            count += 1;
        } else {
            let ch = text[i..].chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    (out, count)
}

fn redact_credit_cards(text: &str) -> (String, usize) {
    let mut count = 0usize;
    let out: Vec<String> = text
        .split(' ')
        .map(|tok| {
            let digits: String = tok.chars().filter(|c| c.is_ascii_digit()).collect();
            if (13..=19).contains(&digits.len()) && tok.chars().all(|c| c.is_ascii_digit() || c == '-' || c == ',') {
                count += 1;
                "[REDACTED_CARD]".to_string()
            } else {
                tok.to_string()
            }
        })
        .collect();
    (out.join(" "), count)
}

fn redact_phones(text: &str) -> (String, usize) {
    let mut count = 0usize;
    let out: Vec<String> = text
        .split(' ')
        .map(|tok| {
            let trimmed = tok.trim_matches(|c: char| matches!(c, ',' | '.' | ';'));
            let digits: String = trimmed.chars().filter(|c| c.is_ascii_digit()).collect();
            let looks_like_phone = (digits.len() == 10 || digits.len() == 11)
                && trimmed.chars().all(|c| c.is_ascii_digit() || matches!(c, '-' | '(' | ')' | '+'));
            if looks_like_phone {
                count += 1;
                tok.replace(trimmed, "[REDACTED_PHONE]")
            } else {
                tok.to_string()
            }
        })
        .collect();
    (out.join(" "), count)
}

fn redact_ipv4(text: &str) -> (String, usize) {
    let mut count = 0usize;
    let out: Vec<String> = text
        .split(' ')
        .map(|tok| {
            let trimmed = tok.trim_matches(|c: char| matches!(c, ',' | '.' | ';'));
            let parts: Vec<&str> = trimmed.split('.').collect();
            if parts.len() == 4 && parts.iter().all(|p| p.parse::<u8>().is_ok()) {
                count += 1;
                tok.replace(trimmed, "[REDACTED_IP]")
            } else {
                tok.to_string()
            }
        })
        .collect();
    (out.join(" "), count)
}
