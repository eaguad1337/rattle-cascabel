fn hex_value(byte: u8) -> Option<u8> {
    if byte >= b'0' && byte <= b'9' {
        Some(byte - b'0')
    } else if byte >= b'a' && byte <= b'f' {
        Some(byte - b'a' + 10)
    } else if byte >= b'A' && byte <= b'F' {
        Some(byte - b'A' + 10)
    } else {
        None
    }
}

/// Decodes `%XX` escapes. A `%` that isn't followed by two hex digits is kept
/// as it is. With `plus_is_space`, a `+` decodes to a space, as in a query.
pub fn percent_decode(input: &[u8], plus_is_space: bool) -> Vec<u8> {
    let mut out = Vec::with_capacity(input.len());
    let mut i = 0;
    while i < input.len() {
        let byte = input[i];
        if byte == b'%' && i + 2 < input.len() {
            match (hex_value(input[i + 1]), hex_value(input[i + 2])) {
                (Some(high), Some(low)) => {
                    out.push(high * 16 + low);
                    i += 3;
                    continue;
                }
                _ => {}
            }
        }
        if byte == b'+' && plus_is_space {
            out.push(b' ');
        } else {
            out.push(byte);
        }
        i += 1;
    }
    out
}

fn decode_component(input: &[u8]) -> Option<String> {
    match String::from_utf8(percent_decode(input, true)) {
        Ok(text) => Some(text),
        Err(_) => None,
    }
}

/// Splits `a=1&b=two` into pairs. A pair that doesn't decode to UTF-8 is
/// skipped, and a key with no `=` gets an empty value.
pub fn parse_query(query: &str) -> Vec<(String, String)> {
    let bytes = query.as_bytes();
    let mut pairs = Vec::new();
    let mut start = 0;
    while start <= bytes.len() {
        let mut end = start;
        while end < bytes.len() && bytes[end] != b'&' {
            end += 1;
        }
        if end > start {
            let mut split = start;
            while split < end && bytes[split] != b'=' {
                split += 1;
            }
            let key = decode_component(&bytes[start..split]);
            let value = if split < end {
                decode_component(&bytes[split + 1..end])
            } else {
                Some(String::new())
            };
            match (key, value) {
                (Some(key), Some(value)) => pairs.push((key, value)),
                _ => {}
            }
        }
        start = end + 1;
    }
    pairs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_escapes() {
        assert_eq!(percent_decode(b"a%20b", false), b"a b".to_vec());
        assert_eq!(percent_decode(b"a+b", true), b"a b".to_vec());
        assert_eq!(percent_decode(b"a+b", false), b"a+b".to_vec());
        assert_eq!(percent_decode(b"%e4%BD%a0", false), "你".as_bytes().to_vec());
    }

    #[test]
    fn keeps_broken_escapes() {
        assert_eq!(percent_decode(b"100%", false), b"100%".to_vec());
        assert_eq!(percent_decode(b"%4", false), b"%4".to_vec());
        assert_eq!(percent_decode(b"%zz1", false), b"%zz1".to_vec());
        assert_eq!(percent_decode(b"%41", false), b"A".to_vec());
    }

    #[test]
    fn splits_queries() {
        let pairs = parse_query("name=Ana+Mar%C3%ADa&flag&empty=&&x=1=2");
        assert_eq!(pairs.len(), 4);
        assert_eq!(pairs[0], (String::from("name"), String::from("Ana María")));
        assert_eq!(pairs[1], (String::from("flag"), String::new()));
        assert_eq!(pairs[2], (String::from("empty"), String::new()));
        assert_eq!(pairs[3], (String::from("x"), String::from("1=2")));
        assert!(parse_query("").is_empty());
        assert!(parse_query("bad=%ff").is_empty());
    }
}
