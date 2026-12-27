# Heavy Shotgun

Copy the whole `heavy_shotgun` folder into `mods` beside `Zortch.exe`. Enable **Heavy Shotgun** in **MODS**, restart and start a fresh map.

Pick up the KGST Destroyer. It comes with eight shells loaded and 12 in reserve. Fire twice at a wall, wait for the pump, then fire both barrels together. The spread angles are 10% smaller in both directions. Each pellet hits harder, but the pump leaves you exposed for longer. A loose `ammo_shell` pick-up or another `gun_shotgun` gives 12 shells instead of 20.

## What it does to the damage

The steps between shots were measured in the game. The damage counts every pellet as one hit, with no damage multiplier. The rates include pumping and leave out the time spent loading shells.

| Fire | Stock damage per shot | Heavy damage per shot | Stock damage per second | Heavy damage per second |
|---|---:|---:|---:|---:|
| Single | 13 × 9 = 117 | 13 × 13 = 169 | 173.3 | 161.0 |
| Double | 26 × 9 = 234 | 26 × 13 = 338 | 163.3 | 152.5 |

The pump starts **after** the last wait. Two singles take 15 + 15 + 51 = 81 steps with the stock gun and 24 + 24 + 78 = 126 with this mod. One double takes 35 + 51 = 86 steps or 55 + 78 = 133. Multiply the damage from two shells by 60 and divide by the steps to get damage per second.

With enough shells in reserve, a reload from empty works out to 182 steps for the stock gun and 171 for this one. The longer pump costs 27 extra steps, but loading four fewer shells saves 38.

Try changing `pump` first in [shotgun.gd](gamedata/shotgun.gd). Set it to 60 for a one-second pump in both modes. Restart and try a fresh map after editing.
