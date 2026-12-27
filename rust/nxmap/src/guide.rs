use crate::check::{COORDINATE_MAX, SECTORS_MAX, SURFACES_MAX, ZONES_MAX};
use crate::map::{Vec3, read_map, stock_maps};
use crate::measure::{at_place, measure_stock, worth};
use nxparse::{content, gamedata};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const NUMBERS: &str = "numbers.md";
const PLACES: &str = "places.md";
const ANCHOR: &str = "| <a id=\"";
const LINK: &str = "](numbers.md#";
const PLACE_KEYS: [&str; 4] = ["size", "height", "light", "enemies"];
const NOT_RULES: [&str; 5] = [
    "README.md",
    "examples.md",
    "multiplayer.md",
    "places.md",
    "stock-maps.md",
];

struct Page {
    name: String,
    text: String,
}

struct Row<'a> {
    id: &'a str,
    cells: Vec<&'a str>,
}

fn pages(folder: &Path) -> Result<Vec<Page>, String> {
    let failed = |e: std::io::Error| format!("{}: {e}", folder.display());
    let mut out = Vec::new();
    for entry in std::fs::read_dir(folder).map_err(failed)? {
        let path = entry.map_err(failed)?.path();
        if path.extension().is_some_and(|e| e == "md") {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            out.push(Page {
                name: name.into_owned(),
                text: std::fs::read_to_string(&path).map_err(failed)?,
            });
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(out)
}

fn page<'a>(pages: &'a [Page], name: &str) -> Result<&'a Page, String> {
    let found = pages.iter().find(|p| p.name == name);
    found.ok_or_else(|| format!("{name} is missing"))
}

fn row(line: &str) -> Option<Row<'_>> {
    let (id, _) = line.strip_prefix(ANCHOR)?.split_once('"')?;
    let inner = line.trim_end().strip_prefix("| ")?.strip_suffix(" |")?;
    Some(Row {
        id,
        cells: inner.split(" | ").collect(),
    })
}

fn rows(text: &str) -> impl Iterator<Item = Row<'_>> {
    text.lines().filter_map(row)
}

fn with_cells(
    text: &str,
    change: impl Fn(&Row<'_>) -> Result<Vec<String>, String>,
) -> Result<String, String> {
    let mut out = String::new();
    for line in text.lines() {
        match row(line) {
            Some(found) => {
                let cells = change(&found).map_err(|e| format!("{}: {e}", found.id))?;
                out.push_str(&format!("| {} |", cells.join(" | ")));
            }
            None => out.push_str(line),
        }
        out.push('\n');
    }
    Ok(out)
}

fn position(text: &str) -> Result<Vec3, String> {
    let mut out = [0.0; 3];
    let mut parts = text.trim_matches('`').split_whitespace();
    let wrong = || format!("{text} needs three finite coordinates, x y z");
    for v in &mut out {
        *v = parts
            .next()
            .and_then(|p| p.parse::<f32>().ok())
            .filter(|p| p.is_finite())
            .ok_or_else(wrong)?;
    }
    if parts.next().is_some() {
        return Err(wrong());
    }
    Ok(out)
}

fn show(value: f64) -> String {
    let rounded = match value.abs() {
        v if v >= 10.0 => format!("{value:.0}"),
        v if v >= 1.0 => format!("{value:.1}"),
        _ => format!("{value:.2}"),
    };
    if let Some((whole, part)) = rounded.split_once('.') {
        let part = part.trim_end_matches('0');
        return if part.is_empty() {
            whole.to_owned()
        } else {
            format!("{whole}.{part}")
        };
    }
    if rounded.len() < 5 {
        return rounded;
    }
    let mut out = String::new();
    for (i, c) in rounded.chars().enumerate() {
        if i > 0 && (rounded.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

fn look(data: &Value, path: &str) -> Option<f64> {
    if let Some(rest) = path.strip_prefix("summary.") {
        let (key, stat) = rest.rsplit_once('.')?;
        return data["summary"][key][stat].as_f64();
    }
    path.split('.')
        .try_fold(data, |at, key| at.get(key))?
        .as_f64()
}

fn value(data: &Value, source: &str) -> Result<String, String> {
    let (path, form) = match source.split_once(" as ") {
        Some((path, form)) => (path, Some(form)),
        None => (source, None),
    };
    let part =
        |path: &str| look(data, path).ok_or_else(|| format!("nothing is measured as {path}"));
    let number = match path.split_once(" / ") {
        Some((a, b)) => part(a)? / part(b)?,
        None => part(path)?,
    };
    match form {
        None => Ok(show(number)),
        Some("percent") => Ok(format!("{:.0}%", number * 100.0)),
        Some("grid") => Ok(show((number / 16.0).round() * 16.0)),
        Some("side") => Ok(show((number.sqrt() / 16.0).round() * 16.0)),
        Some(other) => Err(format!("{other} is not a way to write a number")),
    }
}

fn place(game: &BTreeMap<String, String>, row: &Row<'_>) -> Result<Value, String> {
    let [_, level, at, ..] = row.cells[..] else {
        return Err("a place needs a level and a position".to_owned());
    };
    let folder = game.get(level).ok_or_else(|| format!("no level {level}"))?;
    let found = at_place(&read_map(Path::new(folder))?, position(at)?);
    if found.is_null() {
        return Err(format!(
            "{at} in {level} is not on a floor the player can reach"
        ));
    }
    Ok(found)
}

fn rejected(maps: &Value) -> Value {
    let levels: Vec<&Value> = maps
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(name, _)| name.contains("cut"))
        .map(|(_, map)| map)
        .collect();
    let count = |test: &dyn Fn(&Value) -> bool| levels.iter().filter(|m| test(m)).count();
    json!({
        "levels": levels.len(),
        "no_secret": count(&|m| m["counts"]["secrets"] == 0),
        "no_gun": count(&|m| m["supplies"]["first_gun_seconds"].is_null()),
        "no_light": count(&|m| m["light"]["floors"]["least"] == 1.0),
        "one_setting": count(&|m| m["enemies"]["share_on"]["pushover"] == 1.0),
    })
}

fn gathered(game: &Path, places: &Page) -> Result<Value, String> {
    let mut data = measure_stock(game)?;
    let short = |name: &str| name.trim_start_matches("map_").to_owned();
    let folders: BTreeMap<String, String> = stock_maps(game)?
        .into_iter()
        .map(|m| (short(&m.name), m.path.to_string_lossy().into_owned()))
        .collect();
    let maps = data["maps"].as_array().cloned().unwrap_or_default();
    let named = |m: Value| Some((short(m["name"].as_str()?), m));
    data["maps"] = Value::Object(maps.into_iter().filter_map(named).collect());
    data["limits"] = json!({
        "surfaces": SURFACES_MAX,
        "rows": ZONES_MAX,
        "vis_boxes": SECTORS_MAX,
        "coordinate": COORDINATE_MAX,
        "triangles": content::TRIANGLES_MAX,
        "vertices": content::VERTICES_MAX,
    });
    data["rejected"] = rejected(&data["maps"]);
    data["pickup"] = worth();
    data["health"] = Value::Object(
        gamedata::keys()
            .filter(|k| k.key == "health" && k.section.starts_with("beast_"))
            .map(|k| {
                (
                    k.section.trim_start_matches("beast_").to_owned(),
                    json!(k.vanilla),
                )
            })
            .collect(),
    );
    let mut totals: BTreeMap<&str, BTreeMap<&str, u64>> = BTreeMap::new();
    let whole = data["summary_of"].as_array().into_iter().flatten();
    for name in whole.filter_map(Value::as_str) {
        let map = &data["maps"][short(name)];
        for (group, kinds) in [
            ("movers", &map["kinds"]["movers"]),
            ("zones", &map["kinds"]["zones"]),
            ("enemies", &map["enemies"]["kinds"]),
        ] {
            for (kind, n) in kinds.as_object().into_iter().flatten() {
                *totals.entry(group).or_default().entry(kind).or_default() +=
                    n.as_u64().unwrap_or(0);
            }
        }
    }
    let totals = json!(totals);
    data["totals"] = totals;
    let mut found = serde_json::Map::new();
    let mut lost = Vec::new();
    for row in rows(&places.text) {
        match place(&folders, &row) {
            Ok(seen) => {
                found.insert(row.id.to_owned(), seen);
            }
            Err(e) => lost.push(format!("{PLACES} {}: {e}", row.id)),
        }
    }
    if !lost.is_empty() {
        return Err(lost.join("\n"));
    }
    data["places"] = Value::Object(found);
    Ok(data)
}

fn place_cells(data: &Value, row: &Row<'_>) -> Result<Vec<String>, String> {
    if !(5..=5 + PLACE_KEYS.len()).contains(&row.cells.len()) {
        return Err("a place needs five written columns and up to four measurements".to_owned());
    }
    let mut cells: Vec<String> = row.cells[..5].iter().map(|c| (*c).to_owned()).collect();
    let get = |key: &str| value(data, &format!("places.{}.{key}", row.id));
    for key in PLACE_KEYS {
        cells.push(match key {
            "size" => format!(
                "{} x {}",
                get("short_side as grid")?,
                get("long_side as grid")?
            ),
            "height" => get("height").unwrap_or_else(|_| "open".to_owned()),
            "light" => get("light").unwrap_or_else(|_| "none baked".to_owned()),
            _ => get(key)?,
        });
    }
    Ok(cells)
}

fn linked(text: &str, numbers: &BTreeMap<&str, &str>) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find(LINK) {
        let (before, after) = rest.split_at(at + LINK.len());
        let id = after.split(')').next().unwrap_or_default();
        match (rest[..at].rfind('['), numbers.get(id)) {
            (Some(open), Some(number)) => {
                out.push_str(&before[..=open]);
                out.push_str(number);
                out.push_str(LINK);
            }
            _ => out.push_str(before),
        }
        rest = after;
    }
    out.push_str(rest);
    out
}

fn numbers(text: &str) -> BTreeMap<&str, &str> {
    rows(text)
        .filter_map(|r| Some((r.id, *r.cells.get(1)?)))
        .collect()
}

pub fn write_guide(game: &Path, folder: &Path) -> Result<Vec<String>, String> {
    let mut all = pages(folder)?;
    let data = gathered(game, page(&all, PLACES)?)?;
    let table = with_cells(&page(&all, NUMBERS)?.text, |row| {
        let source = row.cells.last().copied().unwrap_or_default();
        let mut cells: Vec<String> = row.cells.iter().map(|c| (*c).to_owned()).collect();
        if cells.len() != 4 {
            return Err("a number needs four cells".to_owned());
        }
        cells[1] = value(&data, source.trim_matches('`'))?;
        Ok(cells)
    })?;
    let places = with_cells(&page(&all, PLACES)?.text, |row| place_cells(&data, row))?;
    let known = numbers(&table);
    let mut changed = Vec::new();
    for page in &mut all {
        let text = match page.name.as_str() {
            NUMBERS => table.clone(),
            PLACES => places.clone(),
            _ => linked(&page.text, &known),
        };
        if text != page.text {
            let path = folder.join(&page.name);
            std::fs::write(&path, &text).map_err(|e| format!("{}: {e}", path.display()))?;
            changed.push(page.name.clone());
        }
    }
    Ok(changed)
}

fn level_name(word: &str) -> bool {
    let b = word.as_bytes();
    let rejected = word.strip_prefix("cut");
    rejected.is_some_and(|n| n.bytes().all(|c| c.is_ascii_digit()))
        || matches!(b, [b'e', n, rest @ ..] if n.is_ascii_digit()
            && (rest == b"boss" || matches!(rest, [b'm', m] if m.is_ascii_digit())))
}

fn without_code(text: &str) -> String {
    let mut plain = String::new();
    let mut code = false;
    for line in text.lines() {
        if line.starts_with("```") {
            code = !code;
        } else if !code {
            for (i, part) in line.split('`').enumerate() {
                plain.push_str(if i % 2 == 0 { part } else { " " });
            }
        }
        plain.push('\n');
    }
    plain
}

fn after_list_number(line: &str) -> &str {
    let digits = line.trim_start_matches(|c: char| c.is_ascii_digit());
    digits.strip_prefix(". ").unwrap_or(line)
}

fn typed_numbers(plain: &str) -> Vec<String> {
    let plain: Vec<&str> = plain.lines().map(after_list_number).collect();
    let plain = plain.join("\n");
    let mut words = String::new();
    let mut rest = plain.as_str();
    while let Some(at) = rest.find("](") {
        let open = rest[..at].rfind('[').unwrap_or(at);
        words.push_str(&rest[..open]);
        words.push(' ');
        rest = rest[at..].split_once(')').map_or("", |r| r.1);
    }
    words.push_str(rest);
    words
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| w.contains(|c: char| c.is_ascii_digit()) && !level_name(w))
        .map(str::to_owned)
        .collect()
}

fn links(text: &str) -> impl Iterator<Item = (&str, &str)> {
    text.match_indices("](").map(|(at, _)| {
        let open = text[..at].rfind('[').map_or(at, |i| i + 1);
        let target = text[at + 2..].split(')').next().unwrap_or_default();
        (&text[open..at], target)
    })
}

fn bare_rules(text: &str) -> Vec<&str> {
    text.split("\n\n")
        .flat_map(|part| part.split("\n- "))
        .filter_map(|part| {
            let part = part.trim_start_matches("- ");
            let (rule, _) = part.strip_prefix("**")?.split_once("**")?;
            let backed = [NUMBERS, PLACES, "pinion"].iter().any(|w| part.contains(w));
            (!backed).then_some(rule)
        })
        .collect()
}

pub fn guide_faults(folder: &Path) -> Result<Vec<String>, String> {
    let all = pages(folder)?;
    let known = numbers(&page(&all, NUMBERS)?.text);
    let places: BTreeSet<&str> = rows(&page(&all, PLACES)?.text).map(|r| r.id).collect();
    let mut unused: BTreeSet<&str> = known.keys().chain(&places).copied().collect();
    let mut out = Vec::new();
    for name in [NUMBERS, PLACES] {
        let mut seen = BTreeSet::new();
        let twice = rows(&page(&all, name)?.text).filter(|r| !seen.insert(r.id));
        out.extend(twice.map(|r| format!("{name}: {} stands twice", r.id)));
    }
    for page in &all {
        let plain = without_code(&page.text);
        for (text, target) in links(&plain) {
            let (file, id) = target.split_once('#').unwrap_or((target, ""));
            let wrong = match file {
                _ if target.contains("://") => None,
                NUMBERS if !id.is_empty() => match known.get(id) {
                    Some(number) if *number == text => None,
                    Some(number) => Some(format!("says {text}, the table says {number}")),
                    None => Some("is not in the table".to_owned()),
                },
                PLACES if !id.is_empty() && !places.contains(id) => {
                    Some("is not in the table".to_owned())
                }
                "" => None,
                _ if !folder.join(file).exists() => Some("does not exist".to_owned()),
                _ => None,
            };
            unused.remove(id);
            out.extend(wrong.map(|w| format!("{}: {target} {w}", page.name)));
        }
        if page.name != NUMBERS && page.name != PLACES {
            let typed = typed_numbers(&plain);
            out.extend(
                typed
                    .iter()
                    .map(|w| format!("{}: {w} is typed by hand", page.name)),
            );
        }
        if !NOT_RULES.contains(&page.name.as_str()) {
            let bare = bare_rules(&page.text);
            out.extend(bare.iter().map(|rule| {
                format!(
                    "{}: \"{rule}\" has no number, no place and is not marked as opinion",
                    page.name
                )
            }));
        }
    }
    out.extend(unused.iter().map(|id| format!("no page uses {id}")));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_written_short() {
        let shown = [
            0.5, 0.004, 1.25, 3.0, 9.96, 257.4, 9999.0, 19510.0, 131072.0,
        ]
        .map(show);
        let wanted = [
            "0.5", "0", "1.2", "3", "10", "257", "9999", "19,510", "131,072",
        ];
        assert_eq!(shown, wanted);
    }

    #[test]
    fn a_source_is_a_path_a_share_or_a_ratio() {
        let data = json!({"summary": {"a.b": {"median": 257.0}}, "player": {"x": 0.25, "y": 0.5}});
        let get = |s: &str| value(&data, s);
        assert_eq!(get("summary.a.b.median as grid"), Ok("256".to_owned()));
        assert_eq!(get("player.x as percent"), Ok("25%".to_owned()));
        assert_eq!(get("player.x / player.y"), Ok("0.5".to_owned()));
        assert!(get("player.z").is_err());
    }

    #[test]
    fn a_short_place_row_keeps_its_description() {
        let data = json!({"places": {"hall": {
            "short_side": 256, "long_side": 512, "enemies": 2
        }}});
        let text = "| <a id=\"hall\"></a>Hall | e1m1 | `0 0 0` | `90` | Look here |";
        let filled = with_cells(text, |r| place_cells(&data, r));
        assert_eq!(
            filled,
            Ok(format!("{text} 256 x 512 | open | none baked | 2 |\n"))
        );
    }

    #[test]
    fn a_place_needs_three_finite_coordinates() {
        assert!(position("`1 2 3 4`").is_err());
        assert!(position("`1 NaN 3`").is_err());
        assert!(position("`1 2 1e90`").is_err());
    }

    #[test]
    fn links_take_the_number_from_the_table() {
        let known = BTreeMap::from([("door", "256")]);
        let text = "See [a](b.md), [1](numbers.md#door) and [2](numbers.md#none).";
        let wanted = "See [a](b.md), [256](numbers.md#door) and [2](numbers.md#none).";
        assert_eq!(linked(text, &known), wanted);
        assert_eq!(
            typed_numbers(&without_code("Room `5` in e1m1 is [7](x) or 12 wide")),
            ["12"]
        );
    }

    #[test]
    fn a_rule_needs_a_number_a_place_or_the_word_opinion() {
        let text = "**One.** [1](numbers.md#a)\n\n- **Two.** Why.\n- **Opinion: three.** Why.\n\n**Four.** See [x](places.md#x).";
        assert_eq!(bare_rules(text), ["Two."]);
        assert!(
            level_name("cut12") && level_name("e1m2") && !level_name("cute") && !level_name("12")
        );
    }
}
