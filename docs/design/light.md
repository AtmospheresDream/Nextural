# Light and textures

## How bright

**Light the floor to about [0.64](numbers.md#floor-light), on a scale from `0` to `1`.** The darkest tenth of a stock level is at [0.24](numbers.md#floor-dark) and the brightest at [0.97](numbers.md#floor-bright). Read `light.floors` in `nxmap measure` or `numbers.light.floors` in `build_map`. Near `1`, shadows and coloured light disappear. `build_map` warns when a named room's median floor light reaches `0.97`. It skips self-lit floors for this check.

**Aim for [0.1](numbers.md#seen-light) after texturing.** The floor light says how much baked light falls on the floor. The game multiplies it with the texture, and the stock textures are dark. [The gym](places.md#gym) in e1m2 has nearly full light and still looks dim. `light.seen` estimates screen brightness from floor light times average texture brightness. Pass the game folder to `nxmap measure` for stock textures. The darkest stock levels have [0.05](numbers.md#seen-dark), the brightest [0.14](numbers.md#seen-bright). When `light.floors` is right and `light.seen` is low, take a lighter floor texture instead of more lamps.

**Use contrast in dark levels.** Go down to [0.05](numbers.md#seen-dark) on the screen and not below. Keep the lamps bright and few, and stand each fight in the light of one. [The dark room](places.md#dark-room) in e1m3 is dim, and bright rock lies right outside. In a level that is dark everywhere the player sees only his own gun.

**Keep a fight above [0.31](numbers.md#fight-dark), and most fights near [0.7](numbers.md#fight-light).** [The middle room](places.md#middle-room) in e1m1 is one of the normal ones. Below that the player shoots at sounds. Dark rooms are fine as places to walk through.

**Make neighbouring rooms differ.** The darkest tenth of rooms fall at or below [0.2](numbers.md#room-dark). The brightest tenth reach [0.94](numbers.md#room-bright) or more. A bright room looks bright only after a darker one. In e1m3 [the dark room](places.md#dark-room) and [the bright gorge](places.md#bright-room) are of nearly the same size, and lie a few steps apart.

## Light from a surface

Normal and High use the colours of common game textures for light and reflections. Try a red carpet by a white wall. Light from a lamp above the carpet gives the wall a red tint. A custom picture with an unfamiliar name gets a neutral tint.

See [light quality](../sdk/levels.md#light-quality) for the usual strength of each material and how much detail fits in the map.

Use **Gives light** on one side to change the strength. Look at the nearest wall before adding another lamp. A ceiling lamp casts a pool below it. Look under the lamp and then in a corner to judge the fall-off.

On Normal and High a window or skylight shaft lights the surfaces it reaches. A bar across the opening casts a shadow through the pool. High gives the pool a narrower edge and picks up more colour from nearby surfaces. Old style uses hard shadows and sixteen steps per colour channel.

## Where it comes from

**Show the source of every light.** In [the arena](places.md#arena) of e2m2 lamps hang from the beams, each with its cone of light. [The torch hall](places.md#torch-hall) in e4m2 has a flame on a stand. Light from nowhere looks like a mistake. In a plan, give the light a `lamp`, which hangs a glowing panel on the ceiling above it. The ceiling must be within `1024` units. A `flare` adds a star in the light's colour.

**Opinion: match the lamp to the colour of its light.** The panel keeps the colour of its picture, so a red light under a warm white tube looks wrong. [Make a level](../sdk/levels.md#the-plan) lists lamps by colour.

**Repeat the lamp to show depth.** The hoops of [the hoop tunnel](places.md#hoop-tunnel) in e5m1 get smaller towards the end, and the player sees at once how long the tunnel is.

## Where it leads

**Light the way on.** In e3m1 a blue hall ends at a ramp, and above it glows [the warm tunnel](places.md#warm-tunnel). In e1m2 [the diner](places.md#diner) is the only lit thing in a dark valley. Nobody needs an arrow.

**Use a second colour to draw attention.** [The lagoon](places.md#lagoon) in e1m3 sets blue water against orange rock. The warm colour comes forward and the cold one goes back.

**Opinion: keep one colour for danger.** The bright green of [the slime hall](places.md#slime-hall) in e2m3 says at once where not to step. A green lamp over a safe door would spoil it.

## How many lights

**Expect to place about [153](numbers.md#lights) lights in a whole level.** e2m3 has exactly that many. They are baked into the lightmap, so more of them make the build slower, not the game.

## Textures

**Let a texture repeat every [512](numbers.md#texture-repeat) units, and every [128](numbers.md#texture-fine) on small things.** A big texture on a small lamp looks blurred. A small one on a big wall shows its pattern.

**Give each texture one job.** A level uses [78](numbers.md#textures) different ones, but a room needs only a few. Choose one each for floor, walls, ceiling and fittings. In [the barrel yard](places.md#barrel-yard) the whole gate has the same riveted metal, so the player reads the frame at a glance.

**Opinion: let the floor belong to the walls.** Stone, grating or tread plate goes with metal walls, sand and rock with a cave. Sand on the floor of a metal hall looks like a level that nobody finished. [Make a level](../sdk/levels.md#textures) has sets that fit, and `show_textures` shows each one as a picture.

**Opinion: put something on every ceiling and every long wall.** A flat ceiling over a big room is the emptiest thing on the screen. Beams across it, a lamp every few steps and a strip along the top of the walls are enough. In [the arena](places.md#arena) of e2m2 the lamps hang from such beams.

**Opinion: put something between two textures.** A beam, a step or a frame hides the line where wall and floor or two walls meet. A bare change in the middle of a flat wall looks like an error.
