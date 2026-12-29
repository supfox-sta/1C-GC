//! Human-readable view of the same schema used by --format json.
use serde_json::Value;
use std::io::{self, Write};

pub(super) fn write(out: &mut impl Write, node: &Value, indent: usize) -> io::Result<()> {
    match node {
        Value::Array(children) => {
            for child in children {
                write(out, child, indent)?;
            }
        }
        Value::Object(fields) => {
            let kind = node["kind"].as_str().unwrap_or("Node");
            write!(out, "{:indent$}{kind}", "")?;
            for key in ["name", "operator", "value"] {
                let v = &node[key];
                if !v.is_null() && !v.is_object() && !v.is_array() {
                    if let Some(s) = v.as_str().filter(|_| key != "value") {
                        write!(out, ": {s}")?;
                    } else {
                        write!(out, ": {v}")?;
                    }
                }
            }
            writeln!(out)?;
            for (key, value) in fields {
                if matches!(key.as_str(), "kind" | "span")
                    || value.is_null()
                    || value.as_array().is_some_and(Vec::is_empty)
                {
                    continue;
                }
                if value.is_object() || value.is_array() {
                    writeln!(out, "{:indent$}  {key}", "")?;
                    write(out, value, indent + 4)?;
                } else if !matches!(key.as_str(), "name" | "operator" | "value") {
                    writeln!(out, "{:indent$}  {key}: {value}", "")?;
                }
            }
        }
        other => writeln!(out, "{:indent$}{other}", "")?,
    }
    Ok(())
}
