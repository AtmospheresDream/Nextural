use crate::field::{Field, length, placed_box};
use crate::map::{Fault, LIGHTMAPS, MOVER_DATA, MOVER_PATHS, Map, Vec3, Zone};
use crate::place::Place;
use crate::progress::{finishes, progress};
use crate::vector::{add, sub};
use crate::walk::{BODY, CROUCH, RADIUS, Rule, SPRINT, STAND, Walk};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

pub use nxparse::content::{SURFACES_MAX, VIS_MAX as SECTORS_MAX, ZONES_MAX};
pub const COORDINATE_MAX: f32 = 32_000.0;
const REPEATS: usize = 12;
const SAMPLES: usize = 3_000;
pub const UNHEARD: i64 = 18_000;
const OWN_TAGS: [i64; 4] = [1_900, 1_901, 17_000, UNHEARD];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Weight {
    Error,
    Warning,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Problem {
    pub weight: Weight,
    pub code: &'static str,
    pub message: String,
    pub at: Option<Vec3>,
    pub place: Option<Place>,
    pub key: String,
}

impl Problem {
    pub fn to_json(&self) -> Value {
        let mut out = json!({
            "weight": if self.weight == Weight::Error { "error" } else { "warning" },
            "code": self.code,
            "message": self.message,
            "at": self.at,
        });
        if let Some(place) = self.place {
            out["place"] = json!(place.to_string());
            out["key"] = json!(self.key);
        }
        out
    }
}

pub struct Spot {
    at: Option<Vec3>,
    place: Option<Place>,
}

impl From<Option<Vec3>> for Spot {
    fn from(at: Option<Vec3>) -> Self {
        Self { at, place: None }
    }
}

impl From<&Zone> for Spot {
    fn from(zone: &Zone) -> Self {
        Self {
            at: Some(zone.at),
            place: zone.place,
        }
    }
}

#[derive(Default)]
pub struct Report {
    problems: Vec<Problem>,
    pub sprint: bool,
}

impl Report {
    pub fn add(
        &mut self,
        weight: Weight,
        code: &'static str,
        message: String,
        spot: impl Into<Spot>,
    ) {
        let Spot { at, place } = spot.into();
        self.problems.push(Problem {
            weight,
            code,
            message,
            at,
            place,
            key: String::new(),
        });
    }

    pub fn error(&mut self, code: &'static str, message: String, spot: impl Into<Spot>) {
        self.add(Weight::Error, code, message, spot);
    }

    pub fn warning(&mut self, code: &'static str, message: String, spot: impl Into<Spot>) {
        self.add(Weight::Warning, code, message, spot);
    }
}

pub(crate) fn first_few(mut problems: Vec<Problem>) -> Vec<Problem> {
    problems.sort_by_key(|p| p.weight);
    let mut told: BTreeMap<&str, usize> = BTreeMap::new();
    problems.retain(|p| {
        let count = told.entry(p.code).or_default();
        *count += 1;
        *count <= REPEATS
    });
    problems
}

pub fn check(map: &Map) -> Vec<Problem> {
    first_few(check_all(map))
}

pub fn check_all(map: &Map) -> Vec<Problem> {
    check_with_senders(map, map)
}

pub(crate) fn check_with_senders(map: &Map, playing: &Map) -> Vec<Problem> {
    let mut report = Report::default();
    files(map, &mut report);
    limits(map, &mut report);
    surfaces(map, &mut report);
    tags(playing, &mut report);
    for zone in map.zones_of("actor") {
        if zone.kind == "setbgm" && zone.text("wname").starts_with("@music/") {
            report.warning(
                "setbgm-name",
                "Use mod_id__track in setbgm.wname. Only mod.txt takes @music/track.".to_owned(),
                Some(zone.at),
            );
        }
    }
    idle(map, &mut report);
    report.problems.extend(kinds(&map.zones));
    movers(map, &Field::new(map), &mut report);
    if !map.surfaces.is_empty() && !map.mesh.triangles.is_empty() {
        play(playing, &mut report);
    }
    report.problems
}

pub fn check_finish(map: &Map) -> Result<(), String> {
    let mut report = Report::default();
    files(map, &mut report);
    limits(map, &mut report);
    surfaces(map, &mut report);
    tags(map, &mut report);
    movers(map, &Field::new(map), &mut report);
    if let Some(fault) = report.problems.iter().find(|p| p.weight == Weight::Error) {
        return Err(format!("{}: {}", fault.code, fault.message));
    }
    if finishes(map) {
        Ok(())
    } else {
        Err("the player cannot finish".to_owned())
    }
}

pub fn check_textures(map: &Map, stock: &[String]) -> Vec<Problem> {
    let mut report = Report::default();
    for skin in unknown_textures(map, stock) {
        report.error("texture", no_texture(skin), None);
    }
    first_few(report.problems)
}

pub fn no_texture(skin: &str) -> String {
    format!(
        "no texture called {skin}: not in the game and no {skin}.png in the level or in mapskin/"
    )
}

pub fn unknown_textures<'a>(map: &'a Map, stock: &[String]) -> Vec<&'a str> {
    let mut skins: BTreeSet<&str> = map.surfaces.iter().map(|s| s.skin.as_str()).collect();
    skins.extend(map.zones_of("mover").map(|z| z.skin.as_str()));
    skins.extend(map.mover_skins.values().flatten().map(String::as_str));
    let known = |skin: &str| {
        let own = format!("{skin}.png");
        skin.is_empty()
            || matches!(skin, "none" | "sky")
            || stock.iter().any(|s| s.eq_ignore_ascii_case(skin))
            || map.files.keys().any(|f| f.eq_ignore_ascii_case(&own))
    };
    skins.into_iter().filter(|skin| !known(skin)).collect()
}

fn files(map: &Map, report: &mut Report) {
    for Fault { file, line, reason } in &map.faults {
        match line {
            None => report.error("file", format!("{file}: {reason}"), None),
            Some(line) => report.warning(
                "script-line",
                format!("{file}:{line}: the loader drops this line: {reason}"),
                None,
            ),
        }
    }
    let has = |name: &str| map.files.keys().any(|f| f.eq_ignore_ascii_case(name));
    if !LIGHTMAPS.iter().any(|name| has(name)) {
        report.warning(
            "no-lightmap",
            format!("no {}: the level has no baked light", LIGHTMAPS[0]),
            None,
        );
    }
    if map.zones_of("mover").next().is_some() && !has(MOVER_DATA) {
        report.error(
            "missing-file",
            format!("movers are placed, but there is no {MOVER_DATA}"),
            None,
        );
    }
}

fn limits(map: &Map, report: &mut Report) {
    let sectors = map.zones.iter().filter(|z| z.is("zone", "vis")).count();
    if sectors > nxparse::content::OLD_VIS_MAX && sectors <= SECTORS_MAX {
        let boxes: Vec<_> = map
            .zones_of("zone")
            .filter(|z| z.kind == "vis")
            .map(|z| (z.min, z.max))
            .collect();
        if !nxparse::content::spaced(&boxes) {
            report.error(
                "limit",
                "Keep the vis boxes apart and give each at most 15 neighbours.".into(),
                None,
            );
        }
    }
    for (what, count, most) in [
        ("surfaces", map.surfaces.len(), SURFACES_MAX),
        ("rows in map.zone", map.zones.len(), ZONES_MAX),
        ("vis boxes", sectors, SECTORS_MAX),
    ] {
        if count > most {
            report.error(
                "limit",
                format!("{count} {what}. Nextural takes {most}"),
                None,
            );
        }
    }
    let far = |v: &Vec3| v.iter().any(|c| c.abs() > COORDINATE_MAX);
    if far(&map.mesh.min) || far(&map.mesh.max) {
        report.error(
            "limit",
            format!("the level reaches past {COORDINATE_MAX} units from the middle"),
            None,
        );
    }
}

fn surfaces(map: &Map, report: &mut Report) {
    let total = map.mesh.triangles.len();
    let mut uses = vec![0u32; total];
    for (i, s) in map.surfaces.iter().enumerate() {
        let end = s.first as usize + s.count as usize;
        if end > total {
            report.error(
                "surface-range",
                format!("surface {i} ({}) names triangles past the end", s.skin),
                None,
            );
            continue;
        }
        uses[s.first as usize..end].iter_mut().for_each(|n| *n += 1);
    }
    let place = |i: usize| Some(map.mesh.corners(i)[0].at);
    if let Some(i) = uses.iter().position(|&n| n == 0) {
        let count = uses.iter().filter(|&&n| n == 0).count();
        report.error(
            "uncovered",
            format!("{count} triangles belong to no surface: neither drawn nor solid"),
            place(i),
        );
    }
    if let Some(i) = uses.iter().position(|&n| n > 1) {
        let count = uses.iter().filter(|&&n| n > 1).count();
        report.error(
            "covered-twice",
            format!("{count} triangles belong to more than one surface"),
            place(i),
        );
    }
}

pub fn label(zone: &Zone) -> String {
    match zone.place {
        Some(place) => format!("{place} ({} {})", zone.spec, zone.kind),
        None => format!("{} ({} {})", zone.name, zone.spec, zone.kind),
    }
}

fn tags(map: &Map, report: &mut Report) {
    let heard: BTreeSet<i64> = map.zones.iter().map(|z| z.tag).collect();
    let sent: BTreeSet<i64> = map.zones.iter().map(|z| z.sends).collect();
    for zone in map.zones.iter().filter(|z| z.sends != 0) {
        if !heard.contains(&zone.sends) && !OWN_TAGS.contains(&zone.sends) {
            report.warning(
                "tag-unheard",
                format!(
                    "{} sends {}, and nothing has that tag",
                    label(zone),
                    zone.sends
                ),
                zone,
            );
        }
    }
    for zone in map.zones_of("zone") {
        if zone.sends == 0 && zone.kind.contains("trig") {
            report.warning(
                "trigger-loose",
                format!(
                    "{} has no dtag, so it opens every door near it, even a locked one. Give it the dtag {UNHEARD}, which nothing hears",
                    label(zone)
                ),
                zone,
            );
        }
    }
    let locked = |zone: &Zone| {
        let waits = zone.kind == "exitmap" || (zone.kind == "exitbutton" && zone.tag != 0);
        waits && (zone.tag == 0 || !sent.contains(&zone.tag))
    };
    let shut = map.exits().all(locked);
    for zone in map.exits().filter(|z| locked(z)) {
        report.add(
            if shut { Weight::Error } else { Weight::Warning },
            "exit-locked",
            if zone.tag == 0 {
                format!(
                    "{} has no tag. Give it a non-zero tag that something sends",
                    label(zone)
                )
            } else {
                format!(
                    "{} waits for tag {}, and nothing sends it",
                    label(zone),
                    zone.tag
                )
            },
            zone,
        );
    }
    let mut seen = BTreeSet::new();
    for zone in &map.zones {
        if !zone.link.is_empty() && !seen.contains(zone.link.as_str()) {
            report.warning(
                "link",
                format!(
                    "{} is linked to {}, which no earlier row has",
                    label(zone),
                    zone.link
                ),
                zone,
            );
        }
        seen.insert(zone.name.as_str());
    }
}

const IDLE: [(&str, &str, &str); 3] = [
    ("mover", "jumppad", "it is a solid plate and throws nobody"),
    (
        "mover",
        "boxmover",
        "without a link or an exarg of 1 it is only an unseen box",
    ),
    (
        "zone",
        "ladder",
        "nobody can climb it. Give the wall the texture ladderwall instead",
    ),
];

fn idle(map: &Map, report: &mut Report) {
    for zone in &map.zones {
        let stuck = zone.is("mover", "keepdoor") && zone.tag != 0;
        let moves = !zone.link.is_empty() || zone.number("exarg") == 1.0;
        let kind = IDLE
            .iter()
            .find(|k| zone.is(k.0, k.1) && !(k.1 == "boxmover" && moves))
            .map(|k| k.2);
        if let Some(what) = kind.or(stuck.then_some("with a tag it never opens")) {
            report.warning(
                "does-nothing",
                format!("{} does nothing in the game: {what}", label(zone)),
                zone,
            );
        }
    }
}

const KINDS: [(&str, &str); 6] = [
    ("actdeco", "cadaver plant"),
    (
        "actor",
        "activator alerttrig ambient ammo_bloop ammo_box ammo_flame ammo_grenade ammo_grenade3 \
          ammo_grenadebox ammo_mach ammo_pistol ammo_remote ammo_shell ammo_shell3 ammo_snipe \
          ammo_tripmine armor_high armor_low armor_med armorbonus ball basketball beachball \
          beast_bat beast_bigeye beast_biginsect beast_bloop beast_brainprime beast_brainsucker \
          beast_brainsuckerboss beast_brainsuckinv beast_brute beast_ceilturret beast_creep \
          beast_creepboss beast_creepsmall beast_deepmine beast_dino beast_dinoblue \
          beast_dinoshade beast_dinosmall beast_fembrute beast_femflame beast_femhoming \
          beast_feminvis beast_femlaunch beast_femmach beast_femrocket beast_femshot beast_fishy \
          beast_flamebot beast_flamebrute beast_floater beast_frogboss beast_globule \
          beast_greenbrute beast_gunbot beast_hollow beast_hunter beast_insect beast_invader \
          beast_jelly beast_jumpbrute beast_jumpbruteflame beast_jumpbruteinvis \
          beast_jumpbrutelaunch beast_jumpbrutemach beast_jumpbruteshot beast_largebloop \
          beast_launchbot beast_launchbrute beast_lizard beast_lizardred beast_minibloop \
          beast_minibrute beast_monsthand beast_monsthandleft beast_orbbot beast_plasmbot \
          beast_rocketbot beast_rocketslug beast_rocketslug_small beast_sawbot beast_shotbrute \
          beast_skull beast_smalleye beast_spiderbomb beast_spiderclimb beast_spiderfall \
          beast_splaser beast_turret beast_unclimb \
          beast_undead beast_wasp beast_waspbrute beast_waspnest beast_waterbeast beast_zombiecow \
          bouldx brainjar bubblegen candy coil conturret crate crategen craw decocam decodrill \
          dissmoke emptycrate endcam exitbutton exitmap explobarrel explocrate fakeflare \
          fakestart firebarrel firegen fish flagcounter flare food_burger food_sixpack food_soda \
          fountain fountsmoke gun_bloop gun_flame gun_launcher gun_pistol gun_railgun gun_remote \
          gun_shotgun gun_subgun gun_tool hardcrate heavyball hollowgen icecube item_outofexplo \
          jumpblob jumpexplo jumpnode jumpnode_autolink laser lensflare liftcall liftcon \
          lightning makebeast marker metronode molecule moveamb movesub numpad officechair oil \
          powerup_bucket powerup_damage powerup_sphere ptest qmark randen remact reset_item \
          reset_nogun reset_nogun_debug sbtn seccam setbgm smallglass smallpalm smokegen snowman \
          soccerball sparker spec_darkfog spec_sun start start_onfloor statue switch_1 switch_3 \
          switch_6 switch_7 switch_8 talkscript tallpalm targetball timed_trig toastcounter \
          toastcounter_silent toggle torchfire torchfirebig trashbag trashcrate trigball \
          trigcounter trigcounter_silent trigcrate trigexplo triggib trigquake trigsmoke \
          trigsound trigsoundrep tripmine wallcrack waterfall wgen xgen",
    ),
    (
        "item",
        "item_armor item_bluekey item_boot item_burger item_chocbar item_greenkey item_healthkit \
          item_heart item_nightvision item_redkey item_scuba item_sixpack item_soda item_vest",
    ),
    (
        "mover",
        "addmover airplank altmetro blendmover boxmover burger camview chromemover closedoor \
          conveyor deco decorock decotri decowood destpathvator destpathvator_stand \
          destpathvator_trig drill energydoor energydoor_hidden explowall fakemover fastdoor \
          glass grind harddeco harddeco_add harddeco_blend harddeco_fade hardglass jumppad \
          keepdoor keydoor_blue keydoor_green keydoor_red ladmov makevator maskdeco maskmover \
          metro pathbutton pathvator pathvator_backforth pathvator_deco pathvator_frame \
          pathvator_noloop pathvator_onframe pathvator_onsleep pathvator_togg pathvator_use \
          pathvator_useonce plantmover rocketmover rotate rotdoor subcar swingdoor telemonst \
          teleplay teleplay_silent teleport teleport_silent toggdeco trigdoor trigdoorstay \
          usedoor usedooronce usedoorstay usemover vator vator_backforth waterplank wooddoor",
    ),
    (
        "sharedeco",
        "barstool dmonitor extingusher ladder minicomp moviecam officebin post roadblock \
          skulltorch standtorch toilet trashcan vending vending2 vending3 vending_ammo vent \
          ventice ventrust",
    ),
    (
        "zone",
        "alertmonst ambientlight ambientsound antilight antiwater atrig atrig_multi balltrigger \
          caustics continue creepcounter doorhack exitzone flatwater fogwater ladder lava \
          lowammozone makething mirrorzone nograv nosoundzone nuke quakefx rain reactor redalert \
          removeall secret smokebox telezone telezone_monst telezone_monst_silent telezone_player \
          telezone_player_silent telezone_silent topfogwater topwater trig trig_multi vis water \
          zone zonedebris zoneexplo",
    ),
];

pub fn kinds<'a>(zones: impl IntoIterator<Item = &'a Zone>) -> Vec<Problem> {
    let mut report = Report::default();
    for zone in zones {
        let known = KINDS.iter().find(|k| k.0 == zone.spec);
        if known.is_none_or(|k| k.1.split(' ').any(|kind| kind == zone.kind)) {
            continue;
        }
        report.warning(
            "unknown-kind",
            format!(
                "{}: no level of the game has this kind and no document names it, so most likely nothing appears. Look at the spelling",
                label(zone)
            ),
            zone,
        );
    }
    for problem in &mut report.problems {
        "kind".clone_into(&mut problem.key);
    }
    report.problems
}

pub fn needs_path(kind: &str) -> bool {
    kind.contains("vator")
        || kind.contains("closedoor")
        || kind.contains("keydoor")
        || kind.contains("usedoor")
        || matches!(kind, "fastdoor" | "keepdoor")
}

fn movers(map: &Map, field: &Field, report: &mut Report) {
    for zone in map.zones_of("mover") {
        let Some(mover) = map.mover(&zone.name) else {
            report.error(
                "mover-mesh",
                format!("{} has no mesh in {MOVER_DATA}", label(zone)),
                zone,
            );
            continue;
        };
        let path = map.mover_path(&zone.name);
        if let Some(first) = path.and_then(|p| p.frames.first()) {
            let off = length(sub(first.at, zone.at));
            if off > 1.0 {
                report.warning(
                    "mover-path",
                    format!(
                        "the path of {} begins {off:.0} units from where the mover stands{}",
                        label(zone),
                        if zone.link.is_empty() {
                            ""
                        } else {
                            "; the path of a linked mover is measured from the mover it is linked to"
                        }
                    ),
                    zone,
                );
            }
        }
        if needs_path(&zone.kind) && path.is_none() {
            report.error(
                "mover-path",
                format!(
                    "{} has no path in {MOVER_PATHS}, so it cannot move",
                    label(zone)
                ),
                zone,
            );
        }
        if zone.kind.contains("door") && !zone.kind.contains("energy") {
            doorway(
                field,
                zone,
                placed_box(&mover.mesh, zone.at, zone.turn),
                report,
            );
        }
    }
}

fn doorway(field: &Field, zone: &Zone, (min, max): (Vec3, Vec3), report: &mut Report) {
    let [x, _, z] = [0, 1, 2].map(|i| f32::midpoint(min[i], max[i]));
    let layers: Vec<(f32, bool)> = field
        .heights(x, z)
        .into_iter()
        .map(|(y, i)| (y, field.triangles[i].normal[1] > 0.0))
        .collect();
    let gap = layers
        .windows(2)
        .filter(|w| w[0].1 && !w[1].1 && w[0].0 < max[1] && w[1].0 > min[1])
        .map(|w| (w[0].0, w[1].0 - w[0].0))
        .filter(|gap| gap.1 > 1.0)
        .max_by(|a, b| a.1.total_cmp(&b.1));
    let Some((floor, height)) = gap else {
        return;
    };
    let eye = [x, floor + 0.5 * height.min(max[1] - floor), z];
    let across = if max[0] - min[0] > max[2] - min[2] {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 0.0, 1.0]
    };
    let sides = [across, across.map(|v| -v)].map(|way| field.free(eye, way, 512.0));
    let width = sides[0] + sides[1];
    if height < CROUCH {
        report.warning(
            "door-low",
            format!(
                "the opening of {} is {height:.0} high; the player needs {CROUCH:.0} crouched and {STAND:.0} standing",
                label(zone)
            ),
            zone,
        );
    }
    if width < 2.0 * RADIUS {
        report.warning(
            "door-narrow",
            format!(
                "the opening of {} is {width:.0} wide; the player needs {:.0}",
                label(zone),
                2.0 * RADIUS
            ),
            zone,
        );
    }
}

fn play(map: &Map, report: &mut Report) {
    let mut walk = Walk::explored(map);
    crate::jump::check(map, &walk, report);
    let mut starts = map.zones.iter().filter(|z| z.is("actor", "start"));
    let Some(start) = starts.next() else {
        report.error("no-start", "no actor of type start".to_owned(), None);
        return;
    };
    if let Some(second) = starts.next() {
        report.warning(
            "two-starts",
            "more than one start: the game uses the first".to_owned(),
            second,
        );
    }
    let Some(node) = walk.start else {
        report.error(
            "start-blocked",
            format!(
                "the player does not fit at the start: he needs a floor below, {:.0} on every side and {CROUCH:.0} above",
                RADIUS
            ),
            start,
        );
        things(map, &walk, false, report);
        return;
    };
    let roof = walk.nodes[node].roof - walk.nodes[node].y;
    let buried = walk.field.free(start.at, [0.0, -1.0, 0.0], 100_000.0) >= 100_000.0;
    if buried || start.at[1] > walk.nodes[node].roof {
        report.error(
            "start-blocked",
            "the start is outside the level or inside a wall".to_owned(),
            start,
        );
        things(map, &walk, false, report);
        return;
    }
    if roof < STAND {
        report.warning(
            "start-low",
            format!("{roof:.0} free above the start; standing needs {STAND:.0}"),
            start,
        );
    }
    leaks(&walk, &Field::sealed(map), report);
    let mut exits = map.exits().peekable();
    if exits.peek().is_none() {
        report.warning(
            "no-exit",
            "no exitbutton, exitmap or exitzone: the level cannot be finished".to_owned(),
            None,
        );
    }
    let lost: Vec<&Zone> = exits
        .filter(|e| e.kind != "exitmap" && !walk.cost_to(e).is_finite())
        .collect();
    things(map, &walk, true, report);
    let ends: Vec<String> = lost.iter().map(|e| way_ends(&walk, e)).collect();
    progress(map, &mut walk, node, report);
    let several = map.exits().nth(1).is_some();
    if several && !lost.is_empty() {
        walk.explore(
            map,
            node,
            &Rule {
                leap: SPRINT,
                ..Rule::default()
            },
        );
    }
    for (exit, end) in lost.into_iter().zip(ends) {
        let sprint = if several {
            walk.cost_to(exit).is_finite()
        } else {
            report.sprint
        };
        if sprint {
            report.warning(
                "exit-unreachable",
                format!("the player gets to {} only with a sprint", label(exit)),
                exit,
            );
        } else {
            report.error(
                "exit-unreachable",
                format!(
                    "the player cannot get from the start to {}{end}",
                    label(exit)
                ),
                exit,
            );
        }
    }
}

fn way_ends(walk: &Walk, exit: &Zone) -> String {
    if let Some(told) = walk.missing_step(&walk.around(exit)) {
        return format!(". {told}");
    }
    let gap = |i: usize| {
        let way = sub(walk.at(i), exit.at);
        way[0].hypot(way[2]) + 4.0 * way[1].abs()
    };
    let near = walk.reached().min_by(|&a, &b| gap(a).total_cmp(&gap(b)));
    near.map_or(String::new(), |i| {
        let at = walk.at(i).map(|v| v.round() as i64);
        format!(". The nearest floor he gets to is {at:?}")
    })
}

pub fn pickup(kind: &str) -> bool {
    ["item_", "gun_", "ammo_", "food_", "armor", "powerup_"]
        .iter()
        .any(|p| kind.starts_with(p))
}

fn things(map: &Map, walk: &Walk, started: bool, report: &mut Report) {
    for zone in map.zones.iter().filter(|z| z.thing()) {
        let beast = zone.kind.starts_with("beast_");
        if !beast && !pickup(&zone.kind) {
            continue;
        }
        if walk.field.free(zone.at, [0.0, -1.0, 0.0], 100_000.0) >= 100_000.0 {
            report.warning(
                "thing-outside",
                format!(
                    "{} has no floor below it: it is outside the rooms or inside something solid",
                    label(zone)
                ),
                zone,
            );
        } else if started && pickup(&zone.kind) && !walk.reaches(zone.at) {
            report.warning(
                "thing-unreachable",
                format!("the player cannot walk to {}", label(zone)),
                zone,
            );
        }
    }
}

fn leaks(walk: &Walk, sealed: &Field, report: &mut Report) {
    let reached: Vec<usize> = walk.reached().collect();
    let every = reached.len() / SAMPLES + 1;
    let far = length([
        walk.field.max[0] - walk.field.min[0],
        walk.field.max[1] - walk.field.min[1],
        walk.field.max[2] - walk.field.min[2],
    ]) + 256.0;
    let mut open = 0;
    let mut first: Option<(Vec3, Vec3)> = None;
    for &node in reached.iter().step_by(every) {
        let foot = walk.at(node);
        let eye = [foot[0], foot[1] + CROUCH * 0.8, foot[2]];
        for x in -1..=1 {
            for y in -1..=1 {
                for z in -1..=1 {
                    if (x, y, z) == (0, 0, 0) {
                        continue;
                    }
                    let way = [x as f32 + 0.013, y as f32 + 0.017, z as f32 + 0.011];
                    let way = way.map(|v| v / length(way));
                    let to = [0, 1, 2].map(|a| eye[a] + way[a] * far);
                    let through = |side: f32| {
                        let aside = [way[2] * side, side, -way[0] * side];
                        sealed.ray(add(eye, aside), add(to, aside)).is_none()
                    };
                    if through(0.0) && through(BODY) && through(-BODY) {
                        open += 1;
                        first.get_or_insert((eye, way));
                    }
                }
            }
        }
    }
    if let Some((eye, way)) = first {
        report.warning(
            "hole",
            format!(
                "the level is not closed: {open} of {} test rays leave it; from here one goes out along {}",
                reached.len().div_ceil(every) * 26,
                way.map(crate::decimal).join(" ")
            ),
            Some(eye),
        );
    }
    let pits: Vec<Vec3> = reached
        .iter()
        .filter(|&&i| walk.nodes[i].roof.is_finite())
        .filter_map(|&i| walk.pit(sealed, i))
        .collect();
    if let Some(&at) = pits.first() {
        report.warning(
            "no-floor",
            format!(
                "the player can fall out of the level: no floor beside {} spots",
                pits.len()
            ),
            Some(at),
        );
    }
}
