use crate::compile::{ValidationCode, ValidationError};
use serde_json::{Map, Value};
use yaml_rust2::{
    Event,
    parser::Parser,
    scanner::{Marker, ScanError, Scanner, TScalarStyle, Token, TokenType},
};

pub const MAX_CONTRACT_BYTES: usize = 65_536;
const MAX_DEPTH: usize = 16;
const MAX_NODES: usize = 8_192;

pub(crate) fn decode(input: &[u8]) -> Result<Value, ValidationError> {
    if input.len() > MAX_CONTRACT_BYTES {
        return Err(ValidationError::new(
            ValidationCode::InputLimit,
            "contract exceeds 65536 bytes",
        ));
    }
    let text = std::str::from_utf8(input)
        .map_err(|_| ValidationError::new(ValidationCode::InvalidUtf8, "contract must be UTF-8"))?;
    if text
        .chars()
        .any(|ch| ch == '\u{feff}' || (ch.is_control() && !matches!(ch, '\r' | '\n' | '\t')))
    {
        return Err(ValidationError::new(
            ValidationCode::UnsupportedYaml,
            "byte order marks and non-whitespace control characters are unsupported",
        ));
    }

    // The event parser drops directives. Check those and other forbidden tokens before decoding.
    scan_subset(text)?;
    let mut parser = Parser::new_from_str(text);
    expect(&mut parser, Event::StreamStart)?;
    expect(&mut parser, Event::DocumentStart)?;
    let mut remaining = MAX_NODES;
    let event = parser.next_token().map_err(malformed)?;
    let root = read_value(&mut parser, event, 1, &mut remaining)?;
    expect(&mut parser, Event::DocumentEnd)?;
    let (end, marker) = parser.next_token().map_err(malformed)?;
    if end != Event::StreamEnd {
        return Err(at(
            ValidationCode::MultipleDocuments,
            "expected exactly one YAML document",
            marker,
        ));
    }
    Ok(root)
}

fn scan_subset(text: &str) -> Result<(), ValidationError> {
    let mut scanner = Scanner::new(text.chars());
    while let Some(Token(marker, token)) = scanner.next_token().map_err(malformed)? {
        if matches!(
            token,
            TokenType::VersionDirective(..)
                | TokenType::TagDirective(..)
                | TokenType::Tag(..)
                | TokenType::Anchor(..)
                | TokenType::Alias(..)
                | TokenType::Scalar(TScalarStyle::Literal | TScalarStyle::Folded, _)
        ) {
            return Err(at(
                ValidationCode::UnsupportedYaml,
                "directives, tags, anchors, aliases and block scalars are unsupported",
                marker,
            ));
        }
    }
    Ok(())
}

type ContractParser<'a> = Parser<std::str::Chars<'a>>;

fn expect(parser: &mut ContractParser<'_>, expected: Event) -> Result<(), ValidationError> {
    let (actual, marker) = parser.next_token().map_err(malformed)?;
    if actual == expected {
        Ok(())
    } else {
        Err(at(
            ValidationCode::MalformedYaml,
            "unexpected YAML event",
            marker,
        ))
    }
}

fn read_value(
    parser: &mut ContractParser<'_>,
    event: (Event, Marker),
    depth: usize,
    remaining: &mut usize,
) -> Result<Value, ValidationError> {
    let (event, marker) = event;
    if depth > MAX_DEPTH || *remaining == 0 {
        return Err(at(
            ValidationCode::InputLimit,
            "contract exceeds 16 levels or 8192 YAML nodes",
            marker,
        ));
    }
    *remaining -= 1;
    match event {
        Event::Scalar(text, style, 0, None) => scalar(text, style, marker),
        Event::SequenceStart(0, None) => {
            let mut values = Vec::new();
            loop {
                let event = parser.next_token().map_err(malformed)?;
                if event.0 == Event::SequenceEnd {
                    return Ok(Value::Array(values));
                }
                values.push(read_value(parser, event, depth + 1, remaining)?);
            }
        }
        Event::MappingStart(0, None) => {
            let mut values = Map::new();
            loop {
                let (key, marker) = parser.next_token().map_err(malformed)?;
                if key == Event::MappingEnd {
                    return Ok(Value::Object(values));
                }
                if !matches!(key, Event::Scalar(..)) {
                    return Err(at(
                        ValidationCode::UnsupportedYaml,
                        "mapping keys must be scalar strings",
                        marker,
                    ));
                }
                let Value::String(key) = read_value(parser, (key, marker), depth + 1, remaining)?
                else {
                    return Err(at(
                        ValidationCode::UnsupportedYaml,
                        "mapping keys must be scalar strings",
                        marker,
                    ));
                };
                if key == "<<" {
                    return Err(at(
                        ValidationCode::UnsupportedYaml,
                        "merge keys are unsupported",
                        marker,
                    ));
                }
                if values.contains_key(&key) {
                    return Err(at(
                        ValidationCode::DuplicateKey,
                        format!("duplicate mapping key {key:?}"),
                        marker,
                    ));
                }
                let event = parser.next_token().map_err(malformed)?;
                values.insert(key, read_value(parser, event, depth + 1, remaining)?);
            }
        }
        _ => Err(at(
            ValidationCode::MalformedYaml,
            "expected a scalar, mapping or sequence",
            marker,
        )),
    }
}

fn scalar(text: String, style: TScalarStyle, marker: Marker) -> Result<Value, ValidationError> {
    if text
        .chars()
        .any(|ch| ch.is_control() || matches!(ch, '\u{feff}' | '\u{2028}' | '\u{2029}'))
    {
        return Err(at(
            ValidationCode::UnsupportedYaml,
            "decoded scalars cannot contain control characters or line separators",
            marker,
        ));
    }
    if style != TScalarStyle::Plain {
        return Ok(Value::String(text));
    }
    if !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit()) {
        if (text.len() == 1 || !text.starts_with('0'))
            && let Ok(value) = text.parse::<u64>()
        {
            return Ok(Value::from(value));
        }
    } else if !ambiguous_plain(&text) {
        return Ok(Value::String(text));
    }

    Err(at(
        ValidationCode::UnsupportedYaml,
        "plain scalars must be text or unsigned decimal integers without leading zeros",
        marker,
    ))
}

fn ambiguous_plain(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    let unsigned = lower.trim_start_matches(['+', '-']);
    matches!(
        lower.as_str(),
        "" | "~" | "null" | "true" | "false" | "yes" | "no" | "y" | "n" | "on" | "off"
    ) || matches!(unsigned, ".nan" | ".inf")
        || ["0x", "0o", "0b"]
            .iter()
            .any(|prefix| unsigned.starts_with(prefix))
        || text.replace('_', "").parse::<f64>().is_ok()
}

fn malformed(error: ScanError) -> ValidationError {
    at(
        ValidationCode::MalformedYaml,
        "invalid YAML syntax",
        *error.marker(),
    )
}

fn at(code: ValidationCode, message: impl Into<String>, marker: Marker) -> ValidationError {
    let mut error = ValidationError::new(code, message);
    error.line = Some(marker.line());
    error.column = Some(marker.col() + 1);
    error
}
