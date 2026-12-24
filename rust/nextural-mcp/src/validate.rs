use serde_json::{Map, Value};

fn number(schema: &Value, name: &str) -> Option<u64> {
    schema.get(name).and_then(Value::as_u64)
}

pub fn validate(schema: &Value, value: &Value, at: &str) -> Result<(), String> {
    let kind = schema.get("type").and_then(Value::as_str).unwrap_or("any");
    let good = match kind {
        "object" => value.is_object(),
        "array" => value.is_array(),
        "string" => value.is_string(),
        "integer" => value.is_u64() || value.is_i64(),
        "number" => value.is_number(),
        "boolean" => value.is_boolean(),
        _ => true,
    };
    if !good {
        return Err(format!("{at} must be of type {kind}."));
    }
    if let Some(allowed) = schema.get("enum").and_then(Value::as_array)
        && !allowed.contains(value)
    {
        let names: Vec<String> = allowed
            .iter()
            .map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_owned))
            .collect();
        return Err(format!("{at} must be one of: {}.", names.join(", ")));
    }
    if let Some(text) = value.as_str()
        && let Some(most) = number(schema, "maxLength")
        && text.chars().count() as u64 > most
    {
        return Err(format!("{at} can be {most} characters at most."));
    }
    if matches!(kind, "integer" | "number") {
        let low = schema.get("minimum").and_then(Value::as_f64);
        let high = schema.get("maximum").and_then(Value::as_f64);
        let n = value.as_f64().unwrap_or(f64::INFINITY);
        if low.is_some_and(|l| n < l) || high.is_some_and(|h| n > h) {
            return Err(format!(
                "{at} must be between {} and {}.",
                low.unwrap_or(f64::MIN),
                high.unwrap_or(f64::MAX)
            ));
        }
    }
    if let Some(items) = value.as_array() {
        let count = items.len() as u64;
        let fewest = number(schema, "minItems").unwrap_or(0);
        let most = number(schema, "maxItems").unwrap_or(u64::MAX);
        if count < fewest {
            return Err(format!("{at} needs at least {fewest} items."));
        }
        if count > most {
            return Err(format!("{at} can hold at most {most} items."));
        }
        if let Some(each) = schema.get("items") {
            for (i, item) in items.iter().enumerate() {
                validate(each, item, &format!("{at}[{i}]"))?;
            }
        }
    }
    if let Some(fields) = value.as_object() {
        object(schema, fields, at)?;
    }
    Ok(())
}

fn object(schema: &Value, fields: &Map<String, Value>, at: &str) -> Result<(), String> {
    let needed = schema.get("required").and_then(Value::as_array);
    let missing: Vec<&str> = needed
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|name| !fields.contains_key(*name))
        .collect();
    if !missing.is_empty() {
        return Err(format!("{at} needs {}.", missing.join(" and ")));
    }
    let known = schema.get("properties").and_then(Value::as_object);
    let closed = schema.get("additionalProperties") == Some(&Value::Bool(false));
    for (name, value) in fields {
        match known.and_then(|k| k.get(name)) {
            Some(schema) => validate(schema, value, &format!("{at}.{name:.40}"))?,
            None if closed => {
                let names: Vec<&str> =
                    known.map_or(Vec::new(), |k| k.keys().map(String::as_str).collect());
                return Err(format!(
                    "{at} has no field {name:.40}. It takes: {}.",
                    names.join(", ")
                ));
            }
            None => {}
        }
    }
    Ok(())
}
