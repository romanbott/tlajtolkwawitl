pub(crate) fn decode_number(raw: &str) -> Result<f64, String> {
    let value = raw
        .parse::<f64>()
        .map_err(|_| format!("invalid number {raw:?}"))?;

    if !value.is_finite() {
        return Err(format!("number out of range: {raw}"));
    }

    Ok(value)
}

pub(crate) fn decode_string(raw: &str) -> Result<String, String> {
    let inner = raw
        .strip_prefix('"')
        .and_then(|value| value.strip_suffix('"'))
        .ok_or_else(|| "string token is not quoted".to_string())?;

    let mut output = String::with_capacity(inner.len());

    let mut chars = inner.chars();

    while let Some(c) = chars.next() {
        if c != '\\' {
            if !c.is_ascii() {
                return Err(format!("non-ASCII character {c:?} is not supported"));
            }

            output.push(c);
            continue;
        }

        let escaped = chars
            .next()
            .ok_or_else(|| "trailing backslash in string".to_string())?;

        match escaped {
            '"' => output.push('"'),
            '\\' => output.push('\\'),
            '/' => output.push('/'),
            'b' => output.push('\u{0008}'),
            'f' => output.push('\u{000C}'),
            'n' => output.push('\n'),
            'r' => output.push('\r'),
            't' => output.push('\t'),
            'u' => return Err("\\u escapes are not supported".to_string()),
            other => return Err(format!("invalid escape \\{other}")),
        }
    }

    Ok(output)
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_plain_string() {
        assert_eq!(decode_string(r#""hello""#).unwrap(), "hello");
    }

    #[test]
    fn decodes_empty_string() {
        assert_eq!(decode_string("\"\"").unwrap(), "");
    }

    #[test]
    fn decodes_simple_escapes() {
        assert_eq!(
            decode_string(r#""a\"b\\c\/d\n\t\r\b\f""#).unwrap(),
            "a\"b\\c/d\n\t\r\u{8}\u{c}"
        );
    }

    #[test]
    fn rejects_unicode_escape() {
        assert!(decode_string(r#""\u00f3""#).is_err());
    }

    #[test]
    fn rejects_raw_non_ascii() {
        assert!(decode_string("\"é\"").is_err());
    }

    #[test]
    fn decodes_numbers() {
        assert_eq!(decode_number("0").unwrap(), 0.0);
        assert_eq!(decode_number("-0").unwrap(), -0.0);
        assert_eq!(decode_number("1.5").unwrap(), 1.5);
        assert_eq!(decode_number("1e10").unwrap(), 1e10);
        assert_eq!(decode_number("1E-3").unwrap(), 1e-3);
    }

    #[test]
    fn rejects_non_finite_number() {
        assert!(decode_number("1e999").is_err());
    }
}
