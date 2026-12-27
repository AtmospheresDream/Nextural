use crate::picture::{HEIGHT, Picture, WIDTH};

pub fn paint(picture: &Picture, rgb: &mut Vec<u8>) {
    rgb.clear();
    rgb.resize(WIDTH * HEIGHT * 3, 0);
    let [us, vs] = &picture.tint;
    for (y, out) in rgb
        .as_chunks_mut::<{ WIDTH * 3 }>()
        .0
        .iter_mut()
        .enumerate()
    {
        let light = picture.light.row(y).as_chunks::<2>().0;
        let tint = us.row(y / 2).iter().zip(vs.row(y / 2));
        for ((two, pair), (u, v)) in out.as_chunks_mut::<6>().0.iter_mut().zip(light).zip(tint) {
            let (u, v) = (i32::from(*u) - 128, i32::from(*v) - 128);
            let (red, green, blue) = (459 * v, -55 * u - 136 * v, 541 * u);
            let one = |light: u8| {
                let light = (i32::from(light) - 16) * 298 + 128;
                [red, green, blue].map(|c| ((light + c) >> 8).clamp(0, 255) as u8)
            };
            let [[a, b, c], [d, e, f]] = pair.map(one);
            *two = [a, b, c, d, e, f];
        }
    }
}
