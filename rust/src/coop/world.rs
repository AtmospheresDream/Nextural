use super::{PEOPLE, Take};

#[repr(C)]
#[derive(Default, Clone, Copy)]
pub(crate) struct Page {
    round: u32,
    load: u32,
    step: u32,
    sequence: u32,
    stamp: u16,
    op: u8,
    from: u8,
    to: u8,
    channel: u8,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
pub(crate) struct Change {
    value: f32,
    credit: f32,
    wait: i32,
    extra: i32,
    row: u16,
    turn: u16,
    kind: u8,
    who: u8,
    drop: u8,
    flags: u8,
    delay: u8,
    shot: u8,
    weapon: u8,
    ticket: u16,
    pos: [f32; 3],
}

fn entry(r: &mut Take<'_>, page: &Page) -> Option<Change> {
    let mut c = Change {
        row: r.u16().filter(|i| *i < 4095)?,
        kind: r.at_most(43).filter(|k| *k != 0)?,
        ..Change::default()
    };
    match page.op {
        2 | 4 => {
            c.turn = r.u16()?;
            c.flags = r.at_most(7)?;
            c.delay = r.at_most(15)?;
            c.value = r.f32(0., 100_000.)?;
            c.wait = i32::try_from(r.u32()?).ok().filter(|v| *v <= 1_000_000)?;
            c.extra = r.u32()? as i32;
            c.drop = r.at_most(15)?;
            if !(-1_000_000..=1_000_000).contains(&c.extra) {
                return None;
            }
        }
        3 | 7 => {
            c.turn = r.u16()?;
            c.who = r.at_most(PEOPLE).filter(|id| *id > 0)?;
            c.drop = r.at_most(15)?;
            c.shot = r.u8()?;
            c.weapon = r.at_most(13)?;
            if (9..=11).contains(&c.kind) {
                c.ticket = r.u16().filter(|v| *v != 0)?;
            }
            if page.from != 1 && c.who != page.from {
                return None;
            }
        }
        5 | 6 => {
            c.value = r.f32(f32::MIN_POSITIVE, 10_000.)?;
            if page.op == 5 {
                c.shot = r.u8()?;
                c.weapon = r.at_most(13)?;
            } else {
                c.credit = r.f32(0., 10_000.)?;
            }
        }
        _ => return None,
    }
    if c.kind == 39
        && (!matches!(page.op, 2 | 4)
            || c.turn != 0
            || c.delay != 0
            || c.value != 0.
            || c.extra != 0
            || !(c.flags == 0 || (matches!(c.flags, 4 | 7) && c.wait == 0)))
    {
        return None;
    }
    if (40..=42).contains(&c.kind)
        && (!matches!(page.op, 2 | 4)
            || c.turn != 0
            || c.delay != 0
            || c.wait != 0
            || c.extra != 0
            || (c.kind != 40 && c.value != 0.)
            || !(c.flags == 0 || matches!((c.kind, c.flags), (40, 2) | (41, 4) | (42, 1))))
    {
        return None;
    }
    if c.drop != 0 {
        if !(2..=4).contains(&c.kind) {
            return None;
        }
        for v in &mut c.pos {
            *v = r.f32(-524288., 524288.)?;
        }
    }
    Some(c)
}

fn charge(r: &mut Take, p: &Page) -> Option<i32> {
    let op = r.u8()?;
    let owner = r.u8()?;
    let incarnation = r.u32()?;
    let serial = r.u32()?;
    if !(1..=PEOPLE).contains(&owner)
        || owner == p.to
        || incarnation == 0
        || serial == 0
        || (p.from != 1 && (owner != p.from || incarnation != p.load))
        || !matches!((p.op, op), (10, 1..=6) | (11, 7))
    {
        return None;
    }
    for _ in 0..3 {
        r.f32(-999999.0, 999999.0)?;
    }
    if matches!(op, 1 | 6) {
        let mut speed = 0.0;
        for _ in 0..3 {
            let v = r.f32(-1000.0, 1000.0)?;
            speed += v * v;
        }
        if speed >= 1_000_000.0 || (op == 1 && speed == 0.0) {
            return None;
        }
    }
    r.done().then_some(0)
}

pub(super) fn decode(b: &[u8], page: &mut Page, out: &mut [Change]) -> Option<i32> {
    if b.len() > 1000 {
        return None;
    }
    let mut r = Take::new(b);
    page.op = r.u8()?;
    let round = r.u32()?;
    if r.u32()? != page.load
        || !crate::net::map_direction(page.from, page.to, page.channel, page.op)
        || (round != page.round && !(page.from == 1 && page.op == 8))
    {
        return None;
    }
    page.round = round;
    page.step = r.u32()?;
    page.sequence = r.u32()?;
    if page.op <= 7 {
        page.stamp = u16::try_from(page.sequence).ok()?;
    }
    if r.u16()? != 0 || r.u16()? != 1 {
        return None;
    }
    if page.op == 12 {
        let count = r.at_most(24)?;
        let mut seen = 0u128;
        for _ in 0..count {
            let bit = 1u128 << r.at_most(127)?;
            if seen & bit != 0 {
                return None;
            }
            seen |= bit;
            r.at_most(100)?;
            r.bytes::<3>()?;
            r.at_most(100)?;
            if r.at_most(1)? != 0 {
                for _ in 0..3 {
                    r.f32(-1e6, 1e6)?;
                }
                let mut norm = 0.;
                for _ in 0..4 {
                    let v = r.f32(-1., 1.)?;
                    norm += v * v;
                }
                if !(0.98..=1.02).contains(&norm) {
                    return None;
                }
            }
        }
        return (count > 0 && r.done()).then_some(0);
    }
    if matches!(page.op, 10 | 11) {
        return charge(&mut r, page);
    }
    if page.op == 8 {
        let n = r.u16()?;
        let digest = r.bytes::<32>()?;
        return (r.done() && (n <= 4095 || (n == u16::MAX && digest == [0; 32]))).then_some(0);
    }
    if matches!(page.op, 1 | 9) {
        let bits = r.bytes::<512>()?;
        return (r.done() && bits.last()? & 128 == 0).then_some(0);
    }
    let mut n: usize = 0;
    while !r.done() {
        let next = entry(&mut r, page)?;
        *out.get_mut(n)? = next;
        n = n.checked_add(1)?;
    }
    i32::try_from(n).ok().filter(|count| *count > 0)
}

#[cfg(test)]
mod tests {
    use super::{Change, Page, decode};

    fn page(op: u8, round: u32, load: u32, data: &[u8]) -> Vec<u8> {
        let mut b = vec![op];
        b.extend(round.to_le_bytes());
        b.extend(load.to_le_bytes());
        b.extend(0u32.to_le_bytes());
        b.extend(65535u32.to_le_bytes());
        b.extend([0, 0, 1, 0]);
        b.extend(data);
        b
    }

    #[test]
    fn light_pages_need_a_host_and_a_complete_pose() -> Result<(), &'static str> {
        let mut p = Page {
            from: 1,
            to: 2,
            channel: 14,
            load: 3,
            round: 8,
            ..Page::default()
        };
        let mut b = page(12, 8, 3, &[1, 127, 100, 255, 50, 10, 30, 1]);
        b.extend([0; 24]);
        b.extend(1f32.to_le_bytes());
        assert_eq!(decode(&b, &mut p, &mut []), Some(0));
        let mut prefix = b.as_slice();
        while let Some((_, shorter)) = prefix.split_last() {
            assert_eq!(decode(shorter, &mut p, &mut []), None);
            prefix = shorter;
        }
        p.from = 2;
        p.to = 1;
        assert_eq!(decode(&b, &mut p, &mut []), None);
        p.from = 1;
        p.to = 2;
        b.get_mut(29..33)
            .ok_or("missing light position")?
            .copy_from_slice(&f32::NAN.to_le_bytes());
        assert_eq!(decode(&b, &mut p, &mut []), None);
        assert_eq!(
            decode(
                &page(12, 8, 3, &[1, 0, 101, 0, 0, 0, 0, 0]),
                &mut p,
                &mut []
            ),
            None
        );
        Ok(())
    }

    #[test]
    fn charge_owner_and_length() -> Result<(), &'static str> {
        let mut p = Page {
            from: 2,
            to: 1,
            channel: 15,
            round: 8,
            load: 65539,
            ..Page::default()
        };
        let mut b = page(10, p.round, p.load, &[1, 2]);
        b.extend(p.load.to_le_bytes());
        b.extend(1u32.to_le_bytes());
        b.extend([0; 20]);
        b.extend(28f32.to_le_bytes());
        let mut out = [];
        assert_eq!(b.len(), 55);
        assert_eq!(decode(&b, &mut p, &mut out), Some(0));
        for i in 0..b.len() {
            assert!(decode(b.get(..i).ok_or("missing test byte")?, &mut p, &mut out).is_none());
        }
        for i in [21, 22, 23, 27] {
            *b.get_mut(i).ok_or("missing test byte")? ^= 1;
            assert!(decode(&b, &mut p, &mut out).is_none());
            *b.get_mut(i).ok_or("missing test byte")? ^= 1;
        }
        for i in [31, 35, 39, 43, 47, 51] {
            let mut bad = b.clone();
            bad.get_mut(i..i + 4)
                .ok_or("missing test byte")?
                .copy_from_slice(&f32::NAN.to_le_bytes());
            assert!(decode(&bad, &mut p, &mut out).is_none());
        }
        b.get_mut(51..55).ok_or("missing velocity")?.fill(0);
        assert!(decode(&b, &mut p, &mut out).is_none());
        *b.get_mut(21).ok_or("missing test byte")? = 6;
        assert_eq!(decode(&b, &mut p, &mut out), Some(0));
        p.from = 3;
        assert!(decode(&b, &mut p, &mut out).is_none());
        p.from = 1;
        p.to = 3;
        assert_eq!(decode(&b, &mut p, &mut out), Some(0));
        b.truncate(43);
        for op in 0..=8 {
            *b.get_mut(21).ok_or("missing test byte")? = op;
            assert_eq!(
                decode(&b, &mut p, &mut out).is_some(),
                (2..=5).contains(&op)
            );
        }
        *b.get_mut(0).ok_or("missing test byte")? = 11;
        *b.get_mut(21).ok_or("missing test byte")? = 7;
        assert!(decode(&b, &mut p, &mut out).is_none());
        p.channel = 14;
        assert_eq!(decode(&b, &mut p, &mut out), Some(0));
        Ok(())
    }

    #[test]
    fn proof_and_removals() -> Result<(), &'static str> {
        let mut p = Page {
            from: 1,
            to: 4,
            channel: 13,
            round: 90000,
            load: 65539,
            ..Page::default()
        };
        let mut out = [];
        let mut proof = page(8, p.round, p.load, &[0; 34]);
        proof
            .get_mut(21..23)
            .ok_or("missing test byte")?
            .copy_from_slice(&4095u16.to_le_bytes());
        assert_eq!(decode(&proof, &mut p, &mut out), Some(0));
        *proof.get_mut(22).ok_or("missing test byte")? = 16;
        assert!(decode(&proof, &mut p, &mut out).is_none());
        let mut bits = page(9, p.round, p.load, &[0; 512]);
        assert_eq!(decode(&bits, &mut p, &mut out), Some(0));
        for i in [1, 5, 17, 19, 532] {
            *bits.get_mut(i).ok_or("missing test byte")? ^= 128;
            assert!(decode(&bits, &mut p, &mut out).is_none());
            *bits.get_mut(i).ok_or("missing test byte")? ^= 128;
        }
        for op in 12..=19 {
            *bits.get_mut(0).ok_or("missing test byte")? = op;
            assert!(decode(&bits, &mut p, &mut out).is_none());
        }
        Ok(())
    }

    #[test]
    fn counter_state() {
        let mut out = [Change::default()];
        let mut p = Page {
            from: 1,
            to: 2,
            channel: 13,
            ..Page::default()
        };
        for (op, flags, count, valid) in [
            (2, 0, 2u32, true),
            (4, 4, 0, true),
            (2, 7, 0, true),
            (4, 7, 0, true),
            (4, 7, 1, false),
            (4, 4, 1, false),
            (4, 2, 0, false),
            (4, 0, 1_000_001, false),
        ] {
            let mut b = page(op, 0, 0, &[1, 0, 39, 0, 0, flags, 0, 0, 0, 0, 0]);
            b.extend(count.to_le_bytes());
            b.extend([0; 5]);
            assert_eq!(decode(&b, &mut p, &mut out).is_some(), valid);
        }
        p.from = 2;
        p.to = 1;
        p.channel = 12;
        let b = page(3, 0, 0, &[1, 0, 39, 1, 0, 2, 0, 4, 1]);
        assert!(decode(&b, &mut p, &mut out).is_none());
    }

    #[test]
    fn gates_and_boxes() {
        let mut out = [Change::default()];
        let mut p = Page {
            from: 1,
            to: 2,
            channel: 13,
            ..Page::default()
        };
        for (op, kind, flags, value, wait, valid) in [
            (2, 40, 2, 60f32, 0u32, true),
            (4, 40, 0, 1., 0, true),
            (4, 40, 4, 1., 0, false),
            (4, 40, 0, 1., 1, false),
            (4, 40, 0, f32::NAN, 0, false),
            (4, 41, 4, 0., 0, true),
            (2, 41, 0, 0., 0, true),
            (4, 41, 1, 0., 0, false),
            (4, 41, 4, 1., 0, false),
            (4, 42, 1, 0., 0, true),
            (4, 42, 2, 0., 0, false),
            (4, 43, 4, 0., 0, true),
            (4, 44, 0, 0., 0, false),
        ] {
            let mut b = page(op, 0, 0, &[1, 0, kind, 0, 0, flags, 0]);
            b.extend(value.to_le_bytes());
            b.extend(wait.to_le_bytes());
            b.extend([0; 5]);
            assert_eq!(decode(&b, &mut p, &mut out).is_some(), valid);
        }
    }

    #[test]
    fn switches_and_drops() {
        let mut out = [Change::default()];
        let mut p = Page {
            from: 2,
            to: 1,
            channel: 12,
            ..Page::default()
        };
        let mut b = page(3, 0, 0, &[1, 0, 9, 1, 0, 2, 0, 4, 1]);
        assert!(decode(&b, &mut p, &mut out).is_none());
        b.extend(0u16.to_le_bytes());
        assert!(decode(&b, &mut p, &mut out).is_none());
        b.truncate(30);
        b.extend(42u16.to_le_bytes());
        assert_eq!(decode(&b, &mut p, &mut out), Some(1));
        for x in [f32::INFINITY, f32::NAN, 530000., 512.] {
            let mut data = page(3, 0, 0, &[1, 0, 2, 1, 0, 2, 7, 4, 1]);
            data.extend(x.to_le_bytes());
            assert!(decode(&data, &mut p, &mut out).is_none());
            data.extend([0; 8]);
            assert_eq!(decode(&data, &mut p, &mut out).is_some(), x == 512.);
        }
    }

    #[test]
    fn direction_load_and_whole_rows() {
        let mut out = [Change::default(); 1];
        let b = page(3, 3, 7, &[254, 15, 1, 1, 0, 8, 0, 2, 1]);
        let mut p = Page {
            from: 8,
            to: 1,
            round: 3,
            load: 7,
            channel: 12,
            ..Page::default()
        };
        assert_eq!(decode(&b, &mut p, &mut out), Some(1));
        assert_eq!(p.stamp, 65535);
        for n in 0..b.len() {
            assert!(decode(b.get(..n).unwrap_or_default(), &mut p, &mut out).is_none());
        }
        for i in [0, 1, 2, 5, 8, 17, 19, 22, 23, 26, 27, 29] {
            let mut bad = b.clone();
            if let Some(v) = bad.get_mut(i) {
                *v = 255;
            }
            assert!(decode(&bad, &mut p, &mut out).is_none());
        }
        assert!(decode(&b, &mut p, &mut []).is_none());
        p.channel = 13;
        assert!(decode(&b, &mut p, &mut out).is_none());
    }

    #[test]
    fn bitmap_and_partial_damage() {
        let mut out = [Change::default()];
        let mut p = Page {
            from: 1,
            to: 2,
            round: 99,
            channel: 13,
            ..Page::default()
        };
        let mut b = page(1, 99, 0, &[]);
        b.resize(533, 0);
        assert_eq!(decode(&b, &mut p, &mut out), Some(0));
        assert_eq!(p.round, 99);
        if let Some(v) = b.last_mut() {
            *v = 128;
        }
        assert!(decode(&b, &mut p, &mut out).is_none());
        p.channel = 14;
        for value in [f32::NAN, f32::INFINITY, -1., 0., 10_001., 50.] {
            let mut data = page(6, 99, 0, &[0, 0, 1]);
            data.extend(value.to_le_bytes());
            data.extend(0f32.to_le_bytes());
            assert_eq!(decode(&data, &mut p, &mut out).is_some(), value == 50.);
        }
    }
}
