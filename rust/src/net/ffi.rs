#![allow(unsafe_code)]
#![allow(clippy::not_unsafe_ptr_arg_deref)]

use super::turn::{self, Answer, Credential};
use super::way::{Offer, Open, Place, Ways, offer, open, stun, ways};
use super::*;
use crate::crypto::old::hmac_sha1;
use crate::ffi::bytes;
use core::ffi::{c_char, c_void};
use core::slice;

#[repr(C)]
pub struct Rd {
    p: *const u8,
    n: usize,
    i: usize,
    bad: i32,
}

#[repr(C)]
struct Field {
    name: *const c_char,
    ty: i32,
}

#[repr(C)]
pub struct Msg {
    name: [u8; 33],
    nfields: u8,
    reliable: u8,
    rpc: u8,
    fname: [[u8; 33]; 32],
    fields: [Field; 32],
}

#[repr(C)]
pub struct Mod {
    id: [u8; 33],
    net: u8,
    nmsgs: u8,
    nvars: u8,
    msgs: *const Msg,
    vars: *const c_void,
}

#[unsafe(no_mangle)]
pub static nxn_b32_alpha: [u8; 33] = *b"0123456789ABCDEFGHJKMNPQRSTVWXYZ\0";

unsafe fn input<'a>(p: *const u8, len: usize) -> Option<&'a [u8]> {
    if len > isize::MAX as usize {
        return None;
    }
    if len == 0 && !p.is_null() {
        return Some(unsafe { slice::from_raw_parts(p, 0) });
    }
    unsafe { bytes(p, len) }
}

unsafe fn header<'a>(h: *const Header) -> Option<(&'a Header, &'a [u8])> {
    let h = unsafe { h.as_ref()? };
    if usize::from(h.len) > PAYLOAD_MAX {
        return None;
    }
    let b = unsafe { input(h.payload, usize::from(h.len))? };
    Some((h, b))
}

fn set<T>(p: *mut T, v: Option<T>) -> i32 {
    if p.is_null() {
        return 0;
    }
    if let Some(v) = v {
        unsafe {
            p.write(v);
        }
        1
    } else {
        0
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn nxn_tag(key: *const u8, buf: *const u8, len: usize, out: *mut u8) {
    let Some(k) = (unsafe { input(key, 16) }) else {
        return;
    };
    let Some(b) = (unsafe { input(buf, len) }) else {
        return;
    };
    let t = tag(k, b);
    if !out.is_null() {
        unsafe { out.cast::<[u8; 8]>().write(t) };
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn nxn_parse(key: *const u8, buf: *const u8, len: usize, out: *mut Header) -> i32 {
    if out.is_null() || !(28..=1200).contains(&len) {
        return 1;
    }
    let Some(b) = (unsafe { input(buf, len) }) else {
        return 1;
    };
    let Some(k) = (unsafe { input(key, 16) }) else {
        return 4;
    };
    match parse(k, b) {
        Ok(h) => {
            unsafe {
                out.write(h);
            }
            0
        }
        Err(e) => e,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn nxn_utf8_ok(s: *const u8, len: usize) -> i32 {
    i32::from(unsafe { input(s, len) }.is_some_and(utf8))
}

#[unsafe(no_mangle)]
pub extern "C" fn nxn_ident_ok(s: *const c_char, len: usize, field: i32) -> i32 {
    i32::from(len <= 32 && unsafe { input(s.cast(), len) }.is_some_and(|b| ident(b, field != 0)))
}

#[unsafe(no_mangle)]
pub extern "C" fn nxn_kind_ok(s: *const c_char, len: usize) -> i32 {
    i32::from(len <= 32 && unsafe { input(s.cast(), len) }.is_some_and(kind))
}

#[unsafe(no_mangle)]
pub extern "C" fn nxn_map_ok(s: *const c_char, len: usize) -> i32 {
    i32::from(len <= 96 && unsafe { input(s.cast(), len) }.is_some_and(map))
}

#[unsafe(no_mangle)]
pub extern "C" fn nxn_sanitize_name(s: *const u8, len: usize, out: *mut c_char) {
    let b = unsafe { input(s, len) }.unwrap_or_default();
    let (name, n) = sanitize(b);
    if !out.is_null() {
        let n = n.saturating_add(1);
        if let Some(b) = name.get(..n) {
            unsafe {
                ptr::copy_nonoverlapping(b.as_ptr(), out.cast(), n);
            }
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn nx_net_join_code_parse(
    code: *const c_char,
    len: usize,
    ip: *mut u32,
    port: *mut u16,
    key: *mut u8,
) -> i32 {
    if len > 64 || ip.is_null() || port.is_null() || key.is_null() {
        return -9;
    }
    let Some((i, p, k)) = unsafe { input(code.cast(), len) }.and_then(join_code) else {
        return -9;
    };
    unsafe {
        ip.write(i);
        port.write(p);
        ptr::copy_nonoverlapping(k.as_ptr(), key, 16);
    }
    0
}

#[unsafe(no_mangle)]
pub extern "C" fn nxn_dec_hello(h: *const Header, dgram: usize, out: *mut Hello) -> i32 {
    set(
        out,
        unsafe { header(h) }.and_then(|(h, b)| hello(h, b, dgram)),
    )
}

#[unsafe(no_mangle)]
pub extern "C" fn nxn_dec_challenge(h: *const Header, out: *mut Challenge) -> i32 {
    set(out, unsafe { header(h) }.and_then(|(h, b)| challenge(h, b)))
}

#[unsafe(no_mangle)]
pub extern "C" fn nxn_dec_join(h: *const Header, out: *mut Join) -> i32 {
    set(out, unsafe { header(h) }.and_then(|(h, b)| join(h, b)))
}

#[unsafe(no_mangle)]
pub extern "C" fn nxn_dec_welcome(h: *const Header, out: *mut Welcome) -> i32 {
    set(out, unsafe { header(h) }.and_then(|(h, b)| welcome(h, b)))
}

#[unsafe(no_mangle)]
pub extern "C" fn nxn_dec_reject(h: *const Header, out: *mut Reject) -> i32 {
    set(out, unsafe { header(h) }.and_then(|(h, b)| reject(h, b)))
}

#[unsafe(no_mangle)]
pub extern "C" fn nxn_dec_ctl(h: *const Header, has: *mut i32, val: *mut u32) -> i32 {
    if has.is_null() || val.is_null() {
        return 0;
    }
    let result = unsafe { header(h) }.and_then(|(h, b)| ctl(h, b));
    let (a, b) = result.unwrap_or_default();
    unsafe {
        has.write(a);
        val.write(b);
    }
    i32::from(result.is_some())
}

fn valid_record(mods: *const Mod, nmods: i32, host: i32, rec: &Record) -> bool {
    record_ok(rec, host != 0, |slot, msg| {
        if mods.is_null() || !(0..=256).contains(&nmods) || i32::from(slot) >= nmods {
            return None;
        }
        let m = unsafe { mods.add(usize::from(slot)) };
        let net = unsafe { (&raw const (*m).net).read() };
        if net == 0 {
            return None;
        }
        let limit = if net == 2 { 17 } else { 16 };
        let rpc = if matches!(rec.kind, 0 | 4)
            && msg < limit
            && msg < unsafe { (&raw const (*m).nmsgs).read() }
        {
            let msgs = unsafe { (&raw const (*m).msgs).read() };
            if msgs.is_null() {
                return None;
            }
            Some(unsafe { (&raw const (*msgs.add(usize::from(msg))).rpc).read() } != 0)
        } else {
            None
        };
        Some((true, rpc))
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn nxn_record_ok(
    mods: *const Mod,
    nmods: i32,
    host: i32,
    rec: *const Record,
) -> i32 {
    i32::from(unsafe { rec.as_ref() }.is_some_and(|r| valid_record(mods, nmods, host, r)))
}

#[unsafe(no_mangle)]
pub extern "C" fn nxn_dec_data(
    mods: *const Mod,
    nmods: i32,
    host: i32,
    h: *const Header,
    out: *mut Data,
) -> i32 {
    set(
        out,
        unsafe { header(h) }.and_then(|(h, b)| data(h, b, |r| valid_record(mods, nmods, host, r))),
    )
}

fn with_reader<T>(p: *mut Rd, f: impl FnOnce(&mut Reader<'_>) -> Option<T>) -> Option<T> {
    let rd = unsafe { p.as_mut()? };
    let Some(b) = (unsafe { input(rd.p, rd.n) }) else {
        rd.bad = 1;
        return None;
    };
    let Some(rest) = b.get(rd.i..) else {
        rd.bad = 1;
        return None;
    };
    let mut r = Reader {
        rest,
        base: rd.p,
        pos: rd.i,
        bad: rd.bad != 0,
    };
    let result = f(&mut r);
    rd.i = r.pos;
    if r.bad {
        rd.bad = 1;
    }
    result
}

#[unsafe(no_mangle)]
pub extern "C" fn nxn_next_record(r: *mut Rd, out: *mut Record) -> i32 {
    if out.is_null() {
        return 0;
    }
    set(out, with_reader(r, next_record))
}

#[unsafe(no_mangle)]
pub extern "C" fn nxn_decode_msg(
    m: *const Msg,
    buf: *const u8,
    len: usize,
    vals: *mut Value,
) -> i32 {
    if m.is_null() {
        return 0;
    }
    let count = usize::from(unsafe { (&raw const (*m).nfields).read() });
    if count > 32 || len > 1024 || (count != 0 && vals.is_null()) {
        return 0;
    }
    let Some(b) = (unsafe { input(buf, len) }) else {
        return 0;
    };
    let mut tmp = [Value::default(); 32];
    let Some(values) = tmp.get_mut(..count) else {
        return 0;
    };
    let fields = unsafe { (&raw const (*m).fields).cast::<Field>() };
    let types = (0..count).map(|i| unsafe { (&raw const (*fields.add(i)).ty).read() });
    if message(types, b, values).is_none() {
        return 0;
    }
    if !values.is_empty() {
        unsafe {
            ptr::copy_nonoverlapping(values.as_ptr(), vals, values.len());
        }
    }
    1
}

#[unsafe(no_mangle)]
pub extern "C" fn nxn_decode_var(r: *mut Rd, out: *mut Var) -> i32 {
    if out.is_null() {
        return 0;
    }
    set(out, with_reader(r, decode_var))
}

#[unsafe(no_mangle)]
pub extern "C" fn nxn_dec_var(b: *const u8, len: usize, out: *mut NamedVar) -> i32 {
    set(out, unsafe { input(b, len) }.and_then(named_var))
}

#[unsafe(no_mangle)]
pub extern "C" fn nxn_dec_snap(b: *const u8, len: usize, out: *mut Snap) -> i32 {
    set(out, unsafe { input(b, len) }.and_then(snap))
}

#[unsafe(no_mangle)]
pub extern "C" fn nxn_dec_delta(b: *const u8, len: usize, out: *mut Delta) -> i32 {
    set(out, unsafe { input(b, len) }.and_then(delta))
}

#[unsafe(no_mangle)]
pub extern "C" fn nxn_dec_sys(sub: i32, b: *const u8, len: usize, out: *mut Sys) -> i32 {
    set(out, unsafe { input(b, len) }.and_then(|b| sys(sub, b)))
}

#[unsafe(no_mangle)]
extern "C" fn nxn_dec_open(key: *const u8, b: *const u8, len: usize, out: *mut Open) -> i32 {
    let key = unsafe { input(key, 16) };
    let b = unsafe { input(b, len) };
    set(out, key.zip(b).and_then(|(k, b)| open(k, b)))
}

#[unsafe(no_mangle)]
extern "C" fn nxn_dec_stun(b: *const u8, len: usize, id: *const u8, out: *mut Place) -> i32 {
    let id = unsafe { input(id, 12) }.and_then(|x| x.try_into().ok());
    let b = unsafe { input(b, len) };
    set(out, id.zip(b).and_then(|(id, b)| stun(b, id)))
}

#[unsafe(no_mangle)]
extern "C" fn nxn_dec_offer(seal: *const u8, role: i32, b: *const u8, out: *mut Offer) -> i32 {
    let seal = unsafe { input(seal, 32) };
    let b = unsafe { input(b, 52) };
    let role = u8::try_from(role).unwrap_or_default();
    set(out, seal.zip(b).and_then(|(s, b)| offer(s, role, b)))
}

#[unsafe(no_mangle)]
extern "C" fn nxn_dec_ways(seal: *const u8, role: i32, b: *const u8, out: *mut Ways) -> i32 {
    let seal = unsafe { input(seal, 32) };
    let b = unsafe { input(b, 64) };
    let role = u8::try_from(role).unwrap_or_default();
    set(out, seal.zip(b).and_then(|(s, b)| ways(s, role, b)))
}

#[unsafe(no_mangle)]
extern "C" fn nxn_turn_key(
    who: *const Credential,
    realm: *const u8,
    realm_len: usize,
    out: *mut [u8; 16],
) -> i32 {
    let who = unsafe { who.as_ref() };
    let realm = unsafe { input(realm, realm_len) };
    let text = |b: &[u8]| b.split(|c| *c == 0).next().unwrap_or_default().to_vec();
    set(
        out,
        who.zip(realm)
            .map(|(w, r)| turn::key(&text(&w.name), r, &text(&w.password))),
    )
}

#[unsafe(no_mangle)]
extern "C" fn nxn_turn_sign(
    key: *const [u8; 16],
    b: *const u8,
    len: usize,
    out: *mut [u8; 20],
) -> i32 {
    let key = unsafe { key.as_ref() };
    let b = unsafe { input(b, len) };
    set(out, key.zip(b).map(|(k, b)| hmac_sha1(k, b)))
}

#[unsafe(no_mangle)]
extern "C" fn nxn_dec_turn(
    key: *const [u8; 16],
    b: *const u8,
    len: usize,
    out: *mut Answer,
) -> i32 {
    let key = unsafe { key.as_ref() };
    set(
        out,
        unsafe { input(b, len) }.and_then(|b| turn::answer(key, b)),
    )
}

#[unsafe(no_mangle)]
extern "C" fn nxn_dec_credential(b: *const u8, len: usize, out: *mut Credential) -> i32 {
    set(out, unsafe { input(b, len) }.and_then(turn::credential))
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::mem::MaybeUninit;

    #[test]
    fn reader_cursor() {
        let payload = [3, 129, 0];
        let mut r = Rd {
            p: payload.as_ptr(),
            n: payload.len(),
            i: 0,
            bad: 0,
        };
        let mut out = MaybeUninit::<Var>::uninit();
        assert_eq!(nxn_decode_var(&mut r, out.as_mut_ptr()), 0);
        assert_eq!((r.i, r.bad), (2, 0));
        let payload = [1, 1];
        r = Rd {
            p: payload.as_ptr(),
            n: payload.len(),
            i: 0,
            bad: 0,
        };
        assert_eq!(nxn_decode_var(&mut r, out.as_mut_ptr()), 1);
        let out = unsafe { out.assume_init() };
        assert_eq!((out.ty, out.num), (1, 1.0));
        assert_eq!((r.i, r.bad), (2, 0));
        let mut rec = MaybeUninit::<Record>::uninit();
        assert_eq!(nxn_next_record(&mut r, rec.as_mut_ptr()), 0);
        assert_eq!((r.i, r.bad), (2, 1));
        r.i = 3;
        assert_eq!(nxn_next_record(&mut r, rec.as_mut_ptr()), 0);
        assert_eq!((r.i, r.bad), (3, 1));
    }

    #[test]
    fn null_inputs() {
        let null = ptr::null();
        assert_eq!(nxn_utf8_ok(null, 0), 1);
        assert_eq!(nxn_utf8_ok(null, 1), 0);
        assert_eq!(nxn_parse(null, null, 0, ptr::null_mut()), 1);
        assert_eq!(nxn_ident_ok(null.cast(), 1, 0), 0);
        assert_eq!(nxn_kind_ok(null.cast(), 1), 0);
        assert_eq!(nxn_map_ok(null.cast(), 1), 0);
        let mut name = [0u8; 25];
        nxn_sanitize_name(null, usize::MAX, name.as_mut_ptr().cast());
        assert!(name.starts_with(b"player\0"));
        assert_eq!(
            nx_net_join_code_parse(
                null.cast(),
                0,
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut()
            ),
            -9
        );
        assert_eq!(nxn_dec_hello(ptr::null(), 512, ptr::null_mut()), 0);
        assert_eq!(nxn_dec_challenge(ptr::null(), ptr::null_mut()), 0);
        assert_eq!(nxn_dec_join(ptr::null(), ptr::null_mut()), 0);
        assert_eq!(nxn_dec_welcome(ptr::null(), ptr::null_mut()), 0);
        assert_eq!(nxn_dec_reject(ptr::null(), ptr::null_mut()), 0);
        assert_eq!(
            nxn_dec_ctl(ptr::null(), ptr::null_mut(), ptr::null_mut()),
            0
        );
        assert_eq!(nxn_record_ok(ptr::null(), 0, 0, ptr::null()), 0);
        assert_eq!(
            nxn_dec_data(ptr::null(), 0, 0, ptr::null(), ptr::null_mut()),
            0
        );
        assert_eq!(nxn_next_record(ptr::null_mut(), ptr::null_mut()), 0);
        assert_eq!(nxn_decode_msg(ptr::null(), null, 0, ptr::null_mut()), 0);
        assert_eq!(nxn_decode_var(ptr::null_mut(), ptr::null_mut()), 0);
        assert_eq!(nxn_dec_var(null, 0, ptr::null_mut()), 0);
        assert_eq!(nxn_dec_snap(null, 0, ptr::null_mut()), 0);
        assert_eq!(nxn_dec_delta(null, 0, ptr::null_mut()), 0);
        assert_eq!(nxn_dec_sys(0, null, 0, ptr::null_mut()), 0);
        assert_eq!(nxn_dec_open(null, null, 45, ptr::null_mut()), 0);
        assert_eq!(nxn_dec_stun(null, 32, null, ptr::null_mut()), 0);
        assert_eq!(nxn_dec_offer(null, 1, null, ptr::null_mut()), 0);
        assert_eq!(nxn_dec_ways(null, 1, null, ptr::null_mut()), 0);
    }
}
