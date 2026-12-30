# Address table provenance

One row per entry of each `addr/<build>.tbl`. The notes describe what a function of the game does, seen from outside. They are not part of this repository.

| Id | Behaviour note | Author | Reviewer | Date |
|-|-|-|-|-|
| `fs.open_read` | docs/behaviour/files-memory.md#fs.open_read | claude-opus 6a | pending | 2026-12-08 |
| `save.path` | docs/behaviour/saves.md#save.path | claude-opus 6a | pending | 2026-12-08 |
| `map.load_begin` | docs/behaviour/maps.md#map.load_begin | claude-opus 6a | pending | 2026-12-08 |
| `crt.malloc` | docs/behaviour/files-memory.md#crt.malloc | claude-opus 6a | pending | 2026-12-08 |
| `crt.free` | docs/behaviour/files-memory.md#crt.free | claude-opus 6a | pending | 2026-12-08 |
| `frame.tick` | docs/behaviour/frame.md#frame.tick | claude-opus 6a | pending | 2026-12-08 |
| `frame.menu_tick` | docs/behaviour/frame.md#frame.menu_tick | claude-opus 6a | pending | 2026-12-08 |
| `frame.hud_drawn` | docs/behaviour/frame.md#frame.hud_drawn | claude-opus 6a | pending | 2026-12-08 |
| `menu.frame` | docs/behaviour/ui-menu.md#menu.frame | claude-opus 6a | pending | 2026-12-08 |
| `ui.draw_text` | docs/behaviour/ui-menu.md#ui.draw_text | claude-opus 6a | pending | 2026-12-08 |
| `ui.draw_rect` | docs/behaviour/ui-menu.md#ui.draw_rect | claude-opus 6a | pending | 2026-12-08 |
| `ui.draw_image` | docs/behaviour/ui-menu.md#ui.draw_image | claude-opus 6a | pending | 2026-12-08 |
| `ui.texture_from_png` | docs/behaviour/ui-menu.md#ui.texture_from_png | claude-opus 6a | pending | 2026-12-08 |
| `ui.message` | docs/behaviour/ui-menu.md#ui.message | claude-opus 6a | pending | 2026-12-08 |
| `script.run_text` | docs/behaviour/scripts.md#script.run_text | claude-opus 6a | pending | 2026-12-08 |
| `script.custom_episodes_loaded` | docs/behaviour/scripts.md#script.custom_episodes_loaded | claude-opus 6a | pending | 2026-12-08 |
| `map.load_end` | docs/behaviour/maps.md#map.load_end | claude-opus 6a | pending | 2026-12-08 |
| `map.choose_next` | docs/behaviour/maps.md#map.choose_next | claude-opus 6a | pending | 2026-12-08 |
| `save.written` | docs/behaviour/saves.md#save.written | claude-opus 6a | pending | 2026-12-08 |
| `save.loaded` | docs/behaviour/saves.md#save.loaded | claude-opus 6a | pending | 2026-12-08 |
| `ach.unlock` | docs/behaviour/achievements.md#ach.unlock | claude-opus 6a | pending | 2026-12-08 |
| `ach.reset_all` | docs/behaviour/achievements.md#ach.reset_all | claude-opus 6a | pending | 2026-12-08 |
| `ui.screen` | docs/behaviour/ui-menu.md#ui.screen | claude-opus 6a | pending | 2026-12-08 |
| `ent.list` | docs/behaviour/entities.md#ent.list | claude-opus 6a | pending | 2026-12-08 |
| `game.map_time` | docs/behaviour/player-world.md#game.map_time | claude-opus 6a | pending | 2026-12-08 |
| `fs.exists` | docs/behaviour/files-memory.md#fs.exists | claude-opus 6a | pending | 2026-12-08 |
| `ui.bind_texture` | docs/behaviour/ui-menu.md#ui.bind_texture | claude-opus 6a | pending | 2026-12-08 |
| `menu.button` | docs/behaviour/ui-menu.md#menu.button | claude-opus 6a | pending | 2026-12-08 |
| `save.before_load` | docs/behaviour/saves.md#save.before_load | claude-opus 6a | pending | 2026-12-08 |
| `episode.start` | docs/behaviour/maps.md#episode.start | claude-opus 6a | pending | 2026-12-08 |
| `episode.find_level` | docs/behaviour/maps.md#episode.find_level | claude-opus 6a | pending | 2026-12-08 |
| `game.skill_name` | docs/behaviour/maps.md#game.skill_name | claude-opus 6a | pending | 2026-12-08 |
| `ent.spawned` | docs/behaviour/entities.md#ent.spawned | claude-opus 6a | pending | 2026-12-08 |
| `ent.add` | docs/behaviour/entities.md#ent.add | claude-opus 6a | pending | 2026-12-08 |
| `ent.freed` | docs/behaviour/entities.md#ent.freed | claude-opus 6a | pending | 2026-12-08 |
| `ent.create` | docs/behaviour/entities.md#ent.create | claude-opus 6a | pending | 2026-12-08 |
| `ent.by_id` | docs/behaviour/entities.md#ent.by_id | claude-opus 6a | pending | 2026-12-08 |
| `ent.type_name` | docs/behaviour/entities.md#ent.type_name | claude-opus 6a | pending | 2026-12-08 |
| `item.pickup` | docs/behaviour/player-world.md#item.pickup | claude-opus 6a | pending | 2026-12-08 |
| `zone.enter` | docs/behaviour/player-world.md#zone.enter | claude-opus 6a | pending | 2026-12-08 |
| `zone.enter_multi` | docs/behaviour/player-world.md#zone.enter_multi | claude-opus 6a | pending | 2026-12-08 |
| `secret.found` | docs/behaviour/player-world.md#secret.found | claude-opus 6a | pending | 2026-12-08 |
| `world.trigger` | docs/behaviour/player-world.md#world.trigger | claude-opus 6a | pending | 2026-12-08 |
| `input.text` | docs/behaviour/ui-menu.md#input.text | claude-opus 6a | pending | 2026-12-08 |
| `input.pad_sample` | docs/behaviour/actions.md#order-and-exceptions. The main thread copies the pad before mapping actions. | codex | pending | 2026-12-30 |
| `input.pad_buttons` | docs/behaviour/actions.md#keys-buttons-and-repeat. The mask includes Start and both triggers. | codex | pending | 2026-12-30 |
| `input.pad_sticks` | docs/behaviour/actions.md#keys-buttons-and-repeat. The check covers the stores to all four consecutive doubles. | codex | pending | 2026-12-30 |
| `game.state` | docs/behaviour/maps.md#game.state | claude-opus 6a | pending | 2026-12-08 |
| `game.skill` | docs/behaviour/maps.md#game.skill | claude-opus 6a | pending | 2026-12-08 |
| `menu.open` | docs/behaviour/ui-menu.md#menu.open | claude-opus 6a | pending | 2026-12-08 |
| `menu.page` | docs/behaviour/ui-menu.md#menu.page | claude-opus 6a | pending | 2026-12-08 |
| `menu.skill` | docs/behaviour/maps.md#menu.skill | claude-opus 6a | pending | 2026-12-08 |
| `save.pending_slot` | docs/behaviour/saves.md#save.pending_slot | claude-opus 6a | pending | 2026-12-08 |
| `map.name` | docs/behaviour/maps.md#map.name | claude-opus 6a | pending | 2026-12-08 |
| `map.title` | docs/behaviour/answers.md, section 2 | claude-opus nx-script | pending | 2026-12-24 |
| `save.titles` | docs/spec/saves-and-menu.md, "The game's save list" | claude-opus nx-mods | pending | 2026-12-24 |
| `save.notes` | docs/spec/saves-and-menu.md, "The game's save list" | claude-opus nx-mods | pending | 2026-12-24 |
| `save.used` | docs/spec/saves-and-menu.md, "The game's save list" | claude-opus nx-mods | pending | 2026-12-24 |
| `save.picture` | docs/spec/saves-and-menu.md, "The game's save list" | claude-opus nx-mods | pending | 2026-12-24 |
| `sound.slot` | docs/behaviour/answers.md, section 1 | claude-opus nx-script | pending | 2026-12-24 |
| `sound.load_wav` | docs/behaviour/answers.md, section 1 | claude-opus nx-script | pending | 2026-12-24 |
| `sound.stop_main` | docs/behaviour/answers.md, section 1 | claude-opus nx-script | pending | 2026-12-24 |
| `sound.stop_low` | docs/behaviour/answers.md, section 1 | claude-opus nx-script | pending | 2026-12-24 |
| `sound.stop_high` | docs/behaviour/answers.md, section 1 | claude-opus nx-script | pending | 2026-12-24 |
| `sound.records` | docs/behaviour/answers.md, section 1 | claude-opus nx-script | pending | 2026-12-24 |
| `font.load` | docs/behaviour/answers.md, section 1 | claude-opus nx-script | pending | 2026-12-24 |
| `font.outx` | docs/behaviour/answers.md, section 1 | claude-opus nx-script | pending | 2026-12-24 |
| `font.outx_second` | docs/behaviour/answers.md, section 1 | claude-opus nx-script | pending | 2026-12-24 |
| `font.tfont` | docs/behaviour/answers.md, section 1 | claude-opus nx-script | pending | 2026-12-24 |
| `font.lcdfont` | docs/behaviour/answers.md, section 1 | claude-opus nx-script | pending | 2026-12-24 |
| `map.bounds` | docs/behaviour/maps.md#map.bounds | claude-opus 6a | pending | 2026-12-08 |
| `map.bounds_max` | docs/behaviour/maps.md#map.bounds_max | claude-opus 6a | pending | 2026-12-08 |
| `type.names` | docs/behaviour/entities.md#type.names | claude-opus 6a | pending | 2026-12-08 |
| `player.entity` | docs/behaviour/player-world.md#player.entity | claude-opus 6a | pending | 2026-12-08 |
| `secret.count` | docs/behaviour/player-world.md#secret.count | claude-opus 6a | pending | 2026-12-08 |
| `secret.total` | docs/behaviour/player-world.md#secret.total | claude-opus 6a | pending | 2026-12-08 |
| `ent.type` | docs/behaviour/entities.md#ent.type | claude-opus 6a | pending | 2026-12-08 |
| `ent.pos` | docs/behaviour/entities.md#ent.pos | claude-opus 6a | pending | 2026-12-08 |
| `ent.hp` | docs/behaviour/entities.md#ent.hp | claude-opus 6a | pending | 2026-12-08 |
| `ent.id` | docs/behaviour/entities.md#ent.id | claude-opus 6a | pending | 2026-12-08 |
| `ent.dead` | docs/behaviour/entities.md#ent.dead | claude-opus 6a | pending | 2026-12-08 |
| `ent.asleep` | docs/behaviour/entities.md#ent.asleep | claude-opus 6a | pending | 2026-12-08 |
| `ent.ori` | docs/behaviour/entities.md#ent.ori | claude-opus 6a | pending | 2026-12-08 |
| `ent.hp_max` | docs/behaviour/entities.md#ent.hp_max | claude-opus 6a | pending | 2026-12-08 |
| `player.jump_speed` | docs/behaviour/gamedata-stats.md#player.jump_speed | Codex | pending | 2026-12-08 |
| `skill.state_ratio` | docs/behaviour/gamedata-stats.md#active-skill-writes | Codex | pending | 2026-12-08 |
| `skill.auto_respawn` | docs/behaviour/gamedata-stats.md#active-skill-writes | Codex | pending | 2026-12-08 |
| `skill.max_creep` | docs/behaviour/gamedata-stats.md#active-skill-writes | Codex | pending | 2026-12-08 |
| `skill.burn_damage` | docs/behaviour/gamedata-stats.md#active-skill-writes | Codex | pending | 2026-12-08 |
| `skill.no_item_drop` | docs/behaviour/gamedata-stats.md#active-skill-writes | Codex | pending | 2026-12-08 |
| `skill.player_hurt` | docs/behaviour/gamedata-stats.md#active-skill-writes | Codex | pending | 2026-12-08 |
| `skill.player_dmg` | docs/behaviour/gamedata-stats.md#active-skill-writes | Codex | pending | 2026-12-08 |
| `skill.boss_health_ratio` | docs/behaviour/gamedata-stats.md#active-skill-writes | Codex | pending | 2026-12-08 |
| `skill.boss_skill` | docs/behaviour/gamedata-stats.md#active-skill-writes | Codex | pending | 2026-12-08 |
| `skill.run_and_gun` | docs/behaviour/gamedata-stats.md#active-skill-writes | Codex | pending | 2026-12-08 |
| `beast.place` | docs/behaviour/gamedata-stats.md#fresh-beast-identity | Codex | pending | 2026-12-08 |
| `placement.type` | docs/behaviour/gamedata-stats.md#fresh-beast-identity | Codex | pending | 2026-12-08 |
| `item.type` | docs/behaviour/gamedata-stats.md#pickups | claude-opus nx-script | pending | 2026-12-24 |
| `ent.base_damage` | docs/behaviour/gamedata-stats.md#brute-projectile-damage | Codex | pending | 2026-12-08 |
| `ent.monster` | docs/behaviour/answers.md, section 8, who sets things off | claude-opus | pending | 2026-12-24 |
| `ent.target` | docs/behaviour/answers.md, section 8, monsters | claude-opus | pending | 2026-12-24 |
| `ent.body` | docs/behaviour/answers.md, section 4, the place other objects see | claude-opus | pending | 2026-12-24 |
| `ent.param` | docs/behaviour/entities.md, object layout | claude-opus | pending | 2026-12-24 |
| `ent.ridden` | seen from outside in a running game: holds the id of the lift while the player stands on it, and -13 on the level itself | claude-opus | pending | 2026-12-24 |
| `lift.wait` | seen from outside: counts up to 60 while the player stands on a lift that is down, and down from 59 on an empty lift that is up | claude-opus | pending | 2026-12-24 |
| `lift.still` | seen from outside: 1 at both ends of a lift's path, 0 while it moves | claude-opus | pending | 2026-12-24 |
| `lift.up` | seen from outside: 1 from the start of the way up until the way down starts | claude-opus | pending | 2026-12-24 |
| `ent.tag` | docs/behaviour/entities.md, object layout; the numbers of a level's plan stand there in a running game | claude-opus | pending | 2026-12-27 |
| `ent.sends` | docs/behaviour/coop.md, deaths of monsters, for a monster; seen from outside: on trigger boxes, timers and things to pick up it holds the `sends` of the level's plan | claude-opus | pending | 2026-12-27 |
| `field.off` | seen from outside: 1 on a force field that is off, 0 as soon as its tag has switched it on | claude-opus | pending | 2026-12-27 |
| `ent.name` | seen from outside: on trigger boxes and timers it holds the `wname` of the level's plan, `trigger` or `none` where the plan gives none | claude-opus | pending | 2026-12-27 |
| `ent.frame` | seen from outside in a running game: the only fields that change on a standing monster are its fall speed and this one, and a value written here picks the pose | claude-opus | pending | 2026-12-24 |
| `vt.kill` | docs/behaviour/entities.md, virtual table slots; called on monsters in a running game | claude-opus | pending | 2026-12-24 |
| `vt.use` | docs/behaviour/entities.md, virtual table slots | claude-opus | pending | 2026-12-24 |
| `vt.place` | docs/behaviour/answers.md, section 4, entry 41; called on monsters in a running game | claude-opus | pending | 2026-12-24 |
| `player.yaw` | docs/behaviour/answers.md, section 4, turning | claude-opus | pending | 2026-12-24 |
| `player.pitch` | docs/behaviour/answers.md, section 4, turning | claude-opus | pending | 2026-12-24 |
| `input.fire` | docs/behaviour/ui-menu.md#input.action gives the row of action bytes; which one is fire was seen from outside: it is 1 while the fire button is down. The check covers bytes that hold the address | claude-opus | pending | 2026-12-24 |
| `level.end` | docs/behaviour/answers.md, section 5 (address and values); the check covers bytes that hold the documented address | claude-opus | pending | 2026-12-24 |
| `video.step_mode` | docs/behaviour/answers.md, section 7 (address and values); the check covers bytes that hold the documented address | claude-opus | pending | 2026-12-27 |
| `video.leaves_out` | docs/behaviour/answers.md, section 7 (address and values); the check covers bytes that hold the documented address | claude-opus | pending | 2026-12-27 |
| `mouse.tick` | docs/behaviour/input-window.md#clicks-that-get-lost | claude-opus ways2-game | pending | 2026-12-29 |
| `mouse.pressed` | docs/behaviour/input-window.md#clicks-that-get-lost | claude-opus ways2-game | pending | 2026-12-29 |
| `mouse.down` | docs/behaviour/input-window.md#clicks-that-get-lost | claude-opus ways2-game | pending | 2026-12-29 |
| `window.inactive` | docs/behaviour/input-window.md#focus | claude-opus nx-mcp | pending | 2026-12-24 |
| `player.ammo` | docs/behaviour/gamedata-stats.md#weapons | claude-opus nx-mcp | pending | 2026-12-24 |
| `player.guns` | docs/behaviour/gamedata-stats.md#weapons | claude-opus nx-mcp | pending | 2026-12-24 |
| `player.keys` | docs/behaviour/gamedata-stats.md#pickups | claude-opus nx-mcp | pending | 2026-12-24 |
| `player.loaded` | docs/behaviour/gamedata-stats.md#weapons | claude-opus nx-mcp | pending | 2026-12-24 |
| `player.armour` | docs/behaviour/gamedata-stats.md#weapons | claude-opus nx-mcp | pending | 2026-12-24 |
| `vt.stand` | docs/behaviour/answers.md#4-moving-and-turning-the-player-from-outside | claude-opus nx-kit | pending | 2026-12-24 |
| `map.reach` | docs/behaviour/maps.md#map.reach | claude-opus nx-saves | pending | 2026-12-24 |
| `map.records` | docs/behaviour/maps.md#map.records | claude-opus nx-saves | pending | 2026-12-24 |
| `sound.play_at` | docs/behaviour/coop.md#sounds | claude-opus behaviour | pending | 2026-12-25 |
| `world.sight` | docs/behaviour/coop.md#sight | claude-opus behaviour | pending | 2026-12-25 |
| `ui.left` | docs/behaviour/coop.md#text | claude-opus behaviour | pending | 2026-12-25 |
| `ui.right` | docs/behaviour/coop.md#text | claude-opus behaviour | pending | 2026-12-25 |
| `ui.text_align` | docs/behaviour/coop.md#text | claude-opus behaviour | pending | 2026-12-25 |
| `view.projection` | docs/behaviour/coop.md#camera | claude-opus behaviour | pending | 2026-12-25 |
| `view.matrix` | docs/behaviour/coop.md#camera | claude-opus behaviour | pending | 2026-12-25 |
| `view.place` | docs/behaviour/coop.md#camera | claude-opus behaviour | pending | 2026-12-25 |
| `view.rotation` | docs/behaviour/coop.md#camera | claude-opus behaviour | pending | 2026-12-25 |
| `view.shake` | docs/behaviour/coop.md#camera | claude-opus behaviour | pending | 2026-12-25 |
| `view.angle` | docs/behaviour/coop.md#camera | claude-opus behaviour | pending | 2026-12-25 |
| `ent.think` | docs/behaviour/coop.md#step | claude-opus behaviour | pending | 2026-12-25 |
| `ent.team` | docs/behaviour/coop.md#shots | claude-opus behaviour | pending | 2026-12-25 |
| `ent.flags` | docs/behaviour/coop.md#shots | claude-opus behaviour | pending | 2026-12-25 |
| `ent.owner` | docs/behaviour/coop.md#shots | claude-opus behaviour | pending | 2026-12-25 |
| `ent.state` | docs/behaviour/coop.md#states | claude-opus behaviour | pending | 2026-12-25 |
| `ent.state_time` | docs/behaviour/coop.md#states | claude-opus behaviour | pending | 2026-12-25 |
| `ent.turn` | docs/behaviour/coop.md#picture | claude-opus behaviour | pending | 2026-12-25 |
| `ent.aim_pitch` | docs/behaviour/coop.md#picture | claude-opus behaviour | pending | 2026-12-25 |
| `ent.aim_roll` | docs/behaviour/coop.md#picture | claude-opus behaviour | pending | 2026-12-25 |
| `ent.anim_first` | docs/behaviour/coop.md#picture | claude-opus behaviour | pending | 2026-12-25 |
| `ent.anim_last` | docs/behaviour/coop.md#picture | claude-opus behaviour | pending | 2026-12-25 |
| `ent.anim_speed` | docs/behaviour/coop.md#picture | claude-opus behaviour | pending | 2026-12-25 |
| `ent.anim_done` | docs/behaviour/coop.md#picture | claude-opus behaviour | pending | 2026-12-25 |
| `ent.blend_frame` | docs/behaviour/coop.md#picture | claude-opus behaviour | pending | 2026-12-25 |
| `ent.blend_left` | docs/behaviour/coop.md#picture | claude-opus behaviour | pending | 2026-12-25 |
| `ent.rotation` | docs/behaviour/coop.md#picture | claude-opus behaviour | pending | 2026-12-25 |
| `ent.scale` | docs/behaviour/coop.md#picture | claude-opus behaviour | pending | 2026-12-25 |
| `ent.tint` | docs/behaviour/coop.md#picture | claude-opus behaviour | pending | 2026-12-25 |
| `ent.walk` | docs/behaviour/coop.md#picture | claude-opus behaviour | pending | 2026-12-25 |
| `ent.smooth` | docs/behaviour/coop.md#picture | claude-opus behaviour | pending | 2026-12-25 |
| `ent.box_rise` | docs/behaviour/coop.md#picture | claude-opus behaviour | pending | 2026-12-25 |
| `ent.gib_hp` | docs/behaviour/coop.md#hurt | claude-opus behaviour | pending | 2026-12-25 |
| `vt.think` | docs/behaviour/coop.md#step | claude-opus behaviour | pending | 2026-12-25 |
| `vt.draw` | docs/behaviour/coop.md#bodies | claude-opus behaviour | pending | 2026-12-25 |
| `vt.update` | docs/behaviour/coop.md#step | claude-opus behaviour | pending | 2026-12-25 |
| `vt.hurt` | docs/behaviour/coop.md#hurt | claude-opus behaviour | pending | 2026-12-25 |
| `vt.link` | docs/behaviour/coop.md#step | claude-opus behaviour | pending | 2026-12-25 |
| `vt.set_anim` | docs/behaviour/coop.md#picture | claude-opus behaviour | pending | 2026-12-25 |
| `vt.step_anim` | docs/behaviour/coop.md#picture | claude-opus behaviour | pending | 2026-12-25 |
| `vt.brain` | docs/behaviour/coop.md#step | claude-opus behaviour | pending | 2026-12-25 |
| `vt.set_state` | docs/behaviour/coop.md#states | claude-opus behaviour | pending | 2026-12-25 |
| `beast.hurt` | docs/behaviour/coop.md#hurt | claude-opus behaviour | pending | 2026-12-25 |
| `beast.hurt_fish` | docs/behaviour/coop.md#hurt | claude-opus behaviour | pending | 2026-12-25 |
| `beast.hurt_bone` | docs/behaviour/coop.md#hurt | claude-opus behaviour | pending | 2026-12-25 |
| `beast.kill` | docs/behaviour/coop.md#death | claude-opus behaviour | pending | 2026-12-25 |
| `ent.lit_shot` | docs/behaviour/coop.md#picture | claude-opus behaviour | pending | 2026-12-25 |
| `ent.lit_hit` | docs/behaviour/coop.md#picture | claude-opus behaviour | pending | 2026-12-25 |
| `ent.shown` | docs/behaviour/coop.md#picture | claude-opus behaviour | pending | 2026-12-25 |
| `ent.gun_gone` | docs/behaviour/coop.md#death | claude-opus behaviour | pending | 2026-12-25 |
| `ent.head_gone` | docs/behaviour/coop.md#hurt | claude-opus behaviour | pending | 2026-12-25 |
| `ent.head_bone` | docs/behaviour/coop.md#hurt | claude-opus behaviour | pending | 2026-12-25 |
| `ent.pulse` | docs/behaviour/coop.md#picture | claude-opus behaviour | pending | 2026-12-25 |
| `ent.death_tag` | docs/behaviour/coop.md#hurt | claude-opus behaviour | pending | 2026-12-25 |
| `ent.kind` | docs/behaviour/coop.md#picture | claude-opus behaviour | pending | 2026-12-25 |
| `ent.race` | docs/behaviour/coop.md#hurt | claude-opus behaviour | pending | 2026-12-25 |
| `vt.fire` | docs/behaviour/coop.md#shots | claude-opus behaviour | pending | 2026-12-25 |
| `vt.push` | docs/behaviour/coop.md#hurt | claude-opus behaviour | pending | 2026-12-25 |
| `vt.loot` | docs/behaviour/coop.md#death | claude-opus behaviour | pending | 2026-12-25 |
| `vt.burst` | docs/behaviour/coop.md#death | claude-opus behaviour | pending | 2026-12-25 |
| `ent.speed` | docs/behaviour/coop.md#shots | claude-opus behaviour | pending | 2026-12-25 |
| `ent.aim_place` | docs/behaviour/coop.md#picture | claude-opus behaviour | pending | 2026-12-25 |
| `ent.aim_valid` | docs/behaviour/coop.md#picture | claude-opus behaviour | pending | 2026-12-25 |
| `player.draw` | docs/behaviour/coop.md#bodies | claude-opus behaviour | pending | 2026-12-25 |
| `view.pass` | docs/behaviour/coop.md#camera | claude-opus behaviour | pending | 2026-12-25 |
| `player.kick_until` | docs/behaviour/coop.md#bodies | claude-opus behaviour | pending | 2026-12-25 |
| `player.shine` | docs/behaviour/coop.md#bodies | claude-opus behaviour | pending | 2026-12-25 |
| `player.walked` | docs/behaviour/coop.md#bodies | claude-opus behaviour | pending | 2026-12-25 |
| `player.busy_until` | docs/behaviour/coop.md#bodies | claude-opus behaviour | pending | 2026-12-25 |
| `player.grounded` | docs/behaviour/coop.md#bodies | claude-opus behaviour | pending | 2026-12-25 |
| `player.slide` | docs/behaviour/coop.md#bodies | claude-opus behaviour | pending | 2026-12-25 |
| `player.height` | docs/behaviour/coop.md#bodies | claude-opus behaviour | pending | 2026-12-25 |
| `player.height_now` | docs/behaviour/coop.md#bodies | claude-opus behaviour | pending | 2026-12-25 |
| `ent.light` | docs/behaviour/coop.md#picture | claude-opus behaviour | pending | 2026-12-25 |
| `body.model` | docs/behaviour/coop.md#bodies | claude-opus behaviour | pending | 2026-12-25 |
| `body.draw_model` | docs/behaviour/coop.md#bodies | claude-opus behaviour | pending | 2026-12-25 |
| `body.light` | docs/behaviour/coop.md#bodies | claude-opus behaviour | pending | 2026-12-25 |
| `view.follow` | docs/behaviour/coop.md#camera | claude-opus behaviour | pending | 2026-12-25 |
| `input.forward` | docs/behaviour/actions.md#bindings-and-state. The check covers bytes that hold the address | claude-opus events | pending | 2026-12-27 |
| `input.back` | docs/behaviour/actions.md#bindings-and-state. The check covers bytes that hold the address | claude-opus events | pending | 2026-12-27 |
| `input.left` | docs/behaviour/actions.md#bindings-and-state. The check covers bytes that hold the address | claude-opus events | pending | 2026-12-27 |
| `input.right` | docs/behaviour/actions.md#bindings-and-state. The check covers bytes that hold the address | claude-opus events | pending | 2026-12-27 |
| `input.jump` | docs/behaviour/actions.md#bindings-and-state. The check covers bytes that hold the address | claude-opus events | pending | 2026-12-27 |
| `input.altfire` | docs/behaviour/actions.md#bindings-and-state. The check covers bytes that hold the address | claude-opus events | pending | 2026-12-27 |
| `input.reload` | docs/behaviour/actions.md#bindings-and-state. The check covers bytes that hold the address | claude-opus events | pending | 2026-12-27 |
| `input.crouch` | docs/behaviour/actions.md#bindings-and-state. The check covers bytes that hold the address | claude-opus events | pending | 2026-12-27 |
| `input.use` | docs/behaviour/actions.md#bindings-and-state. The check covers bytes that hold the address | claude-opus events | pending | 2026-12-27 |
| `input.run` | docs/behaviour/actions.md#bindings-and-state. The check covers bytes that hold the address | claude-opus events | pending | 2026-12-27 |
| `input.kick` | docs/behaviour/actions.md#bindings-and-state. The check covers bytes that hold the address | claude-opus events | pending | 2026-12-27 |
| `input.heal` | docs/behaviour/actions.md#bindings-and-state. The check covers bytes that hold the address | claude-opus events | pending | 2026-12-27 |
| `input.nightvision` | docs/behaviour/actions.md#bindings-and-state. The check covers bytes that hold the address | claude-opus events | pending | 2026-12-27 |
| `input.flashlight` | docs/behaviour/actions.md#bindings-and-state. The check covers bytes that hold the address | claude-opus events | pending | 2026-12-27 |
| `console.open` | docs/behaviour/actions.md#order-and-exceptions. The check covers bytes that hold the address | claude-opus events | pending | 2026-12-27 |
| `world.level` | docs/behaviour/rays.md#worldtrace_level. The check covers bytes that hold the address | claude-opus events | pending | 2026-12-27 |
| `world.trace_level` | docs/behaviour/rays.md#worldtrace_level | claude-opus events | pending | 2026-12-27 |
| `world.trace_entity` | docs/behaviour/rays.md#worldtrace_entity | claude-opus events | pending | 2026-12-27 |
| `mover.shape` | docs/behaviour/rays.md#is-it-safe-inside-a-step | claude-opus events | pending | 2026-12-27 |
| `vt.shape` | docs/behaviour/rays.md#how-exact-an-entity-hit-is | claude-opus events | pending | 2026-12-27 |
| `vt.apply` | docs/behaviour/hits.md#enthurt | claude-opus events | pending | 2026-12-27 |
| `mover.contact` | docs/behaviour/rays.md#is-it-safe-inside-a-step | claude-opus events | pending | 2026-12-27 |
| `player.dead` | docs/behaviour/deaths.md#the-player | claude-opus events | pending | 2026-12-27 |
| `site.shot` | docs/behaviour/hits.md#causes, return addresses of the calls that hurt | claude-opus events | pending | 2026-12-27 |
| `site.shot_or_kick` | docs/behaviour/hits.md#causes, return addresses of the calls that hurt | claude-opus events | pending | 2026-12-27 |
| `site.kick` | docs/behaviour/hits.md#causes, return addresses of the calls that hurt | claude-opus events | pending | 2026-12-27 |
| `site.head` | docs/behaviour/hits.md#causes, return addresses of the calls that hurt | claude-opus events | pending | 2026-12-27 |
| `site.blast` | docs/behaviour/hits.md#causes, return addresses of the calls that hurt | claude-opus events | pending | 2026-12-27 |
| `site.lightning` | docs/behaviour/hits.md#causes, return addresses of the calls that hurt | claude-opus events | pending | 2026-12-27 |
| `site.fire` | docs/behaviour/hits.md#causes, return addresses of the calls that hurt | claude-opus events | pending | 2026-12-27 |
| `site.laser` | docs/behaviour/hits.md#causes, return addresses of the calls that hurt | claude-opus events | pending | 2026-12-27 |
| `site.melee` | docs/behaviour/hits.md#causes, return addresses of the calls that hurt | claude-opus events | pending | 2026-12-27 |
| `site.falling` | docs/behaviour/hits.md#causes, return addresses of the calls that hurt | claude-opus events | pending | 2026-12-27 |
| `site.crush` | docs/behaviour/hits.md#causes, return addresses of the calls that hurt | claude-opus events | pending | 2026-12-27 |
| `site.zone` | docs/behaviour/hits.md#causes, return addresses of the calls that hurt | claude-opus events | pending | 2026-12-27 |
| `site.apply_crush` | docs/behaviour/hits.md#causes, return addresses of the calls that hurt | claude-opus events | pending | 2026-12-27 |
| `site.apply_drowning` | docs/behaviour/hits.md#causes, return addresses of the calls that hurt | claude-opus events | pending | 2026-12-27 |
| `weapon.dispatch` | docs/behaviour/actions.md#what-the-player-did. Call at 0x41829c, no arguments. The first two instructions take eight bytes. | codex | pending | 2026-12-27 |
| `weapon.transfer` | docs/behaviour/actions.md#what-the-player-did. Player on stack at 0x59f721, return pops four at 0x59b305. First two instructions take five bytes. | codex | pending | 2026-12-27 |
| `player.hand` | 0x5af318 reads the request. 0x5af322 writes the hand. | codex | pending | 2026-12-27 |
| `player.barrel` | 0x5aa24b sets both barrels to 3, then 0x5aa463 increments the state before launch. | codex | pending | 2026-12-27 |
| `player.pistol_clip` | docs/behaviour/gamedata-stats.md#weapons. Pistol top-up at 0x59aea4. | codex | pending | 2026-12-27 |
| `player.smg_clip` | docs/behaviour/gamedata-stats.md#weapons. SMG top-up at 0x59afec. | codex | pending | 2026-12-27 |
| `player.launcher_clip` | docs/behaviour/gamedata-stats.md#weapons. Launcher top-up at 0x59ad5a. | codex | pending | 2026-12-27 |
| `player.flame_clip` | docs/behaviour/gamedata-stats.md#weapons. Fuel transfer at 0x59ac1d. | codex | pending | 2026-12-27 |
| `game.demo` | docs/behaviour/frame.md#frame.tick. Input checks playback at 0x415992. | codex | pending | 2026-12-27 |
| `site.launch` | docs/behaviour/actions.md#what-the-player-did. Direct adds from swing, pistol, flame, stream and rail in that order. | codex | pending | 2026-12-27 |
| `site.launch_alt` | Direct adds from throw, tank and burst. The five bytes before each return call 0x5524d0. | codex | pending | 2026-12-27 |
| `site.launch_trigger` | SMG, TNT, launcher and rocket share an add per weapon. They test the alternate trigger at 0x5ab8eb, 0x5ac500, 0x5aa91e and 0x5aea88. | codex | pending | 2026-12-27 |
| `site.launch_shell` | 0x5aa7a3 calls 0x5524d0 per pellet after writing the owner at 0x5aa763. | codex | pending | 2026-12-27 |
| `run.menu` | 0x5333c2 sets the state after menu selection. One ten-byte store precedes the difficulty call and the jump to a fresh start. | codex | pending | 2026-12-27 |
| `run.step` | docs/behaviour/frame.md. At 0x4182d4 the map clock has just advanced. Copy only the six-byte total clock add, leaving the loop branch in place. | codex | pending | 2026-12-27 |
| `run.finish` | 0x417fa7 checks results before the step loop. After the end flag test at 0x586daf and counter test at 0x586dd1, only count one reaches the seven-byte comparison at 0x586dd9. | codex | pending | 2026-12-27 |
| `game.debug` | docs/behaviour/actions.md#order-and-exceptions. The world update reads the debug byte at 0x417e26. | codex | pending | 2026-12-27 |
| `gun_tool.*` | docs/behaviour/weapon-numbers.tsv | claude-opus astra-numbers | pending | 2026-12-27 |
| `gun_pistol.*` | docs/behaviour/weapon-numbers.tsv | claude-opus astra-numbers | pending | 2026-12-27 |
| `gun_shotgun.*` | docs/behaviour/weapon-numbers.tsv | claude-opus astra-numbers | pending | 2026-12-27 |
| `gun_subgun.*` | docs/behaviour/weapon-numbers.tsv | claude-opus astra-numbers | pending | 2026-12-27 |
| `gun_remote.*` | docs/behaviour/weapon-numbers.tsv | claude-opus astra-numbers | pending | 2026-12-27 |
| `gun_launcher.*` | docs/behaviour/weapon-numbers.tsv | claude-opus astra-numbers | pending | 2026-12-27 |
| `gun_flame.*` | docs/behaviour/weapon-numbers.tsv | claude-opus astra-numbers | pending | 2026-12-27 |
| `gun_bloop.*` | docs/behaviour/weapon-numbers.tsv | claude-opus astra-numbers | pending | 2026-12-27 |
| `ammo_tripmine.*` | docs/behaviour/weapon-numbers.tsv | claude-opus astra-numbers | pending | 2026-12-27 |
| `kick.*` | docs/behaviour/weapon-numbers.tsv | claude-opus astra-numbers | pending | 2026-12-27 |
| `blast.*` | docs/behaviour/weapon-numbers.tsv | claude-opus astra-numbers | pending | 2026-12-27 |
| `gun_shotgun_low.*` | docs/behaviour/weapon-numbers.tsv | claude-opus astra-numbers | pending | 2026-12-27 |
| `gun_launcher_low.*` | docs/behaviour/weapon-numbers.tsv | claude-opus astra-numbers | pending | 2026-12-27 |
| `ammo_pistol.*` | docs/behaviour/weapon-numbers.tsv | claude-opus astra-numbers | pending | 2026-12-27 |
| `ammo_mach.*` | docs/behaviour/weapon-numbers.tsv | claude-opus astra-numbers | pending | 2026-12-27 |
| `ammo_remote.*` | docs/behaviour/weapon-numbers.tsv | claude-opus astra-numbers | pending | 2026-12-27 |
| `ammo_grenade3.*` | docs/behaviour/weapon-numbers.tsv | claude-opus astra-numbers | pending | 2026-12-27 |
| `ammo_grenadebox.*` | docs/behaviour/weapon-numbers.tsv | claude-opus astra-numbers | pending | 2026-12-27 |
| `ammo_flame.*` | docs/behaviour/weapon-numbers.tsv | claude-opus astra-numbers | pending | 2026-12-27 |
| `ammo_bloop.*` | docs/behaviour/weapon-numbers.tsv | claude-opus astra-numbers | pending | 2026-12-27 |
| `ammo_box.*` | docs/behaviour/weapon-numbers.tsv | claude-opus astra-numbers | pending | 2026-12-27 |
| `armor_low.*` | docs/behaviour/weapon-numbers.tsv | claude-opus astra-numbers | pending | 2026-12-27 |
| `armor_med.*` | docs/behaviour/weapon-numbers.tsv | claude-opus astra-numbers | pending | 2026-12-27 |
| `armor_high.*` | docs/behaviour/weapon-numbers.tsv | claude-opus astra-numbers | pending | 2026-12-27 |
| `armorbonus.*` | docs/behaviour/weapon-numbers.tsv | claude-opus astra-numbers | pending | 2026-12-27 |
| `food.*` | docs/behaviour/weapon-numbers.tsv | claude-opus astra-numbers | pending | 2026-12-27 |
| `food_soda.*` | docs/behaviour/weapon-numbers.tsv | claude-opus astra-numbers | pending | 2026-12-27 |
| `food_burger.*` | docs/behaviour/weapon-numbers.tsv | claude-opus astra-numbers | pending | 2026-12-27 |
| `food_sixpack.*` | docs/behaviour/weapon-numbers.tsv | claude-opus astra-numbers | pending | 2026-12-27 |
| `candy.*` | docs/behaviour/weapon-numbers.tsv | claude-opus astra-numbers | pending | 2026-12-27 |
| `item_hp.*` | docs/behaviour/weapon-numbers.tsv | claude-opus astra-numbers | pending | 2026-12-27 |
| `item_heart.*` | docs/behaviour/weapon-numbers.tsv | claude-opus astra-numbers | pending | 2026-12-27 |
| `item_chocbar.*` | docs/behaviour/weapon-numbers.tsv | claude-opus astra-numbers | pending | 2026-12-27 |
| `item_healthkit.*` | docs/behaviour/weapon-numbers.tsv | claude-opus astra-numbers | pending | 2026-12-27 |
| `powerup_sphere.*` | docs/behaviour/weapon-numbers.tsv | claude-opus astra-numbers | pending | 2026-12-27 |
| `powerup_damage.*` | docs/behaviour/weapon-numbers.tsv | claude-opus astra-numbers | pending | 2026-12-27 |
| `powerup_bucket.*` | docs/behaviour/weapon-numbers.tsv | claude-opus astra-numbers | pending | 2026-12-27 |
| `item_boot.*` | docs/behaviour/weapon-numbers.tsv | claude-opus astra-numbers | pending | 2026-12-27 |
| `item_scuba.*` | docs/behaviour/weapon-numbers.tsv | claude-opus astra-numbers | pending | 2026-12-27 |
| `item_nightvision.*` | docs/behaviour/weapon-numbers.tsv | claude-opus astra-numbers | pending | 2026-12-27 |
| `player.*` | docs/behaviour/weapon-numbers.tsv | claude-opus astra-numbers | pending | 2026-12-27 |
| `map.place` | breakables.md#sending-the-change-once | Codex | pending | 2026-12-27 |
| `map.drop` | breakables.md#sending-the-change-once | Codex | pending | 2026-12-27 |
| `remote.table` | docs/behaviour/entity-fields-tables.md | Codex | pending | 2026-12-28 |
| `remote.hurt` | docs/behaviour/deaths-tables.md | Codex | pending | 2026-12-28 |
| `remote.kill` | docs/behaviour/deaths-tables.md | Codex | pending | 2026-12-28 |
| `remote.blast` | docs/behaviour/deaths-tables.md | Codex | pending | 2026-12-28 |
| `remote.use` | n12-rows-plan-result.md#10-a-returned-charge-disappears-quietly | Codex | pending | 2026-12-28 |
| `placement.count` | docs/behaviour/gamedata-stats.md#map-definitions-and-instance-lifetime | Codex | pending | 2026-12-28 |
| `placement.base` | docs/behaviour/gamedata-stats.md#map-definitions-and-instance-lifetime | Codex | pending | 2026-12-28 |
| `placement.call` | docs/behaviour/gamedata-stats.md#map-definitions-and-instance-lifetime | Codex | pending | 2026-12-28 |

The placement checks cover the complete relative call at 414096 to map.place. The loader also checks the return address, count, record stride and ordinal before using the array.
The calling convention audit counts ECX in thiscall argument sizes. Type name, zone and secret handlers pop 4 bytes, monster hurt pops 12, bone hurt pops 8, kill and player draw pop none. The WAV and font loaders take ECX and a 28-byte string with caller cleanup.
