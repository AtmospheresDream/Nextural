# Gameplay-data overrides

Build 17658549 exposes 145 keys. In modded mode, `mods/schema.txt` lists each available `section.key`, its type, inclusive minimum and maximum, and its vanilla default. The loader uses verified address-table entries for globals and actor fields. A missing or failed dependency disables the affected keys. Menu-only and vanilla modes do not apply overrides.

## Files and resolution

```ini
[player]
jump_speed = 15

[skill.dominator]
bossHealthRatio = 1.2
playerDmg *= 0.8

[beast_brute]
health *= 1.5
damage = 35
```

Use UTF-8 with an optional BOM, LF or CRLF, and `#` comments. Each mod may list up to 16 files of at most 256 KiB and 10,000 lines each. Section names fit 48 bytes. An unknown section, unknown key or malformed line gives a warning and is skipped. The mod stays active.

Global mods contribute in load order. The mod of the active campaign comes last, wherever it stands in the list, so its values win. Within a mod, manifest file order and then line order apply. For every numeric key, `=` replaces the current operand and `*=` multiplies it. Inputs must be finite decimals. Integer assignments must be integral and each integer product rounds toward zero. Boolean keys accept only `= 0` or `= 1`. Clamp once after merging. If that changes the value, warn with the mod, the file and the line that wrote it last. Multiple mods setting the same key appear in `conflicts.log`. The file, ordering and conflict rules carry over from the previous spec. V1 changes the starting operand and write moment according to the lifetime of each field.

## Player

| Key | Type | Unit | Vanilla | Clamp | Apply | Restore |
|-|-|-|-:|-|-|-|
| `player.jump_speed` | f32 | world units/step | 13.5 | 0–18 | `map.load_begin` pre, including slot loads | At the next map entry restore the original word before applying that map’s mods. |

## Difficulty

A column and row together specify a full key. For example, column `dominator` and row `bossSkill` give `skill.dominator.bossSkill`. Column headings are the exact v1 section suffixes and the numbers in parentheses are game IDs. ID 7 displays as “Not that MAXED”. ID 6 has no named section. All seven sections use the same ten storage rows, selected by the read-only `game.skill` ID.

| Key in `[skill.<preset>]` | Storage row | Schema type | Unit | Clamp | `visitor` (0) | `pushover` (1) | `warrior` (2) | `dominator` (3) | `subjugator` (4) | `maxed` (5) | `not_that_maxed` (7) |
|-|-|-|-|-|-:|-:|-:|-:|-:|-:|-:|
| `stateRatio` | `skill.state_ratio` | f32 | AI timing multiplier | 1–5 | 1 | 2 | 2 | 2 | 3 | 5 | 5 |
| `autoRespawn` | `skill.auto_respawn` | bool | switch | 0–1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 |
| `maxCreep` | `skill.max_creep` | i32 | creeps | 32–270 | 32 | 64 | 180 | 200 | 230 | 270 | 270 |
| `burnDamage` | `skill.burn_damage` | f32 | damage multiplier | 0.3–0.6 | 0.3 | 0.3 | 0.3 | 0.3 | 0.3 | 0.6 | 0.6 |
| `noItemDrop` | `skill.no_item_drop` | bool | switch | 0–1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| `playerHurt` | `skill.player_hurt` | f32 | incoming damage multiplier | 0.5–1.3 | 0.5 | 0.8 | 1 | 1 | 1 | 1.3 | 1.3 |
| `playerDmg` | `skill.player_dmg` | f32 | outgoing damage multiplier | 0–100 | 1.25 | 1 | 1 | 1 | 1 | 1 | 1 |
| `bossHealthRatio` | `skill.boss_health_ratio` | f32 | starting HP multiplier | 0.6–1.5 | 0.6 | 0.8 | 1 | 1 | 1.2 | 1.5 | 1.5 |
| `bossSkill` | `skill.boss_skill` | i32 | AI level | 0–10 | 0 | 0 | 0 | 0 | 1 | 10 | 10 |
| `runAndGun` | `skill.run_and_gun` | bool | switch | 0–1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |

**Apply and restore for every difficulty key.** On an ordinary `map.load_begin` pre-call, use the profile for the selected ID before the first placement. Keep the unmodified baseline and last write for each owned field and map. When the game has selected a new preset, discard ownership of the old preset. Otherwise undo the preceding map’s writes before resolving the new map. Preserve intervening game changes to unowned fields, including the `RUNANDGUN` toggle. For the same ID, compare current bits with the last write before restoring. An observed preset change starts a new baseline even if values coincide. Build 17658549 exposes the selected ID and field values. A same-ID reselection that leaves every observed bit unchanged has no distinct signal in the address table. Resolve `*=` from that baseline once per map.

On slot load the saved block replaces the old one **after** `map.load_begin`. Drop outgoing ownership when the block is replaced. At nested `map.load_end` **pre**, use the restored ID. The saved block is already effective for a matching mod profile. For a changed override, or a saved override that must be removed, use the slot’s unmodified baseline and ownership if recorded. For a stock slot, its restored values supply the baseline. A modded slot without baseline metadata cannot recover a pre-mod custom value from a resolved number. Preserve it rather than multiplying it again or guessing. Leave unowned saved fields alone. V1 stores the ten fields’ baseline and ownership in `slotN.gdb` beside the redirected save, bound to its build and save timestamp. A legacy `.mod` sidecar identifies a modded slot when its baseline record is missing. A corrupt or out-of-range baseline preserves the saved field. An imported numbered save without loader sidecars is treated as stock. Unidentified direct loads preserve the restored scalars. The restore window is after saved actors have been rebuilt and before map-start scripts. Changes here affect subsequent uses or fresh actors. They do not revise saved HP, copied AI timing or saved creep counts.

## Monster health

Each key below has schema type `f32`, unit HP, and clamp **1–100000**. The runtime class is the name after the compiler’s `class ` prefix. Some placement keys share that name.

**Apply for every row.** Resolve the listed key on a successful, fresh `ent.spawned` **post-call** before publishing the spawn event. Apply only a configured key to a live beast whose finite, positive current HP still equals its starting HP. Write the resolved value once to both `ent.hp_max` and `ent.hp`. This preserves negative-HP placements and class-authored spawn exceptions. Use the per-instance starting HP as the operand for `*=`. For the five entries marked **B**, the constructor already applied the active `bossHealthRatio`. An absolute assignment specifies final HP. A multiplier scales that already-adjusted HP once.

**Restore for every row.** New actors get their own constructor values. Dropping the key on the next map requires no write to an old actor. Keep the saved pair on slot restore, including damage and death. Never walk the rebuilt list to reinitialize HP. `ent.add` goes through the same detour as `ent.spawned`.

| Full key | Runtime class | Vanilla starting HP |
|-|-|-:|
| `beast_brute.health` | `xBrute` | 170 |
| `beast_minibrute.health` | `xBruteMini` | 380 |
| `beast_greenbrute.health` | `xBruteGreen` | 190 |
| `beast_shotbrute.health` | `xBruteShot` | 250 |
| `beast_launchbrute.health` | `xBruteLaunch` | 250 |
| `beast_flamebrute.health` | `xBruteFlame` | 230 |
| `beast_fembrute.health` | `xFemBrute` | 150 |
| `beast_femmach.health` | `xFemMach` | 150 |
| `beast_femrocket.health` | `xFemRocket` | 230 |
| `beast_femhoming.health` | `xFemHoming` | 150 |
| `beast_femflame.health` | `xFemFlame` | 150 |
| `beast_feminvis.health` | `xFemInvis` | 150 |
| `beast_femshot.health` | `xFemShot` | 260 |
| `beast_femlaunch.health` | `xFemLaunch` | 230 |
| `beast_jumpbrute.health` | `xJumpBrute` | 250 |
| `beast_jumpbruteinvis.health` | `xJumpBruteInvis` | 250 |
| `beast_jumpbrutemach.health` | `xJumpBruteMach` | 250 |
| `beast_jumpbrutelaunch.health` | `xJumpBruteLaunch` | 230 |
| `beast_jumpbruteshot.health` | `xJumpBruteShot` | 260 |
| `beast_jumpbruteflame.health` | `xJumpBruteFlame` | 260 |
| `beast_sawbot.health` | `xSawBot` | 110 |
| `beast_gunbot.health` | `xGunBot` | 120 |
| `beast_flamebot.health` | `xFlameBot` | 150 |
| `beast_rocketbot.health` | `xRocketBot` | 250 |
| `beast_launchbot.health` | `xLaunchBot` | 300 |
| `beast_plasmbot.health` | `xPlasmBot` | 120 |
| `beast_orbbot.health` | `xOrbBot` | 360 |
| `beast_skull.health` | `xSkullBot` | 190 |
| `beast_wasp.health` | `xWasp` | 13 |
| `beast_waspnest.health` | `xWaspNest` | 500 |
| `beast_invader.health` | `xInvader` | 280 |
| `beast_dino.health` | `xDinoJump` | 490 |
| `beast_dinosmall.health` | `xDinoSmall` | 130 |
| `beast_dinoblue.health` | `xDinoBlue` | 340 |
| `beast_dinoshade.health` | `xDinoShade` | 490 |
| `beast_bloop.health` | `xBloop` | 1100 |
| `beast_minibloop.health` | `xMiniBloop` | 490 |
| `beast_rocketslug.health` | `xRocketSlug` | 1900 |
| `beast_rocketslug_small.health` | `xRocketSlugSmall` | 700 |
| `beast_floater.health` | `xFloater` | 2300 |
| `beast_bigeye.health` | `xBigEye` | 800 |
| `beast_smalleye.health` | `xSmallEye` | 150 |
| `beast_lizard.health` | `xLizard` | 380 |
| `beast_lizardred.health` | `xLizardRed` | 380 |
| `beast_insect.health` | `xInsect` | 150 |
| `beast_biginsect.health` | `xBigInsect` | 900 |
| `beast_monsthand.health` | `xMonstHand` | 350 |
| `beast_monsthandleft.health` | `xMonstHandLeft` | 350 |
| `beast_creep.health` | `xSuperCreep` | 70 |
| `beast_creepboss.health` | `xSuperCreep` | 70 |
| `beast_splaser.health` | `xSpLaser` | 100 |
| `beast_hunter.health` | `xHunter` | 13000 × B |
| `beast_frogboss.health` | `xFrogBoss` | 3300 × B |
| `beast_brainsucker.health` | `xBrainSucker` | 2900 |
| `beast_brainsuckinv.health` | `xBrainSucker` | 2900 |
| `beast_brainprime.health` | `xBrainPrime` | 13500 × B |
| `beast_brainsuckerboss.health` | `xBrainSuckerBoss` | 5170 × B |
| `beast_undead.health` | `xUndead` | 300 |
| `beast_unclimb.health` | `xUndead` | 300 |
| `beast_hollow.health` | `xHollow` | 60 |
| `beast_spiderbomb.health` | `xSpiderBomb` | 220 |
| `beast_spiderclimb.health` | `xSpiderBomb` | 220 |
| `beast_spiderfall.health` | `xSpiderBomb` | 220 |
| `beast_turret.health` | `xTurret` | 90 |
| `beast_ceilturret.health` | `xCeilTurret` | 90 |
| `beast_fishy.health` | `xShark` | 190 |
| `beast_jelly.health` | `xJelly` | 190 |
| `beast_deepmine.health` | `xDeepMine` | 100 |
| `beast_globule.health` | `xGlobule` | 93 |
| `beast_bat.health` | `xDevilBat` | 190 |
| `beast_waspbrute.health` | `xWaspBrute` | 5950 |
| `beast_largebloop.health` | `xLargeBloop` | 11500 × B |
| `beast_zombiecow.health` | `xZombieCow` | 1700 |

For map placements, use the beast factory’s resolved placement string at add entry. This distinguishes the two creeps, the two brain-sucker spellings with the same class, the undead pair, and all three spider placements. A high-skill substitution uses the resulting beast’s key. For other fresh adds, match an unambiguous runtime class, or an exact type supplied by the creator. Skip an ambiguous variant if the source name is unavailable. The same fallback applies if the factory or placement-string row fails verification.

Bracket the original `save.loaded` call on the main thread, including direct loads that bypass `save.before_load`. Clear its restore state on success and on every early return. Suppress HP and damage initialization until the nested `map.load_end` entry. The saved actor reader bypasses ordinary add, and at that boundary all saved actors are registered. Enable fresh-add handling for map-start scripts once the restored difficulty profile is ready.

## Other verified instance value

| Key | Storage row | Type | Unit | Vanilla | Clamp | Apply | Restore |
|-|-|-|-:|-:|-|-|-|
| `beast_brute.damage` | `ent.base_damage` | f32 | base damage points per brute projectile | 31 | 0–90 | Fresh live `xBrute`, `ent.spawned` post, before its first attack | The next fresh brute starts at 31. Keep the saved actor’s value on load. |

The brute's hit handler can adjust damage for its target. Multiplication uses the fresh brute's base damage.

## Not supported in v1

- `player.run_speed` and `player.gravity_speed` use state-dependent acceleration and shared constants.
- `beast_brute.speed` and `beast_brute.drops` come from class behaviour. Other beast attacks lack a verified, independent damage field for the requested effect.
- `gun_shotgun.damage` and `gun_shotgun.clip` use firing and reload code. Live projectile damage and loaded-round counts have per-instance or inventory lifetimes.
- `item_healthkit.amount` and other item, ammo, armour and food grants use pickup code. Inventory initialization or slot restoration can replace ammo limits and power-up durations.
- Difficulty identity, display name and placement flag are coupled. The game exposes one active record and ID 6 has no named preset.
