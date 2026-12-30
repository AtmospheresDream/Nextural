use super::{Corner, Made, PICTURE, Tint, rgb};

pub(super) fn symbol(kind: &str) -> Option<([u8; 9], Tint)> {
    let (bits, colour) = match kind {
        "start" | "start_onfloor" | "fakestart" => {
            ([28, 28, 8, 62, 107, 8, 20, 34, 65], 0x64_ee_82)
        }
        "trigsound" | "trigsoundrep" | "ambient" | "ambientsound" | "moveamb" => {
            ([0, 8, 25, 58, 122, 58, 25, 8, 0], 0x5d_bb_ff)
        }
        "nosoundzone" => ([0, 8, 24, 61, 122, 61, 24, 8, 0], 0x9e_a4_b0),
        "setbgm" => ([0, 15, 9, 15, 9, 9, 11, 59, 48], 0x65_bd_ef),
        "jumpnode" | "jumpnode_autolink" | "metronode" => {
            ([0, 8, 28, 54, 99, 8, 8, 8, 0], 0x41_d3_8c)
        }
        "toastcounter" | "toastcounter_silent" => {
            ([0, 62, 127, 73, 73, 119, 62, 42, 0], 0xff_96_84)
        }
        "timed_trig" => ([28, 8, 62, 73, 73, 71, 65, 62, 0], 0xf3_bf_57),
        "trigcounter" | "trigcounter_silent" | "creepcounter" | "flagcounter" => {
            ([0, 18, 18, 127, 36, 127, 36, 36, 0], 0xe8_bd_6a)
        }
        "secret" => ([0, 62, 99, 3, 14, 8, 0, 8, 0], 0xff_db_56),
        "trigquake" => ([0, 0, 16, 18, 85, 53, 8, 8, 0], 0xed_99_58),
        "trigexplo" | "zoneexplo" => ([8, 73, 42, 28, 127, 28, 42, 73, 8], 0xff_89_46),
        "smokegen" | "fountsmoke" | "trigsmoke" | "smokebox" | "spec_darkfog" | "dissmoke" => {
            ([4, 8, 36, 18, 36, 8, 16, 62, 0], 0xb9_c4_da)
        }
        "firegen" | "torchfire" | "torchfirebig" => {
            ([8, 12, 14, 46, 103, 119, 99, 54, 28], 0xff_93_36)
        }
        "sparker" | "lightning" | "laser" => ([6, 12, 24, 48, 126, 12, 24, 48, 32], 0xff_d1_4c),
        "fakeflare" | "flare" | "lensflare" | "f3" | "f5" | "f6" | "f8" | "f9" | "f10" | "f11"
        | "f13" => ([8, 8, 42, 28, 127, 28, 42, 8, 8], 0xff_ed_8c),
        "spot" | "dir" | "spec_sun" => ([28, 34, 65, 73, 42, 28, 0, 28, 8], 0xff_ed_8c),
        "waterfall" | "fountain" | "bubblegen" | "rain" | "water" | "topwater" | "topfogwater" => {
            ([8, 8, 28, 28, 62, 127, 95, 62, 0], 0x58_9f_e9)
        }
        "lava" | "nuke" => ([8, 8, 28, 28, 62, 127, 95, 62, 0], 0xf2_64_39),
        "telezone" | "zone" | "exitzone" | "exitmap" => {
            ([0, 120, 72, 10, 127, 10, 72, 120, 0], 0x69_df_c2)
        }
        "crategen" | "makething" | "makebeast" | "hollowgen" => {
            ([0, 8, 28, 8, 0, 127, 65, 65, 127], 0xf9_b0_47)
        }
        "trig" | "trig_multi" | "balltrigger" | "alertmonst" | "lowammozone" | "antilight"
        | "nograv" | "redalert" | "mirrorzone" | "doorhack" | "vis" => {
            ([0, 127, 65, 73, 93, 73, 65, 127, 0], 0xe6_97_ff)
        }
        "talkscript" | "remact" | "reset_nogun" | "reset_nogun_debug" | "endcam"
        | "creepscreen" | "skyhack" => ([0, 127, 65, 85, 65, 127, 48, 32, 0], 0xbf_95_ef),
        _ => return None,
    };
    Some((bits, rgb(colour)))
}

pub(super) fn sign(kind: &str) -> Option<Made> {
    let (bits, colour) = symbol(kind)?;
    let mut picture = vec![[0; 4]; PICTURE * PICTURE];
    let mut corners = Vec::new();
    for (row, mask) in bits.into_iter().enumerate() {
        for column in 0..7 {
            if mask & (64 >> column) == 0 {
                continue;
            }
            for y in 10 + row * 12..22 + row * 12 {
                for x in 22 + column * 12..34 + column * 12 {
                    picture[y * PICTURE + x] = colour
                }
            }
            let scale = match kind {
                "start" => 14.0,
                "spot" | "dir" => 3.0,
                _ => 6.0,
            };
            for side in [false, true] {
                for [u, v] in [[0, 0], [0, 1], [1, 1], [1, 1], [1, 0], [0, 0]] {
                    let x = ((column + u) as f32 - 3.5) * scale;
                    let y = (4.5 - (row + v) as f32) * scale;
                    let at = if side { [0., y, x] } else { [x, y, 0.] };
                    corners.push(Corner {
                        at,
                        from: [0.; 2],
                        tint: colour,
                    });
                }
            }
        }
    }
    Some(Made {
        corners,
        skins: vec![],
        missing: None,
        picture,
    })
}

#[test]
fn baked_flares_use_a_sign_without_a_model_file() {
    for kind in ["f3", "f5", "f6", "f9", "f10", "f11"] {
        assert_eq!(symbol(kind), symbol("flare"), "{kind}");
    }
}
