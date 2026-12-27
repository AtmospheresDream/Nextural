use crate::maps;
use crate::workspace::Workspace;
use nxrun::check::{checker, look};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;

pub fn check(
    w: &Workspace,
    given: Option<&PathBuf>,
    id: &str,
    cancel: &AtomicBool,
) -> Result<Value, String> {
    let checker = checker(given).ok_or(
        "The checker program nextural-check is not beside this server. Run the installer of Nextural again, it puts both there.",
    )?;
    let files = w.files(id)?;
    let (mut good, mut problems) = look(&checker, &w.dir(id)?)?;
    let mut warnings = Vec::new();
    if let Ok(summary) = w.summary(id) {
        let made_in_play = |map: &String| {
            let mut endless = summary.campaigns.iter().filter(|c| c.endless);
            endless.any(|c| c.episodes.iter().any(|(_, maps)| maps.contains(map)))
        };
        for (map, dir) in summary.maps.iter().filter(|(map, _)| !made_in_play(map)) {
            let wanted = format!("{dir}/map.mdx4");
            if !files.iter().any(|(f, _)| f.eq_ignore_ascii_case(&wanted)) {
                problems.retain(|l| !l.ends_with(&format!(", {wanted} is missing")));
                problems.push(format!(
                    "{wanted}: the campaign lists the map {map}, but it has no map file. Make it with build_map."
                ));
                good = false;
                continue;
            }
            let found = maps::check(w, id, dir, cancel)
                .unwrap_or_else(|e| json!({"problems": [format!("{dir}: {e}")]}));
            let lines = |name: &str| {
                let all = found.get(name).and_then(Value::as_array);
                all.into_iter()
                    .flatten()
                    .filter_map(|l| Some(l.as_str()?.to_owned()))
            };
            good &= lines("problems").next().is_none();
            problems.extend(lines("problems"));
            warnings.extend(lines("warnings"));
        }
    }
    Ok(
        json!({"mod": id, "passed": good, "problems": problems, "warnings": warnings, "files": files.len()}),
    )
}
