use crate::desk::{Desk, FOLDED};
use crate::paint::Area;
use crate::parts::{explorer, toolbox};
use crate::ui::Ui;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Step {
    There,
    Scroll,
    Unfold,
    Shut,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Way {
    pub step: Step,
    pub name: String,
    pub area: Area,
}

fn is_shut(desk: &Desk, window: &str) -> bool {
    let windows = &desk.windows;
    match window {
        "toolbox" => !windows.toolbox,
        "explorer" => !windows.explorer,
        "properties" | "values" => !windows.properties,
        _ => false,
    }
}

pub fn way(ui: &Ui, desk: &Desk, name: &str) -> Option<Way> {
    let found = |step, name: &str| {
        let area = ui.place(name)?;
        Some(Way {
            step,
            name: name.into(),
            area,
        })
    };
    if let Some(there) = found(Step::There, name) {
        return Some(there);
    }
    let window = name.split('.').next().unwrap_or(name);
    if is_shut(desk, window) {
        return found(Step::Shut, "menu.view");
    }
    match window {
        "toolbox" => {
            let (group, line) = toolbox::home(name)?;
            if line > 0 && desk.windows.folded.contains(group) {
                let head = format!("toolbox.{group}");
                return found(Step::Unfold, &head).or_else(|| found(Step::Scroll, "toolbox.list"));
            }
            found(Step::Scroll, "toolbox.list")
        }
        "explorer" => {
            let mut up = name;
            while let Some((above, _)) = up.rsplit_once('.') {
                if ui.place(&format!("{above}.open")).is_some()
                    && !explorer::is_open(desk, above, false)
                {
                    return found(Step::Unfold, above);
                }
                up = above;
            }
            found(Step::Scroll, "explorer.tree")
        }
        "values" => found(Step::Scroll, "properties"),
        _ => None,
    }
}

pub fn reveal(desk: &mut Desk, name: &str) {
    let window = name.split('.').next().unwrap_or(name);
    let at = match window {
        "toolbox" => {
            desk.windows.toolbox = true;
            if let Some((group, line)) = toolbox::home(name)
                && line > 0
            {
                desk.windows.folded.remove(group);
            }
            desk.windows.find.clear();
            0
        }
        "explorer" => {
            desk.windows.explorer = true;
            1
        }
        "properties" | "values" => {
            desk.windows.properties = true;
            2
        }
        "dock" | "problems" => {
            desk.windows.dock = Some(true);
            return;
        }
        _ => return,
    };
    desk.windows.front = at;
    desk.windows.wants = Some(name.into());
}

pub fn is_long(group: &str) -> bool {
    FOLDED.contains(&group)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_of_a_folded_group_is_shown_and_never_taken() {
        let mut desk = Desk::default();
        desk.windows.toolbox = false;
        let tool = desk.tool;
        reveal(&mut desk, "toolbox.enemies.brute");
        assert!(desk.windows.toolbox && !desk.windows.folded.contains("enemies"));
        assert_eq!(desk.windows.wants.as_deref(), Some("toolbox.enemies.brute"));
        assert_eq!(desk.tool, tool);
    }
}
