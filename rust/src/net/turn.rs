use super::Reader;
use super::way::{COOKIE, Place};
use crate::crypto::ct_equal;
use crate::crypto::old::{hmac_sha1, md5};

const REALM: usize = 128;
const NONCE: usize = 256;
const PASSWORD: usize = 251;

#[repr(C)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Answer {
    pub(super) kind: u16,
    pub(super) code: u16,
    pub(super) signed: u8,
    pub(super) id: [u8; 12],
    pub(super) realm_len: u16,
    pub(super) nonce_len: u16,
    pub(super) realm: [u8; REALM],
    pub(super) nonce: [u8; NONCE],
    pub(super) relayed: Place,
    pub(super) seconds: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Credential {
    pub(super) seconds: u32,
    pub(super) name: [u8; 256],
    pub(super) password: [u8; PASSWORD + 1],
}

pub(super) fn key(name: &[u8], realm: &[u8], password: &[u8]) -> [u8; 16] {
    md5(&[name, realm, password].join(&b':'))
}

fn text<const N: usize>(out: &mut [u8; N], len: &mut u16, value: &[u8]) -> Option<()> {
    out.get_mut(..value.len())?.copy_from_slice(value);
    *len = u16::try_from(value.len()).ok()?;
    Some(())
}

fn place(value: &[u8]) -> Option<Place> {
    let [_, 1, a, b, c, d, e, f] = *value else {
        return None;
    };
    Some(Place {
        ip: u32::from_be_bytes([c, d, e, f]) ^ COOKIE,
        port: u16::from_be_bytes([a, b]) ^ 0x2112,
    })
}

pub(super) fn answer(key: Option<&[u8; 16]>, b: &[u8]) -> Option<Answer> {
    let mut r = Reader::new(b);
    let mut out = Answer {
        kind: u16::from_be_bytes(r.array()?),
        code: 0,
        signed: 0,
        id: [0; 12],
        realm_len: 0,
        nonce_len: 0,
        realm: [0; REALM],
        nonce: [0; NONCE],
        relayed: Place::default(),
        seconds: 0,
    };
    let len = u16::from_be_bytes(r.array()?);
    let cookie = u32::from_be_bytes(r.array()?);
    out.id = r.array()?;
    let failed = out.kind & 0x0010 != 0;
    if out.kind & 0xc100 != 0x0100 || cookie != COOKIE || usize::from(len) != r.rest.len() {
        return None;
    }
    while !r.rest.is_empty() {
        let at = r.pos;
        let name = u16::from_be_bytes(r.array()?);
        let size = usize::from(u16::from_be_bytes(r.array()?));
        let value = r.take(size)?;
        r.take(size.wrapping_neg() & 3)?;
        match name {
            0x0008 => {
                let mut head: Vec<u8> = b.get(..at)?.to_vec();
                let signed = u16::try_from(at.checked_add(4)?).ok()?.to_be_bytes();
                head.get_mut(2..4)?.copy_from_slice(&signed);
                let right = key.is_some_and(|k| ct_equal(&hmac_sha1(k, &head), value));
                out.signed = if right { 1 } else { 2 };
                break;
            }
            0x0009 if failed && out.code == 0 => {
                let [_, _, class @ 3..=6, number @ 0..=99, ..] = *value else {
                    return None;
                };
                out.code = u16::from(class)
                    .checked_mul(100)?
                    .checked_add(u16::from(number))?;
            }
            0x000d => out.seconds = u32::from_be_bytes(value.try_into().ok()?),
            0x0014 => text(&mut out.realm, &mut out.realm_len, value)?,
            0x0015 => text(&mut out.nonce, &mut out.nonce_len, value)?,
            0x0016 => out.relayed = place(value)?,
            _ => {}
        }
    }
    (failed == (out.code != 0)).then_some(out)
}

pub(super) fn credential(b: &[u8]) -> Option<Credential> {
    let mut r = Reader::new(b);
    let mut out = Credential {
        seconds: r.u32()?,
        name: [0; 256],
        password: [0; PASSWORD + 1],
    };
    let printed = |b: &[u8]| !b.is_empty() && b.iter().all(|b| (0x21..=0x7e).contains(b));
    let (len, field): (u8, [u8; 255]) = (r.u8()?, r.array()?);
    let name = field.get(..usize::from(len))?;
    out.name.get_mut(..name.len())?.copy_from_slice(name);
    let (len, field): (u8, [u8; PASSWORD]) = (r.u8()?, r.array()?);
    let password = field.get(..usize::from(len))?;
    out.password
        .get_mut(..password.len())?
        .copy_from_slice(password);
    (r.done() && out.seconds != 0 && printed(name) && printed(password)).then_some(out)
}

#[cfg(test)]
#[allow(
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    clippy::unwrap_used
)]
mod tests {
    use super::super::tests::{mutated, stun_bytes, truncations};
    use super::*;

    fn turn_bytes(kind: u16, attributes: &[(u16, &[u8])], key: Option<&[u8; 16]>) -> Vec<u8> {
        let mut b = stun_bytes(&[9; 12], attributes);
        b[..2].copy_from_slice(&kind.to_be_bytes());
        if let Some(key) = key {
            let len = u16::try_from(b.len() + 4).unwrap_or_default();
            b[2..4].copy_from_slice(&len.to_be_bytes());
            let mac = hmac_sha1(key, &b);
            b.extend([0, 8, 0, 20]);
            b.extend(mac);
        }
        b
    }

    #[test]
    fn turn_signature_of_rfc_5769() {
        let request = b"\x00\x01\x00\x60\x21\x12\xa4\x42\x78\xad\x34\x33\xc6\xad\x72\xc0\x29\xda\x41\x2e\
        \x00\x06\x00\x12\xe3\x83\x9e\xe3\x83\x88\xe3\x83\xaa\xe3\x83\x83\xe3\x82\xaf\xe3\x82\xb9\x00\x00\
        \x00\x15\x00\x1c\x66\x2f\x2f\x34\x39\x39\x6b\x39\x35\x34\x64\x36\x4f\x4c\x33\x34\x6f\x4c\x39\x46\x53\x54\x76\x79\x36\x34\x73\x41\
        \x00\x14\x00\x0b\x65\x78\x61\x6d\x70\x6c\x65\x2e\x6f\x72\x67\x00";
        let key = key(
            "\u{30de}\u{30c8}\u{30ea}\u{30c3}\u{30af}\u{30b9}".as_bytes(),
            b"example.org",
            b"TheMatrIX",
        );
        assert_eq!(
            hmac_sha1(&key, request),
            *b"\xf6\x70\x24\x65\x6d\xd6\x4a\x3e\x02\xb8\xe0\x71\x2e\x85\xc9\xa2\x8c\xa8\x96\x66"
        );
    }

    #[test]
    fn turn_answers() {
        let key = [7; 16];
        let place = [0, 1, 0x21, 0x13, 0x21, 0x12, 0xa4, 0x43];
        let good: [(u16, &[u8]); 4] = [
            (0x0016, &place),
            (0x000d, &[0, 0, 2, 0x58]),
            (0x0020, &place),
            (0x8022, b"a server"),
        ];
        let b = turn_bytes(0x0103, &good, Some(&key));
        let a = answer(Some(&key), &b).unwrap();
        assert_eq!((a.kind, a.code, a.signed, a.seconds), (0x0103, 0, 1, 600));
        assert_eq!(a.relayed, Place { ip: 1, port: 1 });
        truncations(&b, |x| answer(Some(&key), x).is_none());
        mutated(&b, |x| {
            if let Some(a) = answer(Some(&key), x) {
                assert!(a.signed != 1 || x == b);
            }
        });
        assert_eq!(answer(None, &b).unwrap().signed, 2);
        let plain = turn_bytes(0x0103, &good, None);
        assert_eq!(answer(Some(&key), &plain).unwrap().signed, 0);
        let mut later = b.clone();
        later.extend([0, 0x16, 0, 8, 0, 1, 0, 0, 0, 0, 0, 0]);
        let len = u16::try_from(later.len() - 20).unwrap();
        later[2..4].copy_from_slice(&len.to_be_bytes());
        let a = answer(Some(&key), &later).unwrap();
        assert_eq!((a.signed, a.relayed.ip), (1, 1));

        let nonce = [b'n'; 256];
        let asked: [(u16, &[u8]); 3] = [
            (0x0009, b"\0\0\x04\x01no"),
            (0x0014, b"cloudflare.com"),
            (0x0015, &nonce),
        ];
        let a = answer(None, &turn_bytes(0x0113, &asked, None)).unwrap();
        assert_eq!((a.code, a.realm_len, a.nonce_len), (401, 14, 256));
        assert!(a.realm.starts_with(b"cloudflare.com\0") && a.nonce == nonce);
        for bad in [
            turn_bytes(0x0113, &[(0x0015, &[b'n'; 257])], None),
            turn_bytes(
                0x0113,
                &[(0x0009, b"\0\0\x04\x01"), (0x0014, &[b'r'; 129])],
                None,
            ),
            turn_bytes(0x0113, &[(0x0009, b"\0\0\x07\x01")], None),
            turn_bytes(0x0113, &[(0x0009, b"\0\0\x04\x64")], None),
            turn_bytes(0x0113, &[], None),
            turn_bytes(0x0003, &good, None),
            turn_bytes(0x0017, &good, None),
            turn_bytes(0x4103, &good, None),
            turn_bytes(0x0103, &[(0x0016, &[0; 20])], None),
            turn_bytes(0x0103, &[(0x000d, &[0; 5])], None),
        ] {
            assert_eq!(answer(Some(&key), &bad), None);
        }
    }

    #[test]
    fn turn_credentials() {
        let make = |seconds: u32, name: &[u8], password: &[u8]| {
            let mut b = vec![0; 512];
            b[..4].copy_from_slice(&seconds.to_le_bytes());
            b[4] = u8::try_from(name.len()).unwrap();
            b[5..5 + name.len()].copy_from_slice(name);
            b[260] = u8::try_from(password.len()).unwrap();
            b[261..261 + password.len()].copy_from_slice(password);
            b
        };
        let c = credential(&make(43200, &[b'n'; 255], &[b'p'; 251])).unwrap();
        assert_eq!((c.seconds, c.name[254], c.name[255]), (43200, b'n', 0));
        assert_eq!((c.password[250], c.password[251]), (b'p', 0));
        for bad in [
            make(0, b"name", b"password"),
            make(1, b"", b"password"),
            make(1, b"name", b""),
            make(1, b"na me", b"password"),
            make(1, b"name", b"pass\0word"),
            make(1, "n\u{e4}me".as_bytes(), b"password"),
            vec![1; 511],
            vec![1; 513],
        ] {
            assert_eq!(credential(&bad), None);
        }
        let mut long = make(1, b"name", b"password");
        long[260] = 252;
        assert_eq!(credential(&long), None);
    }
}
