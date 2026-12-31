#[cfg(not(target_family = "wasm"))]
mod ffi;
#[cfg(test)]
mod tests;
mod turn;
mod way;

use crate::crypto::{ct_equal, hmac_sha256};
use crate::vfs::valid_mod_id;
use core::{mem, ptr};

const ALPHA: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
const PEERS: u8 = 25;
const PAYLOAD_MAX: usize = 1100;
const TICKET_MAX: usize = 730;
const PROOF_LEN: usize = 110;
const SEAT_LEN: usize = 16 + 32 + 16 + PROOF_LEN + 64;
const DETAIL_MAX: usize = 1000;
const TITLE_MAX: usize = 32;

#[repr(C)]
#[derive(Clone, Copy)]
struct Header {
    ty: u8,
    flags: u8,
    epoch: u8,
    sid: u32,
    seq: u16,
    ack: u16,
    ack_bits: u32,
    len: u16,
    payload: *const u8,
}

#[repr(C)]
struct Hello {
    version: u8,
    build: [u16; 4],
    nonce: *const u8,
    name: *const u8,
    name_len: usize,
}

#[repr(C)]
struct Challenge {
    nonce: *const u8,
    sid: u32,
    cookie: *const u8,
    host_id: u64,
    public: *const u8,
}

#[repr(C)]
struct Join {
    cookie: *const u8,
    nonce: *const u8,
    public: *const u8,
    name: *const u8,
    name_len: usize,
    build: *const u8,
    mods: *const u8,
    schema: *const u8,
    order: *const u8,
    clash: *const u8,
    steam_id: u64,
    ticket: *const u8,
    ticket_len: usize,
    proof: *const u8,
    signature: *const u8,
}

#[repr(C)]
struct Welcome {
    nonce: *const u8,
    salt: *const u8,
    me: u8,
    count: u8,
    epoch: u8,
    ids: [u8; PEERS as usize],
    names: [[u8; 25]; PEERS as usize],
    map: [u8; 97],
    seed: u64,
}

#[repr(C)]
struct Reject {
    nonce: *const u8,
    code: u8,
    detail: *const u8,
    detail_len: usize,
}

#[repr(C)]
struct Data {
    reliable: i32,
    rseq: u16,
    body: *const u8,
    len: usize,
    records: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Record {
    kind: u8,
    slot: u8,
    msg: u8,
    len: u16,
    body: *const u8,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Value {
    num: f64,
    vec: [f64; 3],
    str: *const u8,
    len: usize,
}

impl Default for Value {
    fn default() -> Self {
        Self {
            num: 0.0,
            vec: [0.0; 3],
            str: ptr::null(),
            len: 0,
        }
    }
}

#[repr(C)]
struct Var {
    ty: i32,
    num: f64,
    len: usize,
    str: [u8; 129],
}

impl Default for Var {
    fn default() -> Self {
        Self {
            ty: 0,
            num: 0.0,
            len: 0,
            str: [0; 129],
        }
    }
}

#[repr(C)]
#[derive(Default)]
struct Entity {
    pos: [f32; 3],
    ori: [f32; 3],
    hp: f32,
}

#[repr(C)]
struct Snap {
    id: u16,
    fields: u8,
    kind: [u8; 33],
    st: Entity,
}

#[repr(C)]
struct Delta {
    id: u16,
    mask: u8,
    removed: i32,
    st: Entity,
}

#[repr(C)]
struct NamedVar {
    name: [u8; 33],
    name_len: usize,
    v: Var,
}

#[repr(C)]
struct Sys {
    sub: i32,
    epoch: u8,
    id: u8,
    code: u8,
    seed: u64,
    map: [u8; 97],
    name: [u8; 25],
    seat: *const u8,
}

struct Reader<'a> {
    rest: &'a [u8],
    base: *const u8,
    pos: usize,
    bad: bool,
}

impl<'a> Reader<'a> {
    fn new(b: &'a [u8]) -> Self {
        Self {
            rest: b,
            base: b.as_ptr(),
            pos: 0,
            bad: false,
        }
    }
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        if let Some((head, tail)) = self.rest.split_at_checked(n) {
            self.pos = self.pos.checked_add(n)?;
            self.rest = tail;
            Some(head)
        } else {
            self.bad = true;
            None
        }
    }
    fn array<const N: usize>(&mut self) -> Option<[u8; N]> {
        self.take(N)?.try_into().ok()
    }
    fn u8(&mut self) -> Option<u8> {
        self.take(1)?.first().copied()
    }
    fn u16(&mut self) -> Option<u16> {
        Some(u16::from_le_bytes(self.array()?))
    }
    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.array()?))
    }
    fn u64(&mut self) -> Option<u64> {
        Some(u64::from_le_bytes(self.array()?))
    }
    fn sized(&mut self) -> Option<&'a [u8]> {
        let n = usize::from(self.u8()?);
        self.take(n)
    }
    fn pointer(&self) -> *const u8 {
        self.base.wrapping_add(self.pos)
    }
    fn done(&self) -> bool {
        !self.bad && self.rest.is_empty()
    }
}

fn tag(key: &[u8], b: &[u8]) -> [u8; 8] {
    let [a, b, c, d, e, f, g, h, ..] = hmac_sha256(key, b);
    [a, b, c, d, e, f, g, h]
}

fn parse(key: &[u8], b: &[u8]) -> Result<Header, i32> {
    if !(28..=1200).contains(&b.len()) {
        return Err(1);
    }
    let mut r = Reader::new(b);
    let magic = r.u16().ok_or(2)?;
    let version = r.u8().ok_or(2)?;
    let ty = r.u8().ok_or(2)?;
    let sid = r.u32().ok_or(2)?;
    let seq = r.u16().ok_or(2)?;
    let ack = r.u16().ok_or(2)?;
    let ack_bits = r.u32().ok_or(2)?;
    let flags = r.u8().ok_or(2)?;
    let epoch = r.u8().ok_or(2)?;
    let len = r.u16().ok_or(2)?;
    if magic != 0x545a || version != 1 || !(1..=9).contains(&ty) || flags & 0xfe != 0 {
        return Err(2);
    }
    let payload = r.pointer();
    if usize::from(len) > PAYLOAD_MAX {
        return Err(3);
    }
    r.take(usize::from(len)).ok_or(3)?;
    let (signed, mac) = b.split_at_checked(r.pos).ok_or(3)?;
    if mac.len() != 8 {
        return Err(3);
    }
    if !ct_equal(&tag(key, signed), mac) {
        return Err(4);
    }
    Ok(Header {
        ty,
        flags,
        epoch,
        sid,
        seq,
        ack,
        ack_bits,
        len,
        payload,
    })
}

fn utf8(b: &[u8]) -> bool {
    !b.contains(&0) && core::str::from_utf8(b).is_ok()
}

fn ident(b: &[u8], field: bool) -> bool {
    !b.is_empty()
        && b.len() <= 32
        && b.first().is_some_and(|c| {
            c.is_ascii_lowercase() || field && (c.is_ascii_uppercase() || *c == b'_')
        })
        && b.iter().all(|c| {
            c.is_ascii_lowercase()
                || c.is_ascii_digit()
                || *c == b'_'
                || field && c.is_ascii_uppercase()
        })
}

fn kind(b: &[u8]) -> bool {
    !b.is_empty()
        && b.len() <= 32
        && b.iter()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'_')
}

fn map(b: &[u8]) -> bool {
    b.len() <= 96
        && b.split(|c| *c == b'/').all(|s| {
            !s.is_empty()
                && s.iter()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-' | b'.'))
        })
        && crate::vfs::normalize(b, 0).is_ok()
}

fn cstr<const N: usize>(b: &[u8]) -> [u8; N] {
    let mut out = [0; N];
    crate::ffi::write_cstr(&mut out, b);
    out
}

fn sanitize(b: &[u8]) -> ([u8; 25], usize) {
    let mut out = [0; 25];
    let mut n = 0usize;
    for c in b
        .iter()
        .copied()
        .filter(|c| (32..=126).contains(c))
        .skip_while(|c| *c == b' ')
        .take(24)
    {
        if let Some(d) = out.get_mut(n) {
            *d = c;
        }
        n = n.saturating_add(1);
    }
    while n > 0 && out.get(n.saturating_sub(1)) == Some(&b' ') {
        n = n.saturating_sub(1);
        if let Some(d) = out.get_mut(n) {
            *d = 0;
        }
    }
    if n == 0 {
        return (cstr(b"player"), 6);
    }
    (out, n)
}

fn decimal(b: &[u8], max: u32) -> Option<u32> {
    if b.is_empty() || b.len() > 5 || b.len() > 1 && b.first() == Some(&b'0') {
        return None;
    }
    let n = b.iter().try_fold(0u32, |n, c| {
        if !c.is_ascii_digit() {
            return None;
        }
        n.checked_mul(10)?
            .checked_add(u32::from(c.checked_sub(b'0')?))
    })?;
    (n <= max).then_some(n)
}

fn join_code(b: &[u8]) -> Option<(u32, u16, [u8; 16])> {
    if b.len() > 64 {
        return None;
    }
    let (prefix, rest) = b.split_at_checked(3)?;
    if !prefix.eq_ignore_ascii_case(b"ZT-") {
        return None;
    }
    let (addr, rest) = rest.split_at_checked(rest.iter().position(|c| *c == b':')?)?;
    let rest = rest.get(1..)?;
    let (port, code) = rest.split_at_checked(rest.iter().position(|c| *c == b'-')?)?;
    let code = code.get(1..)?;
    let mut parts = addr.split(|c| *c == b'.');
    let mut oct = [0; 4];
    for x in &mut oct {
        *x = u8::try_from(decimal(parts.next()?, 255)?).ok()?;
    }
    if parts.next().is_some() || !matches!(oct.first(), Some(1..=223)) {
        return None;
    }
    let port = u16::try_from(decimal(port, 65535)?).ok()?;
    if port == 0 || code.len() != 26 {
        return None;
    }
    let mut key = [0; 16];
    let mut it = key.iter_mut();
    let mut acc = 0u32;
    let mut bits = 0u32;
    for c in code {
        let c = match c.to_ascii_uppercase() {
            b'O' => b'0',
            b'I' | b'L' => b'1',
            v => v,
        };
        let v = u32::try_from(ALPHA.iter().position(|a| *a == c)?).ok()?;
        acc = (acc << 5) | v;
        bits = bits.checked_add(5)?;
        if bits >= 8 {
            bits = bits.checked_sub(8)?;
            *it.next()? = u8::try_from(acc >> bits).ok()?;
            acc &= (1u32 << bits).checked_sub(1)?;
        }
    }
    if bits != 2 || acc != 0 || it.next().is_some() {
        return None;
    }
    Some((u32::from_be_bytes(oct), port, key))
}

fn hello(h: &Header, b: &[u8], dgram: usize) -> Option<Hello> {
    if h.ty != 1 || h.sid != 0 || dgram < 512 || dgram.checked_sub(28) != Some(b.len()) {
        return None;
    }
    let mut r = Reader::new(b);
    let version = r.u8()?;
    let nonce = r.take(16)?.as_ptr();
    let (build, name) = if version < 7 {
        ([0; 4], b"".as_slice())
    } else {
        ([r.u16()?, r.u16()?, r.u16()?, r.u16()?], r.sized()?)
    };
    (name.len() <= 24).then_some(Hello {
        version,
        build,
        nonce,
        name: name.as_ptr(),
        name_len: name.len(),
    })
}

fn challenge(h: &Header, b: &[u8]) -> Option<Challenge> {
    if h.ty != 2 {
        return None;
    }
    let mut r = Reader::new(b);
    let nonce = r.take(16)?.as_ptr();
    let sid = r.u32()?;
    let cookie = r.take(16)?.as_ptr();
    let host_id = r.u64()?;
    let public = r.take(32)?.as_ptr();
    (sid != 0 && sid == h.sid && r.done()).then_some(Challenge {
        nonce,
        sid,
        cookie,
        host_id,
        public,
    })
}

fn join(h: &Header, b: &[u8]) -> Option<Join> {
    if h.ty != 3 {
        return None;
    }
    let mut r = Reader::new(b);
    let cookie = r.take(16)?.as_ptr();
    let nonce = r.take(16)?.as_ptr();
    let public = r.take(32)?.as_ptr();
    let name = r.sized()?;
    let build = r.take(32)?.as_ptr();
    let mods = r.take(32)?.as_ptr();
    let schema = r.take(16)?.as_ptr();
    let order = r.take(8)?.as_ptr();
    let clash = r.take(8)?.as_ptr();
    let steam_id = r.u64()?;
    let len = usize::from(r.u16()?);
    let bytes = r.take(len)?;
    let (ticket, ticket_len) = if (1..=TICKET_MAX).contains(&len) {
        (bytes.as_ptr(), len)
    } else {
        (ptr::null(), 0)
    };
    let (proof, signature) = match r.u8()? {
        0 => (ptr::null(), ptr::null()),
        1 => (r.take(PROOF_LEN)?.as_ptr(), r.take(64)?.as_ptr()),
        _ => return None,
    };
    (r.done() && name.len() <= 24).then_some(Join {
        cookie,
        nonce,
        public,
        name: name.as_ptr(),
        name_len: name.len(),
        build,
        mods,
        schema,
        order,
        clash,
        steam_id,
        ticket,
        ticket_len,
        proof,
        signature,
    })
}

fn welcome(h: &Header, b: &[u8]) -> Option<Welcome> {
    if h.ty != 4 {
        return None;
    }
    let mut r = Reader::new(b);
    let nonce = r.take(16)?.as_ptr();
    let salt = r.take(16)?.as_ptr();
    let me = r.u8()?;
    let count = r.u8()?;
    if !(2..=PEERS).contains(&me) || !(2..=PEERS).contains(&count) {
        return None;
    }
    let mut ids = [0; PEERS as usize];
    let mut names = [[0; 25]; PEERS as usize];
    let mut seen = 0u32;
    for (id_out, name_out) in ids
        .iter_mut()
        .zip(names.iter_mut())
        .take(usize::from(count))
    {
        let id = r.u8()?;
        let name = r.sized()?;
        if !(1..=PEERS).contains(&id) || seen & (1u32 << id) != 0 || name.len() > 24 {
            return None;
        }
        seen |= 1u32 << id;
        *id_out = id;
        *name_out = sanitize(name).0;
    }
    let m = r.sized()?;
    let epoch = r.u8()?;
    let seed = r.u64()?;
    if !r.done() || seen & 2 == 0 || seen & (1u32 << me) == 0 || !map(m) {
        return None;
    }
    Some(Welcome {
        nonce,
        salt,
        me,
        count,
        epoch,
        ids,
        names,
        map: cstr(m),
        seed,
    })
}

fn mod_rows(b: &[u8], order_len: u16) -> Option<()> {
    let mut r = Reader::new(b);
    let mut left = r.u16()?;
    if order_len != 0 && order_len != left {
        return None;
    }
    let mut last = b"".as_slice();
    while !r.done() {
        if left == 0 && order_len != 0 {
            return (permutation(r.take(usize::from(order_len))?) && r.done()).then_some(());
        }
        left = left.checked_sub(1)?;
        let id = r.sized()?;
        r.take(10)?;
        let stopped = r.u8()?;
        let title = r.sized()?;
        if !valid_mod_id(id)
            || id <= last
            || stopped > 1
            || title.len() > TITLE_MAX
            || !title.iter().all(|c| (b' '..=b'~').contains(c))
        {
            return None;
        }
        last = id;
    }
    (order_len == 0).then_some(())
}

fn permutation(b: &[u8]) -> bool {
    let mut seen = [false; 256];
    !b.is_empty()
        && b.iter().all(|&i| {
            usize::from(i) < b.len()
                && seen
                    .get_mut(usize::from(i))
                    .is_some_and(|s| !mem::replace(s, true))
        })
}

fn visit(b: &[u8]) -> Option<()> {
    let mut r = Reader::new(b);
    let place = r.u64()?;
    let host = r.sized()?;
    let count = usize::from(r.u8()?);
    if !(1..1 << 46).contains(&place)
        || !(1..=24).contains(&host.len())
        || !host.iter().all(|c| (b' '..=b'~').contains(c))
        || !(1..=13).contains(&count)
    {
        return None;
    }
    let mut ids = Vec::with_capacity(count);
    for _ in 0..count {
        let id = r.sized()?;
        if !valid_mod_id(id) || ids.contains(&id) {
            return None;
        }
        ids.push(id);
        r.take(38)?;
    }
    r.done().then_some(())
}

fn reject(h: &Header, b: &[u8]) -> Option<Reject> {
    let (nonce, rest) = b.split_at_checked(16)?;
    let (&code, detail) = rest.split_first()?;
    let known = match code {
        _ if detail.len() > DETAIL_MAX => false,
        1 => matches!(detail, [] | [2..=PEERS]),
        3 => (detail.is_empty() && h.ack == 0) || mod_rows(detail, h.ack).is_some(),
        5 => matches!(detail.len(), 0 | 8),
        9 => permutation(detail),
        10 => h.ack == 0 && visit(detail).is_some(),
        _ => (1..9).contains(&code) && detail.is_empty(),
    };
    (h.ty == 5 && known).then_some(Reject {
        nonce: nonce.as_ptr(),
        code,
        detail: detail.as_ptr(),
        detail_len: detail.len(),
    })
}

fn ctl(h: &Header, b: &[u8]) -> Option<(i32, u32)> {
    match (h.ty, b) {
        (7, []) => Some((0, 0)),
        (7 | 8, [a, b, c, d]) => Some((1, u32::from_le_bytes([*a, *b, *c, *d]))),
        (9, [v]) if *v < 8 => Some((1, u32::from(*v))),
        _ => None,
    }
}

fn next_record(r: &mut Reader<'_>) -> Option<Record> {
    let kind = r.u8().unwrap_or_default();
    let slot = r.u8().unwrap_or_default();
    let msg = r.u8().unwrap_or_default();
    let len = r.u16().unwrap_or_default();
    let body = r.pointer();
    r.take(usize::from(len))?;
    (!r.bad).then_some(Record {
        kind,
        slot,
        msg,
        len,
        body,
    })
}

fn record_ok(
    rec: &Record,
    host: bool,
    lookup: impl FnOnce(u8, u8) -> Option<(bool, Option<bool>)>,
) -> bool {
    if rec.kind == 5 {
        return !host && rec.slot == 0 && rec.msg <= 3;
    }
    if rec.kind > 5 {
        return false;
    }
    let Some((true, rpc)) = lookup(rec.slot, rec.msg) else {
        return false;
    };
    match rec.kind {
        0 => rpc == Some(false) && rec.len <= 1024,
        4 => host && rpc == Some(true) && rec.len <= 1024,
        _ => !host && rec.msg == 0,
    }
}

fn data(h: &Header, b: &[u8], mut check: impl FnMut(&Record) -> bool) -> Option<Data> {
    if h.ty != 6 {
        return None;
    }
    let mut r = Reader::new(b);
    r.base = h.payload;
    let reliable = i32::from(h.flags & 1);
    let rseq = if reliable != 0 { r.u16()? } else { 0 };
    let body = r.pointer();
    let len = r.rest.len();
    let mut records = 0i32;
    while !r.rest.is_empty() {
        if !check(&next_record(&mut r)?) {
            return None;
        }
        records = records.checked_add(1)?;
    }
    Some(Data {
        reliable,
        rseq,
        body,
        len,
        records,
    })
}

fn finite32(r: &mut Reader<'_>) -> Option<f32> {
    let v = f32::from_bits(r.u32()?);
    v.is_finite().then_some(v)
}

fn message(types: impl IntoIterator<Item = i32>, b: &[u8], vals: &mut [Value]) -> Option<()> {
    if b.len() > 1024 {
        return None;
    }
    let mut r = Reader::new(b);
    for (ty, v) in types.into_iter().zip(vals.iter_mut()) {
        *v = Value::default();
        match ty {
            0 => {
                let x = r.u8()?;
                if x > 1 {
                    return None;
                }
                v.num = f64::from(x);
            }
            1 => v.num = f64::from(r.u8()?),
            2 => v.num = f64::from(r.u16()?),
            3 => v.num = f64::from(r.u32()?),
            4 => v.num = f64::from(i32::from_le_bytes(r.array()?)),
            5 => v.num = f64::from(finite32(&mut r)?),
            6 => {
                let s = r.sized()?;
                if s.len() > 128 || !utf8(s) {
                    return None;
                }
                v.str = s.as_ptr();
                v.len = s.len();
            }
            7 => {
                for x in &mut v.vec {
                    *x = f64::from(finite32(&mut r)?);
                }
            }
            8 => {
                let len = usize::from(r.u16()?);
                if len > 1000 {
                    return None;
                }
                let s = r.take(len)?;
                v.str = s.as_ptr();
                v.len = s.len();
            }
            _ => return None,
        }
    }
    r.done().then_some(())
}

fn decode_var(r: &mut Reader<'_>) -> Option<Var> {
    let mut v = Var::default();
    let ty = r.u8()?;
    match ty {
        1 => {
            let x = r.u8()?;
            if x > 1 {
                return None;
            }
            v.num = f64::from(x);
        }
        2 => {
            let lo = r.u32().unwrap_or_default();
            let hi = r.u32().unwrap_or_default();
            v.num = f64::from_bits(u64::from(lo) | (u64::from(hi) << 32));
            if !v.num.is_finite() {
                return None;
            }
        }
        3 => {
            let len = usize::from(r.u8()?);
            if len > 128 {
                return None;
            }
            let s = r.take(len)?;
            if !utf8(s) {
                return None;
            }
            v.str = cstr(s);
            v.len = s.len();
        }
        _ => return None,
    }
    v.ty = i32::from(ty);
    (!r.bad).then_some(v)
}

fn named_var(b: &[u8]) -> Option<NamedVar> {
    let mut r = Reader::new(b);
    let name = r.sized()?;
    if !ident(name, false) {
        return None;
    }
    let v = decode_var(&mut r)?;
    r.done().then_some(NamedVar {
        name: cstr(name),
        name_len: name.len(),
        v,
    })
}

fn state(r: &mut Reader<'_>, fields: u8) -> Option<Entity> {
    let mut st = Entity::default();
    if fields & 1 != 0 {
        for x in &mut st.pos {
            *x = (f64::from(i32::from_le_bytes(r.array()?)) / 16.0) as f32;
        }
    }
    if fields & 2 != 0 {
        for x in &mut st.ori {
            *x = (f64::from(r.u16()?) * 360.0 / 65536.0) as f32;
        }
    }
    if fields & 4 != 0 {
        st.hp = finite32(r)?;
    }
    Some(st)
}

fn snap(b: &[u8]) -> Option<Snap> {
    let mut r = Reader::new(b);
    let id = r.u16()?;
    let k = r.sized()?;
    let fields = r.u8()?;
    if !(1..=1024).contains(&id) || !kind(k) || !(1..=7).contains(&fields) {
        return None;
    }
    let st = state(&mut r, fields)?;
    r.done().then_some(Snap {
        id,
        fields,
        kind: cstr(k),
        st,
    })
}

fn delta(b: &[u8]) -> Option<Delta> {
    let mut r = Reader::new(b);
    let id = r.u16()?;
    let mask = r.u8()?;
    if !(1..=1024).contains(&id) {
        return None;
    }
    let removed = i32::from(mask == 0x80);
    let st = if removed != 0 {
        Entity::default()
    } else {
        if !(1..=7).contains(&mask) {
            return None;
        }
        state(&mut r, mask)?
    };
    r.done().then_some(Delta {
        id,
        mask,
        removed,
        st,
    })
}

fn sys(sub: i32, b: &[u8]) -> Option<Sys> {
    let mut r = Reader::new(b);
    let mut out = Sys {
        sub,
        epoch: 0,
        id: 0,
        code: 0,
        seed: 0,
        map: [0; 97],
        name: [0; 25],
        seat: ptr::null(),
    };
    match sub {
        0 => {
            out.epoch = r.u8()?;
            out.seed = r.u64()?;
            let m = r.sized()?;
            if !map(m) {
                return None;
            }
            out.map = cstr(m);
        }
        1 => {
            out.id = r.u8()?;
            let name = r.sized()?;
            if !(2..=PEERS).contains(&out.id) || name.len() > 24 {
                return None;
            }
            out.name = sanitize(name).0;
        }
        2 => {
            out.id = r.u8()?;
            out.code = r.u8()?;
            if !(2..=PEERS).contains(&out.id) || out.code >= 7 {
                return None;
            }
        }
        3 => {
            out.id = r.u8()?;
            out.seat = r.take(SEAT_LEN)?.as_ptr();
            if !(1..=PEERS).contains(&out.id) {
                return None;
            }
        }
        _ => return None,
    }
    r.done().then_some(out)
}

pub(crate) fn map_direction(from: u8, to: u8, channel: u8, op: u8) -> bool {
    matches!(
        (from, to, channel, op),
        (2..=PEERS, 1, 12, 3 | 8)
            | (2..=PEERS, 1, 14, 5 | 7 | 11)
            | (2..=PEERS, 1, 15, 10)
            | (1, 2..=PEERS, 13, 1..=4 | 8 | 9)
            | (1, 2..=PEERS, 14, 6 | 7 | 11 | 12)
            | (1, 2..=PEERS, 15, 10)
    )
}
