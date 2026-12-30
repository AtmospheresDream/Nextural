#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Pass {
    #[default]
    Solid,
    Mask,
    Blend,
    Semi,
    Add,
}

impl Pass {
    pub fn surface(skin: &str, spec: &str) -> Self {
        if spec.contains("add") {
            Self::Add
        } else if spec.contains("alpha") || skin == "leaf" {
            Self::Mask
        } else if spec.contains("blend") {
            Self::Blend
        } else if spec.contains("semi") || skin.contains("semi") {
            Self::Semi
        } else {
            Self::Solid
        }
    }

    pub fn bright(self, skin: &str, spec: &str) -> bool {
        self == Self::Add
            || spec.contains("unlit")
            || spec.contains("light")
            || skin.contains("unlit")
            || matches!(skin, "fullblack" | "fullwhite" | "rembull")
    }
}

pub fn water(kind: &str, min: crate::Vec3, max: crate::Vec3) -> Option<[[crate::Vec3; 3]; 2]> {
    if !matches!(kind, "topwater" | "topfogwater" | "flatwater") {
        return None;
    }
    let [x, _, z] = min;
    let [u, y, v] = max;
    let [a, b, c, d] = [[x, y, z], [x, y, v], [u, y, z], [u, y, v]];
    Some([[a, b, c], [c, b, d]])
}
