use tlajtol_json::{JsonValue, parse};

#[test]
fn parses_scalars() {
    assert_eq!(parse("null").unwrap(), JsonValue::Null);
    assert_eq!(parse("true").unwrap(), JsonValue::Bool(true));
    assert_eq!(parse("false").unwrap(), JsonValue::Bool(false));
    assert_eq!(parse("0").unwrap(), JsonValue::Number(0.0));
    assert_eq!(parse("-1.5").unwrap(), JsonValue::Number(-1.5));
    assert_eq!(
        parse(r#""hello""#).unwrap(),
        JsonValue::String("hello".to_string())
    );
}

#[test]
fn parses_empty_containers() {
    assert_eq!(parse("{}").unwrap(), JsonValue::Object(Vec::new()));
    assert_eq!(parse("[]").unwrap(), JsonValue::Array(Vec::new()));
}

#[test]
fn parses_nested_values() {
    let value = parse(r#"{"a":[1,true,null,{"b":"c"}]}"#).unwrap();

    let array = value.get("a").unwrap().as_array().unwrap();
    assert_eq!(array.len(), 4);
    assert_eq!(array[0], JsonValue::Number(1.0));
    assert_eq!(array[1], JsonValue::Bool(true));
    assert_eq!(array[2], JsonValue::Null);
    assert_eq!(array[3].get("b").unwrap().as_str(), Some("c"));
}

#[test]
fn accepts_whitespace() {
    assert_eq!(
        parse(" \n\t\r{ \n } \t").unwrap(),
        JsonValue::Object(Vec::new())
    );
}

#[test]
fn decodes_string_escapes() {
    assert_eq!(
        parse(r#""a\"b\\c\/d\n\t\r\b\f""#).unwrap(),
        JsonValue::String("a\"b\\c/d\n\t\r\u{8}\u{c}".to_string())
    );
}

#[test]
fn rejects_unicode_escape() {
    assert!(parse(r#""\u00f3""#).is_err());
}

#[test]
fn rejects_invalid_strings() {
    let invalid = [r#""\q""#, "\"unterminated", "\"raw\nnewline\""];

    for input in invalid {
        assert!(parse(input).is_err(), "should reject {input:?}");
    }
}

#[test]
fn rejects_leading_zero_numbers() {
    assert!(parse("01").is_err());
    assert!(parse("-01").is_err());
    assert!(parse("00").is_err());
    assert!(parse("0").is_ok());
    assert!(parse("-0").is_ok());
    assert!(parse("0.5").is_ok());
    assert!(parse("10").is_ok());
}

#[test]
fn accepts_valid_numbers() {
    for input in ["0", "-0", "1", "-1", "1.5", "-1.5", "1e10", "1E-3", "1e+3"] {
        assert!(parse(input).is_ok(), "should accept {input}");
    }
}

#[test]
fn rejects_invalid_numbers() {
    for input in ["01", ".5", "1.", "+1", "1e", "1e+", "-", "1e999"] {
        assert!(parse(input).is_err(), "should reject {input}");
    }
}

#[test]
fn rejects_trailing_tokens() {
    for input in ["null true", "{} []", "1 2"] {
        assert!(parse(input).is_err(), "should reject {input}");
    }
}

#[test]
fn rejects_empty_input() {
    assert!(parse("").is_err());
    assert!(parse(" \n\t").is_err());
}

#[test]
fn rejects_duplicate_keys() {
    let error = parse(r#"{"a":1,"a":2}"#).unwrap_err();

    assert!(
        error.message.contains("duplicate object key"),
        "unexpected error: {error}"
    );
}

#[test]
fn preserves_object_order() {
    let value = parse(r#"{"b":1,"a":2}"#).unwrap();
    let keys: Vec<&str> = value
        .as_object()
        .unwrap()
        .iter()
        .map(|(key, _)| key.as_str())
        .collect();

    assert_eq!(keys, ["b", "a"]);
}

#[test]
fn reports_error_positions() {
    let trailing = parse("null\ntrue").unwrap_err();
    assert_eq!(trailing.line, 2);
    assert_eq!(trailing.column, 1);

    let number = parse("1e999").unwrap_err();
    assert_eq!(number.line, 1);
    assert_eq!(number.column, 1);
}

#[test]
fn parses_sample_scene() {
    let input = r#"{
        "imagen": { "ancho": 400, "alto": 225 },
        "camara": { "posicion": [0, 1, 3], "mira_a": [0, 0, -3], "fov": 60 },
        "fondo": [0.6, 0.8, 1.0],
        "luz_ambiental": 0.1,
        "luces": [
            { "posicion": [5, 5, 0], "intensidad": 1.0 }
        ],
        "objetos": [
            { "tipo": "esfera", "centro": [0, 0, -3], "radio": 1, "color": [0.9, 0.3, 0.2] },
            { "tipo": "plano", "punto": [0, -1, 0], "normal": [0, 1, 0], "color": [0.8, 0.8, 0.8] }
        ]
    }"#;

    let value = parse(input).unwrap();

    let image = value.get("imagen").unwrap();
    assert_eq!(image.get("ancho").unwrap().as_i64(), Some(400));
    assert_eq!(image.get("alto").unwrap().as_i64(), Some(225));

    let background = value.get("fondo").unwrap().as_array().unwrap();
    assert_eq!(background.len(), 3);
    assert_eq!(background[0].as_f64(), Some(0.6));

    let objects = value.get("objetos").unwrap().as_array().unwrap();
    assert_eq!(objects.len(), 2);

    assert_eq!(objects[0].get("tipo").unwrap().as_str(), Some("esfera"));
    assert_eq!(objects[0].get("radio").unwrap().as_f64(), Some(1.0));

    assert_eq!(objects[1].get("tipo").unwrap().as_str(), Some("plano"));
    assert_eq!(
        objects[1].get("normal").unwrap().as_array().unwrap().len(),
        3
    );
}
