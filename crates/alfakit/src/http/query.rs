//! Query strings with PHP's bracket syntax (`records[0]=1&arguments[step]=2`) as JSON, the
//! way the renderers' `buildQuery()` writes them.

use serde_json::{Map, Value};

fn decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;

    while index < bytes.len() {
        match bytes[index] {
            b'+' => decoded.push(b' '),
            b'%' if index + 2 < bytes.len() => {
                match u8::from_str_radix(std::str::from_utf8(&bytes[index + 1..index + 3]).unwrap_or("zz"), 16) {
                    Ok(byte) => {
                        decoded.push(byte);
                        index += 2;
                    }
                    Err(_) => decoded.push(b'%'),
                }
            }
            byte => decoded.push(byte),
        }
        index += 1;
    }

    String::from_utf8_lossy(&decoded).into_owned()
}

/// `records[0]` → `["records", "0"]`.
fn key_path(key: &str) -> Vec<String> {
    let Some(open) = key.find('[') else { return vec![key.to_owned()] };
    let mut path = vec![key[..open].to_owned()];
    let mut rest = &key[open..];

    while let Some(stripped) = rest.strip_prefix('[') {
        let Some(close) = stripped.find(']') else { break };
        path.push(stripped[..close].to_owned());
        rest = &stripped[close + 1..];
    }

    path
}

fn insert(target: &mut Value, path: &[String], value: Value) {
    let Some((first, rest)) = path.split_first() else { return };

    if !target.is_object() {
        *target = Value::Object(Map::new());
    }

    let Value::Object(object) = target else { return };
    let key = if first.is_empty() { object.len().to_string() } else { first.clone() };

    if rest.is_empty() {
        object.insert(key, value);
    } else {
        insert(object.entry(key).or_insert(Value::Null), rest, value);
    }
}

/// Objects whose keys are 0, 1, 2… become arrays.
fn listify(value: Value) -> Value {
    match value {
        Value::Object(object) => {
            let is_list = !object.is_empty() && object.keys().enumerate().all(|(index, key)| key.parse::<usize>() == Ok(index));
            let object: Map<String, Value> = object.into_iter().map(|(key, value)| (key, listify(value))).collect();

            if is_list { Value::Array(object.into_iter().map(|(_, value)| value).collect()) } else { Value::Object(object) }
        }
        other => other,
    }
}

/// Parses a raw query string into a JSON object.
pub fn parse(raw: &str) -> Value {
    let mut root = Value::Object(Map::new());

    for pair in raw.split('&').filter(|pair| !pair.is_empty()) {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        insert(&mut root, &key_path(&decode(key)), Value::String(decode(value)));
    }

    listify(root)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    #[test]
    fn brackets() {
        assert_eq!(
            super::parse("token=a%2Bb&action=go&records%5B0%5D=1&records%5B1%5D=2&arguments[step]=2&bulk=1"),
            json!({ "token": "a+b", "action": "go", "records": ["1", "2"], "arguments": { "step": "2" }, "bulk": "1" })
        );
    }
}
