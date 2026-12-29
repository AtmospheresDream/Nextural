use crate::files::{
    COPY_FILE_MAX, FILES_MAX, MOD_MAX, loader_file, plain_file, prune, read_plain, real_dir, say,
    walk, write_atomic,
};
use nxparse::{get::paper, mods, vfs};
use std::fs;
use std::path::{Path, PathBuf};

const MANIFEST: &str = "mod.txt";
const MANIFEST_MAX: u64 = 65536;
const SCRIPTS: &str = "scripts";

pub fn record(records: &Path, id: &str) -> PathBuf {
    records.join(".installed").join(id)
}

fn clean(target: &Path, below: &str, files: &[(String, u64)]) -> Result<bool, String> {
    let mut there = Vec::new();
    if real_dir(&target.join(below)) {
        let prefix = if below.is_empty() {
            String::new()
        } else {
            format!("{below}/")
        };
        walk(&target.join(below), &prefix, 0, &mut there)?;
    }
    let mut changed = false;
    for (name, _) in there {
        if !loader_file(&name) && !files.iter().any(|f| f.0 == name) {
            fs::remove_file(target.join(&name)).map_err(|e| say("Cannot replace", &name, &e))?;
            changed = true;
        }
    }
    Ok(changed)
}

fn put(target: &Path, name: &str, data: &[u8]) -> Result<(), String> {
    let at = target.join(name);
    at.parent()
        .map_or(Ok(()), fs::create_dir_all)
        .and_then(|()| write_atomic(&at, data))
        .map_err(|e| say("Cannot copy", name, &e))
}

fn get(from: &Path, name: &str) -> Result<Vec<u8>, String> {
    read_plain(&from.join(name), COPY_FILE_MAX)
        .ok_or_else(|| format!("{name}: cannot be read, or larger than 128 MiB"))
}

pub fn install(
    from: &Path,
    id: &str,
    mods: &Path,
    records: &Path,
    manifest: Option<&str>,
) -> Result<PathBuf, String> {
    if !vfs::mod_id_ok(id) || !real_dir(from) {
        return Err(format!("There is no mod called {id:.40} to install."));
    }
    let target = mods.join(id);
    let ours = record(records, id);
    let mark = mods.display().to_string();
    if fs::symlink_metadata(&target).is_ok()
        && (!real_dir(&target) || read_plain(&ours, 4096).as_deref() != Some(mark.as_bytes()))
    {
        return Err(format!(
            "The game's mods folder already has a mod called {id} that was not installed from here. It was left alone. Take it out of that folder, or give your mod another id."
        ));
    }
    let mut files = Vec::new();
    walk(from, "", 0, &mut files)?;
    if files.iter().map(|f| f.1).sum::<u64>() > MOD_MAX {
        return Err("The mod is larger than 1 GiB.".into());
    }
    files.retain(|f| !loader_file(&f.0) && !paper(&f.0));
    for (name, _) in &files {
        vfs::mod_file(id, name).map_err(|why| format!("{name}: {why}"))?;
    }
    ours.parent()
        .map_or(Ok(()), fs::create_dir_all)
        .and_then(|()| write_atomic(&ours, mark.as_bytes()))
        .map_err(|e| say("Cannot write", "the install record", &e))?;
    clean(&target, "", &files)?;
    prune(&target);
    for (name, _) in &files {
        match manifest.filter(|_| name == MANIFEST) {
            Some(text) => put(&target, name, text.as_bytes())?,
            None => put(&target, name, &get(from, name)?)?,
        }
    }
    Ok(target)
}

pub fn install_scripts(from: &Path, id: &str, mods: &Path) -> Result<usize, String> {
    let target = mods.join(id);
    if !vfs::mod_id_ok(id) || !real_dir(&target) {
        return Err(format!("{id:.40} is not installed."));
    }
    let mut files = Vec::new();
    if real_dir(&from.join(SCRIPTS)) {
        walk(&from.join(SCRIPTS), "scripts/", 0, &mut files)?;
    }
    if files.len() > FILES_MAX || files.iter().map(|f| f.1).sum::<u64>() > MOD_MAX {
        return Err("The mod has too many scripts.".into());
    }
    let mut ready = Vec::new();
    for (name, _) in &files {
        vfs::mod_file(id, name).map_err(|why| format!("{name}: {why}"))?;
        let data = get(from, name)?;
        if read_plain(&target.join(name), COPY_FILE_MAX).as_ref() != Some(&data) {
            ready.push((name, data));
        }
    }
    let gone = clean(&target, SCRIPTS, &files)?;
    for (name, data) in &ready {
        put(&target, name, data)?;
    }
    Ok(ready.len() + usize::from(gone))
}

fn lines(text: &str) -> impl Iterator<Item = (String, &str)> {
    let mut section = String::new();
    text.split_inclusive('\n').map(move |line| {
        let plain = line.trim();
        if let Some(name) = plain.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            section = name.split_whitespace().collect::<Vec<_>>().join(" ");
        }
        (section.clone(), line)
    })
}

fn value<'a>(section: &str, line: &'a str, kind: &str, key: &str) -> Option<&'a str> {
    let (name, value) = line.split_once('=')?;
    (section.starts_with(kind) && name.trim() == key).then_some(value.trim())
}

fn without(text: &str, gone: &[String]) -> String {
    let kept = |maps: &str| -> Vec<String> {
        let all = maps.split_whitespace().map(str::to_owned);
        all.filter(|m| !gone.contains(m)).collect()
    };
    let mut out_of: Vec<String> = gone.iter().map(|m| format!("map {m}")).collect();
    out_of.extend(lines(text).filter_map(|(section, line)| {
        let maps = value(&section, line, "episode ", "maps")?;
        kept(maps).iter().all(|m| m == "ending").then_some(section)
    }));
    let empty = |episode: &str| out_of.contains(&format!("episode {episode}"));
    let mut campaigns: Vec<(String, bool)> = Vec::new();
    for (section, line) in lines(text) {
        if let Some(episodes) = value(&section, line, "campaign ", "episode") {
            let none = episodes.split(',').map(str::trim).all(empty);
            match campaigns.iter_mut().find(|c| c.0 == section) {
                Some(campaign) => campaign.1 &= none,
                None => campaigns.push((section, none)),
            }
        }
    }
    let campaigns: Vec<String> = campaigns.into_iter().filter(|c| c.1).map(|c| c.0).collect();
    let mut out = String::new();
    for (section, line) in lines(text) {
        if out_of.contains(&section) || campaigns.contains(&section) {
            continue;
        }
        if let Some(maps) = value(&section, line, "episode ", "maps") {
            out += &format!("maps = {}\n", kept(maps).join(" "));
        } else if let Some(episodes) = value(&section, line, "campaign ", "episode")
            && episodes.split(',').map(str::trim).any(empty)
        {
            let kept: Vec<_> = episodes
                .split(',')
                .map(str::trim)
                .filter(|e| !empty(e))
                .collect();
            if !kept.is_empty() {
                out += &format!("episode = {}\n", kept.join(", "));
            }
        } else {
            out += line;
        }
    }
    out
}

pub struct Ready {
    pub manifest: String,
    pub left_out: Vec<String>,
}

pub fn only_built(from: &Path, id: &str) -> Result<Ready, String> {
    let data = read_plain(&from.join(MANIFEST), MANIFEST_MAX)
        .ok_or("The mod has no mod.txt that can be read.")?;
    let summary = mods::summary(id, &data)?;
    let text = String::from_utf8(data).map_err(|_| "mod.txt is not valid text.")?;
    let all = summary.maps.len();
    let left_out: Vec<String> = summary
        .maps
        .into_iter()
        .filter(|(_, dir)| plain_file(&from.join(dir).join("map.mdx4")).is_none())
        .map(|(map, _)| map)
        .collect();
    let endless = text.lines().any(|l| {
        l.split_once('=')
            .is_some_and(|(key, on)| key.trim() == "endless" && on.trim() == "1")
    });
    if left_out.is_empty() || endless {
        return Ok(Ready {
            manifest: text,
            left_out: Vec::new(),
        });
    }
    if left_out.len() == all {
        return Err(format!("Build these maps first: {}.", left_out.join(", ")));
    }
    let manifest = without(&text, &left_out);
    mods::summary(id, manifest.as_bytes())?;
    Ok(Ready { manifest, left_out })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::{Scratch, bench};

    const TEXT: &str = "format = 1\nid = demo\ntitle = Demo\nversion = 0.1.0\nscope = campaign\n\n[campaign main]\ntitle = Demo\nepisode = one\n\n[episode one]\ntitle = Demo\nmaps = first second ending\n\n[map first]\ntitle = First\n\n[map second]\ntitle = Second\nbgm = night\n";

    fn folders(name: &str) -> (Scratch, PathBuf, PathBuf) {
        let root = bench(name);
        let (from, mods) = (root.0.join("work/demo"), root.0.join("game/mods"));
        for dir in [&from.join("scripts"), &mods] {
            assert!(fs::create_dir_all(dir).is_ok());
        }
        assert!(fs::write(from.join(MANIFEST), TEXT).is_ok());
        assert!(fs::write(from.join("scripts/main.luau"), "print(1)").is_ok());
        (root, from, mods)
    }

    fn built(from: &Path, map: &str) {
        let dir = from.join(format!("maps/map_{map}"));
        assert!(fs::create_dir_all(&dir).is_ok());
        assert!(fs::write(dir.join("map.mdx4"), "x").is_ok());
    }

    #[test]
    fn a_map_that_is_not_built_yet_stays_out_of_the_game() {
        let (_root, from, _) = folders("unbuilt");
        assert!(only_built(&from, "demo").is_err_and(|e| e.contains("first, second")));
        built(&from, "first");
        let Ok(ready) = only_built(&from, "demo") else {
            unreachable!("one map is built")
        };
        assert_eq!(ready.left_out, ["second"]);
        assert!(
            ready.manifest.contains("maps = first ending\n")
                && ready.manifest.contains("[map first]")
        );
        assert!(!ready.manifest.contains("second") && !ready.manifest.contains("night"));
        built(&from, "second");
        assert!(only_built(&from, "demo").is_ok_and(|r| r.manifest == TEXT));
        assert!(fs::remove_dir_all(from.join("maps")).is_ok());
        let endless = TEXT.replace("episode = one", "episode = one\nendless = 1");
        assert!(fs::write(from.join(MANIFEST), &endless).is_ok());
        assert!(only_built(&from, "demo").is_ok_and(|r| r.manifest == endless));
    }

    #[test]
    fn a_campaign_can_list_built_and_unbuilt_episodes_on_one_line() {
        let (_root, from, _) = folders("episode_list");
        let text = TEXT.replace("episode = one", "episode = one, two").replace(
            "first second ending",
            "first ending\n\n[episode two]\ntitle = Two\nmaps = second ending",
        );
        assert!(fs::write(from.join(MANIFEST), text).is_ok());
        built(&from, "second");
        let ready = only_built(&from, "demo");
        assert!(ready.is_ok(), "{:?}", ready.err());
        assert!(ready.is_ok_and(|r| r.manifest.contains("episode = two\n")));
    }

    #[test]
    fn an_episode_without_a_built_map_stays_out_too() {
        let (_root, from, _) = folders("episodes");
        let text = "format = 1\nid = demo\ntitle = Demo\nversion = 0.1.0\nscope = campaign\n\n[campaign main]\ntitle = Demo\nepisode = one\nepisode = two\n\n[episode one]\ntitle = One\nmaps = first second ending\n\n[episode two]\ntitle = Two\nmaps = third fourth ending\n\n[campaign side]\ntitle = Side\nepisode = three\n\n[episode three]\ntitle = Three\nmaps = fifth ending\n\n[map third]\ntitle = Third\n\n[map fifth]\ntitle = Fifth\n";
        assert!(fs::write(from.join(MANIFEST), text).is_ok());
        assert_eq!(
            only_built(&from, "demo").err().as_deref(),
            Some("Build these maps first: third, fifth, first, second, fourth.")
        );
        built(&from, "third");
        let Ok(ready) = only_built(&from, "demo") else {
            unreachable!("one map is built")
        };
        assert_eq!(ready.left_out, ["fifth", "first", "second", "fourth"]);
        assert_eq!(
            ready.manifest,
            "format = 1\nid = demo\ntitle = Demo\nversion = 0.1.0\nscope = campaign\n\n[campaign main]\ntitle = Demo\nepisode = two\n\n[episode two]\ntitle = Two\nmaps = third ending\n\n[map third]\ntitle = Third\n\n"
        );
        built(&from, "fifth");
        assert!(only_built(&from, "demo").is_ok_and(|r| {
            r.manifest.contains("[campaign side]") && r.manifest.contains("episode = three")
        }));
    }

    #[test]
    fn only_changed_scripts_are_copied() {
        let (root, from, mods) = folders("scripts");
        assert!(install_scripts(&from, "demo", &mods).is_err());
        assert!(fs::write(from.join("README.md"), "read me").is_ok());
        assert!(install(&from, "demo", &mods, &root.0, None).is_ok());
        assert!(!mods.join("demo/README.md").exists());
        assert_eq!(install_scripts(&from, "demo", &mods), Ok(0));
        assert!(fs::write(from.join("scripts/main.luau"), "print(2)").is_ok());
        assert!(fs::write(from.join("scripts/more.luau"), "return 1").is_ok());
        assert_eq!(install_scripts(&from, "demo", &mods), Ok(2));
        assert!(fs::remove_file(from.join("scripts/more.luau")).is_ok());
        assert_eq!(install_scripts(&from, "demo", &mods), Ok(1));
        assert!(!mods.join("demo/scripts/more.luau").exists());
        assert!(fs::write(from.join("scripts/tool.exe"), "x").is_ok());
        assert!(install_scripts(&from, "demo", &mods).is_err());
        assert!(!mods.join("demo/scripts/tool.exe").exists());
        #[cfg(unix)]
        {
            assert!(fs::remove_file(from.join("scripts/tool.exe")).is_ok());
            let outside = root.0.join("outside.luau");
            assert!(fs::write(&outside, "secret").is_ok());
            let link = from.join("scripts/link.luau");
            assert!(std::os::unix::fs::symlink(outside, link).is_ok());
            assert!(install_scripts(&from, "demo", &mods).is_err());
        }
    }
}
