use crate::build::spun;
use crate::field::turned;
use crate::place::Place;
use crate::png::Image;
use crate::vector::add;
use crate::zip::Archive;
use nxparse::content;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

pub type Vec3 = [f32; 3];

pub const MESH: &str = "map.mdx4";
pub const SURFACES: &str = "map.surf";
pub const ZONES: &str = "map.zone";
pub const LIGHTMAPS: [&str; 2] = ["lmap_big.png", "lmap.png"];
pub const MOVER_DATA: &str = "moverdata.mdv4";
pub const MOVER_PATHS: &str = "pathmover.pbin";
pub const MOVER_SKINS: &str = "mover.script";
const OLD_ENTITY: usize = 401;
const FILE_MAX: u64 = 128 << 20;
const ROWS_MAX: usize = 16_384;

#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(C)]
pub struct Vertex {
    pub at: Vec3,
    pub uv: [f32; 2],
    pub light_uv: [f32; 2],
    pub color: [u8; 4],
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mesh {
    pub vertices: Vec<Vertex>,
    pub triangles: Vec<[u32; 3]>,
    pub min: Vec3,
    pub max: Vec3,
}

impl Mesh {
    pub fn corners(&self, triangle: usize) -> [Vertex; 3] {
        self.triangles[triangle].map(|i| self.vertices[i as usize])
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Surface {
    pub skin: String,
    pub spec: String,
    pub first: u32,
    pub count: u32,
    pub min: Vec3,
    pub max: Vec3,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Zone {
    pub name: String,
    pub spec: String,
    pub kind: String,
    pub at: Vec3,
    pub turn: [f32; 4],
    pub min: Vec3,
    pub max: Vec3,
    pub tag: i64,
    pub sends: i64,
    pub skill: i64,
    pub link: String,
    pub skin: String,
    pub attributes: BTreeMap<String, String>,
    pub place: Option<Place>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Command {
    Open,
    Toggle,
    Close,
    Death,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Signal {
    pub tag: i64,
    command: Command,
}

impl Zone {
    pub fn present(&self, mask: i64) -> bool {
        !self.thing() || self.skill & mask != 0
    }

    pub fn signal(&self) -> Signal {
        let command = if self.kind.starts_with("switch_") {
            match self.number("exarg") as i64 {
                2 => Command::Open,
                3 => Command::Close,
                _ => Command::Toggle,
            }
        } else if self.opponent() {
            Command::Death
        } else {
            Command::Open
        };
        Signal {
            tag: self.sends,
            command,
        }
    }

    pub fn accepts(&self, signal: Signal) -> bool {
        if self.tag == 0 || signal.tag != self.tag {
            return false;
        }
        match self.kind.as_str() {
            "toastcounter" => signal.command == Command::Death,
            "trigcounter" => true,
            "vator" => signal.command == Command::Toggle,
            _ => signal.command != Command::Close || self.waiting_enemy() && !self.hidden_enemy(),
        }
    }

    pub fn inputs(&self) -> impl Iterator<Item = Signal> {
        [
            Command::Open,
            Command::Toggle,
            Command::Close,
            Command::Death,
        ]
        .into_iter()
        .map(|command| Signal {
            tag: self.tag,
            command,
        })
        .filter(|&s| self.accepts(s))
    }

    pub fn needed(&self, senders: usize) -> usize {
        let count = self.number("value") as usize;
        if self.kind == "trigcounter" && count > 0 {
            count
        } else {
            senders.max(1)
        }
    }

    pub fn needs_call(&self) -> bool {
        self.waiting_enemy() && self.tag != 1900
            || self.tag != 0
                && (self.spec == "zone" && self.kind.contains("trig")
                    || self.kind.starts_with("switch_")
                    || self.kind == "numpad")
    }

    pub fn repeats(&self) -> bool {
        self.spec == "zone" && matches!(self.kind.as_str(), "trig_multi" | "atrig_multi")
    }

    pub fn text(&self, key: &str) -> &str {
        self.attributes.get(key).map_or("", String::as_str)
    }

    pub fn number(&self, key: &str) -> f64 {
        self.text(key).trim().parse().unwrap_or(0.0)
    }

    pub fn is(&self, spec: &str, kind: &str) -> bool {
        self.spec == spec && self.kind == kind
    }

    pub fn hidden_enemy(&self) -> bool {
        let value = self.number("value") as i64;
        self.kind.starts_with("beast_")
            && (self.tag == 1900
                || self.tag > 0 && self.skill & 4096 != 0
                || self.tag != 0 && value > 0
                || matches!(value, 5 | 7))
    }

    pub fn waiting_enemy(&self) -> bool {
        self.hidden_enemy()
            || self.kind.starts_with("beast_") && self.tag > 0 && self.skill & 128 == 0
    }

    pub fn opponent(&self) -> bool {
        self.thing()
            && self.kind.starts_with("beast_")
            && self.number("value") != -9.0
            && !matches!(self.number("exarg") as i64, 10 | 50)
    }

    pub fn calls_on_open(&self) -> bool {
        self.spec == "mover"
            && matches!(
                self.kind.as_str(),
                "closedoor"
                    | "fastdoor"
                    | "keepdoor"
                    | "usedoor"
                    | "usedoorstay"
                    | "keydoor_red"
                    | "keydoor_green"
                    | "keydoor_blue"
            )
    }

    pub fn thing(&self) -> bool {
        matches!(self.spec.as_str(), "actor" | "item")
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mover {
    pub name: String,
    pub mesh: Mesh,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub at: Vec3,
    pub turn: [f32; 4],
    pub wait: i32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MoverPath {
    pub name: String,
    pub frames: Vec<Frame>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Source {
    pub file: String,
    pub sky: String,
    pub ambient: [f32; 4],
    pub meshes: usize,
    pub quads: usize,
    pub vertices: usize,
    pub paths: usize,
    pub entities: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Fault {
    pub file: String,
    pub line: Option<u64>,
    pub reason: String,
}

#[derive(Clone, Debug, Default)]
pub struct Map {
    pub reflections: Vec<u8>,
    pub name: String,
    pub path: PathBuf,
    pub files: BTreeMap<String, u64>,
    pub mesh: Mesh,
    pub surfaces: Vec<Surface>,
    pub zones: Vec<Zone>,
    pub movers: Vec<Mover>,
    pub paths: Vec<MoverPath>,
    pub mover_skins: BTreeMap<String, Vec<String>>,
    pub lightmap: Option<Image>,
    pub source: Option<Source>,
    pub faults: Vec<Fault>,
    pub shades: BTreeMap<String, f32>,
}

impl Map {
    pub fn shaded(mut self, stock: &BTreeMap<String, f32>) -> Self {
        self.shades.clone_from(stock);
        let Ok(place @ Store::Folder(_)) = Store::open(&self.path) else {
            return self;
        };
        let skins = self.surfaces.iter().map(|s| s.skin.to_ascii_lowercase());
        let skins: BTreeSet<String> = skins.collect();
        for file in place.files().unwrap_or_default().into_keys() {
            let lower = file.to_ascii_lowercase();
            if let Some(name) = lower.strip_suffix(".png")
                && skins.contains(name)
                && let Some(image) = place.read(&file).ok().and_then(|d| Image::decode(&d))
            {
                self.shades.insert(name.to_owned(), image.shade());
            }
        }
        self
    }

    pub fn zones_of<'a>(&'a self, spec: &'a str) -> impl Iterator<Item = &'a Zone> {
        self.zones.iter().filter(move |z| z.spec == spec)
    }

    pub fn start(&self) -> Option<&Zone> {
        self.zones.iter().find(|z| z.is("actor", "start"))
    }

    pub fn exits(&self) -> impl Iterator<Item = &Zone> {
        self.zones.iter().filter(|z| {
            z.is("actor", "exitbutton") || z.is("actor", "exitmap") || z.is("zone", "exitzone")
        })
    }

    pub fn mover(&self, name: &str) -> Option<&Mover> {
        self.movers.iter().find(|m| m.name == name)
    }

    pub fn mover_path(&self, name: &str) -> Option<&MoverPath> {
        self.paths.iter().find(|p| p.name == name)
    }
}

enum Store<'a> {
    Folder(PathBuf),
    Archive(Box<Archive>, String),
    Memory(&'a [(&'static str, Vec<u8>)]),
}

impl Store<'_> {
    fn open(path: &Path) -> Result<Self, String> {
        if let Some(archive) = path.ancestors().skip(1).find(|p| p.is_file()) {
            let inside = path
                .strip_prefix(archive)
                .map_err(|e| e.to_string())?
                .components()
                .map(|c| c.as_os_str().to_string_lossy().to_ascii_lowercase())
                .collect::<Vec<_>>()
                .join("/");
            return Ok(Self::Archive(
                Box::new(Archive::open(archive)?),
                inside + "/",
            ));
        }
        Ok(Self::Folder(path.to_path_buf()))
    }

    fn files(&self) -> Result<BTreeMap<String, u64>, String> {
        match self {
            Self::Folder(path) => {
                let failed = |e: std::io::Error| format!("{}: {e}", path.display());
                let mut out = BTreeMap::new();
                for entry in fs::read_dir(path).map_err(failed)? {
                    let entry = entry.map_err(failed)?;
                    let meta = entry.metadata().map_err(failed)?;
                    if meta.is_file() {
                        let name = entry.file_name().to_string_lossy().into_owned();
                        out.insert(name, meta.len());
                    }
                }
                Ok(out)
            }
            Self::Archive(archive, prefix) => Ok(archive
                .names()
                .filter_map(|(name, size)| Some((name.strip_prefix(prefix)?, size)))
                .filter(|(name, _)| !name.contains('/'))
                .map(|(name, size)| (name.to_owned(), size))
                .collect()),
            Self::Memory(files) => Ok(files
                .iter()
                .map(|(name, data)| ((*name).to_owned(), data.len() as u64))
                .collect()),
        }
    }

    fn read(&self, name: &str) -> Result<Vec<u8>, String> {
        match self {
            Self::Folder(path) => {
                let failed = |e: std::io::Error| format!("cannot be read: {e}");
                let path = path.join(name);
                let meta = fs::symlink_metadata(&path).map_err(failed)?;
                if !meta.is_file() {
                    return Err("is a link or a special file".into());
                }
                if name.eq_ignore_ascii_case(crate::reflection::FILE)
                    && meta.len() > content::reflection::MAX_BYTES as u64
                {
                    return Err("room pictures too large".into());
                }
                if meta.len() > FILE_MAX {
                    return Err(format!("larger than {} MiB", FILE_MAX >> 20));
                }
                let mut out = Vec::new();
                fs::File::open(path)
                    .and_then(|file| file.take(FILE_MAX).read_to_end(&mut out))
                    .map_err(failed)?;
                Ok(out)
            }
            Self::Archive(archive, prefix) => archive.read(&format!("{prefix}{name}")),
            Self::Memory(files) => files
                .iter()
                .find(|(file, _)| *file == name)
                .map(|(_, data)| data.clone())
                .ok_or_else(|| "is missing".to_owned()),
        }
    }
}

fn plain(value: &[u8]) -> String {
    let text = String::from_utf8_lossy(value).into_owned();
    if !text.contains('&') {
        return text;
    }
    [
        ("&lt;", "<"),
        ("&gt;", ">"),
        ("&quot;", "\""),
        ("&apos;", "'"),
        ("&amp;", "&"),
    ]
    .iter()
    .fold(text, |text, (from, to)| text.replace(from, to))
}

struct Row(BTreeMap<String, String>);

impl Row {
    fn new(pairs: &[content::Attribute<'_>]) -> Self {
        Self(pairs.iter().map(|(k, v)| (plain(k), plain(v))).collect())
    }

    fn text(&self, key: &str, default: &str) -> String {
        self.0.get(key).map_or(default, String::as_str).to_owned()
    }

    fn number(&self, key: &str, default: f64) -> f64 {
        self.0
            .get(key)
            .and_then(|v| v.trim().parse().ok())
            .filter(|v: &f64| v.is_finite())
            .unwrap_or(default)
    }

    fn numbers<const N: usize>(&self, keys: [&str; N]) -> [f32; N] {
        keys.map(|k| self.number(k, 0.0) as f32)
    }
}

pub(crate) fn mesh(raw: &content::Mesh<'_>) -> Mesh {
    let vertices = raw.vertices.iter().map(|bytes| {
        let words = bytes.as_chunks::<4>().0;
        let mut f = [0.0; 7];
        for (value, word) in f.iter_mut().zip(words) {
            *value = f32::from_le_bytes(*word);
        }
        let [x, y, z, u, v, lu, lv] = f;
        Vertex {
            at: [x, y, z],
            uv: [u, v],
            light_uv: [lu, lv],
            color: words.last().copied().unwrap_or([255; 4]),
        }
    });
    let triangles = raw.indices.iter().map(|bytes| {
        let mut out = [0; 3];
        for (value, word) in out.iter_mut().zip(bytes.as_chunks::<4>().0) {
            *value = u32::from_le_bytes(*word);
        }
        out
    });
    Mesh {
        vertices: vertices.collect(),
        triangles: triangles.collect(),
        min: raw.min,
        max: raw.max,
    }
}

fn surfaces(data: &[u8]) -> Result<Vec<Surface>, String> {
    let mut out = Vec::new();
    content::elements(data, |tag, pairs| {
        if tag == b"mesh" && out.len() < ROWS_MAX {
            let row = Row::new(pairs);
            out.push(Surface {
                skin: row.text("skin", "none"),
                spec: row.text("spec", "spec"),
                first: row.number("start", 0.0) as u32,
                count: row.number("num", 0.0) as u32,
                min: row.numbers(["x0", "y0", "z0"]),
                max: row.numbers(["x1", "y1", "z1"]),
            });
        }
    })?;
    Ok(out)
}

pub(crate) fn zones(data: &[u8]) -> Result<Vec<Zone>, String> {
    let mut out = Vec::new();
    content::elements(data, |tag, pairs| {
        if tag == b"zone" && out.len() < ROWS_MAX {
            out.push(Zone::new(Row::new(pairs), None));
        }
    })?;
    Ok(out)
}

impl Zone {
    pub(crate) fn of(attributes: BTreeMap<String, String>, place: Option<Place>) -> Self {
        Self::new(Row(attributes), place)
    }

    fn new(row: Row, place: Option<Place>) -> Self {
        let [x, y, z] = row.numbers(["qx", "qy", "qz"]);
        Self {
            name: row.text("name", ""),
            spec: row.text("spec", "spec"),
            kind: row.text("type", "none"),
            at: row.numbers(["cx", "cy", "cz"]),
            turn: [x, y, z, row.number("qw", 1.0) as f32],
            min: row.numbers(["x0", "y0", "z0"]),
            max: row.numbers(["x1", "y1", "z1"]),
            tag: row.number("tag", 0.0) as i64,
            sends: row.number("dtag", 0.0) as i64,
            skill: row.number("skill", 255.0) as i64,
            link: row.text("link", ""),
            skin: row.text("skin", ""),
            attributes: row.0,
            place,
        }
    }
}

fn source(file: &str, data: &[u8]) -> Result<Source, String> {
    let mut out = Source {
        file: file.to_owned(),
        ..Source::default()
    };
    content::elements(data, |tag, pairs| match tag {
        b"mapinfo" => {
            let row = Row::new(pairs);
            out.sky = row.text("skyName", "");
            out.ambient = row.numbers(["amb0", "amb1", "amb2", "amb3"]);
        }
        b"quadMesh" => out.meshes += 1,
        b"quad" => out.quads += 1,
        b"vert" => out.vertices += 1,
        b"path" => out.paths += 1,
        b"ent" => out.entities += 1,
        _ => {}
    })?;
    Ok(out)
}

fn old_source(file: &str, data: &[u8]) -> Option<Source> {
    let number = |at: usize| {
        let bytes = data.get(at..)?.first_chunk::<4>()?;
        Some(u32::from_le_bytes(*bytes) as usize)
    };
    if data.first_chunk::<4>() != Some(b"\x80\x65\x77\x88") || number(8) != Some(OLD_ENTITY) {
        return None;
    }
    let sky = data.get(268..300)?.split(|&c| c == 0).next()?;
    let mut out = Source {
        file: file.to_owned(),
        sky: String::from_utf8_lossy(sky).into_owned(),
        entities: number(4412)?,
        ..Source::default()
    };
    for (i, value) in out.ambient.iter_mut().enumerate() {
        *value = f32::from_bits(number(300 + 4 * i)? as u32);
    }
    let mut at = out.entities.checked_mul(OLD_ENTITY)?.checked_add(4416)?;
    out.meshes = number(at)?;
    at += 4;
    for _ in 0..out.meshes {
        let (vertices, quads) = (number(at)?, number(at + 4)?);
        at = (at + 8)
            .checked_add(vertices.checked_mul(64)?)?
            .checked_add(quads.checked_mul(128)?)?;
        out.vertices += vertices;
        out.quads += quads;
    }
    out.paths = number(at)?;
    Some(out)
}

#[test]
fn broken_counts_in_an_old_editor_file_are_rejected() {
    let mut data = vec![0; 4432];
    data[..4].copy_from_slice(b"\x80\x65\x77\x88");
    data[8..12].copy_from_slice(&401u32.to_le_bytes());
    data[4416..4420].copy_from_slice(&1u32.to_le_bytes());
    assert!(old_source("room.xmap", &data).is_some());
    for (at, count) in [(4420, u32::MAX), (4424, u32::MAX), (4412, u32::MAX / 401)] {
        data[at..at + 4].copy_from_slice(&count.to_le_bytes());
        assert!(old_source("room.xmap", &data).is_none());
        data[at..at + 4].fill(0);
    }
}

fn mover_skins(data: &[u8]) -> BTreeMap<String, Vec<String>> {
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for line in String::from_utf8_lossy(data).lines() {
        let words: Vec<&str> = line
            .split(['"', ' ', '\t'])
            .filter(|w| !w.is_empty())
            .collect();
        if let [command, mesh, skin, ..] = words[..]
            && command.eq_ignore_ascii_case("setmskin")
        {
            out.entry(mesh.to_owned())
                .or_default()
                .push(skin.to_owned());
        }
    }
    out
}

pub fn read_map(dir: &Path) -> Result<Map, String> {
    load(&Store::open(dir)?, dir)
}

pub fn read_zones(dir: &Path) -> Result<Vec<Zone>, String> {
    let place = Store::open(dir)?;
    let files = place.files()?;
    let Some(file) = files.keys().find(|f| f.eq_ignore_ascii_case(ZONES)) else {
        return Ok(Vec::new());
    };
    let data = place.read(file)?;
    content::accept(&format!("data/map/map_level/{file}"), &data, &[])
        .map_err(|reason| format!("{}: {reason}", dir.join(file).display()))?;
    zones(&data)
}

pub fn read_files(files: &[(&'static str, Vec<u8>)]) -> Result<Map, String> {
    load(&Store::Memory(files), Path::new("map"))
}

fn load(place: &Store<'_>, dir: &Path) -> Result<Map, String> {
    let files = place.files()?;
    let find = |wanted: &str| files.keys().find(|f| f.eq_ignore_ascii_case(wanted));
    let mut map = Map {
        name: dir
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
        path: dir.to_path_buf(),
        ..Map::default()
    };
    let level = find(MESH).ok_or_else(|| format!("{}: no {MESH}", dir.display()))?;
    let data = place.read(level).map_err(|e| format!("{level}: {e}"))?;
    map.mesh = mesh(&content::level_mesh(&data).map_err(|e| format!("{level}: {e}"))?);

    let meshes = find(MOVER_DATA)
        .and_then(|f| place.read(f).ok())
        .unwrap_or_default();
    let mut faults = Vec::new();
    for file in files.keys() {
        let lower = file.to_ascii_lowercase();
        if [".xtmap", ".xmap", ".xca", ".xcm"]
            .iter()
            .any(|e| lower.ends_with(e))
        {
            continue;
        }
        let mut note = |line: Option<u64>, reason: String| {
            faults.push(Fault {
                file: file.clone(),
                line,
                reason,
            });
        };
        let data = match place.read(file) {
            Ok(data) => data,
            Err(reason) => {
                note(None, reason);
                continue;
            }
        };
        match content::accept(&format!("data/map/map_level/{lower}"), &data, &meshes) {
            Err(reason) => {
                note(None, reason.to_owned());
                continue;
            }
            Ok(dropped) => dropped
                .into_iter()
                .for_each(|(line, reason)| note(Some(line), reason.to_owned())),
        }
        let parsed = match lower.as_str() {
            crate::reflection::FILE => {
                map.reflections = data;
                Ok(())
            }
            SURFACES => surfaces(&data).map(|v| map.surfaces = v),
            ZONES => zones(&data).map(|v| map.zones = v),
            MOVER_DATA => content::mover_meshes(&data)
                .map(|raw| {
                    map.movers = raw
                        .iter()
                        .map(|m| Mover {
                            name: plain(m.name),
                            mesh: mesh(m),
                        })
                        .collect();
                })
                .map_err(str::to_owned),
            MOVER_PATHS => content::mover_paths(&data)
                .map(|raw| {
                    map.paths = raw
                        .iter()
                        .map(|p| MoverPath {
                            name: plain(p.name),
                            frames: p
                                .frames()
                                .map(|([x, y, z, a, b, c, d], wait)| Frame {
                                    at: [x, y, z],
                                    turn: [a, b, c, d],
                                    wait,
                                })
                                .collect(),
                        })
                        .collect();
                })
                .map_err(str::to_owned),
            MOVER_SKINS => {
                map.mover_skins = mover_skins(&data);
                Ok(())
            }
            _ => Ok(()),
        };
        if let Err(reason) = parsed {
            note(None, reason);
        }
    }
    for i in 0..map.paths.len() {
        let hung = map
            .zones_of("mover")
            .find(|z| z.name == map.paths[i].name && !z.link.is_empty())
            .and_then(|z| map.zones_of("mover").find(|p| p.name == z.link))
            .map(|parent| (parent.at, parent.turn));
        if let Some((at, turn)) = hung {
            for frame in &mut map.paths[i].frames {
                frame.at = add(at, turned(turn, frame.at));
                frame.turn = spun(turn, frame.turn);
            }
        }
    }
    if let Some(file) = LIGHTMAPS.iter().find_map(|f| find(f)) {
        map.lightmap = place.read(file).ok().and_then(|d| Image::decode(&d));
        if map.lightmap.is_none() && !faults.iter().any(|f| f.file == *file) {
            faults.push(Fault {
                file: file.clone(),
                line: None,
                reason: "cannot be decoded as an 8-bit PNG without interlacing".to_owned(),
            });
        }
    }
    let ending = |wanted: &str| {
        files
            .keys()
            .find(|f| f.to_ascii_lowercase().ends_with(wanted))
    };
    if let Some(file) = ending(".xtmap").or_else(|| ending(".xmap")) {
        let read = place.read(file).and_then(|data| {
            if file.to_ascii_lowercase().ends_with(".xtmap") {
                source(file, &data)
            } else {
                old_source(file, &data)
                    .ok_or_else(|| "not an editor file of a known kind".to_owned())
            }
        });
        match read {
            Ok(source) => map.source = Some(source),
            Err(reason) => faults.push(Fault {
                file: file.clone(),
                line: None,
                reason,
            }),
        }
    }
    map.faults = faults;
    map.files = files;
    Ok(map)
}

#[derive(Clone, Debug, PartialEq)]
pub struct StockMap {
    pub name: String,
    pub path: PathBuf,
}

pub fn stock_maps(game_dir: &Path) -> Result<Vec<StockMap>, String> {
    let mut out = Vec::new();
    let failed = |e: std::io::Error| format!("{}: {e}", game_dir.display());
    for entry in fs::read_dir(game_dir).map_err(failed)? {
        let path = entry.map_err(failed)?.path();
        if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("dat"))
            && path.is_file()
        {
            for (name, _) in Archive::open(&path)?.names() {
                if let Some(folder) = name.strip_suffix("/map.mdx4") {
                    out.push(path.join(folder));
                }
            }
        }
    }
    if let Ok(entries) = fs::read_dir(game_dir.join("custom")) {
        for entry in entries.flatten() {
            let dir = entry.path();
            if fs::read_dir(&dir).is_ok_and(|files| {
                files.flatten().any(|file| {
                    file.file_name().eq_ignore_ascii_case(MESH)
                        && file.file_type().is_ok_and(|kind| kind.is_file())
                })
            }) {
                out.push(dir);
            }
        }
    }
    let mut out: Vec<StockMap> = out
        .into_iter()
        .map(|path| StockMap {
            name: path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            path,
        })
        .collect();
    out.sort_by(|a, b| (&a.name, &a.path).cmp(&(&b.name, &b.path)));
    Ok(out)
}

type Contents<'a> = &'a dyn Fn() -> Result<Vec<u8>, String>;

pub struct Stock {
    archives: Vec<Archive>,
}

impl Stock {
    pub fn open(game_dir: &Path) -> Result<Self, String> {
        let failed = |e: std::io::Error| format!("{}: {e}", game_dir.display());
        let mut paths = Vec::new();
        for entry in fs::read_dir(game_dir).map_err(failed)? {
            let path = entry.map_err(failed)?.path();
            let ending = path.extension();
            if ending.is_some_and(|e| e.eq_ignore_ascii_case("dat")) && path.is_file() {
                paths.push(path);
            }
        }
        paths.sort();
        let mut fault = format!("{}: no archive of the game", game_dir.display());
        let mut archives = Vec::new();
        for path in &paths {
            match Archive::open(path) {
                Ok(archive) => archives.push(archive),
                Err(why) => fault = why,
            }
        }
        if archives.is_empty() {
            return Err(fault);
        }
        Ok(Self { archives })
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.archives.iter().flat_map(|a| a.names().map(|n| n.0))
    }

    pub fn read(&self, name: &str) -> Result<Vec<u8>, String> {
        match self.archives.iter().rev().find(|a| a.has(name)) {
            Some(archive) => archive.read(name),
            None => Err(format!("{name}: not in the archive")),
        }
    }
}

pub fn stock_files(game_dir: &Path, mut take: impl FnMut(&str, Contents)) -> Result<(), String> {
    let failed = |e: std::io::Error| format!("{}: {e}", game_dir.display());
    let mut archives = Vec::new();
    for entry in fs::read_dir(game_dir).map_err(failed)? {
        let path = entry.map_err(failed)?.path();
        let ending = path.extension();
        if ending.is_some_and(|e| e.eq_ignore_ascii_case("dat")) && path.is_file() {
            archives.push(path);
        }
    }
    archives.sort();
    for path in archives {
        let archive = Archive::open(&path)?;
        for (name, _) in archive.names() {
            take(name, &|| archive.read(name));
        }
    }
    Ok(())
}

fn texture(path: &str) -> Option<&str> {
    let (folder, file) = path.rsplit_once('/')?;
    file.strip_suffix(".png")
        .filter(|_| folder.ends_with("mapskin"))
}

pub fn stock_shades(
    game_dir: &Path,
    wanted: impl Fn(&str) -> bool,
) -> Result<BTreeMap<String, f32>, String> {
    let mut out = BTreeMap::new();
    stock_files(game_dir, |path, data| {
        if let Some(name) = texture(path).filter(|n| wanted(n))
            && let Some(image) = data().ok().and_then(|d| Image::decode(&d))
        {
            out.insert(name.to_owned(), image.shade());
        }
    })?;
    Ok(out)
}

pub fn stock_textures(game_dir: &Path) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    stock_files(game_dir, |path, _| {
        out.extend(texture(path).map(str::to_owned));
    })?;
    out.sort();
    out.dedup();
    Ok(out)
}
