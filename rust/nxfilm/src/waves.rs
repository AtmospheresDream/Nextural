pub type Block = [[f32; 8]; 8];

const HALF: [f32; 9] = [
    0.5,
    0.490_392_64,
    0.461_939_77,
    0.415_734_8,
    0.353_553_4,
    0.277_785_12,
    0.191_341_72,
    0.097_545_16,
    0.0,
];

const fn wave(u: usize, x: usize) -> f32 {
    if u == 0 {
        return 0.353_553_4;
    }
    let turn = (2 * x + 1) * u % 32;
    let (fold, sign) = match turn {
        0..=8 => (turn, 1.0),
        9..=16 => (16 - turn, -1.0),
        17..=24 => (turn - 16, -1.0),
        _ => (32 - turn, 1.0),
    };
    #[allow(clippy::indexing_slicing)]
    let much = HALF[fold];
    much * sign
}

#[allow(clippy::indexing_slicing)]
const WAVES: Block = {
    let mut out = [[0.0; 8]; 8];
    let mut u = 0;
    while u < 8 {
        let mut x = 0;
        while x < 8 {
            out[u][x] = wave(u, x);
            x += 1;
        }
        u += 1;
    }
    out
};

#[allow(clippy::indexing_slicing)]
const TURNED: Block = {
    let mut out = [[0.0; 8]; 8];
    let mut u = 0;
    while u < 8 {
        let mut x = 0;
        while x < 8 {
            out[x][u] = wave(u, x);
            x += 1;
        }
        u += 1;
    }
    out
};

fn times(left: &Block, right: &Block) -> Block {
    let mut out = [[0.0; 8]; 8];
    for (to, factors) in out.iter_mut().zip(left) {
        for (factor, row) in factors.iter().zip(right) {
            for (to, from) in to.iter_mut().zip(row) {
                *to += factor * from;
            }
        }
    }
    out
}

pub fn apart(dots: &Block) -> Block {
    times(&times(&WAVES, dots), &TURNED)
}

pub fn together(waves: &Block) -> Block {
    times(&times(&TURNED, waves), &WAVES)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_and_back() {
        let mut dots = [[0.0; 8]; 8];
        for (i, dot) in dots.iter_mut().flatten().enumerate() {
            *dot = (i * i % 251) as f32;
        }
        let back = together(&apart(&dots));
        for (a, b) in dots.iter().flatten().zip(back.iter().flatten()) {
            assert!((a - b).abs() < 0.01, "{a} {b}");
        }
    }
}
