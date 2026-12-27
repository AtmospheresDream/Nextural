use super::Kind;
use core::ffi::CStr;

pub(super) struct Key {
    pub section: &'static CStr,
    pub name: &'static CStr,
    pub storage: Option<&'static CStr>,
    pub places: usize,
    pub about: &'static str,
    pub class: Option<&'static CStr>,
    pub preset: i32,
    pub field: usize,
    pub kind: Kind,
    pub min: f64,
    pub max: f64,
    pub default: f64,
}

const PRESETS: [(&CStr, i32); 7] = [
    (c"skill.visitor", 0),
    (c"skill.pushover", 1),
    (c"skill.warrior", 2),
    (c"skill.dominator", 3),
    (c"skill.subjugator", 4),
    (c"skill.maxed", 5),
    (c"skill.not_that_maxed", 7),
];

type Skill = (
    &'static CStr,
    &'static CStr,
    Kind,
    f64,
    f64,
    [f64; 7],
    &'static str,
);
const SKILLS: [Skill; 10] = [
    (
        c"stateRatio",
        c"skill.state_ratio",
        Kind::Float,
        1.0,
        5.0,
        [1.0, 2.0, 2.0, 2.0, 3.0, 5.0, 5.0],
        "Multiplier for monster AI timing",
    ),
    (
        c"autoRespawn",
        c"skill.auto_respawn",
        Kind::Bool,
        0.0,
        1.0,
        [0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0],
        "Let dead monsters respawn",
    ),
    (
        c"maxCreep",
        c"skill.max_creep",
        Kind::Int,
        32.0,
        270.0,
        [32.0, 64.0, 180.0, 200.0, 230.0, 270.0, 270.0],
        "Maximum number of creeps a creep boss can spawn",
    ),
    (
        c"burnDamage",
        c"skill.burn_damage",
        Kind::Float,
        0.3,
        0.6,
        [0.3, 0.3, 0.3, 0.3, 0.3, 0.6, 0.6],
        "Multiplier for burn damage to the player",
    ),
    (
        c"noItemDrop",
        c"skill.no_item_drop",
        Kind::Bool,
        0.0,
        1.0,
        [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        "Stop monsters dropping items",
    ),
    (
        c"playerHurt",
        c"skill.player_hurt",
        Kind::Float,
        0.5,
        1.3,
        [0.5, 0.8, 1.0, 1.0, 1.0, 1.3, 1.3],
        "Multiplier for damage the player takes",
    ),
    (
        c"playerDmg",
        c"skill.player_dmg",
        Kind::Float,
        0.0,
        100.0,
        [1.25, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
        "Multiplier for damage the player deals",
    ),
    (
        c"bossHealthRatio",
        c"skill.boss_health_ratio",
        Kind::Float,
        0.6,
        1.5,
        [0.6, 0.8, 1.0, 1.0, 1.2, 1.5, 1.5],
        "Multiplier for the starting health of bosses",
    ),
    (
        c"bossSkill",
        c"skill.boss_skill",
        Kind::Int,
        0.0,
        10.0,
        [0.0, 0.0, 0.0, 0.0, 1.0, 10.0, 10.0],
        "AI level of the bosses",
    ),
    (
        c"runAndGun",
        c"skill.run_and_gun",
        Kind::Bool,
        0.0,
        1.0,
        [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        "Let the player fire while sprinting",
    ),
];

const BEASTS: [(&CStr, &CStr, f64, bool); 73] = [
    (c"beast_brute", c"xBrute", 170.0, false),
    (c"beast_minibrute", c"xBruteMini", 380.0, false),
    (c"beast_greenbrute", c"xBruteGreen", 190.0, false),
    (c"beast_shotbrute", c"xBruteShot", 250.0, false),
    (c"beast_launchbrute", c"xBruteLaunch", 250.0, false),
    (c"beast_flamebrute", c"xBruteFlame", 230.0, false),
    (c"beast_fembrute", c"xFemBrute", 150.0, false),
    (c"beast_femmach", c"xFemMach", 150.0, false),
    (c"beast_femrocket", c"xFemRocket", 230.0, false),
    (c"beast_femhoming", c"xFemHoming", 150.0, false),
    (c"beast_femflame", c"xFemFlame", 150.0, false),
    (c"beast_feminvis", c"xFemInvis", 150.0, false),
    (c"beast_femshot", c"xFemShot", 260.0, false),
    (c"beast_femlaunch", c"xFemLaunch", 230.0, false),
    (c"beast_jumpbrute", c"xJumpBrute", 250.0, false),
    (c"beast_jumpbruteinvis", c"xJumpBruteInvis", 250.0, false),
    (c"beast_jumpbrutemach", c"xJumpBruteMach", 250.0, false),
    (c"beast_jumpbrutelaunch", c"xJumpBruteLaunch", 230.0, false),
    (c"beast_jumpbruteshot", c"xJumpBruteShot", 260.0, false),
    (c"beast_jumpbruteflame", c"xJumpBruteFlame", 260.0, false),
    (c"beast_sawbot", c"xSawBot", 110.0, false),
    (c"beast_gunbot", c"xGunBot", 120.0, false),
    (c"beast_flamebot", c"xFlameBot", 150.0, false),
    (c"beast_rocketbot", c"xRocketBot", 250.0, false),
    (c"beast_launchbot", c"xLaunchBot", 300.0, false),
    (c"beast_plasmbot", c"xPlasmBot", 120.0, false),
    (c"beast_orbbot", c"xOrbBot", 360.0, false),
    (c"beast_skull", c"xSkullBot", 190.0, false),
    (c"beast_wasp", c"xWasp", 13.0, false),
    (c"beast_waspnest", c"xWaspNest", 500.0, false),
    (c"beast_invader", c"xInvader", 280.0, false),
    (c"beast_dino", c"xDinoJump", 490.0, false),
    (c"beast_dinosmall", c"xDinoSmall", 130.0, false),
    (c"beast_dinoblue", c"xDinoBlue", 340.0, false),
    (c"beast_dinoshade", c"xDinoShade", 490.0, false),
    (c"beast_bloop", c"xBloop", 1100.0, false),
    (c"beast_minibloop", c"xMiniBloop", 490.0, false),
    (c"beast_rocketslug", c"xRocketSlug", 1900.0, false),
    (c"beast_rocketslug_small", c"xRocketSlugSmall", 700.0, false),
    (c"beast_floater", c"xFloater", 2300.0, false),
    (c"beast_bigeye", c"xBigEye", 800.0, false),
    (c"beast_smalleye", c"xSmallEye", 150.0, false),
    (c"beast_lizard", c"xLizard", 380.0, false),
    (c"beast_lizardred", c"xLizardRed", 380.0, false),
    (c"beast_insect", c"xInsect", 150.0, false),
    (c"beast_biginsect", c"xBigInsect", 900.0, false),
    (c"beast_monsthand", c"xMonstHand", 350.0, false),
    (c"beast_monsthandleft", c"xMonstHandLeft", 350.0, false),
    (c"beast_creep", c"xSuperCreep", 70.0, false),
    (c"beast_creepboss", c"xSuperCreep", 70.0, false),
    (c"beast_splaser", c"xSpLaser", 100.0, false),
    (c"beast_hunter", c"xHunter", 13000.0, true),
    (c"beast_frogboss", c"xFrogBoss", 3300.0, true),
    (c"beast_brainsucker", c"xBrainSucker", 2900.0, false),
    (c"beast_brainsuckinv", c"xBrainSucker", 2900.0, false),
    (c"beast_brainprime", c"xBrainPrime", 13500.0, true),
    (c"beast_brainsuckerboss", c"xBrainSuckerBoss", 5170.0, true),
    (c"beast_undead", c"xUndead", 300.0, false),
    (c"beast_unclimb", c"xUndead", 300.0, false),
    (c"beast_hollow", c"xHollow", 60.0, false),
    (c"beast_spiderbomb", c"xSpiderBomb", 220.0, false),
    (c"beast_spiderclimb", c"xSpiderBomb", 220.0, false),
    (c"beast_spiderfall", c"xSpiderBomb", 220.0, false),
    (c"beast_turret", c"xTurret", 90.0, false),
    (c"beast_ceilturret", c"xCeilTurret", 90.0, false),
    (c"beast_fishy", c"xShark", 190.0, false),
    (c"beast_jelly", c"xJelly", 190.0, false),
    (c"beast_deepmine", c"xDeepMine", 100.0, false),
    (c"beast_globule", c"xGlobule", 93.0, false),
    (c"beast_bat", c"xDevilBat", 190.0, false),
    (c"beast_waspbrute", c"xWaspBrute", 5950.0, false),
    (c"beast_largebloop", c"xLargeBloop", 11500.0, true),
    (c"beast_zombiecow", c"xZombieCow", 1700.0, false),
];

pub(super) fn boss(section: &str) -> bool {
    BEASTS
        .iter()
        .any(|(name, _, _, scaled)| *scaled && name.to_bytes() == section.as_bytes())
}

pub(super) fn key(index: usize) -> Option<Key> {
    let mut key = Key {
        section: c"player",
        name: c"jump_speed",
        storage: Some(c"player.jump_speed"),
        places: 0,
        about: "Upward speed of both jumps",
        class: None,
        preset: -1,
        field: 0,
        kind: Kind::Float,
        min: 0.0,
        max: 25.0,
        default: 13.5,
    };
    if index == 0 {
        return Some(key);
    }
    let index = index.checked_sub(1)?;
    let profile = index.checked_div(SKILLS.len())?;
    if let Some(&(section, preset)) = PRESETS.get(profile) {
        let field = index.checked_rem(SKILLS.len())?;
        let &(name, storage, kind, min, max, defaults, about) = SKILLS.get(field)?;
        let default = *defaults.get(profile)?;
        return Some(Key {
            section,
            name,
            storage: Some(storage),
            about,
            places: 0,
            class: None,
            preset,
            field,
            kind,
            min,
            max,
            default,
        });
    }
    let index = index.checked_sub(PRESETS.len().checked_mul(SKILLS.len())?)?;
    if let Some(&(section, class, hp, _)) = BEASTS.get(index) {
        key.section = section;
        key.class = Some(class);
        key.name = c"health";
        key.storage = Some(c"ent.hp_max");
        key.about = "Starting health of this monster";
        key.default = hp;
        key.min = 1.0;
        key.max = 100000.0;
    } else if index == BEASTS.len() {
        key.section = c"beast_brute";
        key.class = Some(c"xBrute");
        key.name = c"damage";
        key.storage = Some(c"ent.base_damage");
        key.about = "Damage of each brute shot before difficulty";
        key.default = 31.0;
        key.max = 90.0;
    } else {
        let offset = index.checked_sub(BEASTS.len())?.checked_sub(1)?;
        let &(section, name, kind, min, max, default, places, about) =
            super::numbers::NUMBERS.get(offset)?;
        return Some(Key {
            section,
            name,
            kind,
            min,
            max,
            default,
            places,
            about,
            storage: None,
            ..key
        });
    }
    Some(key)
}
