# Gameplay-data overrides

Build 17658549 supports 411 keys. The seven difficulty presets have 70 settings between them. You can set starting health for 73 monsters and shot damage for the ordinary brute. The other 267 keys cover weapons, ammunition, pick-ups and the player.

In modded mode, `mods/schema.txt` lists each available `section.key`, what it changes, its type, inclusive limits and stock value. Vanilla and menu-only modes leave the game alone.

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

Each mod may list up to 16 files. Use UTF-8 with an optional BOM, LF or CRLF, and `#` comments. Section and key names take up to 48 bytes each.

- The loader warns and skips a file over 256 KiB or 10,000 lines, or one with invalid UTF-8 or a zero byte.
- It warns and skips unknown sections, unknown keys and malformed lines. The mod stays active.

Apply global mods in load order, then the active campaign's mod so its values win. Within a mod, follow manifest file order, then line order. `conflicts.log` lists keys set by multiple mods.

- For finite decimals, `=` replaces the current value and `*=` multiplies it. Skip products that overflow.
- Integer assignments must be whole numbers. Round each integer product towards zero.
- Booleans accept only `= 0` or `= 1`.
- Clamp once after merging. If the value changes, warn with the last writer's mod, file and line.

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

**Ordinary map entry.** At `map.load_begin` pre, apply the selected profile before the first placement. For each field the loader writes, keep its original bits (baseline) and last write for that map.

- A change of preset ID discards ownership and starts a new baseline, even if the values match.
- With the same ID, undo a previous write only if the bits still match it. Preserve game changes, including the `RUNANDGUN` toggle. Build 17658549 exposes only the ID and field values. Reselecting the same ID without changing any bits is undetectable.
- Apply `*=` once per map from that baseline.

**Slot load.** The saved block replaces the old one after `map.load_begin`. Discard outgoing ownership. At nested `map.load_end` pre, use the restored ID. The game has rebuilt saved actors but has yet to run map-start scripts. Changes affect later uses and fresh actors. Saved HP, copied AI timing and saved creep counts stay intact.

V1 records baseline and ownership for all ten fields in `slotN.gdb` beside the redirected save. The record must match the build, save timestamp and preset.

- A matching override is already in effect. For changed or removed overrides, use the recorded baseline if the field still matches the last write. Otherwise use the game's changed value. Leave unowned fields alone unless a new override applies.
- A numbered save without loader sidecars counts as stock, even if imported. Use its restored values as the baseline.
- Without a baseline record, either a legacy `.mod` or a `.mst` marks a modded slot. The resolved number cannot recover a custom baseline. Keep the saved value to avoid multiplying twice.
- Preserve restored fields on unidentified direct loads and for corrupt or out-of-range baselines.

## Monster health

Each key below has schema type `f32`, unit HP, and clamp **1–100000**. The runtime class is the name after the compiler’s `class ` prefix. Some placement keys share that name.

**Apply for every row.** Resolve the listed key on a successful, fresh `ent.spawned` **post-call** before publishing the spawn event. Apply only a configured key to a live beast whose finite, positive current HP still equals its starting HP. Write the resolved value once to both `ent.hp_max` and `ent.hp`. This preserves negative-HP placements and class-authored spawn exceptions. Use the per-instance starting HP as the operand for `*=`. For the five entries marked **B**, the constructor already applied the active `bossHealthRatio`. An absolute assignment specifies final HP. A multiplier scales that already-adjusted HP once.

**Restore for every row.** New actors get their own constructor values. Dropping the key on the next map requires no write to an old actor. Keep the saved pair on slot restore, including damage and death. Never walk the rebuilt list to reinitialise HP. `ent.add` goes through the same detour as `ent.spawned`.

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

Bracket the original `save.loaded` call on the main thread, including direct loads that bypass `save.before_load`. Clear its restore state on success and on every early return. Suppress HP and damage initialisation until the nested `map.load_end` entry. The saved actor reader bypasses ordinary add, and at that boundary all saved actors are registered. Enable fresh-add handling for map-start scripts once the restored difficulty profile is ready.

## Ordinary brute damage

| Key | Storage row | Type | Unit | Vanilla | Clamp | Apply | Restore |
|-|-|-|-:|-:|-|-|-|
| `beast_brute.damage` | `ent.base_damage` | f32 | base damage points per brute projectile | 31 | 0–90 | Fresh live `xBrute`, `ent.spawned` post, before its first attack | The next fresh brute starts at 31. Keep the saved actor’s value on load. |

The brute's hit handler can adjust damage for its target. Multiplication uses the fresh brute's base damage.

## Weapons, items and the player

Use whole numbers for `i32`. For `f32` you can also use a decimal point. Health, armour and damage are in points. Weapon damage is per hit before difficulty or power-ups. A shot's life is in points. It can lose several in one step.

A step is 1/60 of a second. Distances are in units and player speeds in units per step. Shot speeds are in units per movement pass. A shot can make several passes in one step, even as it leaves the gun. Spread is the full angle in radians, about 0.017 for one degree. A single width applies both sideways and vertically unless the table gives a separate vertical spread.

At the start of every map, including a load from a save, the loader starts with the game's values. Each `*=` multiplies the stock value or the result left by earlier changes. The new numbers apply to shots fired from then on. The recorded scenes behind the title screen keep the game's numbers. In co-op a guest's hit on a monster counts for at most 10,000 points. Players need the same mods. A different order is allowed unless it changes the result. See [load order](net.md#load-order). Without a mod that sets a key, nothing changes.

A save keeps the rounds in the gun, reserves and remaining charge. It never stores the mod's rules. The game does save item maxima with the inventory, so the loader restores the current limits on load. A smaller magazine does not empty an overfull gun.

A saved reload resumes where it left off. If the new time to move rounds into the gun has already passed, the reload can finish without adding any. Reload again. If the transfer happens twice, the second only tops up the gun. A reload can start only when the wait after the last shot is over. The loader sets several timings together so `reload` covers the whole wait until you can fire and `fuse` covers the whole wait until a grenade goes off on its own.

`loaded` only counts when you first take a gun. The loader reduces it to `magazine` if necessary. It warns only if a mod explicitly set `loaded` too high.

`ammo_max` only stops ordinary pick-ups. The game checks your reserve before adding the whole amount. With 99 shells and a limit of 100, a pick-up of 20 leaves 119. Loaded shells do not count. A new gun can bypass the check and the ammo box ignores it. Reserves still stop at 999.

### Multitool

| Key | What changes | Type | Stock | Limits |
|---|---|---|---:|---:|
| `gun_tool.damage` | Damage per swing | f32 | 25 | 1–1000 |
| `gun_tool.wait` | Steps until the next swing | i32 | 20 | 1–120 |
| `gun_tool.reach` | Reach of a swing in units | f32 | 160 | 40–320 |
| `gun_tool.spread` | Sideways spread of a swing | f32 | 0.03 | 0–0.3 |
| `gun_tool.spread_vertical` | Vertical spread of a swing | f32 | 0.05 | 0–0.3 |
| `gun_tool.throw_damage` | Damage each time the thrown pickaxe hits | f32 | 48 | 1–1000 |
| `gun_tool.throw_wait` | Steps until the next throw, longer if the pickaxe is still out | i32 | 33 | 1–120 |
| `gun_tool.throw_speed` | Speed of the pickaxe as it leaves your hand | f32 | 64 | 8–96 |
| `gun_tool.throw_spread` | Spread of a throw in both directions | f32 | 0.01 | 0–0.3 |
| `gun_tool.throw_return_speed` | Speed of the returning pickaxe | f32 | 24 | 8–48 |
| `gun_tool.throw_catch_range` | How close the pickaxe must come for you to catch it, in units | f32 | 128 | 64–256 |
| `gun_tool.throw_recall_delay` | Steps before you can press again to recall the pickaxe | i32 | 11 | 2–61 |
| `gun_tool.throw_push` | Fraction of the pickaxe's speed passed on to the target | f32 | 0.35 | 0–0.7 |
| `gun_tool.throw_damage_kept` | Fraction of damage the pickaxe keeps after each direct hit | f32 | 0.5 | 0–1 |

### Pugon Pistol

| Key | What changes | Type | Stock | Limits |
|---|---|---|---:|---:|
| `gun_pistol.damage` | Damage per plasma ball | f32 | 39 | 1–1000 |
| `gun_pistol.wait` | Steps until the next shot | i32 | 9 | 1–120 |
| `gun_pistol.speed` | Speed of plasma balls while you hold fire | f32 | 37 | 8–90 |
| `gun_pistol.first_speed` | Speed of the first plasma ball each time you press fire | f32 | 70 | 8–90 |
| `gun_pistol.spread` | Spread while you hold fire | f32 | 0.019 | 0–0.3 |
| `gun_pistol.first_spread` | Spread of the first plasma ball each time you press fire | f32 | 0.001 | 0–0.3 |
| `gun_pistol.magazine` | Rounds in a full magazine | i32 | 20 | 1–127 |
| `gun_pistol.loaded` | Rounds in the pistol when you first take it | i32 | 15 | 1–127 |
| `gun_pistol.reload` | Steps from pressing reload until you can fire again | i32 | 103 | 5–139 |
| `gun_pistol.ammo` | Rounds added to your reserve when you pick up a pistol | i32 | 20 | 1–150 |
| `gun_pistol.ammo_max` | Ordinary pick-ups stop at this many pistol rounds in reserve | i32 | 150 | 1–999 |
| `gun_pistol.life` | Life of a plasma ball in points | f32 | 500 | 9–1000 |
| `gun_pistol.push` | Horizontal push from a plasma ball | f32 | 5 | 0–10 |
| `gun_pistol.shield_wait` | Steps until you can fire again after placing a shield | i32 | 10 | 1–120 |
| `gun_pistol.shield_reach` | How far ahead you can place a shield, in units | f32 | 150 | 32–256 |
| `gun_pistol.shield_health` | Starting health of a shield | f32 | 350000 | 11–500000 |

The first shot uses `first_speed` and `first_spread`. Hold fire for the ordinary speed and spread. Placing a shield costs no rounds.

### KGST Destroyer (shotgun)

| Key | What changes | Type | Stock | Limits |
|---|---|---|---:|---:|
| `gun_shotgun.damage` | Damage of each pellet | f32 | 9 | 1–1000 |
| `gun_shotgun.pellets` | Pellets in a single shot | i32 | 13 | 1–60 |
| `gun_shotgun.double_pellets` | Total pellets when you fire both barrels | i32 | 26 | 1–60 |
| `gun_shotgun.wait` | Steps after each single shot before you can fire again or start pumping | i32 | 15 | 1–120 |
| `gun_shotgun.double_wait` | Steps after a double shot before you start pumping | i32 | 35 | 1–120 |
| `gun_shotgun.pump` | Steps to pump after two single shots, a double shot or a reload | i32 | 51 | 1–120 |
| `gun_shotgun.magazine` | Shells in a full magazine | i32 | 12 | 2–127 |
| `gun_shotgun.loaded` | Shells in the shotgun when you first take it | i32 | 12 | 1–127 |
| `gun_shotgun.ammo` | Shells added to your reserve by either gun_shotgun or ammo_shell | i32 | 20 | 1–100 |
| `gun_shotgun.ammo_max` | Ordinary pick-ups stop at this many shells in reserve | i32 | 100 | 1–999 |
| `gun_shotgun.reload_rate` | Frames of the reload animation played per step | f32 | 0.8 | 0.25–1 |
| `gun_shotgun.reload_shells` | Shells loaded at a time if two fit and you have two in reserve | i32 | 2 | 1–2 |
| `gun_shotgun.double_minimum` | Shells you need in the gun to fire both barrels | i32 | 2 | 2–127 |
| `gun_shotgun.spread` | Sideways spread of a single shot | f32 | 0.038 | 0–0.3 |
| `gun_shotgun.spread_vertical` | Vertical spread of a single shot | f32 | 0.028 | 0–0.3 |
| `gun_shotgun.double_spread` | Sideways spread of a double shot | f32 | 0.096 | 0–0.3 |
| `gun_shotgun.double_spread_vertical` | Vertical spread of a double shot | f32 | 0.085 | 0–0.3 |
| `gun_shotgun.first_angle` | Sideways angle of the first single shot | f32 | 0.013 | -0.1–0.1 |
| `gun_shotgun.second_angle` | Sideways angle of the second single shot | f32 | -0.013 | -0.1–0.1 |
| `gun_shotgun.speed` | Pellet speed before the random increase | f32 | 300 | 50–400 |
| `gun_shotgun.random_speed` | Maximum random increase in pellet speed | f32 | 50 | 0–100 |
| `gun_shotgun.double_push` | Horizontal push per pellet in a double shot | f32 | 1.6 | 0–4 |
| `gun_shotgun.lift` | Upward push per pellet in either firing mode | f32 | 0.45 | 0–2 |

Both barrels use the same damage per pellet. One pellet can hurt the same monster more than once, also without a mod. A double shot of 26 pellets with 9 damage should do 234. At ten distances from 100 to 700 units it did 180 to 504 to a brute. Slower pellets do this more: with `speed` at 200 and `random_speed` at 0, one double did almost five times its damage at 260 units. Try a new `speed` at several distances. After two single shots or one double, the last wait finishes before the pump starts. A double costs two shells. If `double_minimum` exceeds the magazine size, a full magazine only gives single shots. With no spread at all the two barrels still point a little apart. `first_angle` and `second_angle` are what sets that.

The shotgun loads shells in batches. Raise `reload_rate` to load faster. If only one shell fits or only one remains in reserve, the gun loads one.

### Submachine Gun

| Key | What changes | Type | Stock | Limits |
|---|---|---|---:|---:|
| `gun_subgun.damage` | Damage per round, doubled on the first shot each time you press fire | f32 | 19 | 1–1000 |
| `gun_subgun.wait` | Steps until the next shot | i32 | 4 | 1–120 |
| `gun_subgun.speed` | Speed of a round fired without aiming | f32 | 300 | 50–450 |
| `gun_subgun.aim_speed` | Speed of a round fired while aiming | f32 | 900 | 50–900 |
| `gun_subgun.spread` | Spread when firing without aiming | f32 | 0.036 | 0–0.3 |
| `gun_subgun.aim_spread` | Spread when aiming | f32 | 0.009 | 0–0.3 |
| `gun_subgun.first_spread` | Spread of the first shot each time you press fire, aimed or unaimed | f32 | 0.001 | 0–0.3 |
| `gun_subgun.magazine` | Rounds in a full magazine | i32 | 50 | 1–127 |
| `gun_subgun.loaded` | Rounds in the submachine gun when you first take it | i32 | 50 | 1–127 |
| `gun_subgun.reload` | Steps from pressing reload until you can fire again | i32 | 103 | 5–139 |
| `gun_subgun.ammo` | Rounds added to your reserve when you pick up a submachine gun | i32 | 30 | 1–500 |
| `gun_subgun.ammo_max` | Ordinary pick-ups stop at this many submachine gun rounds in reserve | i32 | 500 | 1–999 |
| `gun_subgun.life` | Life of a submachine gun round in points | f32 | 300 | 9–600 |
| `gun_subgun.lift` | Upward push per round | f32 | 0.5 | 0–2 |

The first round gets double damage and uses `first_spread` even when you aim.

### Remote TNT

| Key | What changes | Type | Stock | Limits |
|---|---|---|---:|---:|
| `gun_remote.damage` | Damage per TNT blast | f32 | 370 | 1–1000 |
| `gun_remote.radius` | Radius of a TNT blast in units | f32 | 512 | 32–1024 |
| `gun_remote.wait` | Steps you must wait after throwing TNT | i32 | 20 | 1–120 |
| `gun_remote.trigger_wait` | Steps you must wait after using the detonator | i32 | 30 | 1–120 |
| `gun_remote.trigger_fuse` | Steps from pressing the detonator until the TNT goes off | i32 | 8 | 1–119 |
| `gun_remote.speed` | Speed of thrown TNT | f32 | 28 | 5–50 |
| `gun_remote.lift` | Extra upward speed when you throw TNT | f32 | 3 | 0–4 |
| `gun_remote.gravity` | Downward pull on TNT per pass | f32 | 0.125 | 0–0.5 |
| `gun_remote.push` | How hard a TNT blast pushes | f32 | 5 | 0–12 |
| `gun_remote.ammo_max` | Ordinary pick-ups stop at this many TNT charges in reserve | i32 | 50 | 1–999 |

Throwing costs one charge. The detonator costs nothing.

### Salad Launcher

| Key | What changes | Type | Stock | Limits |
|---|---|---|---:|---:|
| `gun_launcher.damage` | Damage per grenade or rocket | f32 | 170 | 1–1000 |
| `gun_launcher.wait` | Steps until the next grenade or rocket | i32 | 39 | 1–120 |
| `gun_launcher.speed` | Speed of a grenade at launch | f32 | 20 | 5–45 |
| `gun_launcher.rocket_speed` | Speed of a rocket at launch | f32 | 45 | 5–90 |
| `gun_launcher.radius` | Blast radius of your grenades in units | f32 | 560 | 32–1024 |
| `gun_launcher.rocket_radius` | Blast radius of rockets in units | f32 | 390 | 32–1024 |
| `gun_launcher.monster_radius` | Blast radius of anybody else's grenades in units | f32 | 390 | 32–1024 |
| `gun_launcher.magazine` | Grenades in a full magazine | i32 | 6 | 6–127 |
| `gun_launcher.reload` | Steps from pressing reload until you can fire again | i32 | 103 | 5–139 |
| `gun_launcher.ammo` | Grenades added to your reserve by either gun_launcher or ammo_grenade | i32 | 6 | 1–50 |
| `gun_launcher.ammo_max` | Ordinary pick-ups stop at this many grenades in reserve | i32 | 50 | 1–999 |
| `gun_launcher.fuse` | Steps until a grenade goes off if it hits nothing | i32 | 238 | 18–770 |
| `gun_launcher.gravity` | Downward pull on a grenade per pass | f32 | 0.04125 | 0–0.2 |
| `gun_launcher.rocket_gravity` | Downward pull on a rocket each time it moves | f32 | 0.05 | 0–0.25 |
| `gun_launcher.rocket_lift` | Extra upward speed of a rocket at launch | f32 | 0.5 | 0–4 |
| `gun_launcher.rocket_life` | Life of a rocket in points | f32 | 1000 | 6–1000 |
| `gun_launcher.push` | How hard any grenade blast pushes | f32 | 5 | 0–12 |
| `gun_launcher.rocket_push` | How hard a rocket blast pushes | f32 | 5 | 0–12 |
| `gun_launcher.direct_push` | Horizontal push when a grenade hits a monster directly | f32 | 50 | 0–60 |
| `gun_launcher.direct_damage` | Extra damage on a direct grenade hit against monsters within direct_health | f32 | 1000 | 1–1000 |
| `gun_launcher.direct_health` | Monsters with at most this much starting health take extra direct damage | f32 | 500 | 1–1000 |

The launcher comes with six grenades loaded even if you increase the magazine size. The second fire launches a rocket. Contact can shorten the grenade fuse. A direct hit also deals the extra damage if the monster’s current health is negative.

### Flamethrower

| Key | What changes | Type | Stock | Limits |
|---|---|---|---:|---:|
| `gun_flame.damage` | Damage per flame hit | f32 | 4 | 1–1000 |
| `gun_flame.wait` | Steps between bursts of flame | i32 | 1 | 1–20 |
| `gun_flame.speed` | Speed of a flame | f32 | 38 | 5–65 |
| `gun_flame.spread` | Spread of the stream while you hold fire | f32 | 0.033 | 0–0.3 |
| `gun_flame.first_spread` | Spread when you first press fire | f32 | 0.001 | 0–0.3 |
| `gun_flame.magazine` | Fuel in a full tank | i32 | 20 | 16–127 |
| `gun_flame.loaded` | Fuel in the tank when you first take the flamethrower | i32 | 20 | 1–127 |
| `gun_flame.reload` | Steps from pressing reload until you can fire again | i32 | 103 | 5–139 |
| `gun_flame.ammo` | Fuel added to your reserve when you pick up a flamethrower | i32 | 60 | 1–150 |
| `gun_flame.ammo_max` | Ordinary pick-ups stop at this much fuel in reserve | i32 | 150 | 1–999 |
| `gun_flame.bomb_damage` | Bomb damage, counted twice with more than 5 fuel | f32 | 20 | 1–250 |
| `gun_flame.bomb_wait` | Steps you must wait after firing a bomb | i32 | 40 | 1–120 |
| `gun_flame.bomb_speed` | Speed of a bomb at launch | f32 | 45 | 5–90 |
| `gun_flame.bomb_gravity` | Downward pull on a bomb each time it moves | f32 | 0.38 | 0–1 |
| `gun_flame.bomb_radius` | Blast radius in units with at least 10 fuel | f32 | 700 | 32–1024 |
| `gun_flame.bomb_small_radius` | Blast radius in units with less than 10 fuel | f32 | 500 | 32–1024 |
| `gun_flame.bomb_push` | How hard either size of bomb pushes | f32 | 5 | 0–12 |
| `gun_flame.bomb_bonus` | Extra bomb damage with more than 10 fuel | f32 | 50 | 1–250 |
| `gun_flame.bomb_extra` | Further bomb damage with more than 15 fuel | f32 | 100 | 1–250 |
| `gun_flame.fade` | Fraction of the original flame lost each time it fades | f32 | 0.02 | 0.01–0.1 |
| `gun_flame.push` | Fraction of the flame's horizontal speed passed on to the target | f32 | 0.0063 | 0–0.03 |

Pressing fire costs one fuel. While you hold it, a burst costs fuel only if it falls on every twentieth step of the game, so with a longer `wait` many bursts are free. A bomb uses the whole tank. With stock damage, 1–5 fuel gives 20 damage, 6–10 gives 40, 11–15 gives 90 and 16 or more gives 190. The larger blast starts at 10 fuel. Some very tough monsters need more than a full tank for it.

### Bloop Gun

| Key | What changes | Type | Stock | Limits |
|---|---|---|---:|---:|
| `gun_bloop.damage` | Damage per hit from the stream | f32 | 29 | 1–1000 |
| `gun_bloop.big_damage` | Direct damage from a large shot before multipliers | f32 | 250 | 1–1000 |
| `gun_bloop.big_blast_damage` | Blast damage from a large shot before multipliers | f32 | 512 | 1–1000 |
| `gun_bloop.big_radius` | Blast radius of a large shot in units | f32 | 360 | 32–1024 |
| `gun_bloop.big_wait` | Steps you must wait after a large shot | i32 | 56 | 1–120 |
| `gun_bloop.speed` | Speed of a stream shot before the random increase | f32 | 80 | 10–130 |
| `gun_bloop.random_speed` | Maximum random increase in stream shot speed | f32 | 30 | 0–50 |
| `gun_bloop.big_speed` | Speed of a large shot | f32 | 128 | 16–200 |
| `gun_bloop.spread` | Initial spread of the stream | f32 | 0.03 | 0–0.3 |
| `gun_bloop.cost` | Charge spent on pressing fire and every tenth game step while held | i32 | 1 | 1–127 |
| `gun_bloop.big_cost` | Charge spent per large shot, down to zero | i32 | 20 | 1–127 |
| `gun_bloop.ammo` | Charge added to your reserve when you pick up a Bloop Gun | i32 | 50 | 1–200 |
| `gun_bloop.ammo_max` | Ordinary pick-ups stop at this much charge in reserve | i32 | 200 | 1–999 |
| `gun_bloop.big_children` | Chain shots from the blast of a large shot | i32 | 5 | 1–10 |
| `gun_bloop.big_child_damage` | Damage per chain shot | f32 | 51 | 1–150 |
| `gun_bloop.big_push` | Horizontal push from a direct hit by a large shot | f32 | 25 | 0–40 |
| `gun_bloop.big_lift` | Upward push from a direct hit by a large shot | f32 | 6 | 0–12 |
| `gun_bloop.big_blast_push` | How hard the blast of a large shot pushes | f32 | 7 | 0–12 |
| `gun_bloop.push` | Horizontal push from a stream hit | f32 | 0.15 | 0–1 |
| `gun_bloop.life` | Life of a stream shot in points | f32 | 50 | 10–150 |

The large shot can hit directly and then explode. The blast also sends out chain shots.

### Trip mine

| Key | What changes | Type | Stock | Limits |
|---|---|---|---:|---:|
| `ammo_tripmine.damage` | Damage per mine, unaffected by difficulty | f32 | 250 | 1–1000 |
| `ammo_tripmine.radius` | Blast radius of the shot the mine fires, in units | f32 | 512 | 32–1024 |
| `ammo_tripmine.wait` | Steps you must wait after placing a mine | i32 | 29 | 1–120 |
| `ammo_tripmine.beam` | Maximum beam length in units | f32 | 2048 | 128–4096 |
| `ammo_tripmine.arm_time` | Steps for a mine you place to arm if you stay clear | i32 | 100 | 91–300 |
| `ammo_tripmine.clearance` | Horizontal distance you must keep from the mine for it to arm, in units | f32 | 128 | 32–256 |
| `ammo_tripmine.speed` | Speed of the shot the mine fires | f32 | 96 | 16–128 |
| `ammo_tripmine.cost` | Mines spent per successful placement, down to zero | i32 | 1 | 1–127 |
| `ammo_tripmine.ammo_max` | Ordinary pick-ups stop at this many mines in reserve | i32 | 30 | 1–999 |
| `ammo_tripmine.health` | Starting health of a mine | f32 | 25 | 1–100 |
| `ammo_tripmine.push` | How hard the blast from the mine's shot pushes | f32 | 9 | 0–15 |
| `ammo_tripmine.player_factor` | Fraction of damage you take if the shot hits you directly | f32 | 0.375 | 0–1 |

The countdown waits while somebody stands close to the mine or something moves in its beam. A mine without an owner uses a separate countdown of 25 steps.

### Kick

| Key | What changes | Type | Stock | Limits |
|---|---|---|---:|---:|
| `kick.damage` | Damage per kick | f32 | 55 | 1–1000 |
| `kick.wait` | Steps until the next kick | i32 | 30 | 1–120 |
| `kick.reach` | Reach of a kick in units | f32 | 192 | 48–384 |
| `kick.push` | Horizontal push from a kick | f32 | 15 | 0–30 |
| `kick.lift` | Upward push from a kick | f32 | 5 | 0–10 |
| `kick.boost_push` | Horizontal push from a kick with the Damage power-up | f32 | 60 | 0–60 |
| `kick.boost_lift` | Upward push from a kick with the Damage power-up | f32 | 16 | 0–24 |
| `kick.self_lift` | Upward speed a kick can give you when you are outside water | f32 | 9 | 0–15 |
| `kick.item_push` | Fraction of kick speed passed on to loose items and TNT pick-ups | f32 | 0.2 | 0–1 |
| `kick.item_lift` | Upward speed of kicked items and TNT pick-ups | f32 | 6 | 0–15 |

The stronger kick needs more than ten steps left on the Damage power-up. An ordinary brute loses only one health to a kick, whatever `kick.damage` says.

### Explosions

| Key | What changes | Type | Stock | Limits |
|---|---|---|---:|---:|
| `blast.self_damage_max` | Most damage your own blast can do to you before difficulty applies | f32 | 50 | 0–100 |
| `blast.self_health_min` | Least health your own blast leaves you before difficulty applies | f32 | 10 | 0–100 |
| `blast.outer_factor` | Fraction of damage and push from halfway out to the edge of a blast | f32 | 0.5 | 0–1 |
| `blast.push` | Push multiplier throughout a blast | f32 | 5 | 0–10 |

Walls block a blast. The inner half of the radius gets full damage and push. Difficulty can still change the damage you take from your own blast.

### Ammunition

| Key | What changes | Type | Stock | Limits |
|---|---|---|---:|---:|
| `gun_shotgun_low.ammo` | Shells added to your reserve by this shotgun | i32 | 10 | 1–100 |
| `gun_launcher_low.ammo` | Grenades added to your reserve by this launcher | i32 | 7 | 1–50 |
| `ammo_pistol.amount` | Pistol rounds added to your reserve per pick-up | i32 | 20 | 1–150 |
| `ammo_mach.amount` | Submachine gun rounds added to your reserve per pick-up | i32 | 50 | 1–500 |
| `ammo_remote.amount` | TNT charges added to your reserve per pick-up | i32 | 5 | 1–50 |
| `ammo_grenade3.amount` | Grenades added to your reserve per pick-up | i32 | 1 | 1–50 |
| `ammo_grenadebox.amount` | Grenades added to your reserve per box of grenades | i32 | 8 | 1–50 |
| `ammo_flame.amount` | Fuel added to your reserve per pick-up | i32 | 20 | 1–150 |
| `ammo_bloop.amount` | Charge added to your reserve per pick-up | i32 | 20 | 1–200 |

For `ammo_shell` use `gun_shotgun.ammo`. For `ammo_grenade` use `gun_launcher.ammo`. The smaller `ammo_shell3` still gives three shells.

### Ammo box

| Key | What changes | Type | Stock | Limits |
|---|---|---|---:|---:|
| `ammo_box.pistol_and_fuel` | Starting amount of both pistol rounds and fuel in a box | i32 | 30 | 1–150 |
| `ammo_box.bullets` | Submachine gun rounds in a box | i32 | 60 | 1–500 |
| `ammo_box.remote` | TNT charges in a box before bonuses | i32 | 5 | 1–50 |
| `ammo_box.mines` | Trip mines in a box and extra grenades if you have no railgun | i32 | 3 | 1–30 |
| `ammo_box.charge` | Charge in a box if you have the Bloop Gun | i32 | 20 | 1–200 |
| `ammo_box.no_bloop_grenades` | Grenades before bonuses if you have no Bloop Gun | i32 | 13 | 1–50 |
| `ammo_box.no_flame_remote` | TNT charges before bonuses if you have no flamethrower | i32 | 6 | 1–50 |
| `ammo_box.no_subgun_grenades` | Extra grenades if you have no submachine gun | i32 | 5 | 1–10 |
| `ammo_box.no_subgun_remote` | Extra TNT charges if you have no submachine gun | i32 | 1 | 1–5 |
| `ammo_box.no_launcher_shells` | Extra shells if you have no launcher | i32 | 5 | 1–10 |
| `ammo_box.no_launcher_remote` | Extra TNT charges if you have no launcher | i32 | 1 | 1–5 |
| `ammo_box.no_shotgun_pistol` | Pistol rounds in place of the usual amount if you have no shotgun | i32 | 45 | 1–100 |
| `ammo_box.no_shotgun_remote` | Extra TNT charges if you have no shotgun | i32 | 1 | 1–5 |
| `ammo_box.no_pistol_shells` | Extra shells if you have no pistol | i32 | 5 | 1–10 |
| `ammo_box.no_pistol_remote` | Extra TNT charges if you have no pistol | i32 | 1 | 1–5 |

The box unlocks Remote TNT and normally gives you trip mines. It adjusts its contents for the guns you own. With every ordinary gun and stock settings you get 30 pistol rounds, 10 shells, 60 submachine gun rounds, 5 TNT charges, 13 grenades, 40 fuel, 3 mines and 20 charge. The missing railgun adds the mine count to grenades and 10 to fuel.

Without the flamethrower the box starts with 15 shells. It then checks for the submachine gun, launcher, shotgun and pistol in that order. Each missing gun loses its own ammunition before the box adds its bonuses. A missing pistol can put shells back even without a shotgun. Some game modes restrict the contents.

### Armour

| Key | What changes | Type | Stock | Limits |
|---|---|---|---:|---:|
| `armor_low.amount` | Armour gained from light armour if you have less than this amount | i32 | 100 | 1–127 |
| `armor_med.amount` | Armour gained from medium armour if you have less than this amount | i32 | 200 | 1–999 |
| `armor_high.amount` | Armour gained from heavy armour if you have less than this amount | i32 | 300 | 1–999 |
| `armorbonus.amount` | Armour gained regardless of how much you already have | f32 | 25 | 1–500 |

Each suit adds its full amount. With 99 armour you can take light armour for another 100 and reach 199.

### Food and health

| Key | What changes | Type | Stock | Limits |
|---|---|---|---:|---:|
| `food.health_below` | Health must be below this to take a soda, burger or sixpack | f32 | 200 | 1–999 |
| `food_soda.amount` | Health gained from a soda, including all five numbered varieties | i32 | 20 | 1–127 |
| `food_burger.amount` | Health gained from a burger | i32 | 30 | 1–127 |
| `food_sixpack.amount` | Health gained from a sixpack | i32 | 120 | 1–127 |
| `candy.amount` | Health gained from candy | f32 | 25 | 1–500 |
| `item_hp.amount` | Health gained from a health pick-up | f32 | 20 | 1–500 |
| `item_heart.amount` | Health gained from a heart | i32 | 500 | 1–999 |
| `item_heart.health_below` | Health must be below this to take a heart | f32 | 300 | 1–999 |
| `item_chocbar.amount` | Health gained from a Zamek Bar | i32 | 200 | 1–999 |
| `item_chocbar.health_below` | Health must be below this to take a Zamek Bar | f32 | 900 | 1–999 |
| `item_healthkit.amount` | First aid charge added per kit | i32 | 100 | 1–127 |
| `item_healthkit.charge_max` | Kits stay put once you have this much first aid charge | i32 | 300 | 1–999 |
| `item_healthkit.heal_to` | Health you can reach with enough first aid charge | i32 | 200 | 1–999 |
| `item_healthkit.wait` | Steps you must wait after using first aid | i32 | 5 | 1–60 |

The game checks `health_below` before adding the whole amount. A first aid kit gives charge for later use. You can use it even if you have too little charge to reach `heal_to`.

### Power-ups and equipment

| Key | What changes | Type | Stock | Limits |
|---|---|---|---:|---:|
| `powerup_sphere.health` | Minimum health after taking SuperCharge | f32 | 900 | 1–999 |
| `powerup_sphere.armor` | Minimum armour after taking SuperCharge | f32 | 600 | 1–999 |
| `powerup_damage.time` | Steps the Damage power-up lasts | i32 | 2500 | 11–30000 |
| `powerup_damage.factor` | Damage multiplier that replaces the difficulty multiplier while active | f32 | 8 | 1–8 |
| `powerup_bucket.time` | Steps you stay invisible after taking the Bucket | i32 | 2500 | 11–30000 |
| `item_boot.charge` | Charge in a full set of protective boots | i32 | 4500 | 1–30000 |
| `item_scuba.charge` | Charge in a full scuba mask | i32 | 10000 | 1–30000 |
| `item_nightvision.charge` | Charge in a full set of night vision goggles | i32 | 5000 | 1–30000 |

You can take another Bucket or Damage power-up when ten steps or fewer remain. Equipment pick-ups refill the charge. Trip mines ignore the Damage power-up. The game warns you at 300 steps before a power-up ends, so a shorter one ends without a warning.

### Player movement

| Key | What changes | Type | Stock | Limits |
|---|---|---|---:|---:|
| `player.walk_speed` | Steady walking speed with normal ground friction | f32 | 14.95 | 1.16–28.75 |
| `player.crouch_speed` | Steady speed when crouching with normal ground friction | f32 | 7.245 | 0.58–14.95 |
| `player.sprint_factor` | How much harder you push when sprinting | f32 | 1.8 | 1–3 |
| `player.use_reach` | How far Use reaches from eye level, in units | f32 | 180 | 32–360 |
| `player.slide_time` | Steps a slide lasts | i32 | 60 | 1–120 |
| `player.slide_push` | Initial push when you slide | f32 | 32 | 1–48 |
| `player.slide_kick_wait` | Steps from the end of a slide until you can kick | i32 | 50 | 1–120 |
| `player.carry_factor` | Multiplier on movement input while carrying certain objects | f32 | 0.7 | 0.1–1 |
| `player.mud_factor` | Multiplier on movement input in mud | f32 | 0.5 | 0.1–1 |
| `player.ground_keep` | Fraction of horizontal speed kept each step on normal ground | f32 | 0.92 | 0.5–0.99 |
| `player.ice_keep` | Fraction of horizontal speed kept each step on ice | f32 | 0.97 | 0.5–0.999 |
| `player.knockback_keep` | Fraction of knockback kept each step in the air | f32 | 0.99 | 0–0.999 |
| `player.knockback_ground_keep` | Fraction of knockback kept each step on the ground | f32 | 0.97 | 0–0.999 |

Walking and crouching speeds assume the stock `ground_keep` of 0.92. At another value *k*, multiply them by *k* / (1 − *k*) / 11.5. The game limits horizontal speed to 30 units per step. You cannot use objects while sprinting.

### Jumping and falling

| Key | What changes | Type | Stock | Limits |
|---|---|---|---:|---:|
| `player.jump_speed` | Upward speed of both jumps | f32 | 13.5 | 0–25 |
| `player.gravity` | Downward speed gained per step | f32 | 0.6 | 0.1–2 |
| `player.air_control` | Multiplier on your movement input in the air | f32 | 0.435 | 0–1 |
| `player.double_jump_window` | You need the power-up and fewer than this many steps in the air to jump again | i32 | 30 | 1–120 |
| `player.late_gravity` | Extra downward speed gained per step from your 30th step in the air | f32 | 0.1 | 0–0.5 |
| `player.jetpack_fuel` | Fuel in a full jetpack | i32 | 100 | 1–1000 |
| `player.jetpack_speed` | The jetpack adds thrust below this upward speed | f32 | 6 | 0.5–20 |
| `player.air_keep` | Fraction of horizontal speed kept each step before step 30 in the air | f32 | 0.98 | 0–0.999 |
| `player.late_air_keep` | Fraction of horizontal speed kept per step from step 30 in the air and in water | f32 | 0.99 | 0–0.999 |
| `player.fall_damage` | Health lost on a hard landing, ignoring armour | f32 | 10 | 0–200 |
| `player.fall_damage_speed` | Downward speed at which a landing costs health | f32 | 55 | 1–61 |
| `player.fall_health_min` | Least health a hard landing can leave you | f32 | 20 | 1–200 |
| `player.fall_grace` | Steps at map start when ordinary falls cannot hurt you | i32 | 20 | 0–127 |

The jetpack spends or regains one fuel per step. Holding thrust still costs fuel at the speed threshold.

A hard landing normally needs more than ten steps of falling. Very fast or long falls can bypass protection, including the Damage power-up. Set `fall_damage` to 0 to prevent health loss on landing.

### Water and ladders

| Key | What changes | Type | Stock | Limits |
|---|---|---|---:|---:|
| `player.ladder_speed` | Speed climbing up or down a ladder | f32 | 6 | 1–12 |
| `player.ladder_sprint_speed` | Speed climbing up or down a ladder while sprinting | f32 | 11 | 1–16 |
| `player.ladder_side_speed` | Sideways speed on a ladder | f32 | 3 | 1–8 |
| `player.ladder_side_sprint_speed` | Sideways speed on a ladder while sprinting | f32 | 8 | 1–12 |
| `player.ladder_jump_speed` | Upward speed when you jump off a ladder | f32 | 9 | 1–20 |
| `player.ladder_jump_forward` | Forward speed when you jump off a ladder | f32 | 11 | 1–20 |
| `player.swim_push` | Speed gained per step while wading or swimming | f32 | 0.66 | 0.1–2 |
| `player.swim_up` | Upward speed gained per step while you hold jump in water | f32 | 0.75 | 0.1–2 |
| `player.swim_down` | Downward speed gained per step while diving | f32 | 0.95 | 0.1–2 |
| `player.swim_exit_speed` | Upward speed as you leave water | f32 | 18 | 1–30 |
| `player.water_keep` | Fraction of swimming speed kept each step before you move | f32 | 0.93 | 0.5–0.99 |
| `player.lava_exit_speed` | Upward speed as you leave lava | f32 | 15 | 1–30 |
| `player.air_time` | Steps of air underwater before the first drowning interval starts | i32 | 700 | 121–10000 |
| `player.drown_damage` | Damage per drowning hit before protection, with armour restored afterwards | f32 | 5 | 0–100 |
| `player.drown_interval` | Steps between drowning checks once you run out of air | i32 | 50 | 1–127 |

Sprinting doubles the push in water. The first drowning check comes after `air_time` plus `drown_interval` steps.

### Player health and damage

| Key | What changes | Type | Stock | Limits |
|---|---|---|---:|---:|
| `player.start_health` | Minimum health at map start before any excess drains away | i32 | 200 | 1–999 |
| `player.armor_cost` | Armour lost per point of damage while you have armour | f32 | 0.8 | 0–1 |
| `player.armor_health_factor` | Fraction of damage that costs health while you have armour | f32 | 0.3 | 0–1 |
| `player.low_health_factor` | Damage multiplier below 50 health | f32 | 0.7 | 0–1 |
| `player.mercy_damage` | Quick hits above this total damage after armour briefly block further hits | f32 | 30 | 1–100 |
| `player.mercy_time` | Steps you ignore hits once damage after armour exceeds mercy_damage | i32 | 40 | 1–110 |
| `player.drain_above` | Health above this drains away | i32 | 200 | 1–299 |
| `player.drain` | Health drain multiplier for all bands, with 1 for normal and 0 to stop it | f32 | 1 | 0–2 |
| `player.lava_damage` | Damage every 30 steps in lava or nuclear waste | f32 | 13 | 0–100 |
| `player.hot_floor_damage` | Damage per hit from a hot floor | f32 | 13 | 0–100 |
| `player.hot_floor_interval` | Steps on a hot floor between hits | i32 | 50 | 1–127 |

A map start preserves higher health and the armour carried with it. The game runs 32 player updates before you take control. If you start above `drain_above`, you may already have lost some health.

Drain gets faster above 300, 400, 500, 600, 700 and 800 health. The multiplier applies to all seven rates. Drain stops at 5,000 health or more, while Damage is active or while you see through another view.

The game adds up damage after armour but before the reduction below 50 health. Once the total exceeds `mercy_damage`, it ignores further hits for `mercy_time` steps. This does not prevent direct health loss from a fall.

### How the loader applies the numbers

The loader leaves a key out of `schema.txt` if it cannot verify every place that uses it on the running build. The main thread applies changes before map setup. It checks reserve limits and item maxima again before map scripts and before each game step because the game can reset them. The loader restores the original values when no active mod sets the key any more and when the game closes.

## Not supported

- The game has a number for the player's armour at the start, but it changed nothing in a new game or after a restart. Place an `armor_low` at the start of your map instead.
- Higher costs for the submachine gun, launcher, flame stream or TNT could take ammunition below zero.
- Pistol and shotgun costs share values with other firing rules. Changing them would also change how the guns fire.
- The separate rocket weapon and railgun have no pick-ups in the game. The Salad Launcher’s rocket is available.
- Random shot patterns follow the firing code. Spread changes their width.
- The reserve ceiling stays at 999 because the game checks it separately when adding and spending ammunition.
- Monster speed and drops depend on each monster’s behaviour. Only the ordinary brute has a verified separate attack damage setting.
- The launcher’s starting load doubles as its weapon number. Some pick-up amounts also double as item numbers.
- Reload state markers must keep their meaning in old saves. Moving them can skip a transfer.
- Collision probes and body sizes work together. Changing one alone could leave the player stuck.
- Debug loadouts bypass the ordinary checks. Display values only change what the player sees.
- Difficulty names and placement flags share the preset ID. ID 6 has no named preset.
