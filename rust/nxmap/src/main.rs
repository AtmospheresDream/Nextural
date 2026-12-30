mod cli_skins;

use nxmap::endless::floor_files;
use nxmap::{
    Plan, Problem, Weight, check, check_textures, describe, geometry, guide_faults, measure,
    measure_stock, read_map, stock_maps, stock_shades, stock_textures, table, write_guide,
    write_map,
};
use serde_json::{Value, json};
use std::io::Read;
use std::path::Path;
use std::process::ExitCode;

const PLAN_MAX: u64 = 16 << 20;

const USAGE: &str = "usage:
  nxmap list <game folder>
  nxmap catalogue <game folder>
  nxmap read <level folder>
  nxmap measure <level folder> [game folder]
  nxmap measure <game folder> <file to write>
  nxmap check <level folder> [game folder]
  nxmap build <plan.json> <level folder to write> [--game <game folder>] [--mod <mod folder>]
  nxmap floor <seed> <floor> <level folder to write>
  nxmap guide <game folder> <docs/design folder>";

fn shared_textures(level: &Path) -> impl Iterator<Item = String> {
    let files = std::fs::read_dir(level.join("../../mapskin"));
    let names = files.into_iter().flatten().flatten();
    names.filter(|f| f.path().is_file()).filter_map(|f| {
        let name = f.file_name().to_str()?.to_ascii_lowercase();
        Some(name.strip_suffix(".png")?.to_owned())
    })
}

fn found(level: &str, game: Option<&str>) -> Result<(String, bool), String> {
    let map = read_map(Path::new(level))?;
    let mut problems = check(&map);
    if let Some(game) = game {
        let mut textures = stock_textures(Path::new(game))?;
        textures.extend(shared_textures(Path::new(level)));
        problems.extend(check_textures(&map, &textures));
    }
    let sound = problems.iter().all(|p| p.weight != Weight::Error);
    let problems: Value = problems.iter().map(|p| p.to_json()).collect();
    Ok((format!("{problems:#}"), sound))
}

fn run(args: &[&str]) -> Result<(String, bool), String> {
    let value = match args {
        ["catalogue", game] => {
            let missing = nxmap::catalogue::unknown(Path::new(game))?;
            let lines = missing
                .iter()
                .map(|item| format!("{}\t{}", item.kind, item.name))
                .collect::<Vec<_>>();
            return Ok((lines.join("\n"), missing.is_empty()));
        }
        ["list", game] => {
            let maps = stock_maps(Path::new(game))?;
            let rows = maps.iter().map(|m| json!({"name": m.name, "path": m.path}));
            rows.collect()
        }
        ["read", level] => describe(&read_map(Path::new(level))?),
        ["measure", level] => measure(&read_map(Path::new(level))?),
        ["measure", level, game] if Path::new(level).join("map.mdx4").is_file() => {
            let shades = stock_shades(Path::new(game), |_| true)?;
            measure(&read_map(Path::new(level))?.shaded(&shades))
        }
        ["measure", game, out] => {
            let stock = measure_stock(Path::new(game))?;
            std::fs::write(out, format!("{stock:#}\n")).map_err(|e| format!("{out}: {e}"))?;
            return Ok((table(&stock), true));
        }
        ["check", level] => return found(level, None),
        ["check", level, game] => return found(level, Some(game)),
        ["build", plan, out, options @ ..] => {
            let mut text = String::new();
            std::fs::File::open(plan)
                .and_then(|file| file.take(PLAN_MAX).read_to_string(&mut text))
                .map_err(|e| format!("{plan}: {e}"))?;
            let value = serde_json::from_str(text.trim_start_matches('\u{feff}'))
                .map_err(|e| format!("{plan}: {e}"))?;
            let read = cli_skins::reader(Path::new(plan), Path::new(out), options)?;
            let files = nxmap::reflection::with_textures(read, || {
                write_map(&Plan::from_json(&value)?, Path::new(out))
            })?;
            let problems = geometry(&value).problems;
            let problems: Vec<Value> = problems.iter().map(Problem::to_json).collect();
            json!({"files": files, "problems": problems})
        }
        ["floor", seed, floor, out] => {
            let number = |text: &str| text.parse::<u32>().map_err(|e| format!("{text}: {e}"));
            let files = floor_files(number(seed)?, number(floor)?)?;
            let failed = |e: std::io::Error| format!("{out}: {e}");
            std::fs::create_dir_all(out).map_err(failed)?;
            for (name, data) in &files {
                std::fs::write(Path::new(out).join(name), data).map_err(failed)?;
            }
            json!({"files": files.iter().map(|(name, _)| *name).collect::<Vec<_>>()})
        }
        ["guide", game, folder] => {
            let folder = Path::new(folder);
            let changed = write_guide(Path::new(game), folder)?;
            let faults = guide_faults(folder)?;
            let text = format!("{:#}", json!({"changed": changed, "faults": faults}));
            return Ok((text, faults.is_empty()));
        }
        _ => return Err(USAGE.to_owned()),
    };
    Ok((format!("{value:#}"), true))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match run(&args) {
        Ok((text, sound)) => {
            if !text.is_empty() {
                println!("{}", text.trim_end());
            }
            if sound {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        Err(message) => {
            eprintln!("{message}");
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn pictures_in_the_mods_mapskin_are_known() {
        let root = std::env::temp_dir().join(format!("nxmap-mapskin-{}", std::process::id()));
        let level = root.join("maps/map_a");
        std::fs::create_dir_all(&level).unwrap();
        assert_eq!(shared_textures(&level).count(), 0);
        std::fs::create_dir(root.join("mapskin")).unwrap();
        std::fs::write(root.join("mapskin/Glass.PNG"), "").unwrap();
        std::fs::create_dir(root.join("mapskin/folder.png")).unwrap();
        std::fs::write(root.join("mapskin/notes.txt"), "").unwrap();
        assert_eq!(shared_textures(&level).collect::<Vec<_>>(), ["glass"]);
        std::fs::remove_dir_all(root).unwrap();
    }
}
