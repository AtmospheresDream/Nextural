use super::{Reader, tag};
use crate::crypto::{ct_equal, hmac_sha256};

const OPEN_LEN: usize = 45;
const OFFER_LEN: usize = 52;
const WAYS_LEN: usize = 64;
const STEAM: u8 = 1;
const RELAY: u8 = 2;
const DIRECT: u8 = 4;
const NO_RELAY: u8 = 8;
const ONE_PERSON: u64 = 0x0110_0001;
pub(super) const COOKIE: u32 = 0x2112_a442;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct Place {
    pub(super) ip: u32,
    pub(super) port: u16,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct Offer {
    pub(super) nonce: [u8; 16],
    pub(super) places: [Place; 3],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct Ways {
    pub(super) nonce: [u8; 16],
    pub(super) ways: u8,
    pub(super) steam: u64,
    pub(super) relay: Place,
    pub(super) open: Place,
    pub(super) home: Place,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct Open {
    pub(super) nonce: [u8; 16],
    pub(super) heard: u8,
}

pub(super) fn open(key: &[u8], b: &[u8]) -> Option<Open> {
    let (signed, mac) = b.split_at_checked(OPEN_LEN.checked_sub(8)?)?;
    if b.len() != OPEN_LEN || !ct_equal(&tag(key, signed), mac) {
        return None;
    }
    let mut r = Reader::new(signed);
    let head: [u8; 4] = r.array()?;
    let rest: [u8; 14] = r.array()?;
    let len = r.u16()?;
    let nonce = r.array()?;
    let heard = r.u8()?;
    (head == [0x5a, 0x54, 1, 10] && rest == [0; 14] && len == 17 && heard < 3 && r.done())
        .then_some(Open { nonce, heard })
}

pub(super) fn stun(b: &[u8], id: &[u8; 12]) -> Option<Place> {
    let mut r = Reader::new(b);
    let kind = u16::from_be_bytes(r.array()?);
    let len = u16::from_be_bytes(r.array()?);
    let cookie = u32::from_be_bytes(r.array()?);
    let number: [u8; 12] = r.array()?;
    if kind != 0x0101 || cookie != COOKIE || number != *id || usize::from(len) != r.rest.len() {
        return None;
    }
    while !r.rest.is_empty() {
        let name = u16::from_be_bytes(r.array()?);
        let size = usize::from(u16::from_be_bytes(r.array()?));
        let value = r.take(size)?;
        r.take(size.wrapping_neg() & 3)?;
        if name == 0x0020 {
            let [0, 1, a, b, c, d, e, f] = *value else {
                return None;
            };
            let port = u16::from_be_bytes([a, b]) ^ 0x2112;
            let ip = u32::from_be_bytes([c, d, e, f]) ^ COOKIE;
            return (ip != 0 && port != 0).then_some(Place { ip, port });
        }
    }
    None
}

pub(super) fn offer(seal: &[u8], role: u8, b: &[u8]) -> Option<Offer> {
    let (signed, mac) = b.split_at_checked(OFFER_LEN.checked_sub(16)?)?;
    let sum = hmac_sha256(seal, &[b"nextural seal 1\n".as_slice(), signed].concat());
    if b.len() != OFFER_LEN || !ct_equal(sum.get(..16)?, mac) {
        return None;
    }
    let (head, hidden) = signed.split_at_checked(18)?;
    let mask = hmac_sha256(seal, &[b"nextural hide 1\n".as_slice(), head].concat());
    let plain: Vec<u8> = hidden.iter().zip(mask).map(|(a, b)| a ^ b).collect();
    let mut r = Reader::new(head);
    if r.array()? != [1, role] {
        return None;
    }
    let mut out = Offer {
        nonce: r.array()?,
        ..Offer::default()
    };
    let mut r = Reader::new(&plain);
    for p in &mut out.places {
        let q = place(&mut r)?;
        if q.ip != 0 && q.port != 0 {
            *p = q;
        }
    }
    r.done().then_some(out)
}

fn place(r: &mut Reader<'_>) -> Option<Place> {
    Some(Place {
        ip: u32::from_be_bytes(r.array()?),
        port: r.u16()?,
    })
}

pub(super) fn ways(seal: &[u8], role: u8, b: &[u8]) -> Option<Ways> {
    let (signed, mac) = b.split_at_checked(WAYS_LEN.checked_sub(16)?)?;
    let sum = hmac_sha256(seal, &[b"nextural seal 2\n".as_slice(), signed].concat());
    if b.len() != WAYS_LEN || !ct_equal(sum.get(..16)?, mac) {
        return None;
    }
    let (head, hidden) = signed.split_at_checked(18)?;
    let mask = hmac_sha256(seal, &[b"nextural hide 2\n".as_slice(), head].concat());
    let plain: Vec<u8> = hidden.iter().zip(mask).map(|(a, b)| a ^ b).collect();
    let mut r = Reader::new(head);
    if r.array()? != [2, role] {
        return None;
    }
    let nonce = r.array()?;
    let mut r = Reader::new(&plain);
    let [ways, 0] = r.array()? else {
        return None;
    };
    let out = Ways {
        nonce,
        ways,
        steam: u64::from_le_bytes(r.array()?),
        relay: place(&mut r)?,
        open: place(&mut r)?,
        home: place(&mut r)?,
    };
    let none = Place::default();
    let named = |bit: u8, there: bool| (ways & bit != 0) == there;
    let fits = match role {
        1 => {
            ways & !(STEAM | RELAY | DIRECT | NO_RELAY) == 0
                && ways & (RELAY | NO_RELAY) != RELAY | NO_RELAY
        }
        _ => matches!(ways, STEAM | RELAY | DIRECT),
    };
    (r.array()? == [0, 0]
        && r.done()
        && fits
        && named(STEAM, out.steam != 0)
        && (out.steam == 0 || out.steam >> 32 == ONE_PERSON)
        && named(RELAY, out.relay != none)
        && named(DIRECT, out.open != none)
        && (ways & DIRECT != 0 || out.home == none))
        .then_some(out)
}
