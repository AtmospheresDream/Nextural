use super::*;
use std::collections::BTreeSet;

pub(super) fn last_valid(s: &str) -> bool {
    s.split_once(':')
        .is_some_and(|(id, camp)| mod_id(id).is_ok() && local(camp).is_ok())
}

#[derive(Default)]
pub(super) struct Selection {
    pub ids: Vec<Id>,
    pub last: Field<58>,
    pub mismatch: i32,
    pub trace_vfs: bool,
    pub lighting: u8,
}

pub(super) fn readable(data: &[u8]) -> String {
    let mut text = String::with_capacity(data.len());
    for chunk in data.utf8_chunks() {
        let mut chars = chunk.valid().chars().peekable();
        while let Some(c) = chars.next() {
            if !c.is_control()
                || matches!(c, '\t' | '\n')
                || (c == '\r' && chars.peek() == Some(&'\n'))
            {
                text.push(c);
            } else {
                text.extend(std::iter::repeat_n('?', c.len_utf8()));
            }
        }
        text.extend(std::iter::repeat_n('?', chunk.invalid().len()));
    }
    text
}

pub(super) fn active(lines: &Lines<'_>, mut warn: impl FnMut(u32, &str)) -> Parsed<Selection> {
    let mut result = Selection::default();
    let mut seen = BTreeSet::new();
    for (line, s) in lines.iter() {
        let Some((key, value)) = pair(s) else {
            warn(line, "not a key = value line, ignored");
            continue;
        };
        if !matches!(
            key,
            "format"
                | "enabled"
                | "last_campaign"
                | "allow_hash_mismatch"
                | "trace_vfs"
                | "lighting"
        ) {
            warn(line, "unknown key ignored");
            continue;
        }
        if key != "enabled" && !seen.insert(key) {
            warn(line, "repeated key ignored");
            continue;
        }
        match key {
            "format" if integer(value) == Ok(1) => (),
            "format" => {
                return Err(Diagnostic::new(
                    E::Value,
                    line,
                    "only format = 1 can be read",
                ));
            }
            "enabled" => {
                for id in value.split(',').map(trim).filter(|id| !id.is_empty()) {
                    match mod_id(id) {
                        Ok(id) => result.ids.push(id),
                        Err(_) => warn(line, &format!("{id} is not a mod folder name, ignored")),
                    }
                }
            }
            "last_campaign" if last_valid(value) => result.last = Field::new(value),
            "lighting" if matches!(value, "off" | "old" | "normal" | "high") => {
                result.lighting = match value {
                    "off" => 1,
                    "old" => 2,
                    "high" => 4,
                    _ => 3,
                };
            }
            "trace_vfs" if matches!(value, "0" | "1") => result.trace_vfs = value == "1",
            "allow_hash_mismatch" if matches!(value, "0" | "1") => {
                result.mismatch = i32::from(value == "1")
            }
            _ => warn(line, "invalid value ignored"),
        }
    }
    if !seen.contains("format") {
        warn(0, "the line format = 1 is missing");
    }
    Ok(result)
}

pub(super) fn order(lines: &Lines<'_>, mut warn: impl FnMut(u32, &str)) -> Vec<Id> {
    lines
        .iter()
        .filter_map(|(n, s)| match mod_id(s) {
            Ok(id) => Some(id),
            Err(_) => {
                warn(n, "invalid or unknown id ignored");
                None
            }
        })
        .collect()
}

fn validate(ids: &[Id]) -> Result<()> {
    for id in ids {
        id.cstr()?;
        mod_id(id.text())?;
    }
    Ok(())
}

pub(super) fn write_order(ids: &[Id]) -> Result<String> {
    if ids.len() > LINES {
        return Err(E::Limit);
    }
    validate(ids)?;
    let len = ids
        .iter()
        .fold(ids.len(), |n, id| n.saturating_add(id.bytes().len()));
    if len > FILE_MAX {
        return Err(E::Limit);
    }
    let mut out = String::with_capacity(len);
    for id in ids {
        out.push_str(id.text());
        out.push('\n')
    }
    Ok(out)
}

pub(super) fn write_active(
    ids: &[Id],
    last: &str,
    mismatch: i32,
    trace: bool,
    lighting: u8,
) -> Result<String> {
    if lighting > 4
        || ids.len() > FILE_MAX
        || (!last.is_empty() && !last_valid(last))
        || !matches!(mismatch, 0 | 1)
    {
        return Err(E::Value);
    }
    validate(ids)?;
    let capacity = ids
        .len()
        .saturating_mul(43)
        .saturating_add(128)
        .min(FILE_MAX);
    let mut out = String::with_capacity(capacity);
    let mut add = |s: &str| {
        if out.len().saturating_add(s.len()) > FILE_MAX {
            return Err(E::Limit);
        }
        out.push_str(s);
        Ok(())
    };
    add("format = 1\n")?;
    let mut lines = 2usize
        .saturating_add(usize::from(!last.is_empty()))
        .saturating_add(usize::from(trace))
        .saturating_add(usize::from(lighting != 0));
    let mut col = 0usize;
    for id in ids {
        let n = id.bytes().len();
        if col == 0 || col.saturating_add(2).saturating_add(n) > LINE_MAX {
            if col != 0 {
                add("\n")?
            }
            lines = lines.saturating_add(1);
            if lines > LINES {
                return Err(E::Limit);
            }
            add("enabled = ")?;
            col = 10;
        } else {
            add(", ")?;
            col = col.saturating_add(2);
        }
        add(id.text())?;
        col = col.saturating_add(n);
    }
    if col != 0 {
        add("\n")?
    }
    if !last.is_empty() {
        add("last_campaign = ")?;
        add(last)?;
        add("\n")?;
    }
    if lighting != 0 {
        add("lighting = ")?;
        add(["", "off", "old", "normal", "high"]
            .get(usize::from(lighting))
            .ok_or(E::Value)?)?;
        add("\n")?;
    }
    if trace {
        add("trace_vfs = 1\n")?;
    }
    add(if mismatch == 1 {
        "allow_hash_mismatch = 1\n"
    } else {
        "allow_hash_mismatch = 0\n"
    })?;
    Ok(out)
}
