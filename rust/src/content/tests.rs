use super::{Error, Result, binary::Mesh, check, script};
use std::time::{Duration, Instant};

type Drops = Vec<(u64, Error)>;

fn filter(data: &[u8], owner: &[u8]) -> Result<(Vec<u8>, Drops)> {
    emit(script::Checked::new(data, owner, false)?, None)
}

fn mover(data: &[u8], meshes: &[u8]) -> Result<(Vec<u8>, Drops)> {
    let mut table = super::binary::meshes(meshes)?;
    emit(script::Checked::new(data, b"demo", true)?, Some(&mut table))
}

fn emit(checked: script::Checked<'_>, meshes: Option<&mut [Mesh<'_>]>) -> Result<(Vec<u8>, Drops)> {
    let mut out = Vec::new();
    let mut drops = Vec::new();
    checked.emit(
        meshes,
        |s| {
            out.extend_from_slice(s);
            Ok(())
        },
        |line, err| drops.push((line, err)),
    )?;
    assert!(out.len() <= checked.capacity()?);
    assert_eq!(out.pop(), Some(0));
    assert!(drops.windows(2).all(|w| matches!(w, [a,b] if a.0 <= b.0)));
    Ok((out, drops))
}

fn trial(path: &[u8], data: &[u8]) -> Result {
    check(path, data, |s, mover| {
        emit(script::Checked::new(s, b"demo", mover)?, None).map(drop)
    })
}

fn script_case(owner: &[u8], source: &[u8], expected: &[u8], count: usize) {
    let actual = filter(source, owner);
    assert!(actual.is_ok(), "{actual:?}");
    if let Ok((out, logs)) = actual {
        assert_eq!(out, expected);
        assert_eq!(logs.len(), count);
    }
}

fn drop_reason(source: &[u8], reason: Error) {
    assert_eq!(filter(source, b"demo"), Ok((vec![], vec![(1, reason)])));
}

#[test]
fn xml_and_script_rejections() {
    assert_eq!(trial(b"a.surf", b"<?xml version=\"1.0\" encoding=\"UTF-8\"?><x a='a&amp;b'><!-- note --><![CDATA[data]]></x>"), Ok(()));
    assert_eq!(trial(b"a.zone", b"<a><b></a></b>"), Err(Error::Xml));
    assert_eq!(trial(b"a.zone", b"<a x='x' x='y'/>"), Err(Error::Xml));
    assert_eq!(trial(b"a.zone", b"<a/><b/>"), Err(Error::Xml));
    assert_eq!(trial(b"a.zone", b"<a>&unknown;</a>"), Err(Error::Xml));
    assert_eq!(trial(b"a.zone", b"<a>]]></a>"), Err(Error::Xml));
    assert_eq!(trial(b"a.zone", b"<a><!-- x -- y --></a>"), Err(Error::Xml));
    assert_eq!(trial(b"a.zone", b"<a x='<'/>"), Err(Error::Xml));
    assert_eq!(trial(b"a.zone", b"<a x='z'y='z'/>"), Err(Error::Xml));
    assert_eq!(trial(b"a.xfnt", b"<!DOCTYPE x><x/>"), Err(Error::XmlDecl));
    assert_eq!(trial(b"a.xms", b"<!ENTITY x 'z'><x/>"), Err(Error::XmlDecl));
    assert_eq!(
        trial(b"a.xms", b"<x><!-- <!DOCTYPE x> --></x>"),
        Err(Error::XmlDecl)
    );
    assert_eq!(
        trial(b"a.xms", b"<?xml version='1.0' encoding='UTF-16'?><x/>"),
        Err(Error::XmlDecl)
    );
    assert_eq!(trial(b"a.xms", b"<a>\xc0\x80</a>"), Err(Error::Utf8));
    assert_eq!(trial(b"a.xms", b"<a>\x01</a>"), Err(Error::Xml));
    assert_eq!(trial(b"a.xms", b"<a>\xef\xbf\xbf</a>"), Err(Error::Xml));
    assert_eq!(trial(b"a.script", b"func test\n"), Err(Error::Func));
    assert_eq!(trial(b"a.script", b"endfunc\n"), Err(Error::Func));
    assert_eq!(
        trial(b"a.script", b"func x\nFUNC y\nendfunc\nendfunc\n"),
        Err(Error::Func)
    );
    assert_eq!(trial(b"a.script", b"ADDMAP \"ending"), Err(Error::Quote));
    assert_eq!(
        trial(b"a.script", b"func a\\b\nendfunc\n"),
        Err(Error::Func)
    );
    assert_eq!(
        trial(b"a.script", b"func x\nendfunc a\"b\"\n"),
        Err(Error::Func)
    );
    assert_eq!(trial(b"a.script", b"\xef\xbb\xbfrem x\n"), Err(Error::Byte));
    assert_eq!(trial(b"a.script", b"rem \x7f"), Err(Error::Byte));
    drop_reason(b"unlisted arg", Error::Command);
    drop_reason(b"ADDMAP demo__../path", Error::Map);
    drop_reason(b"ADDMAP demo__ending", Error::Map);
    drop_reason(b"ADDMAP demo__CON", Error::Map);
    drop_reason(b"ADDMAP other__room", Error::Map);
    drop_reason(b"ADDMAP", Error::Arguments);
    drop_reason(b"ADDMAP ending extra", Error::Arguments);
    drop_reason(b"ADDCUSTOMEP \"A\tB\" \"demo__room\"", Error::Arguments);
    drop_reason(
        b"ADDCUSTOMEP \"0123456789012345678901234567890123456789012345678\" \"demo__room\"",
        Error::Arguments,
    );
    drop_reason(b"ADDCUSTOMEP \"A\\B\" \"demo__room\"", Error::Arguments);
    drop_reason(b"ADDCUSTOMEP \"A\"\"B\" \"demo__room\"", Error::Arguments);
    drop_reason(b"SETMAPBGM demo__room \"con\"", Error::Arguments);
    drop_reason(b"SETMAPBGM demo__room \"a:stream\"", Error::Arguments);
    drop_reason(b"SETMAPSKY demo__room \"cloud\" extra", Error::Arguments);
    drop_reason(b"SETMAPSUN demo__room NaN 0 0 0", Error::Arguments);
    drop_reason(
        b"SETMAPSUN demo__room 999999999999999999999999999999999999999999 0 0 0",
        Error::Arguments,
    );
    drop_reason(b"IMAGE \"a\rb\"", Error::Arguments);
    drop_reason(b"SETANIM 1 2 3 4 5 6 7 8", Error::Arguments);
}

#[test]
fn canonical_commands_and_logging() {
    script_case(
        b"demo",
        b"SETANIM 1 2 3\nADDTILE 4 5\nIMAGE foo.png\n",
        b"SETANIM 1 2 3\nADDTILE 4 5\nIMAGE foo.png\n",
        0,
    );
    script_case(
        b"demo",
        b"func mover\nSETANIM 1\n\nendfunc\n",
        b"func mover\nSETANIM 1\n\nendfunc\n",
        0,
    );
    script_case(
        b"demo",
        b"func mover\nADDMAP ending\n\nendfunc\n",
        b"func mover\nADDMAP ending\n\nendfunc\n",
        0,
    );
    script_case(
        b"demo",
        b"func m\nquit\nADDMAP other__x\nendfunc\n",
        b"func m\nendfunc\n",
        2,
    );
    script_case(b"demo", b"ADDCUSTOMEP \"Ember Station: Act 1\" \"demo__ember_a\"\nADDMAP demo__ember_a\nADDMAP ending\n", b"ADDCUSTOMEP \"Ember Station: Act 1\" \"demo__ember_a\"\nADDMAP demo__ember_a\nADDMAP ending\n", 0);
    script_case(
        b"demo",
        b"ADDCUSTOMEP \"Rock & Roll #2\" \"demo__room\"\n",
        b"ADDCUSTOMEP \"Rock & Roll #2\" \"demo__room\"\n",
        0,
    );
    script_case(
        b"demo",
        b"ADDCUSTOMEP \"012345678901234567890123456789012345678901234567\" \"demo__room\"\n",
        b"ADDCUSTOMEP \"012345678901234567890123456789012345678901234567\" \"demo__room\"\n",
        0,
    );
    script_case(
        b"demo",
        b"ADDMAP ending\r\r\nADDMAP ending\r",
        b"ADDMAP ending\nADDMAP ending\n",
        0,
    );
    script_case(b"demo", b"ADDMAP ending\rADDMAP ending\n", b"", 1);
    script_case(b"demo", b" \t\r\n\n", b"\n\n", 0);
    script_case(b"demo", b"addmap ending\n", b"ADDMAP ending\n", 0);
    script_case(b"demo", b"\tADDMAP   ending\r\n", b"ADDMAP ending\n", 0);
    script_case(
        b"demo",
        b"ADDMAP demo__room\nADDMAP other__room\nADDMAP ending\n",
        b"ADDMAP demo__room\nADDMAP ending\n",
        1,
    );
    script_case(
        b"demo",
        b"ADDCUSTOMEP \"A Room\" \"demo__room\"\nSETMAPSUN demo__room 1.0 2.0 -3.0 4.0\n",
        b"ADDCUSTOMEP \"A Room\" \"demo__room\"\nSETMAPSUN demo__room 1.0 2.0 -3.0 4.0\n",
        0,
    );
    script_case(
        b"demo",
        b"SETMAPBGM demo__room \"demo__music\"\nSETMAPSKY demo__room \"clouds\" plane\n",
        b"SETMAPBGM demo__room \"demo__music\"\nSETMAPSKY demo__room \"clouds\" plane\n",
        0,
    );
    script_case(
        b"demo",
        b"ADDMAP demo__room ADDMAP ending\nADDMAP ending\n",
        b"ADDMAP ending\n",
        1,
    );
    script_case(
        b"demo",
        b"SETMAPBGM demo__room \"../track\"\nADDMAP ending\n",
        b"ADDMAP ending\n",
        1,
    );
    script_case(
        b"demo",
        b"ADDMAP \"demo__room\"junk\nADDMAP ending\n",
        b"ADDMAP ending\n",
        1,
    );
    script_case(
        b"demo",
        b"func test\nADDMAP ending\nendfunc\nADDMAP ending\n",
        b"func test\nADDMAP ending\nendfunc\nADDMAP ending\n",
        0,
    );
    script_case(
        b"demo",
        b"rem plain comment\nADDMAP ending",
        b"rem\nADDMAP ending\n",
        0,
    );
    script_case(b"demo_", b"ADDMAP demo___room\nSETMAPBGM demo___room \"demo___track\"\nSETMAPSKY demo___room \"demo___sky\" plane\n", b"ADDMAP demo___room\nSETMAPBGM demo___room \"demo___track\"\nSETMAPSKY demo___room \"demo___sky\" plane\n", 0);
    script_case(
        b"demo",
        b"SETMAPBGM demo__room \"demo___track\"\nSETMAPBGM demo__room \"demo_x__y\"\n",
        b"",
        2,
    );
    for name in [
        "SETMSKIN",
        "SETANIM",
        "SETMUZZLEID",
        "SETMUZZLE2ID",
        "SETMUZZLE3ID",
        "SETRIBID",
        "SETGUNID",
        "SETGUN2ID",
        "SETBODYFRAME",
        "IMAGE",
        "CHUT",
        "APP",
        "ADDTILE",
        "RENTILE",
        "TSCROLL",
        "SETMANENTRY",
        "ADDMANSTR",
    ] {
        let source = format!("{}  1\t\"x y\" other__z\n", name.to_ascii_lowercase());
        script_case(
            b"demo",
            source.as_bytes(),
            format!("{name} 1 \"x y\" other__z\n").as_bytes(),
            0,
        );
        script_case(b"demo", name.as_bytes(), format!("{name}\n").as_bytes(), 0);
    }
}

const PNG: &[u8] =
    b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x01\0\0\0\x01\x08\x06\0\0\0\x1f\x15\xc4\x89\
    \0\0\0\x10IDAT\x78\x01\x01\x05\0\xfa\xff\0\0\0\0\0\0\x05\0\x01\x64\x78\x95\x38\
    \0\0\0\0IEND\xae\x42\x60\x82";
const PACKED: &[u8] =
    b"\x78\xda\x95\x8e\x51\x6e\xaa\x40\x00\x00\x57\x44\x64\x90\x5a\x6a\x11\x81\x22\x22\x22\
    \x6e\x75\x05\x44\x4a\x29\xa5\xf4\xfe\xb7\x7a\xf1\x00\xef\xa3\xc9\x7c\x4d\x32\xc9\x08\
    \x26\x1a\xfa\x8c\xb9\x89\xb5\xe0\x69\x89\xf3\xc2\xab\x8b\xb7\x21\x08\x89\xb6\xec\x12\
    \xd2\x03\xc7\x1c\xf9\xce\x45\x51\x94\x42\x98\xf8\x09\x55\x87\xe9\x90\x48\x3a\x81\xe3\
    \x23\x2b\xfe\xeb\x05\xf1\x95\x45\x48\x37\xe7\xd8\xb0\xda\xf3\xbb\x44\x7d\x13\x48\x8c\
    \x35\x77\x8d\xa4\xe4\x29\xa2\x87\x53\x8b\x7b\x60\x22\xf0\x14\x7e\x41\x58\x11\xd5\xc4\
    \x0d\x49\x4b\xda\x91\xf5\xe4\x03\x72\xe4\x2c\x50\x1a\x85\x4e\x65\x50\x9b\x34\x96\x10\
    \x5b\x36\x0d\xc5\x82\x59\x4a\xf4\xc5\xdd\xc1\x3a\xb1\x1f\xe9\xd6\x3c\x2b\xf2\x29\x3f\
    \x21\xee\x8d\x8b\x89\xb6\x23\x68\x1f\x4b\xa6\xa2\xf1\x49\x74\xec\x8a\x2e\x22\x33\x71\
    \x1a\x86\x04\x69\xe3\x76\x88\x0c\xe5\xe0\x0f\xe8\x92\xca\x25\x12\x5c\x3c\xd4\x86\xab\
    \x4f\x11\x50\x86\x54\x6f\xdc\x22\xea\x2d\xf7\x98\x66\xc7\x47\x42\xbb\xe7\x33\xa5\x3b\
    \xf0\x95\xd1\x1f\x85\xa8\xf1\x4c\x54\x8c\xd6\xe0\x5b\x14\x09\x7a\x4b\x68\x53\xa5\x18\
    \x1d\xd1\x92\x3a\xc3\xec\x89\x1d\x9a\x1c\x6b\x78\x2c\xd5\x17\xb6\x1e\xe6\x84\xbb\x22\
    \xde\x80\x46\x73\x65\xe7\x63\x4d\xf9\x28\x48\x02\x16\x3a\x6d\xc9\x3e\xc4\x9e\xf1\x29\
    \x1e\xc9\x5f\x10\x62\xce\x3a\xe2\x7c\xe3\xd7\xc0\x7d\xe3\xbd\x62\x9c\xf1\x1a\x22\x4b\
    \x7e\x74\x56\x01\xa7\x82\x61\xca\x8b\x4f\x7e\xe5\x5b\x7b\x54\xd1\x19\xc3\xa5\x1a\x09\
    \x25\xfa\x8a\x62\xc0\xcf\xd1\x1c\x54\x8f\x97\x21\x96\x9c\x3b\xdc\x94\xd1\x46\xb6\xac\
    \xfe\x01\xfa\x23\x31\x21";
const WAV: &[u8] = b"RIFF\x26\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0\x40\x1f\0\0\x40\x1f\0\0\x01\0\x08\0data\x01\0\0\0\0\0";
const XML: &[u8] = b"\xef\xbb\xbf<root a=\"b\"><node/></root>";
const FONT: &[u8] =
    b"<xfont image='o.png' w='512' h='512' size='32' ascent='25' descent='-6' linegap='0'>\
<char c='32' x='1' y='1' w='16' h='16' ox='-8' oy='-8' addx='9' /></xfont>";
const TEXT: &[u8] = b"hello \xc3\xa9";

fn words(values: &[u32]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}

fn floats(values: &[f32]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}

fn named(tag: &[u8], count: u32, name: &[u8]) -> Vec<u8> {
    let mut out = tag.to_vec();
    out.resize(32, 0);
    out.extend(words(&[count]));
    out.extend_from_slice(name);
    out.resize(68, 0);
    out
}

fn door() -> Vec<u8> {
    let mut out = named(b"mdx4vec", 1, b"Door");
    out.extend(words(&[1, 3, 0]));
    out.extend(floats(&[0.0, 0.0, 0.0, 64.0, 32.0, 0.0]));
    out.resize(148, 0);
    out.extend(words(&[0, 1, 2]));
    for at in [[0.0, 0.0, 0.0], [64.0, 0.0, 0.0], [0.0, 32.0, 0.0]] {
        out.extend(floats(&at));
        out.extend(floats(&[f32::NAN; 5]));
    }
    out
}

fn skeleton() -> Vec<u8> {
    let mut out = b"SKELBINF004\0".to_vec();
    out.extend(words(&[2, 1, 0, 0, 0, 0]));
    for (parent, depth) in [(u32::MAX, 0), (0, 1)] {
        out.extend(words(&[depth, parent, depth]));
        out.extend(pose());
        out.extend(floats(&[1.0, 1.0, 1.0, -1.0, -1.0, -1.0]));
    }
    out.extend(b"SKINPAR\0");
    out.extend(floats(&[1.0, 2.0, 3.0, 0.0, 1.0, 0.0]));
    out.extend(words(&[2, 1, 0, 77, 99]));
    out.extend(floats(&[0.75, 0.25, f32::NAN, 9.0]));
    out
}

fn animation() -> Vec<u8> {
    let mut out = b"BAX003_2013\0".to_vec();
    out.extend(words(&[2, 1, 0, 0, 0, 0]));
    out.extend(pose());
    out.extend(pose());
    out
}

fn pose() -> Vec<u8> {
    floats(&[0.0, 8.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0])
}

fn path(tag: &[u8], frames: u32, bytes: usize) -> Vec<u8> {
    let mut out = named(tag, 1, b"Door");
    out.extend(words(&[frames]));
    out.extend(vec![0; bytes]);
    out
}

struct Rng(u32);

impl Rng {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }

    fn below(&mut self, bound: usize) -> Result<usize> {
        (self.next() as usize).checked_rem(bound).ok_or(Error::Arg)
    }
}

fn bits(fields: &[(u32, u32)]) -> Vec<u8> {
    let all = fields
        .iter()
        .flat_map(|&(value, size)| (0..size).map(move |i| value >> i & 1));
    let all: Vec<u32> = all.collect();
    all.chunks(8)
        .map(|byte| {
            (0u8..)
                .zip(byte)
                .fold(0, |sum, (i, bit)| sum | (*bit as u8) << i)
        })
        .collect()
}

const BOOK: u32 = u32::from_le_bytes(*b"BCV\0");

const SETUP: [(u32, u32); 58] = [
    (1, 8),
    (BOOK, 24),
    (1, 16),
    (2, 24),
    (0, 1),
    (0, 1),
    (0, 5),
    (0, 5),
    (0, 4),
    (BOOK, 24),
    (2, 16),
    (2, 24),
    (0, 1),
    (0, 1),
    (0, 5),
    (0, 5),
    (1, 4),
    (0, 32),
    (0, 32),
    (3, 4),
    (0, 1),
    (5, 4),
    (0, 6),
    (0, 16),
    (0, 6),
    (1, 16),
    (1, 5),
    (0, 4),
    (0, 3),
    (0, 2),
    (1, 8),
    (0, 2),
    (5, 4),
    (10, 5),
    (0, 6),
    (0, 16),
    (0, 24),
    (4, 24),
    (1, 24),
    (0, 6),
    (0, 8),
    (1, 3),
    (0, 1),
    (1, 8),
    (0, 6),
    (0, 16),
    (0, 1),
    (0, 1),
    (0, 2),
    (0, 8),
    (0, 8),
    (0, 8),
    (0, 6),
    (0, 1),
    (0, 16),
    (0, 16),
    (0, 8),
    (1, 1),
];

fn tune(setup: &[(u32, u32)], sound: &[(u32, u32)], length: u64) -> Vec<u8> {
    let first = b"\x01vorbis\0\0\0\0\x01\x44\xac\0\0\0\0\0\0\0\0\0\0\0\0\0\0\x86\x01";
    let second = b"\x03vorbis\0\0\0\0\0\0\0\0\x01";
    let third = [b"\x05vorbis".as_slice(), &bits(setup)].concat();
    let sound = bits(sound);
    let mut out = Vec::new();
    for (sequence, flags, position, packets) in [
        (0u8, 2u8, 0, vec![first.as_slice()]),
        (1, 0, 0, vec![second.as_slice(), &third]),
        (2, 4, length, vec![&sound, &sound, &sound]),
    ] {
        out.extend(b"OggS\0");
        out.push(flags);
        out.extend(position.to_le_bytes());
        out.extend([0, 0, 0, 0, sequence, 0, 0, 0, 0, 0, 0, 0]);
        let lacing = packets.iter().flat_map(|packet| {
            let mut sizes = vec![255; packet.len() / 255];
            sizes.push((packet.len() % 255) as u8);
            sizes
        });
        let lacing: Vec<u8> = lacing.collect();
        out.push(lacing.len() as u8);
        out.extend(lacing);
        out.extend(packets.concat());
    }
    out
}

const SOUND: [(u32, u32); 6] = [(0, 1), (1, 1), (200, 8), (100, 8), (1, 1), (0, 5)];

fn picture(size: [u8; 2], format: [u8; 3], data: &[u8]) -> Vec<u8> {
    let (first, rest) = data.split_at_checked(1).unwrap_or_default();
    pieces(size, format, &[first, rest])
}

fn pieces(size: [u8; 2], format: [u8; 3], parts: &[&[u8]]) -> Vec<u8> {
    let [width, height] = size;
    let [depth, color, laced] = format;
    let head = [0, 0, 0, width, 0, 0, 0, height, depth, color, 0, 0, laced];
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let parts = parts.iter().map(|part| (b"IDAT", *part));
    let start = [(b"IHDR", head.as_slice())];
    for (kind, body) in start.into_iter().chain(parts).chain([(b"IEND", &[][..])]) {
        out.extend((body.len() as u32).to_be_bytes());
        out.extend(kind);
        out.extend(body);
        out.extend([0; 4]);
    }
    out
}

#[test]
fn png_streams() {
    let packed = |data: &[u8]| trial(b"a.png", &picture([12, 12], [8, 6, 0], data));
    assert_eq!(packed(PACKED), Ok(()));
    for end in 0..PACKED.len() - 4 {
        assert!(
            packed(PACKED.get(..end).unwrap_or_default()).is_err(),
            "{end}"
        );
    }
    for (size, format) in [
        ([12, 11], [8, 6, 0]),
        ([12, 13], [8, 6, 0]),
        ([11, 12], [8, 6, 0]),
    ] {
        let bad = picture(size, format, PACKED);
        assert_eq!(trial(b"a.png", &bad), Err(Error::Frame));
    }
    let stored = |size: u16| {
        let mut out = b"\x78\x01\x01".to_vec();
        out.extend(size.to_le_bytes());
        out.extend((!size).to_le_bytes());
        out.resize(out.len() + usize::from(size), 0);
        out
    };
    for (size, format, length) in [
        ([9, 5], [8, 2, 0], 140),
        ([9, 5], [1, 0, 0], 15),
        ([9, 5], [8, 4, 0], 95),
        ([9, 5], [1, 0, 1], 24),
        ([9, 5], [8, 6, 1], 191),
        ([1, 1], [8, 0, 1], 2),
    ] {
        for (add, expected) in [(0, Ok(())), (1, Err(Error::Frame))] {
            for length in [length + add, length - add] {
                let file = picture(size, format, &stored(length));
                assert_eq!(
                    trial(b"a.png", &file),
                    expected,
                    "{size:?} {format:?} {length}"
                );
            }
        }
    }
    let long = stored(140);
    for data in [PACKED, long.as_slice()] {
        let (size, format) = if data == PACKED {
            ([12, 12], [8, 6, 0])
        } else {
            ([9, 5], [8, 2, 0])
        };
        for length in [1, 2, 3, 7, 64] {
            for (left, expected) in [(data.len(), Ok(())), (data.len() - 5, Err(Error::Frame))] {
                let data = data.get(..left).unwrap_or_default();
                let parts: Vec<&[u8]> = data.chunks(length).flat_map(|p| [p, &[]]).collect();
                let file = pieces(size, format, &parts);
                assert_eq!(trial(b"a.png", &file), expected, "{length} {left}");
            }
        }
    }
    let fixed = |fields: &[(u32, u32)]| {
        let head = [(0x178, 16), (1, 1), (1, 2)];
        let data = bits(&[&head, fields].concat());
        trial(b"a.png", &picture([1, 1], [8, 6, 0], &data))
    };
    let (literal, four, end) = ((0x0c, 8), (0x20, 7), (0, 7));
    assert_eq!(fixed(&[literal, four, (0, 5), end]), Ok(()));
    for bad in [
        [four, (0, 5), literal, end],
        [literal, four, (0x10, 5), end],
        [literal, four, (0x0f, 5), end],
        [literal, literal, literal, end],
    ] {
        assert_eq!(fixed(&bad), Err(Error::Frame));
    }
    let mut table = vec![(0, 1), (2, 2), (0, 5), (0, 5), (14, 4)];
    table.extend((0..18).map(|at| (u32::from(at == 2 || at == 17), 3)));
    table.extend([(1, 1), (127, 7), (1, 1), (107, 7), (0, 1), (0, 1), (0, 1)]);
    let last = [(1, 1), (1, 2), literal, four, (0, 5), end];
    for (count, expected) in [(64, Ok(())), (65, Err(Error::Count))] {
        let data = bits(&[&[(0x178, 16)], table.repeat(count).as_slice(), &last].concat());
        assert_eq!(
            trial(b"a.png", &picture([1, 1], [8, 6, 0], &data)),
            expected,
            "{count}"
        );
    }
    for (count, expected) in [(13000, Ok(())), (13200, Err(Error::Frame))] {
        let data = [
            b"\x78\x01",
            b"\0\0\0\xff\xff".repeat(count).as_slice(),
            &bits(&last),
        ]
        .concat();
        assert_eq!(
            trial(b"a.png", &picture([1, 1], [8, 6, 0], &data)),
            expected,
            "{count}"
        );
    }
}

#[test]
fn ogg_streams() {
    use Error::{Count, Frame, Header};
    let good = tune(&SETUP, &SOUND, 64);
    assert_eq!(trial(b"a.ogg", &good), Ok(()));
    for (at, value, reason) in [
        (1, BOOK | 1, Header),
        (2, 0, Count),
        (3, 0, Count),
        (3, 1 << 21, Count),
        (3, 3, Header),
        (6, 31, Header),
        (6, 1, Header),
        (8, 3, Header),
        (11, 200, Frame),
        (23, 1, Header),
        (25, 0, Header),
        (27, 1, Header),
        (30, 3, Header),
        (31, 2, Header),
        (33, 0, Header),
        (35, 3, Header),
        (36, 5, Header),
        (37, 33, Header),
        (38, 0, Header),
        (40, 2, Header),
        (43, 0, Header),
        (43, 2, Header),
        (45, 1, Header),
        (47, 1, Header),
        (48, 1, Header),
        (50, 1, Header),
        (51, 1, Header),
        (54, 1, Header),
        (56, 1, Header),
        (57, 0, Header),
    ] {
        let mut setup = SETUP;
        if let Some(field) = setup.get_mut(at) {
            field.0 = value;
        }
        let bad = tune(&setup, &SOUND, 64);
        assert_eq!(trial(b"a.ogg", &bad), Err(reason), "{at} {value}");
    }
    for (setup, sound, length, reason) in [
        (SETUP.as_slice(), &SOUND[..], 65, Frame),
        (SETUP.get(..40).unwrap_or(&[]), &SOUND, 64, Frame),
        (&SETUP, &[(1, 8)], 64, Frame),
        (&SETUP, &[], 64, Frame),
    ] {
        let bad = tune(setup, sound, length);
        assert_eq!(trial(b"a.ogg", &bad), Err(reason), "{length}");
    }
    let stereo = |kind: u32, coupling: &[(u32, u32)]| {
        let mut setup = SETUP.to_vec();
        setup.splice(47..48, coupling.iter().copied());
        setup.splice(35..36, [(kind, 16)]);
        let mut file = tune(&setup, &[SOUND.as_slice(), &[(0, 1)]].concat(), 64);
        if let Some(channels) = file.get_mut(39) {
            *channels = 2;
        }
        trial(b"a.ogg", &file)
    };
    let coupled = [(1, 1), (0, 8), (0, 1), (1, 1)];
    for (kind, coupling, expected) in [
        (1, &[(0, 1)][..], Ok(())),
        (2, &[(0, 1)], Err(Header)),
        (2, &coupled, Ok(())),
    ] {
        assert_eq!(stereo(kind, coupling), expected, "{kind}");
    }
    let mut tall = SETUP.to_vec();
    tall.splice(3..8, [(512, 24), (0, 1), (0, 1)]);
    tall.splice(6..6, [(8, 5); 512]);
    let height = |value: u32| {
        let code = value.reverse_bits() >> 23;
        tune(&tall, &[(0, 1), (1, 1), (10, 8), (10, 8), (code, 9)], 64)
    };
    assert_eq!(trial(b"a.ogg", &height(255)), Ok(()));
    assert_eq!(trial(b"a.ogg", &height(256)), Err(Frame));
    let deep = |log: u32| {
        let entries = 1 << log;
        let mut setup = SETUP.to_vec();
        setup.splice(
            3..8,
            [(entries, 24), (1, 1), (log - 1, 5), (entries, log + 1)],
        );
        trial(b"a.ogg", &tune(&setup, &[(0, 8)], 64))
    };
    assert_eq!([16, 17, 20].map(deep), [Ok(()), Err(Count), Err(Count)]);
}

#[test]
fn fonts() -> Result {
    assert_eq!(trial(b"a.xfnt", FONT), Ok(()));
    let font = core::str::from_utf8(FONT).map_err(|_| Error::Utf8)?;
    for (from, to) in [
        ("c='32'", "c='256'"),
        ("c='32'", "c='-1'"),
        ("c='32' ", ""),
        ("c='32'", "c='32a'"),
        ("addx='9'", "addx='99999999999'"),
        ("h='512'", "h='0'"),
        ("linegap='0'", ""),
        ("image", "picture"),
        ("<char", "<glyph"),
    ] {
        let bad = font.replacen(from, to, 1);
        assert_ne!(bad, font);
        assert_eq!(trial(b"a.xfnt", bad.as_bytes()), Err(Error::Xml), "{to}");
    }
    Ok(())
}

#[test]
fn reference_mutations() -> Result {
    let ogg = tune(&SETUP, &SOUND, 64);
    let mdv4 = door();
    let pbin = path(b"vecpath3", 1, 64);
    let mdx4 = mdv4.get(68..).ok_or(Error::Arg)?;
    let (xskb, xska) = (skeleton(), animation());
    let samples: &[(&[u8], &[u8], u32)] = &[
        (b"data/a.PNG", PNG, 0x9342e22d),
        (b"a.ogg", &ogg, 0x8c7e30e5),
        (b"a.wav", WAV, 0x6033b4b9),
        (b"a.mdv4", &mdv4, 0x1738b1fe),
        (b"a.pbin", &pbin, 0xc5929aa8),
        (b"a.surf", XML, 0xd6c0ffe0),
        (b"a.zone", XML, 0xd6c0ffe0),
        (b"a.xms", XML, 0xd6c0ffe0),
        (b"a.xms", XML, 0xd6c0ffe0),
        (b"a.txt", TEXT, 0x90889ae6),
        (b"a.gd", TEXT, 0x90889ae6),
        (b"a.luau", TEXT, 0x90889ae6),
        (b"a.script", b"ADDMAP demo__room\n", 0xa1dae9fa),
        (b"a.mdx4", mdx4, 0xa51cb25d),
        (b"map.mdx4", mdx4, 0xed440470),
        (b"a.xskb", &xskb, 0x4e0ef602),
        (b"a.xska", &xska, 0xb17a1688),
    ];
    let mut wrong = Vec::new();
    for (i, &(path, sample, expected)) in samples.iter().enumerate() {
        let mut rng = Rng(123456789);
        assert_eq!(trial(path, sample), Ok(()));
        for n in 0..sample.len() {
            let prefix = sample.get(..n).ok_or(Error::Arg)?;
            let result = trial(path, prefix);
            if !(9..=12).contains(&i) {
                assert!(result.is_err());
            }
        }
        let mut hash = 2166136261u32;
        for j in 0..20000 {
            let n = if j % 4 == 0 {
                rng.below(sample.len().checked_add(1).ok_or(Error::Arg)?)?
            } else {
                sample.len()
            };
            let mut data = sample.get(..n).ok_or(Error::Arg)?.to_vec();
            if n != 0 {
                for k in 0..=4 {
                    if k > rng.next() % 4 {
                        break;
                    }
                    let replacement = rng.next() as u8;
                    let index = rng.below(n)?;
                    *data.get_mut(index).ok_or(Error::Arg)? = replacement;
                }
            }
            let code = trial(path, &data).err().unwrap_or(Error::Ok);
            hash = (hash ^ code as u32).wrapping_mul(16777619);
        }
        if hash != expected {
            wrong.push(format!("{} {hash:#x}", String::from_utf8_lossy(path)));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    Ok(())
}

#[test]
fn sounds_count_as_the_game_keeps_them() {
    use super::binary::{ogg, wav};
    assert_eq!(wav(WAV), Ok(2));
    assert_eq!(ogg(&tune(&SETUP, &SOUND, 64)), Ok(128));
}

#[test]
fn wav_24_bit() -> Result {
    for channels in [1u16, 2] {
        let align = channels * 3;
        let mut data = WAV.get(..36).ok_or(Error::Arg)?.to_vec();
        let mut put = |at: usize, bytes: &[u8]| {
            data.splice(at..at + bytes.len(), bytes.iter().copied());
        };
        put(
            4,
            &(36 + u32::from(align) + u32::from(align & 1)).to_le_bytes(),
        );
        put(22, &channels.to_le_bytes());
        put(28, &(8000 * u32::from(align)).to_le_bytes());
        put(32, &align.to_le_bytes());
        put(34, &24u16.to_le_bytes());
        data.extend(b"data");
        data.extend(u32::from(align).to_le_bytes());
        data.extend(vec![0; usize::from(align + (align & 1))]);
        assert_eq!(trial(b"a.wav", &data), Ok(()));
        let mut short = data.clone();
        *short.get_mut(40).ok_or(Error::Arg)? = align as u8 - 1;
        assert!(trial(b"a.wav", &short).is_err());
        let mut wide = data.clone();
        wide.splice(
            4..8,
            (60 + u32::from(align) + u32::from(align & 1)).to_le_bytes(),
        );
        wide.splice(16..22, *b"\x28\0\0\0\xfe\xff");
        wide.splice(
            36..36,
            *b"\x16\0\x18\0\0\0\0\0\x01\0\0\0\0\0\x10\0\x80\0\0\xaa\0\x38\x9b\x71",
        );
        assert_eq!(trial(b"a.wav", &wide), Ok(()));
        for (at, value) in [(34, 32), (36, 0), (38, 20), (44, 3), (59, 0)] {
            let mut bad = wide.clone();
            *bad.get_mut(at).ok_or(Error::Arg)? = value;
            assert_eq!(trial(b"a.wav", &bad), Err(Error::Audio), "{at}");
        }
        *data.get_mut(34).ok_or(Error::Arg)? = 32;
        assert_eq!(trial(b"a.wav", &data), Err(Error::Audio));
    }
    Ok(())
}

#[test]
fn binary_rejections() -> Result {
    use Error::*;
    for (path, data, changes) in [
        (
            b"a.png".as_slice(),
            PNG,
            &[
                (0, 0, Magic),
                (8, 255, Frame),
                (12, b'X', Header),
                (18, 33, Dimension),
                (24, 16, Wide),
                (25, 5, Header),
                (65, b'X', Header),
            ][..],
        ),
        (
            b"a.ogg",
            &tune(&SETUP, &SOUND, 64),
            &[
                (0, b'X', Magic),
                (26, 255, Frame),
                (27, 255, Frame),
                (4, 1, Header),
                (5, 0, Header),
                (39, 3, Audio),
                (41, 0, Audio),
            ],
        ),
        (
            b"a.wav",
            WAV,
            &[
                (0, b'X', Magic),
                (4, 255, Frame),
                (16, 255, Frame),
                (12, b'X', Header),
                (20, 2, Audio),
                (34, 24, Audio),
                (32, 0, Audio),
            ],
        ),
        (
            b"a.mdv4",
            &door(),
            &[
                (0, b'X', Magic),
                (7, 1, Magic),
                (32, 2, Frame),
                (33, 255, Count),
                (32, 0, Frame),
                (68, 2, Frame),
                (71, 255, Count),
                (75, 255, Count),
                (72, 2, Count),
                (83, 0x7f, Dimension),
                (95, 0xc2, Dimension),
                (95, 0x7f, Dimension),
                (156, 3, Count),
                (159, 255, Count),
                (163, 0xbf, Dimension),
                (195, 0x43, Dimension),
            ],
        ),
        (
            b"a.pbin",
            &path(b"vecpath3", 1, 64),
            &[
                (0, b'X', Magic),
                (7, b'9', Magic),
                (33, 255, Count),
                (68, 0, Count),
                (68, 2, Frame),
                (69, 17, Count),
                (75, 0x7f, Dimension),
            ],
        ),
    ] {
        for &(at, byte, reason) in changes {
            let mut mutated = data.to_vec();
            *mutated.get_mut(at).ok_or(Arg)? = byte;
            assert_eq!(trial(path, &mutated), Err(reason));
        }
    }
    trial(b"a.mdv4", &door())
}

#[test]
fn level_mesh_work() {
    let level = |triangles: u32, half: f32| {
        let mut out = words(&[triangles, 3, 0]);
        out.extend(floats(&[-half, 0.0, -half, half, 0.0, half]));
        out.resize(80, 0);
        for _ in 0..triangles {
            out.extend(words(&[0, 1, 2]));
        }
        for at in [[-half, 0.0, -half], [half, 0.0, half], [half, 0.0, -half]] {
            out.extend(floats(&at));
            out.extend([0; 20]);
        }
        out
    };
    assert_eq!(trial(b"map.mdx4", &level(2, 65536.0)), Ok(()));
    assert_eq!(trial(b"map.mdx4", &level(15, 65536.0)), Ok(()));
    assert_eq!(trial(b"map.mdx4", &level(16, 65536.0)), Err(Error::Count));
    assert_eq!(trial(b"map.mdx4", &level(30000, 512.0)), Ok(()));
    let full = level(393_216, 1.);
    assert!(super::map::needs_two(false, &full));
    assert!(!super::map::needs_two(false, &words(&[131072, 262144])));
    assert!(super::map::needs_two(false, &words(&[131072, 262145])));
    assert_eq!(trial(b"map.mdx4", &full), Ok(()));
    assert_eq!(trial(b"a.mdx4", &full), Err(Error::Count));
    assert_eq!(trial(b"map.mdx4", &level(393_217, 1.)), Err(Error::Count));
}

#[test]
fn bones_that_fit() {
    use super::binary::bones_fit;
    let with = |mut file: Vec<u8>, bones: u32| {
        if let Some(count) = file.get_mut(12..16) {
            count.copy_from_slice(&bones.to_le_bytes());
        }
        file
    };
    for (held, moved, wanted) in [
        (2, 1, Ok(())),
        (2, 2, Ok(())),
        (2, 3, Err(Error::Bones)),
        (2, u32::MAX, Err(Error::Bones)),
    ] {
        assert_eq!(
            bones_fit(&with(skeleton(), held), &with(animation(), moved)),
            wanted
        );
    }
    assert_eq!(bones_fit(b"short", &animation()), Err(Error::Frame));
    assert_eq!(bones_fit(&skeleton(), b""), Err(Error::Frame));
}

#[test]
fn surface_ranges() {
    let surf = |rows: &str| trial(b"map.surf", format!("<vecsurf>{rows}</vecsurf>").as_bytes());
    for good in [
        "",
        "<mesh/>",
        "<mesh num='12'/>",
        "<mesh start='12' num='4'/><mesh start='0' num='12'/><mesh start='3' num='0'/>",
        "<mesh start='393215' num='1'/>",
    ] {
        assert_eq!(surf(good), Ok(()), "{good}");
    }
    for bad in [
        "<mesh start='-100000000' num='12'/>",
        "<mesh start='-1' num='1'/>",
        "<mesh start='0' num='-5'/>",
        "<mesh start='' num='1'/>",
        "<mesh start=' 1' num='1'/>",
        "<mesh start='+1' num='1'/>",
        "<mesh start='4294967295' num='1'/>",
        "<mesh start='393215' num='2'/>",
        "<mesh num='12'/><mesh num='12'/>",
        "<mesh start='0' num='12'/><mesh start='11' num='1'/>",
    ] {
        assert_eq!(surf(bad), Err(Error::Surface), "{bad}");
    }
    assert_eq!(surf("<mesh skin='a..b/c...d' num='1'/>"), Ok(()));
    for name in ["../mods/x/a", "a\\..\\b", "a/..", ".."] {
        let row = format!("<mesh num='1'/><mesh skin='{name}' start='1' num='1'/>");
        assert_eq!(surf(&row), Err(Error::Outside), "{name}");
    }
}

#[test]
fn zones_that_lead_out() {
    let rows = "<zone spec='zone' type='vis' wname='a..b'/>\n<zone\n wname='../../mods/x/song' spec='zone' type='vis'/>\n<zone wname='..'/>\n";
    let out = [(4, Error::Outside), (5, Error::Outside)];
    let whole = format!("<vecsurf>\n{rows}</vecsurf>");
    let found = super::map::unsafe_rows(whole.as_bytes(), &[]).unwrap_or_default();
    assert_eq!(
        found.iter().map(|row| (row.0, row.2)).collect::<Vec<_>>(),
        out
    );
}

fn rows_out(rows: &str, meshes: &[u8]) -> Vec<(u64, Error)> {
    let data = format!("<vecsurf>\n{rows}</vecsurf>");
    assert_eq!(trial(b"map.zone", data.as_bytes()), Ok(()));
    let meshes = super::binary::meshes(meshes).unwrap_or_default();
    let found = super::map::unsafe_rows(data.as_bytes(), &meshes).unwrap_or_default();
    for (_, words, _) in &found {
        let words = words.clone().map(|word| data.get(word));
        assert!(matches!(
            words,
            [
                Some("vis" | "sandbox" | "conveyor" | "zonedebris"),
                Some("zone" | "mover")
            ]
        ));
    }
    found
        .into_iter()
        .map(|(line, _, why)| (line, why))
        .collect()
}

#[test]
fn belts_without_a_mesh() {
    let belt = |name: &str| format!("<zone spec='mover' type='conveyor' {name}/>\n");
    let rows = [
        belt("name='Door'"),
        belt("name='none'"),
        belt("name='door'"),
        belt("name='Door&amp;'"),
        belt(""),
        "<zone spec='mover' type='rotate' name='none'/>".to_owned(),
    ];
    let rows = rows.concat();
    let out = [3, 4, 5, 6].map(|line| (line, Error::Mesh));
    assert_eq!(rows_out(&rows, &door()), out);
    assert_eq!(rows_out(&rows, &[]).len(), 5);
    let dropped = super::accept("data/map/map_a/map.zone", rows.as_bytes(), &door());
    assert_eq!(dropped.map(|rows| rows.len()), Err(Error::Xml.reason()));
    let whole = format!("<vecsurf>{rows}</vecsurf>");
    let dropped = super::accept("data/map/map_a/map.zone", whole.as_bytes(), &door());
    assert_eq!(dropped.map(|rows| rows.len()), Ok(4));
}

fn fastest(mut work: impl FnMut()) -> Duration {
    let times = (0..7).map(|_| {
        let start = Instant::now();
        work();
        start.elapsed()
    });
    times.min().unwrap_or_default()
}

#[test]
fn much_of_one_kind_costs_no_more_than_its_size() {
    let row = |width: usize| {
        let words: String = (0..width).map(|n| format!(" name{n:03}='1'")).collect();
        format!("<z{words}/>").repeat(12_800 / width)
    };
    let of = |width| format!("<vecsurf>{}</vecsurf>", row(width));
    let time = |text: &str| fastest(|| assert_eq!(trial(b"a.zone", text.as_bytes()), Ok(())));
    let (narrow, wide) = (time(&of(8)), time(&of(128)));
    assert!(wide < narrow * 3, "{wide:?} for {narrow:?}");
    let twice = of(127).replace("name126", "name001");
    assert_eq!(trial(b"a.zone", twice.as_bytes()), Err(Error::Xml));

    let door = door();
    let mut one = super::binary::meshes(&door).unwrap_or_default();
    let names: Vec<String> = (0..1023).map(|n| format!("belt{n:04}")).collect();
    let belts = "<z type='conveyor' spec='mover' name='belt9999'/>".repeat(2000);
    let belts = format!("<vecsurf>{belts}</vecsurf>");
    let time = |meshes: &[Mesh<'_>]| {
        fastest(|| {
            let rows = super::map::unsafe_rows(belts.as_bytes(), meshes).unwrap_or_default();
            assert_eq!(rows.len(), 2000);
        })
    };
    let few = time(&one);
    for name in &names {
        let more = super::binary::meshes(&door).unwrap_or_default();
        one.extend(more.into_iter().map(|mesh| Mesh {
            name: name.as_bytes(),
            ..mesh
        }));
    }
    let many = time(&one);
    assert!(many < few * 3, "{many:?} for {few:?}");
    let lines = "SETMSKIN belt1022 skin 0 0 1\n".repeat(5000);
    let lines = format!("func \"setMover\"\n{lines}endfunc\n");
    let time = |meshes: &mut [Mesh<'_>]| {
        fastest(|| {
            let checked = script::Checked::new(lines.as_bytes(), b"demo", true);
            let done = checked.and_then(|script| emit(script, Some(meshes)));
            assert!(done.is_ok_and(|(_, drops)| drops.is_empty()));
        })
    };
    let (many, few) = (
        time(&mut one),
        time(one.get_mut(1023..).unwrap_or_default()),
    );
    assert!(many < few * 3, "{many:?} for {few:?}");
}

#[test]
fn sandbox_area() {
    let sand = |low: &str, high: &str| {
        let row = format!(
            "<zone spec='zone' type='sandbox' x0='{low}' z0='{low}' x1='{high}' z1='{high}'/>"
        );
        rows_out(&row, &[]).len()
    };
    assert_eq!(sand("-512", "512"), 0);
    assert_eq!(sand("8192.0", "-8192"), 0);
    for (low, high) in [
        ("-8193", "8192"),
        ("-1000000.000000", "1000000.000000"),
        ("0", "1e30"),
        ("nan", "1"),
        ("0", "inf"),
        ("0", "12a"),
        ("1e9", "1e9"),
        ("-65537", "-65536"),
    ] {
        assert_eq!(sand(low, high), 1, "{low} {high}");
    }
    let flat = |x: &str, z: &str| {
        rows_out(&format!("<zone spec='zone' type='sandbox' {x} {z}/>"), &[]).len()
    };
    assert_eq!(flat("x0='-65536' x1='65536'", ""), 0);
    for wide in ["='1e9'", "='-65537'", "='6000000'"] {
        assert_eq!(flat(&format!("x1{wide}"), ""), 1, "{wide}");
        assert_eq!(flat("", &format!("z0{wide}")), 1, "{wide}");
    }
    let thin = "<zone spec='zone' type='sandbox' x0='-65536' x1='65536'/>\n";
    assert_eq!(rows_out(&thin.repeat(5), &[]), [(6, Error::Zone)]);
    let points = rows_out(&"<zone spec='zone' type='sandbox'/>\n".repeat(1025), &[]);
    assert_eq!(points, [(1026, Error::Zone)]);
    let half = "<zone spec='zone' type='sandbox' x1='16384' z1='8192'/>\n";
    assert_eq!(rows_out(&half.repeat(2), &[]), []);
    let out = [(4, Error::Zone), (5, Error::Zone)];
    assert_eq!(rows_out(&half.repeat(4), &[]), out);
}

#[test]
fn debris_pieces() {
    let pieces = |values: &[&str]| {
        let rows: String = values
            .iter()
            .map(|value| format!("<zone spec='zone' type='zonedebris' {value}/>\n"))
            .collect();
        rows_out(&rows, &[])
    };
    let out =
        |lines: &[u64]| -> Vec<_> { lines.iter().map(|line| (*line, Error::Debris)).collect() };
    assert_eq!(pieces(&["", "value='0'", "value='1000'"]), []);
    assert_eq!(
        pieces(&["value='600'", "value='401'", "value='400'", "value='1'"]),
        out(&[3, 5])
    );
    for bad in [
        "1001",
        "4294967295",
        "4294967297",
        "99999999999",
        "-1",
        "+9",
        " 9",
        "1e3",
        "9.5",
        "0x9",
        "&amp;9",
        "",
    ] {
        assert_eq!(pieces(&[&format!("value='{bad}'")]), out(&[2]), "{bad}");
    }
}

#[test]
fn vis_boxes() {
    let vis = |count| "<zone spec='zone' type='vis'/>\n".repeat(count);
    for n in [512, 513] {
        assert_eq!(
            super::map::needs_two(true, format!("<vecsurf>{}</vecsurf>", vis(n)).as_bytes()),
            n > 512
        );
    }
    assert_eq!(rows_out(&vis(512), &[]), []);
    let strip = |n: usize| {
        (0..n)
            .map(|x| {
                format!(
                    "<zone spec='zone' type='vis' x0='{x}' x1='{}' y1='100' z1='100'/>\n",
                    x + 1
                )
            })
            .collect::<String>()
    };
    assert_eq!(rows_out(&strip(1024), &[]), []);
    assert_eq!(rows_out(&strip(1025), &[]).len(), 1025);
    assert_eq!(
        rows_out(
            &"<zone spec='zone' type='vis' x1='100' y1='100' z1='100'/>\n".repeat(513),
            &[]
        )
        .len(),
        513
    );
    let belt = "<zone spec='mover' type='conveyor'/>\n";
    let out = rows_out(&[vis(300), belt.to_owned(), vis(213)].concat(), &[]);
    assert_eq!(out.len(), 514);
    assert_eq!(
        out.get(299..302),
        Some(&[(301, Error::Zone), (302, Error::Mesh), (303, Error::Zone)][..])
    );
    let belts = |count| format!("<vecsurf>{}</vecsurf>", belt.repeat(count));
    let count = |count| super::map::unsafe_rows(belts(count).as_bytes(), &[]).map(|r| r.len());
    assert_eq!(count(1 << 16), Ok(1 << 16));
    assert_eq!(count((1 << 16) + 1), Err(Error::Count));
}

type Change = (usize, [u8; 4], Error);

#[test]
fn models_skeletons_and_animations() -> Result {
    use Error::*;
    let door = door();
    let model = door.get(68..).ok_or(Arg)?;
    let nan = f32::NAN.to_le_bytes();
    let [high, far] = [100f32, 32769.0].map(f32::to_le_bytes);
    let cases: [(&[u8], &[u8], &[Change]); 3] = [
        (
            b"map.mdx4",
            model,
            &[
                (0, [2, 0, 0, 0], Frame),
                (0, [255; 4], Count),
                (4, [255; 4], Count),
                (12, nan, Dimension),
                (24, [0; 4], Dimension),
                (12, high, Dimension),
                (80, [3, 0, 0, 0], Count),
                (92, high, Dimension),
                (92, nan, Dimension),
            ],
        ),
        (
            b"a.xskb",
            &skeleton(),
            &[
                (0, [0; 4], Magic),
                (12, [0; 4], Count),
                (12, [1, 1, 0, 0], Count),
                (16, [0, 16, 0, 0], Count),
                (16, [2, 0, 0, 0], Frame),
                (20, [1, 0, 0, 0], Header),
                (40, [0; 4], Count),
                (40, [254, 255, 255, 255], Count),
                (44, [1, 0, 0, 0], Count),
                (48, far, Dimension),
                (72, nan, Dimension),
                (72, high, Dimension),
                (116, [1, 0, 0, 0], Count),
                (120, [0; 4], Count),
                (188, [0; 4], Header),
                (196, far, Dimension),
                (220, [0; 4], Count),
                (220, [5, 0, 0, 0], Count),
                (224, [2, 0, 0, 0], Count),
                (228, [255; 4], Count),
                (240, nan, Dimension),
                (240, [0; 4], Dimension),
            ],
        ),
        (
            b"a.xska",
            &animation(),
            &[
                (0, [0; 4], Magic),
                (12, [0; 4], Count),
                (12, [1, 1, 0, 0], Count),
                (16, [1, 16, 0, 0], Count),
                (16, [2, 0, 0, 0], Frame),
                (32, [1, 0, 0, 0], Header),
                (36, far, Dimension),
                (60, nan, Dimension),
                (60, [0; 4], Dimension),
                (112, nan, Dimension),
            ],
        ),
    ];
    for (path, data, changes) in cases {
        trial(path, data)?;
        for &(at, bytes, reason) in changes {
            let mut mutated = data.to_vec();
            let end = at.checked_add(4).ok_or(Arg)?;
            mutated.get_mut(at..end).ok_or(Arg)?.copy_from_slice(&bytes);
            assert_eq!(
                trial(path, &mutated),
                Err(reason),
                "{} at {at}",
                String::from_utf8_lossy(path)
            );
        }
        let mut longer = data.to_vec();
        longer.push(0);
        assert_eq!(trial(path, &longer), Err(Frame));
    }
    let mut loose = model.to_vec();
    loose.get_mut(24..28).ok_or(Arg)?.copy_from_slice(&[0; 4]);
    trial(b"a.mdx4", &loose)?;
    let frames = |bones: u32, count: u32| {
        let mut out = b"BAX003_2013\0".to_vec();
        out.extend(words(&[bones, count, 0, 0, 0, 0]));
        out.extend(pose().repeat(bones.saturating_mul(count) as usize));
        out
    };
    assert_eq!(trial(b"a.xska", &frames(17, 4096)), Err(Count));
    trial(b"a.xska", &frames(16, 4096))
}

#[test]
fn mover_meshes_and_paths() -> Result {
    use Error::*;
    let empty = named(b"mdx4vec", 0, b"");
    trial(b"a.mdv4", empty.get(..36).ok_or(Arg)?)?;
    let long = named(b"mdx4vec", 1, &[b'x'; 32]);
    assert_eq!(trial(b"a.mdv4", &long), Err(Header));
    let mut wide = door();
    wide.get_mut(92..96)
        .ok_or(Arg)?
        .copy_from_slice(&65536f32.to_le_bytes());
    trial(b"a.mdv4", &wide)?;
    wide.get_mut(100..104)
        .ok_or(Arg)?
        .copy_from_slice(&65536f32.to_le_bytes());
    assert_eq!(trial(b"a.mdv4", &wide), Err(Count));
    trial(b"a.pbin", &path(b"vecpath", 1, 28))?;
    trial(b"a.pbin", &path(b"vecpath", 4096, 4096 * 28))?;
    trial(b"a.pbin", &path(b"vecpath3", 4096, 4096 * 64))?;
    assert_eq!(
        trial(b"a.pbin", &path(b"vecpath", 4097, 4097 * 28)),
        Err(Count)
    );
    assert_eq!(trial(b"a.pbin", &path(b"vecpath", 1, 29)), Err(Frame));
    assert_eq!(trial(b"a.pbin", &path(b"vecpath3", 1, 28)), Err(Frame));
    trial(b"a.pbin", &path(b"vecpath3", 2, 128))?;
    for (tag, bytes) in [(b"vecpath3".as_slice(), 64), (b"vecpath", 28)] {
        let mut spin = path(tag, 1, bytes);
        spin.get_mut(96..100)
            .ok_or(Arg)?
            .copy_from_slice(&f32::NAN.to_le_bytes());
        assert_eq!(trial(b"a.pbin", &spin), Err(Dimension));
    }
    trial(b"a.mdv4", &door())
}

fn mover_case(source: &str, expected: &str, reasons: &[Error]) {
    let actual = mover(source.as_bytes(), &door());
    assert!(actual.is_ok(), "{actual:?}");
    if let Ok((out, drops)) = actual {
        assert_eq!(String::from_utf8_lossy(&out), expected, "{source}");
        let logged: Vec<Error> = drops.into_iter().map(|(_, reason)| reason).collect();
        assert_eq!(logged, reasons, "{source}");
    }
}

#[test]
fn mover_scripts() {
    let wrap = |body: &str| format!("func \"setMover\"\n{body}endfunc\n");
    mover_case(
        "#mover script -- autogenerated\nfunc \"setMover\"\r\n\tSETMSKIN Door rust-01_a 0 0 1\r\nendfunc\n#end of \"script\n",
        &format!("\n{}\n", wrap("SETMSKIN Door rust-01_a 0 0 1\n")),
        &[],
    );
    mover_case("", "", &[]);
    mover_case(
        &wrap("SETMSKIN Door a 0 0 0\nSETMSKIN Door b 1 1 0\n"),
        &wrap("SETMSKIN Door a 0 0 0\nSETMSKIN Door b 1 1 0\n"),
        &[],
    );
    for (body, reason) in [
        ("SETMSKIN Door a 0 0 2\n", Error::Mesh),
        ("SETMSKIN Door a 0 2 0\n", Error::Mesh),
        ("SETMSKIN Door a 1 0 1\n", Error::Mesh),
        ("SETMSKIN door a 0 0 1\n", Error::Mesh),
        ("SETMSKIN Gate a 0 0 1\n", Error::Mesh),
        ("SETMSKIN Door a 32 0 1\n", Error::Arguments),
        ("SETMSKIN Door a -1 0 1\n", Error::Arguments),
        ("SETMSKIN Door a 0 0 1x\n", Error::Arguments),
        ("SETMSKIN Door a 0 0 4294967297\n", Error::Arguments),
        ("SETMSKIN Door a 0 0 \"1\"\n", Error::Arguments),
        ("SETMSKIN Door a 0 0\n", Error::Arguments),
        ("SETMSKIN Door a 0 0 1 1\n", Error::Arguments),
        ("SETMSKIN Door ../a 0 0 1\n", Error::Arguments),
        ("SETMSKIN Door a.png 0 0 1\n", Error::Arguments),
        ("SETMSKIN Door \"\" 0 0 1\n", Error::Arguments),
        ("SETMSKIN Door \"a b\" 0 0 1\n", Error::Arguments),
        ("SETMSKIN Door endfunc 0 0 1\n", Error::Arguments),
        ("SETANIM 1 2 3\n", Error::Command),
        ("quit\n", Error::Command),
        ("ADDMAP ending\n", Error::Command),
        ("\"SETMSKIN\" Door a 0 0 1\n", Error::Command),
    ] {
        mover_case(&wrap(body), &wrap(""), &[reason]);
    }
    mover_case(
        &wrap("SETMSKIN Door a 0 0 1;quit;SETMSKIN Door b 1 0 1\n"),
        &wrap("SETMSKIN Door a 0 0 1\nSETMSKIN Door b 1 0 1\n"),
        &[Error::Command],
    );
    mover_case("SETMSKIN Door a 0 0 1\n", "", &[Error::Command]);
    mover_case("# func \"setMover\" quit endfunc\n", "\n", &[]);
    for source in [
        "func \"other\"\nendfunc\n",
        "func setMover\nendfunc\n",
        "func \"setMover\" x\nendfunc\n",
        "func \"setMover\"\nendfunc x\n",
        "func \"setMover\"\nendfunc\nfunc \"setMover\"\nendfunc\n",
        "func \"setMover\"\n",
        "# x;func \"setMover\"\n",
    ] {
        assert_eq!(mover(source.as_bytes(), &door()), Err(Error::Func));
        assert_eq!(
            trial(b"maps/map_a/Mover.script", source.as_bytes()),
            Err(Error::Func)
        );
    }
    assert_eq!(mover(wrap("").as_bytes(), b"mdx4vec"), Err(Error::Frame));
}

#[test]
fn statements_split_like_the_game() {
    script_case(
        b"demo",
        b"ADDMAP ending;ADDMAP demo__a\nIMAGE x;QUIT;ADDMAP ending\n",
        b"ADDMAP ending\nADDMAP demo__a\nIMAGE x\nADDMAP ending\n",
        1,
    );
    script_case(
        b"demo",
        b"// a \"b\n # c;ADDMAP ending\n",
        b"\n\nADDMAP ending\n",
        0,
    );
    assert_eq!(
        trial(b"a.script", b"ADDCUSTOMEP \"A;B\" \"demo__room\""),
        Err(Error::Quote)
    );
}

#[test]
fn limits_and_text() -> Result {
    for path in [b"../a.png".as_slice(), b"archive.dat"] {
        assert_eq!(trial(path, b""), Err(Error::Path));
    }
    let mut large = vec![0; super::FILE_SIZE_MAX.saturating_add(1)];
    assert_eq!(trial(b"a.mdx4", &large), Err(Error::Size));
    large.pop();
    assert_eq!(trial(b"a.mdx4", &large), Err(Error::Frame));
    drop(large);
    assert_eq!(trial(b"a.gd", &vec![b'x'; 262145]), Err(Error::Size));
    for bytes in [
        b"\xc0\x80".as_slice(),
        b"\xed\xa0\x80",
        b"\xf4\x90\x80\x80",
        b"\xe0\x80\x80",
        b"\xf0\x9f\x8c",
        b"\xe0\0",
    ] {
        assert_eq!(trial(b"a.txt", bytes), Err(Error::Utf8));
    }
    trial(b"a.txt", b"\xf0\x9f\x8c\x8d")?;
    for value in [b"x\0y".as_slice(), b"\xe0\0\x80"] {
        assert_eq!(trial(b"a.txt", value), Err(Error::Nul));
    }
    assert_eq!(trial(b"a.surf", b"<x>\0</x>"), Err(Error::Nul));
    assert_eq!(trial(b"a.script", b"rem x\0y"), Err(Error::Nul));
    trial(b"a.script", &[b' '; 512])?;
    assert_eq!(trial(b"a.script", &[b' '; 513]), Err(Error::Line));
    trial(b"a.script", &[b'\n'; 20000])?;
    assert_eq!(trial(b"a.script", &[b'\n'; 20001]), Err(Error::Lines));
    let mut max_script = vec![b' '; 1 << 20];
    for line in max_script.as_chunks_mut::<512>().0 {
        *line.last_mut().ok_or(Error::Arg)? = b'\n';
    }
    trial(b"a.script", &max_script)?;
    max_script.push(b' ');
    assert_eq!(trial(b"a.script", &max_script), Err(Error::Size));
    for (depth, expected) in [(64, Ok(())), (65, Err(Error::Depth))] {
        let source = format!("{}{}", "<a>".repeat(depth), "</a>".repeat(depth));
        assert_eq!(trial(b"a.zone", source.as_bytes()), expected);
    }
    for (children, expected) in [(999999, Ok(())), (1000000, Err(Error::Count))] {
        let source = format!("<a>{}</a>", "<b/>".repeat(children));
        assert_eq!(trial(b"a.zone", source.as_bytes()), expected);
    }
    Ok(())
}

#[test]
fn full_length_custom_resource() {
    let line = b"SETMAPSKY demo__room \"demo__abcdefghijklmnopqrstuvwxyz123456\"\n";
    script_case(b"demo", line, line, 0);
}

#[test]
fn sun_accepts_generated_float_maximum() {
    let line = format!("SETMAPSUN demo__room {:.4} 0 0 0\n", f64::from(f32::MAX));
    script_case(b"demo", line.as_bytes(), line.as_bytes(), 0);
}

#[test]
fn blocks_of_scripts_are_closed() {
    let good = include_bytes!("blocks.luau");
    assert_eq!(super::script(good), Ok(()));
    for good in [
        "",
        "\u{feff}return 1",
        "x = a > if b then 1 else 2 end",
        "# ? !",
    ] {
        assert_eq!(super::script(good.as_bytes()), Ok(()), "{good}");
    }
    for (bad, told) in [
        (
            "function f()\nif a then\nend\n",
            "line 1: this function is never closed",
        ),
        (
            "local x = 1\nend",
            "line 2: here is end, but nothing is open",
        ),
        (
            "do\nf(1\nend",
            "line 3: here is end, but the ( of line 2 is still open",
        ),
        (
            "repeat\nend",
            "line 2: here is end, but the repeat of line 1 is still open",
        ),
        (
            "if a\nend",
            "line 2: here is end, but the if of line 1 is still open",
        ),
        (
            "x = if a then 1\nprint(x) end",
            "line 2: here is end, but the if of line 1 is still open",
        ),
        ("if a then else else end", "here is else"),
        ("else", "line 1: here is else, but nothing is open"),
        ("until x", "here is until"),
        ("then", "here is then"),
        ("x = {1, 2)", "here is )"),
        ("x = 'a\nb'", "line 1: a text has no end"),
        ("\nx = [[a", "line 2: a text has no end"),
        ("--[[ a\n]", "line 1: a comment has no end"),
        ("x = `a{b", "line 1: this { in the text is never closed"),
        ("x = `a{{b}}`", "line 1: a text has no end"),
        ("x = `a{b)}`", "here is )"),
    ] {
        let why = super::script(bad.as_bytes()).err().unwrap_or_default();
        assert!(why.contains(told), "{bad}: {why}");
    }
}

#[test]
fn a_volume_checks_every_wisp_and_lit_section() -> Result {
    let mut file = named(b"mdx4vec", 1, b"Light");
    file.extend(words(&[10, 20, 0]));
    file.resize(68 + 80 + 10 * 12, 0);
    let start = file.len();
    let mut fields = [[0.3125, 0.78125], [8., 1.], [0.3, 32.], [1., 3.]].repeat(4);
    fields.extend([[0.3125, 0.875], [0., 0.], [1., 1.], [1., 0.3]]);
    for [u, v] in fields {
        file.extend(floats(&[0., 0., 0., 1. / 128., 1. / 128., u, v, 0.]));
    }
    assert!(super::binary::meshes(&file).is_ok());
    for (i, offset, value) in [
        (1, 20, 0.),
        (3, 24, 9.),
        (7, 20, 2.),
        (12, 24, 1.),
        (17, 20, 1.),
        (18, 24, f32::NAN),
        (19, 20, 4.),
    ] {
        let mut copy = file.clone();
        let index = start + 32 * i + offset;
        copy.get_mut(index..index + 4)
            .ok_or(Error::Frame)?
            .copy_from_slice(&value.to_le_bytes());
        assert!(matches!(super::binary::meshes(&copy), Err(Error::Frame)));
    }
    Ok(())
}
