use serde_json::{Value, json};
use std::collections::BTreeSet;

include!(concat!(env!("OUT_DIR"), "/docs.rs"));

const SCHEME: &str = "nextural://";
const READ_LINES: usize = 400;
const EXCERPT_MAX: usize = 1_200;
const LINES_SHOWN: usize = 5;
const ROWS_SHOWN: usize = 4;
const COMMON: [&str; 20] = [
    "the", "an", "of", "to", "in", "on", "at", "is", "it", "and", "or", "for", "with", "how", "do",
    "does", "can", "after", "from", "by",
];

fn title(name: &str, text: &str) -> String {
    text.lines()
        .find_map(|l| l.strip_prefix("# "))
        .unwrap_or(name)
        .to_owned()
}

fn mime(name: &str) -> &'static str {
    if name.ends_with(".md") {
        "text/markdown"
    } else {
        "text/plain"
    }
}

fn find(name: &str) -> Option<(&'static str, &'static str)> {
    let name = name.strip_prefix(SCHEME).unwrap_or(name);
    FILES.iter().find(|(n, _)| *n == name).copied()
}

pub fn mentions(kind: &str) -> bool {
    let quoted = format!("`{kind}`");
    FILES.iter().any(|(_, text)| text.contains(&quoted))
}

pub fn about(kind: &str) -> Option<&'static str> {
    let quoted = format!("`{kind}`");
    let (_, guide) = find("docs/sdk/levels.md")?;
    let rows = guide
        .lines()
        .filter_map(|l| l.strip_prefix("| ")?.split_once(" | "));
    let mut rows = rows.filter(|(kinds, _)| kinds.contains(&quoted));
    rows.next()
        .map(|(_, does)| does.trim_end_matches([' ', '|']))
}

pub fn list() -> Value {
    FILES
        .iter()
        .map(|(name, text)| json!({"path": name, "title": title(name, text), "lines": text.lines().count()}))
        .collect()
}

pub fn read(name: &str, from: usize) -> Result<String, String> {
    let (name, text) =
        find(name).ok_or("No such document. Call read_doc without a path to list them.")?;
    let total = text.lines().count();
    let part: Vec<&str> = text
        .lines()
        .skip(from.saturating_sub(1))
        .take(READ_LINES)
        .collect();
    if part.is_empty() {
        return Err(format!("{name} has {total} lines."));
    }
    let end = from.max(1) + part.len() - 1;
    let mut out = part.join("\n");
    if end < total {
        out.push_str(&format!(
            "\n\n[Lines {}-{end} of {total}. Call read_doc again with from_line {}.]",
            from.max(1),
            end + 1
        ));
    }
    Ok(out)
}

struct Section<'a> {
    path: &'a str,
    heading: &'a str,
    line: usize,
    lines: Vec<&'a str>,
}

fn sections() -> Vec<Section<'static>> {
    let mut all = Vec::new();
    for (path, text) in FILES {
        let mut section = Section {
            path,
            heading: path,
            line: 1,
            lines: Vec::new(),
        };
        let mut fenced = false;
        for (i, line) in text.lines().enumerate() {
            fenced ^= line.trim_start().starts_with("```");
            if path.ends_with(".md") && !fenced && line.starts_with('#') {
                all.push(std::mem::replace(
                    &mut section,
                    Section {
                        path,
                        heading: line.trim_start_matches('#').trim(),
                        line: i + 1,
                        lines: Vec::new(),
                    },
                ));
            }
            section.lines.push(line);
        }
        all.push(section);
    }
    all
}

fn excerpt(section: &Section, hits: &[usize]) -> (usize, String) {
    let most = hits.iter().copied().max().unwrap_or_default();
    let best = hits.iter().position(|n| *n == most).unwrap_or_default();
    let row = |i: usize| section.lines.get(i).is_some_and(|l| l.starts_with('|'));
    let mut shown = BTreeSet::new();
    if row(best) {
        let top = (0..best).rev().take_while(|i| row(*i)).last();
        shown.extend(top.into_iter().flat_map(|i| [i, i + 1]));
        let rows = (best..hits.len()).filter(|i| row(*i) && hits.get(*i) == Some(&most));
        shown.extend(rows.take(ROWS_SHOWN));
    } else {
        shown.extend(best.saturating_sub(1)..best + LINES_SHOWN);
    }
    let mut text = String::new();
    for line in shown.iter().filter_map(|i| section.lines.get(*i)) {
        if !text.is_empty() && text.len() + line.len() > EXCERPT_MAX {
            break;
        }
        text.push_str(line);
        text.push('\n');
    }
    (section.line + best, text.trim_end().to_owned())
}

pub fn search(query: &str, limit: usize) -> Value {
    let words: BTreeSet<String> = query
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric() && c != '_' && c != '.')
        .map(|w| w.trim_matches('.').to_owned())
        .filter(|w| w.len() > 1 && !COMMON.contains(&w.as_str()))
        .collect();
    let all = sections();
    let texts: Vec<Vec<String>> = all
        .iter()
        .map(|s| s.lines.iter().map(|l| l.to_lowercase()).collect())
        .collect();
    let weights: Vec<(&String, f64)> = words
        .iter()
        .map(|word| {
            let holds = |t: &&Vec<String>| t.iter().any(|l| l.contains(word.as_str()));
            let with = texts.iter().filter(holds).count().max(1);
            (word, (1.0 + texts.len() as f64 / with as f64).ln())
        })
        .collect();
    let mut scored = Vec::new();
    for (section, lines) in all.iter().zip(&texts) {
        let heading = section.heading.to_lowercase();
        let mut score = 0.0;
        for (word, weight) in &weights {
            let found = lines.iter().filter(|l| l.contains(word.as_str())).count();
            if found > 0 {
                score += weight * (1.0 + found.min(5) as f64 / 10.0);
            }
            if heading.contains(word.as_str()) {
                score += weight * 0.8;
            }
        }
        let hits: Vec<usize> = lines
            .iter()
            .map(|l| words.iter().filter(|w| l.contains(w.as_str())).count())
            .collect();
        let together = hits.iter().max().copied().unwrap_or_default();
        score *= 1.0 + together as f64 / 10.0;
        if section.path.starts_with("docs/sdk") || section.path.starts_with("docs/design") {
            score *= 1.25;
        }
        if score > 0.0 {
            let (line, text) = excerpt(section, &hits);
            let row = json!({
                "path": section.path,
                "heading": section.heading,
                "line": line,
                "text": text,
            });
            scored.push((score, row));
        }
    }
    scored.sort_by(|a, b| b.0.total_cmp(&a.0));
    scored.into_iter().take(limit).map(|(_, v)| v).collect()
}

pub fn resources() -> Value {
    FILES
        .iter()
        .map(|(name, text)| {
            json!({
                "uri": format!("{SCHEME}{name}"),
                "name": name,
                "title": title(name, text),
                "mimeType": mime(name),
                "size": text.len(),
            })
        })
        .collect()
}

pub fn resource(uri: &str) -> Option<Value> {
    let (name, text) = uri.starts_with(SCHEME).then(|| find(uri))??;
    Some(json!([{"uri": uri, "mimeType": mime(name), "text": text}]))
}

pub fn prompt() -> Value {
    json!([{
        "name": "make_a_mod",
        "title": "Make me a mod",
        "description": "Takes an idea for Zortch from nothing to a mod that has been checked, played and looked at.",
        "arguments": [{
            "name": "idea",
            "description": "What the mod should be, in the player's own words.",
            "required": false
        }]
    }])
}

pub fn prompt_text(idea: &str) -> String {
    let design = FILES.iter().any(|(n, _)| n.starts_with("docs/design/"));
    let idea = if idea.trim().is_empty() {
        "Ask the player what they want first: a change to the game as it is, or new maps to play."
    } else {
        idea.trim()
    };
    let design = if design {
        "Read each file under docs/design that read_doc lists, and follow them. They say what makes a Zortch map and fight good."
    } else {
        "Look at how the stock maps do it with list_stock_maps and describe_map."
    };
    format!(
        "Make a mod for the game Zortch with the nextural tools.\n\n\
         The idea: {idea}\n\n\
         1. Read docs/sdk/README.md with read_doc, then search_docs for each thing the idea needs. Use only calls and files the docs describe.\n\
         2. {design}\n\
         3. Call create_mod. Use kind \"campaign\" when the idea needs new maps and \"mod\" when it changes the game as it is.\n\
         4. Write the scripts and data with write_file. Make each map with build_map.\n\
         5. Call check_mod and fix every problem it lists.\n\
         6. Call install_mod, then walk_through on each new map. It must reach the exit. Look at the picture of each room and say what it shows. Use run_game with steps to look closer at one place, a fight or a script.\n\
         7. Change what looks or plays wrong and go round again from step 4.\n\n\
         When it is done, tell the player what the mod does, where it is in the MODS menu, what you saw in the game and what you could not test."
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rare_word_outweighs_common_ones_and_a_table_row_is_shown_whole() {
        let found = search("the player in a map with antilight", 3).to_string();
        assert!(found.contains("antilight"), "{found}");
        let rows = search("telezone", 8);
        let texts = rows.as_array().into_iter().flatten();
        let mut texts = texts.filter_map(|r| r.get("text")?.as_str());
        assert!(texts.all(|t| t.lines().all(|l| !l.starts_with('|') || l.ends_with('|'))));
    }
}
