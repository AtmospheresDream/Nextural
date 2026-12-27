use crate::desk::Desk;
use crate::keys;
use crate::paint::area;
use crate::ui::{Field, Number, Ui};
use crate::view;

const NAME: &str = "go-to";
const PLACE: Number = Number {
    unit: "",
    step: 64.0,
    least: -65_536.0,
    most: 65_536.0,
    places: 2,
};

pub fn show(ui: &mut Ui, desk: &mut Desk) {
    if !ui.is_open(NAME) {
        return;
    }
    let mut ends = None;
    let look = ui.look();
    ui.dialog(NAME, "Go to a place", [330.0, 118.0], |ui, mut room| {
        let row = room.top(26.0);
        let enter = [keys::ENTER, keys::PAD_ENTER];
        let names = ["go-to.0", "go-to.2", "go-to.1"];
        let goes = names.iter().any(|name| ui.pressed_in(name, &enter));
        let part = (row.w / 3.0).floor();
        for (i, (axis, words)) in [(0, "Across"), (2, "Deep"), (1, "Up")].iter().enumerate() {
            let x = row.x + part * i as f32;
            let wide = ui.whole(words) + 5.0;
            ui.say([x, row.y + 3.0], words, look.ink);
            let box_ = area(x + wide, row.y + 2.0, part - wide - 8.0, 18.0);
            let name = format!("go-to.{axis}");
            let value = desk.flat.goal[*axis];
            if let Some(next) = ui.number(&name, box_, value, &PLACE, &Field::default()) {
                desk.flat.goal[*axis] = next;
            }
        }
        let mut foot = room.bottom(24.0);
        if ui.button("go-to.close", foot.right(80.0), "Cancel", true) {
            ends = Some(false);
        }
        foot.right(8.0);
        if ui.button("go-to.go", foot.right(80.0), "Go", true) || goes {
            ends = Some(true);
        }
    });
    if let Some(goes) = ends {
        ui.close(NAME);
        if goes {
            view::go_to(desk, desk.flat.goal);
        }
    }
}
