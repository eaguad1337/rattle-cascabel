//! A small JSON value, parser and writer for Cascabel.
//!
//! Objects keep their keys in insertion order, in a plain vector. Parsing
//! follows RFC 8259 and limits nesting, so hostile input can't overflow the
//! stack.

/// How deep arrays and objects may nest when parsing.
pub const MAX_DEPTH: usize = 64;

/// A JSON value.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Array(Vec<Value>),
    Object(Vec<(String, Value)>),
}

/// Where and why parsing stopped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JsonError {
    pub position: usize,
    pub message: &'static str,
}

impl Value {
    /// An empty object, to fill with [`Value::with`].
    pub fn object() -> Value {
        Value::Object(Vec::new())
    }

    /// An empty array, to fill with [`Value::push`].
    pub fn array() -> Value {
        Value::Array(Vec::new())
    }

    pub fn string(text: &str) -> Value {
        Value::String(String::from(text))
    }

    pub fn number(value: f64) -> Value {
        Value::Number(value)
    }

    /// Sets a key of an object and returns it, so calls can chain. On a value
    /// that isn't an object, this does nothing.
    pub fn with(mut self, key: &str, value: Value) -> Value {
        self.insert(key, value);
        self
    }

    /// Sets a key of an object, replacing an earlier value.
    pub fn insert(&mut self, key: &str, value: Value) {
        match self {
            Value::Object(entries) => {
                let mut i = 0;
                while i < entries.len() {
                    if entries[i].0.as_str() == key {
                        entries[i].1 = value;
                        return;
                    }
                    i += 1;
                }
                entries.push((String::from(key), value));
            }
            _ => {}
        }
    }

    /// Appends to an array and returns it. On a value that isn't an array,
    /// this does nothing.
    pub fn push(mut self, value: Value) -> Value {
        match &mut self {
            Value::Array(items) => items.push(value),
            _ => {}
        }
        self
    }

    /// A key of an object.
    pub fn get(&self, key: &str) -> Option<&Value> {
        match self {
            Value::Object(entries) => {
                let mut i = 0;
                while i < entries.len() {
                    if entries[i].0.as_str() == key {
                        return Some(&entries[i].1);
                    }
                    i += 1;
                }
                None
            }
            _ => None,
        }
    }

    /// An element of an array.
    pub fn at(&self, index: usize) -> Option<&Value> {
        match self {
            Value::Array(items) => {
                if index < items.len() {
                    Some(&items[index])
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::String(text) => Some(text.as_str()),
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Value::Number(value) => Some(*value),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Value::Bool(value) => Some(*value),
            _ => None,
        }
    }

    pub fn is_null(&self) -> bool {
        match self {
            Value::Null => true,
            _ => false,
        }
    }

    /// Compact JSON text. A number that isn't finite is written as `null`.
    pub fn to_json(&self) -> String {
        let mut out = String::new();
        write_value(self, &mut out);
        out
    }
}

fn write_string(text: &str, out: &mut String) {
    out.push('"');
    for character in text.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            other => {
                let code = other as u32;
                if code < 0x20 {
                    let digits = "0123456789abcdef".as_bytes();
                    out.push_str("\\u00");
                    out.push(digits[(code / 16) as usize] as char);
                    out.push(digits[(code % 16) as usize] as char);
                } else {
                    out.push(other);
                }
            }
        }
    }
    out.push('"');
}

fn write_number(value: f64, out: &mut String) {
    if value != value || value == f64::INFINITY || value == f64::NEG_INFINITY {
        out.push_str("null");
        return;
    }
    let limit = 9_007_199_254_740_992.0;
    let whole = value as i64;
    if value > -limit && value < limit && (whole as f64) == value {
        out.push_str(format!("{}", whole).as_str());
    } else {
        out.push_str(format!("{}", value).as_str());
    }
}

fn write_value(value: &Value, out: &mut String) {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(true) => out.push_str("true"),
        Value::Bool(false) => out.push_str("false"),
        Value::Number(number) => write_number(*number, out),
        Value::String(text) => write_string(text.as_str(), out),
        Value::Array(items) => {
            out.push('[');
            let mut i = 0;
            while i < items.len() {
                if i > 0 {
                    out.push(',');
                }
                write_value(&items[i], out);
                i += 1;
            }
            out.push(']');
        }
        Value::Object(entries) => {
            out.push('{');
            let mut i = 0;
            while i < entries.len() {
                if i > 0 {
                    out.push(',');
                }
                write_string(entries[i].0.as_str(), out);
                out.push(':');
                write_value(&entries[i].1, out);
                i += 1;
            }
            out.push('}');
        }
    }
}

struct Parser<'a> {
    bytes: &'a [u8],
    position: usize,
}

fn hex_digit(byte: u8) -> Option<u32> {
    if byte >= b'0' && byte <= b'9' {
        Some((byte - b'0') as u32)
    } else if byte >= b'a' && byte <= b'f' {
        Some((byte - b'a') as u32 + 10)
    } else if byte >= b'A' && byte <= b'F' {
        Some((byte - b'A') as u32 + 10)
    } else {
        None
    }
}

impl<'a> Parser<'a> {
    fn fail<T>(&self, message: &'static str) -> Result<T, JsonError> {
        Err(JsonError { position: self.position, message })
    }

    fn peek(&self) -> Option<u8> {
        if self.position < self.bytes.len() {
            Some(self.bytes[self.position])
        } else {
            None
        }
    }

    fn skip_whitespace(&mut self) {
        while self.position < self.bytes.len() {
            match self.bytes[self.position] {
                b' ' | b'\t' | b'\n' | b'\r' => self.position += 1,
                _ => break,
            }
        }
    }

    fn word(&mut self, word: &str, value: Value) -> Result<Value, JsonError> {
        let expected = word.as_bytes();
        let end = self.position + expected.len();
        if end > self.bytes.len() {
            return self.fail("unexpected end of input");
        }
        let mut i = 0;
        while i < expected.len() {
            if self.bytes[self.position + i] != expected[i] {
                return self.fail("unexpected token");
            }
            i += 1;
        }
        self.position = end;
        Ok(value)
    }

    fn digits(&mut self) -> usize {
        let start = self.position;
        while self.position < self.bytes.len()
            && self.bytes[self.position] >= b'0'
            && self.bytes[self.position] <= b'9'
        {
            self.position += 1;
        }
        self.position - start
    }

    fn number(&mut self) -> Result<Value, JsonError> {
        let start = self.position;
        if self.peek() == Some(b'-') {
            self.position += 1;
        }
        let integer_start = self.position;
        let integer_digits = self.digits();
        if integer_digits == 0 {
            return self.fail("expected a digit");
        }
        if integer_digits > 1 && self.bytes[integer_start] == b'0' {
            self.position = integer_start;
            return self.fail("a number can't have a leading zero");
        }
        if self.peek() == Some(b'.') {
            self.position += 1;
            if self.digits() == 0 {
                return self.fail("expected a digit after the decimal point");
            }
        }
        if self.peek() == Some(b'e') || self.peek() == Some(b'E') {
            self.position += 1;
            if self.peek() == Some(b'+') || self.peek() == Some(b'-') {
                self.position += 1;
            }
            if self.digits() == 0 {
                return self.fail("expected a digit in the exponent");
            }
        }
        // The slice is ASCII digits, signs and a point, by the checks above.
        let text = match std::str::from_utf8(&self.bytes[start..self.position]) {
            Ok(text) => text,
            Err(_) => return self.fail("invalid number"),
        };
        match text.parse::<f64>() {
            Ok(value) => Ok(Value::Number(value)),
            Err(_) => self.fail("invalid number"),
        }
    }

    fn hex4(&mut self) -> Result<u32, JsonError> {
        if self.position + 4 > self.bytes.len() {
            return self.fail("unexpected end of input in a \\u escape");
        }
        let mut code = 0;
        let mut i = 0;
        while i < 4 {
            match hex_digit(self.bytes[self.position + i]) {
                Some(digit) => code = code * 16 + digit,
                None => return self.fail("invalid \\u escape"),
            }
            i += 1;
        }
        self.position += 4;
        Ok(code)
    }

    fn escape(&mut self, out: &mut Vec<u8>) -> Result<(), JsonError> {
        let byte = match self.peek() {
            Some(byte) => byte,
            None => return self.fail("unexpected end of input in a string"),
        };
        self.position += 1;
        let plain = match byte {
            b'"' => b'"',
            b'\\' => b'\\',
            b'/' => b'/',
            b'b' => 0x08,
            b'f' => 0x0c,
            b'n' => b'\n',
            b'r' => b'\r',
            b't' => b'\t',
            b'u' => {
                let mut code = self.hex4()?;
                if code >= 0xd800 && code < 0xdc00 {
                    let is_pair = self.position + 2 <= self.bytes.len()
                        && self.bytes[self.position] == b'\\'
                        && self.bytes[self.position + 1] == b'u';
                    if !is_pair {
                        return self.fail("unpaired surrogate in a \\u escape");
                    }
                    self.position += 2;
                    let low = self.hex4()?;
                    if low < 0xdc00 || low > 0xdfff {
                        return self.fail("unpaired surrogate in a \\u escape");
                    }
                    code = 0x10000 + ((code - 0xd800) << 10) + (low - 0xdc00);
                } else if code >= 0xdc00 && code <= 0xdfff {
                    return self.fail("unpaired surrogate in a \\u escape");
                }
                match char::from_u32(code) {
                    Some(character) => {
                        let mut buffer = [0u8; 4];
                        out.extend_from_slice(character.encode_utf8(&mut buffer).as_bytes());
                    }
                    None => return self.fail("invalid \\u escape"),
                }
                return Ok(());
            }
            _ => {
                self.position -= 1;
                return self.fail("invalid escape");
            }
        };
        out.push(plain);
        Ok(())
    }

    fn string(&mut self) -> Result<String, JsonError> {
        self.position += 1;
        let mut out = Vec::new();
        loop {
            let byte = match self.peek() {
                Some(byte) => byte,
                None => return self.fail("unexpected end of input in a string"),
            };
            if byte == b'"' {
                self.position += 1;
                break;
            }
            if byte < 0x20 {
                return self.fail("control character in a string");
            }
            self.position += 1;
            if byte == b'\\' {
                self.escape(&mut out)?;
            } else {
                out.push(byte);
            }
        }
        // The input was a `&str` and escapes add whole characters, so this is UTF-8.
        match String::from_utf8(out) {
            Ok(text) => Ok(text),
            Err(_) => self.fail("invalid UTF-8 in a string"),
        }
    }

    fn array(&mut self, depth: usize) -> Result<Value, JsonError> {
        self.position += 1;
        let mut items = Vec::new();
        self.skip_whitespace();
        if self.peek() == Some(b']') {
            self.position += 1;
            return Ok(Value::Array(items));
        }
        loop {
            items.push(self.value(depth + 1)?);
            self.skip_whitespace();
            match self.peek() {
                Some(b',') => self.position += 1,
                Some(b']') => {
                    self.position += 1;
                    return Ok(Value::Array(items));
                }
                _ => return self.fail("expected `,` or `]`"),
            }
        }
    }

    fn object(&mut self, depth: usize) -> Result<Value, JsonError> {
        self.position += 1;
        let mut result = Value::object();
        self.skip_whitespace();
        if self.peek() == Some(b'}') {
            self.position += 1;
            return Ok(result);
        }
        loop {
            self.skip_whitespace();
            if self.peek() != Some(b'"') {
                return self.fail("expected a string key");
            }
            let key = self.string()?;
            self.skip_whitespace();
            if self.peek() != Some(b':') {
                return self.fail("expected `:`");
            }
            self.position += 1;
            let value = self.value(depth + 1)?;
            // A repeated key keeps its last value.
            result.insert(key.as_str(), value);
            self.skip_whitespace();
            match self.peek() {
                Some(b',') => self.position += 1,
                Some(b'}') => {
                    self.position += 1;
                    return Ok(result);
                }
                _ => return self.fail("expected `,` or `}`"),
            }
        }
    }

    fn value(&mut self, depth: usize) -> Result<Value, JsonError> {
        if depth > MAX_DEPTH {
            return self.fail("nesting is too deep");
        }
        self.skip_whitespace();
        match self.peek() {
            None => self.fail("unexpected end of input"),
            Some(b'n') => self.word("null", Value::Null),
            Some(b't') => self.word("true", Value::Bool(true)),
            Some(b'f') => self.word("false", Value::Bool(false)),
            Some(b'"') => {
                let text = self.string()?;
                Ok(Value::String(text))
            }
            Some(b'[') => self.array(depth),
            Some(b'{') => self.object(depth),
            Some(byte) => {
                if byte == b'-' || (byte >= b'0' && byte <= b'9') {
                    self.number()
                } else {
                    self.fail("unexpected token")
                }
            }
        }
    }
}

/// Parses one JSON document. Anything but whitespace after it is an error.
pub fn parse(text: &str) -> Result<Value, JsonError> {
    let mut parser = Parser { bytes: text.as_bytes(), position: 0 };
    let value = parser.value(0)?;
    parser.skip_whitespace();
    if parser.position != text.len() {
        return parser.fail("unexpected text after the value");
    }
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_values() {
        let value = Value::object()
            .with("name", Value::string("Ana \"la\" María\n"))
            .with("age", Value::number(31.0))
            .with("ratio", Value::number(0.5))
            .with("tags", Value::array().push(Value::Bool(true)).push(Value::Null))
            .with("nan", Value::number(f64::NAN));
        assert_eq!(
            value.to_json(),
            "{\"name\":\"Ana \\\"la\\\" María\\n\",\"age\":31,\"ratio\":0.5,\"tags\":[true,null],\"nan\":null}"
        );
        assert_eq!(Value::string("\u{1}").to_json(), "\"\\u0001\"");
        assert_eq!(Value::number(-3.0).to_json(), "-3");
    }

    #[test]
    fn parses_values() {
        let value = parse(" {\"a\": [1, -2.5e1, true, null], \"b\": {\"c\": \"d\"}, \"a2\": 0} ").unwrap();
        assert_eq!(value.get("a").unwrap().at(0).unwrap().as_f64(), Some(1.0));
        assert_eq!(value.get("a").unwrap().at(1).unwrap().as_f64(), Some(-25.0));
        assert_eq!(value.get("a").unwrap().at(2).unwrap().as_bool(), Some(true));
        assert!(value.get("a").unwrap().at(3).unwrap().is_null());
        assert_eq!(value.get("b").unwrap().get("c").unwrap().as_str(), Some("d"));
        assert_eq!(value.get("missing"), None);
        assert_eq!(parse("[]").unwrap(), Value::array());
        assert_eq!(parse("{}").unwrap(), Value::object());
    }

    #[test]
    fn parses_escapes() {
        let value = parse("\"a\\n\\t\\\"\\\\\\/\\u00e9\\ud83d\\ude00 ñ\"").unwrap();
        assert_eq!(value.as_str(), Some("a\n\t\"\\/é😀 ñ"));
    }

    #[test]
    fn round_trips() {
        let text = "{\"users\":[{\"id\":1,\"name\":\"Ana\"},{\"id\":2,\"name\":\"Luis\"}],\"ok\":true}";
        assert_eq!(parse(text).unwrap().to_json(), text);
    }

    #[test]
    fn keeps_the_last_of_a_repeated_key() {
        assert_eq!(parse("{\"a\":1,\"a\":2}").unwrap().to_json(), "{\"a\":2}");
    }

    #[test]
    fn refuses_bad_input() {
        let bad = [
            "", "nul", "tru", "[1,]", "[1 2]", "{\"a\"}", "{\"a\":}", "{a:1}", "{\"a\":1,}", "01", "1.", ".5",
            "-", "1e", "\"abc", "\"\\x\"", "\"\\ud800\"", "\"\\udc00\"", "\"\\u12\"", "\"a\nb\"", "1 2", "[", "{",
            "+1", "NaN",
        ];
        let mut i = 0;
        while i < bad.len() {
            assert!(parse(bad[i]).is_err(), "accepted {:?}", bad[i]);
            i += 1;
        }
    }

    #[test]
    fn limits_depth() {
        let deep = format!("{}{}", "[".repeat(MAX_DEPTH + 2), "]".repeat(MAX_DEPTH + 2));
        assert_eq!(parse(deep.as_str()).unwrap_err().message, "nesting is too deep");
        let fine = format!("{}{}", "[".repeat(MAX_DEPTH), "]".repeat(MAX_DEPTH));
        assert!(parse(fine.as_str()).is_ok());
    }
}
