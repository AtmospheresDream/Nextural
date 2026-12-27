use super::{Part, sample};
use crate::commands::Do;
use crate::desk::Desk;
use crate::paint::{Area, area};
use crate::ui::Ui;

#[derive(Default)]
pub struct Hand {}

impl Part for Hand {
    fn show(&mut self, ui: &mut Ui, area_: Area, _: usize, desk: &mut Desk) {
        let look = ui.look();
        let texture = &desk.column.texture;
        let size = if desk.sample {
            Some([512; 2])
        } else {
            desk.skins.size(texture)
        };
        let box_ = area(area_.x + 8.0, area_.y + 9.0, 74.0, 74.0);
        ui.paint.fill(box_, look.field);
        ui.paint.frame(box_, look.line2);
        if desk.sample {
            sample::texture(ui, box_.shrink(1.0), 0);
        } else if let Some(image) = desk.skins.image(&desk.column.texture) {
            ui.paint
                .image(image, box_.shrink(1.0), [0.0, 0.0, 1.0, 1.0]);
        }
        let x = area_.x + 91.0;
        if desk.column.texture.is_empty() && !desk.sample {
            ui.say([x, area_.y + 8.0], "No texture", look.dim);
        } else {
            let name = if desk.sample {
                "tile514"
            } else {
                &desk.column.texture
            };
            ui.say_in(area(x, area_.y + 8.0, area_.w - 95.0, 16.0), name, look.ink);
            if let Some([w, h]) = size {
                ui.say([x, area_.y + 24.0], &format!("{w} x {h}"), look.dim);
            }
        }
        let on = desk.facts.map;
        if ui.button(
            "column.browse",
            area(x, area_.y + 60.0, 72.0, 22.0),
            "Browse",
            on,
        ) {
            desk.order(Do::Texture);
        }
        ui.paint.across(area_.x, area_.y + 92.0, area_.w, look.line);
    }
}
