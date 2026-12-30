use super::{Job, Snapshot, Which, make};
use crate::plan::size::{frame, spun};
use nxrun::Folder;
use nxrun::files::{COPY_FILE_MAX, loader_file, read_plain, walk, write_atomic};
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::atomic::Ordering;

pub(super) enum Edit {
    Replay(Box<Snapshot>, Option<nxrun::Place>),
    Try(String),
}

fn blocked(plan: &Value, at: [f64; 3]) -> bool {
    ["blocks", "walls", "pillars", "movers"]
        .into_iter()
        .any(|kind| {
            plan.get(kind)
                .and_then(Value::as_array)
                .is_some_and(|rows| {
                    rows.iter().filter_map(|row| frame(kind, row)).any(|b| {
                        let offset = spun([0, 1, 2].map(|i| at[i] - b.mid[i]), -b.turn);
                        offset[1] + 1. < b.half[1]
                            && offset[1] + 159. > -b.half[1]
                            && (offset[0].abs() - b.half[0])
                                .max(0.)
                                .hypot((offset[2].abs() - b.half[2]).max(0.))
                                < 32.
                    })
                })
        })
}

fn fixed(root: &Path, dir: &str) -> Result<BTreeSet<String>, String> {
    let mut files = vec![];
    walk(root, "", 0, &mut files)?;
    Ok(files
        .into_iter()
        .map(|f| f.0)
        .filter(|name| {
            !loader_file(name)
                && !nxparse::get::paper(name)
                && name != "mod.txt"
                && !(name.starts_with("scripts/") && name.ends_with(".luau"))
                && !name
                    .rsplit_once('/')
                    .is_some_and(|(at, file)| at == dir && make::BUILT.contains(&file))
        })
        .collect())
}

pub(super) fn send(mods: &Path, message: &str) -> bool {
    let path = mods.join(nxrun::watch::ORDERS);
    !path.exists() && write_atomic(&path, message.as_bytes()).is_ok()
}

impl Job {
    pub(super) fn order(&self, previous: &Option<super::Position>) -> &'static str {
        if self.place.is_none() {
            return "restart";
        }
        if let (Which::One(file), Some((_, at, _))) = (&self.which, previous)
            && let Ok(Some(plan)) = self.from.plan(file)
            && blocked(&plan, *at)
        {
            return "blocked";
        }
        "replay"
    }

    pub(super) fn refresh(&self, folder: &Folder, id: &str) -> Result<(), String> {
        let made = self.build(id).map_err(|_| "Build failed")?;
        let row = made
            .maps
            .iter()
            .find(|m| self.chosen.as_ref() == Some(&m.id))
            .ok_or("Map changed")?;
        let target = folder.mods.join(id);
        let ready = nxrun::install::only_built(&made.folder, id)?;
        if !folder.requires(id)?.is_empty()
            || read_plain(&target.join("mod.txt"), 65536).as_deref()
                != Some(ready.manifest.as_bytes())
        {
            return Err("Mod changed".into());
        }
        let files = fixed(&made.folder, &row.dir)?;
        if files != fixed(&target, &row.dir)? {
            return Err("Files changed".into());
        }
        for name in files {
            let bytes =
                read_plain(&made.folder.join(&name), COPY_FILE_MAX).ok_or("File missing")?;
            if read_plain(&target.join(&name), COPY_FILE_MAX).as_ref() != Some(&bytes) {
                return Err("File changed".into());
            }
        }
        if self.stop.load(Ordering::Relaxed) {
            return Err(make::STOPPED.into());
        }
        folder.install(&made.folder, id)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::blocked;
    use serde_json::json;

    #[test]
    fn a_moved_pillar_needs_room_for_the_whole_player() {
        let plan = json!({"blocks":[{"min":[0,0,640],"max":[128,576,768]}]});
        assert!(blocked(&plan, [64., 0., 704.]));
        assert!(blocked(&plan, [-16., 0., 704.]));
        assert!(!blocked(&plan, [-32., 0., 704.]));
        assert!(!blocked(&plan, [64., 576., 704.]));
        assert!(!blocked(&plan, [-28., 0., 612.]));
        let wall = json!({"walls":[{"from":[0,0,0],"to":[512,0,0]}]});
        assert!(blocked(&wall, [256., 0., 32.]));
        assert!(!blocked(&wall, [256., 0., 64.]));
    }
}
