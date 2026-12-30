use nxmap::{Image, Stock};
use nxparse::{content, mods, vfs};
use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

const PNG_MAX: u64 = 128 << 20;
const MANIFEST_MAX: u64 = 65536;

fn directory(path: &Path) -> bool {
    path.symlink_metadata().is_ok_and(|m| m.is_dir())
}

fn read(path: &Path, limit: u64) -> Option<Vec<u8>> {
    let meta = path.symlink_metadata().ok()?;
    if !meta.is_file() || meta.len() > limit {
        return None;
    }
    let mut bytes = Vec::new();
    fs::File::open(path)
        .ok()?
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    (bytes.len() as u64 <= limit).then_some(bytes)
}

type Pictures = BTreeMap<String, PathBuf>;

fn scan(files: &mut Pictures, root: &Path, relative: &str) -> Result<(), String> {
    let mut dir = root.to_owned();
    if !directory(root) {
        return Ok(());
    }
    for part in relative.split('/').filter(|p| !p.is_empty()) {
        dir.push(part);
        if !directory(&dir) {
            return Ok(());
        }
    }
    let entries = fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for entry in entries.flatten() {
        let Some(name) = entry.file_name().to_str().map(str::to_ascii_lowercase) else {
            continue;
        };
        let Some(key) = name.strip_suffix(".png") else {
            continue;
        };
        if entry.file_type().is_ok_and(|t| t.is_file()) {
            if files.len() >= 65536 {
                return Err("Too many texture files.".into());
            }
            files.entry(key.to_owned()).or_insert_with(|| entry.path());
        }
    }
    Ok(())
}

fn mod_roots(root: &Path, game: Option<&Path>) -> Result<Vec<PathBuf>, String> {
    let mut roots = vec![root.to_owned()];
    let Some(game) = game else { return Ok(roots) };
    let Some(manifest) = read(&root.join("mod.txt"), MANIFEST_MAX) else {
        return Ok(roots);
    };
    let base = game.join("mods");
    let resolved = root
        .canonicalize()
        .map_err(|e| format!("{}: {e}", root.display()))?;
    let id = resolved
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or("Missing mod name.")?;
    if mods::summary(id, &manifest)?.requires.is_empty() {
        return Ok(roots);
    }
    if !directory(&base) {
        return Err("The required mods are missing.".into());
    }
    let order = read(&base.join("loadorder.txt"), MANIFEST_MAX).unwrap_or_default();
    let ids = mods::required_order(id, &manifest, &order, |name| {
        let dir = base.join(name);
        if !vfs::mod_id_ok(name) || !directory(&dir) {
            return None;
        }
        read(&dir.join("mod.txt"), MANIFEST_MAX)
    })?;
    roots.extend(
        ids.into_iter()
            .rev()
            .filter(|s| vfs::mod_id_ok(s))
            .map(|s| base.join(s)),
    );
    Ok(roots)
}

pub fn reader(
    plan: &Path,
    out: &Path,
    options: &[&str],
) -> Result<impl Fn(&str) -> Option<Image> + 'static, String> {
    let (mut game, mut root) = (None, None);
    let mut rest = options;
    while let [flag, value, tail @ ..] = rest {
        let path = Path::new(value);
        if !directory(path) {
            return Err(format!("{} is not a folder.", path.display()));
        }
        match *flag {
            "--game" if game.is_none() => game = Some(path),
            "--mod" if root.is_none() => root = Some(path),
            _ => return Err(super::USAGE.into()),
        }
        rest = tail;
    }
    if !rest.is_empty() {
        return Err(super::USAGE.into());
    }
    let parent = plan
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let here = parent
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|s| s.starts_with("map_"));
    if root.is_none()
        && here
        && let Some(maps) = parent.parent().filter(|d| d.ends_with("maps"))
    {
        root = maps
            .parent()
            .map(|p| {
                if p.as_os_str().is_empty() {
                    Path::new(".")
                } else {
                    p
                }
            })
            .filter(|p| directory(p));
    }
    let mut files = Pictures::new();
    scan(&mut files, out, "")?;
    if out != parent && (here || root.is_some() || game.is_some()) {
        scan(&mut files, parent, "")?;
    }
    if let Some(root) = root {
        let roots = mod_roots(root, game)?;
        for dir in &roots {
            for folder in ["mapskin", "assets/data/custom/mapskin"] {
                scan(&mut files, dir, folder)?;
            }
        }
        for dir in &roots {
            scan(&mut files, dir, "assets/data/mapskin")?;
        }
    }
    let stock = game.map(Stock::open).transpose()?;
    let mut paths = BTreeMap::new();
    for path in stock.iter().flat_map(Stock::names) {
        if let Some((folder, name)) = path.strip_suffix(".png").and_then(|s| s.rsplit_once('/'))
            && folder.ends_with("mapskin")
        {
            paths
                .entry(name.to_ascii_lowercase())
                .or_insert_with(|| path.to_owned());
        }
    }
    Ok(move |name: &str| {
        let key = name.to_ascii_lowercase();
        let data = if let Some(file) = files.get(&key) {
            let data = read(file, PNG_MAX)?;
            content::accept(&format!("data/mapskin/{key}.png"), &data, &[]).ok()?;
            data
        } else {
            stock.as_ref()?.read(paths.get(&key)?).ok()?
        };
        Image::preview(&data)
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn skin_order_matches_the_preview() {
        let root = std::env::temp_dir().join(format!("nxmap-skins-{}", std::process::id()));
        let campaign = root.join("mine");
        let map = campaign.join("maps/map_entry");
        let common = root.join("mods/common/mapskin");
        let shared = campaign.join("mapskin");
        let original = campaign.join("assets/data/mapskin");
        let plan = map.join("plan.txt");
        for path in [&map, &shared, &common, &original] {
            fs::create_dir_all(path).unwrap();
        }
        let file = |dir: &Path, red| {
            let image = Image {
                width: 2,
                height: 2,
                pixels: vec![[red, 0, 0, 255]; 4],
            };
            fs::write(dir.join("Beacon.PNG"), image.encode()).unwrap();
        };
        fs::write(
            campaign.join("mod.txt"),
            "format=1\nid=mine\ntitle=Mine\nversion=1.0.0\nrequires=common\n",
        )
        .unwrap();
        fs::write(
            root.join("mods/common/mod.txt"),
            "format=1\nid=common\ntitle=Common\nversion=1.0.0\n",
        )
        .unwrap();
        assert_eq!(
            mod_roots(&campaign, Some(&root)).unwrap(),
            [campaign.clone(), root.join("mods/common")]
        );
        let custom = campaign.join("assets/data/custom/mapskin");
        fs::create_dir_all(&custom).unwrap();
        file(&custom, 84);
        file(&common, 16);
        let mut archive = [0u8; 22];
        archive[..4].copy_from_slice(b"PK\x05\x06");
        fs::write(root.join("data.dat"), archive).unwrap();
        let lookup = reader(&plan, &map, &["--game", root.to_str().unwrap()]).unwrap();
        assert_eq!(lookup("beacon").unwrap().at(1, 1)[0], 84);
        fs::remove_file(custom.join("Beacon.PNG")).unwrap();
        for (i, dir) in [&original, &shared, &map].iter().enumerate() {
            file(dir, i as u8);
            let lookup = reader(&plan, &map, &[]).unwrap();
            assert_eq!(lookup("beacon").unwrap().at(1, 1), [i as u8, 0, 0, 255]);
            assert!(lookup("../beacon").is_none());
        }
        assert!(reader(&plan, &map, &["--game"]).is_err());
        assert!(
            reader(
                &plan,
                &map,
                &["--mod", campaign.to_str().unwrap(), "--mod", "."]
            )
            .is_err()
        );
        fs::remove_dir_all(root).unwrap();
    }
}
