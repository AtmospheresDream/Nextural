mod dress;
mod events;
mod fights;
mod halls;
mod layout;
mod outside;
mod prizes;
mod rooms;
mod space;
mod theme;

pub use space::{Area, Floor, Link, Rng, Role, Room, Spot, Way};
pub use theme::mood;

use crate::build::map_files;
use crate::check::check_finish;
use crate::map::read_files;
use crate::plan::Plan;
use serde_json::Value;

const ATTEMPTS: u32 = 12;

pub type Files = Vec<(&'static str, Vec<u8>)>;

pub fn floor_plan(seed: u32, floor: u32, attempt: u32) -> Result<Value, String> {
    let mut rng = Rng::new(seed, floor, attempt);
    let mut level = Floor::new(floor);
    let theme = theme::of(seed, floor);
    layout::lay(&mut level, theme, &mut rng)?;
    halls::walk(&mut level, theme, &mut rng);
    let cells = fights::reserve(&mut level, &mut rng);
    events::nooks(&mut level, &mut rng);
    dress::furnish(&mut level, theme, &mut rng);
    let gates = layout::gates(&level);
    fights::fill(&mut level, &cells, &mut rng)?;
    layout::release(&mut level, &gates);
    events::stage(&mut level, theme, theme::mood(seed, floor).0, &mut rng);
    dress::light(&mut level, theme, &mut rng);
    hidden(&mut level.plan);
    Ok(Value::Object(level.plan))
}

fn hidden(plan: &mut serde_json::Map<String, Value>) {
    let rooms = plan.get("rooms").cloned().unwrap_or_default();
    let every = plan.get("wall").cloned().unwrap_or_default();
    for (key, skin) in [
        ("movers", "texture"),
        ("rooms", "wall"),
        ("blocks", "texture"),
    ] {
        let Some(Value::Array(parts)) = plan.get_mut(key) else {
            continue;
        };
        for part in parts {
            let name = part[skin].as_str().and_then(|t| t.strip_prefix('@'));
            if let Some(name) = name {
                let mut same = rooms
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|r| r["name"] == name);
                let own = same
                    .next()
                    .and_then(|r| r.get("wall").or_else(|| r.get("texture")));
                part[skin] = own.unwrap_or(&every).clone();
            }
        }
    }
}

pub fn floor_attempt(seed: u32, floor: u32, attempt: u32) -> Result<Files, String> {
    let plan = Plan::from_json(&floor_plan(seed, floor, attempt)?)?;
    let files = map_files(&plan)?;
    check_finish(&read_files(&files)?)?;
    Ok(files)
}

pub fn floor_files(seed: u32, floor: u32) -> Result<Files, String> {
    let mut last = String::new();
    for attempt in 0..ATTEMPTS {
        match floor_attempt(seed, floor, attempt) {
            Ok(files) => return Ok(files),
            Err(e) => last = e,
        }
    }
    Err(last)
}
