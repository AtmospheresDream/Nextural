# nxfilm

Packs the pictures of a filmed test run into a small file, reads that file, and chooses the best part of it. It has no dependencies, so the downloaded program needs no film encoder. The file is described in [The film of a test run](../../docs/spec/film.md).

```rust
let mut packer = Packer::new(&game.join("mods"), &work.join("recording.nxf"))?;
while run.goes_on() {
    let seconds = packer.step()?;
}
let mut film = packer.finish()?;

let shown = whole(&mut film, &secrets, false)?;
let best = best(&mut film, &secrets)?;
film.picture(n, &mut rgb)?;
let small = part(&mut film, from, to, &work.join("run.nxf"))?;
```

| Call | What it does |
|-|-|
| `Packer::new(mods, out)` | Deletes old pieces in `mods` and starts to pack. Two to eight threads do the work. |
| `packer.step()` | Takes the pieces that lie there and says how many seconds are packed. Call it about 20 times a second. The loader holds the game when four pieces wait, and stops the film after ten seconds of that. When the run begins again, the old take is thrown away. |
| `packer.whole()` | The last piece of the take is packed. |
| `packer.finish()` | Writes the file. Dropping a packer deletes the pieces and what it had. |
| `film.picture(n, rgb)` | Picture `n` as 960 x 540 x 3 bytes, for the preview. The next picture is quick. A jump reads up to one second again. |
| `film.flashes(from, to)` | Flashes in the worst second of a part, counted in all 30 pictures like `site/tools/flashes.mjs` of the site. More than three can cause a seizure. Flashes of light and flashes of saturated red are counted apart, and the higher number is the answer. |
| `part(film, from, to, out)` | 2 to 90 whole seconds, below 25 MiB. It copies when that fits and packs again when not. Seconds that flash too often are dimmed, see below. |
| `whole(film, avoid, quiet)` | The longest part without the seconds in `avoid`. Of equally long ones it takes the last, so the film of a run of more than 90 seconds ends at the exit. With `quiet` it also has no more than three flashes in a second, of light or of red, before anything is dimmed. |
| `best(film, avoid)` | 6 to 15 seconds with movement, light and hits, for the moving picture at the top of a page. 8 to 12 seconds are preferred, and only a film without a good part of that length gives one of 4 or 5. The first picture must be good as a still. Parts that begin and end in a calm picture that shows the room are preferred, and so are parts without a dull second. A part with hits in several seconds is better than one with a single exchange. Up to four such seconds count. A film with less than 4 seconds has none, and neither has one whose quiet parts all begin at a bare wall. Seconds that are black or flash are left out, the first second is never dull, and no more than half of the part is. Flashes are counted in the piece of the picture that the page shows, 684 x 448 at 152, 92, because an explosion fills more of that. |
| `still(film)` | The number of the best single picture. It is the large picture of the page and the one that a link shows. |

A dull second is one in which the player stood still without a hit, had a wall right in front of his eyes, or had an enemy so near that it covers the picture ([film.md](../../docs/spec/film.md)). A picture is no still when it is black, when the second is dull, when a weapon is just being changed, when an explosion lights it up, or when a hit colours it. For the last two the picture is compared with the second around it, and its colour also with the middle of the five seconds before and after it. A hit takes light away from one side of the colours only, so a place that turns from brown to blue is not taken for one. The colour of a picture is the middle of its cells, which a waterfall in one half does not change.

Among the pictures that are left, sharp ones count most, then light ones, then ones with several colours. Rough rock is sharp and light too, and that is how a bare wall got to the top of a page: the colours tell the two apart. The weights were chosen by looking at thirteen recordings of twelve levels.

## Red

A picture that changes between red and blue of the same brightness can cause a seizure as well, and its light never changes. So each of the 64 x 36 cells is measured twice: its light, and the share of red in it, R / (R + G + B) of the linear colours. A flash of red goes to or from a share of at least 0.8 and changes it by at least 0.24. [WCAG 2.2](https://www.w3.org/WAI/WCAG22/Understanding/three-flashes-or-below-threshold.html) asks for the same 0.8 and for a distance of more than 0.2 between the two colours in the CIE 1976 diagram. Every pair of colours that is that far apart differs by at least 0.24 in its share, so this rule never counts less. Black has no colour, so 0.009 is added to each of the three first: black counts as grey, and red counts from about 70 of 255 on. The lava of the game flows, but its share changes by less than that: four films with much lava keep the number that they had.

## Dimmed seconds

An explosion in a small room can light the whole picture five times in a second. Such seconds used to be thrown away, and most of a run with them. Now `part` keeps them and dims them softly:

1. It knows for each of the 64 x 36 cells the light that is usual there: what the cell has most of the time in the 25 pictures around this one, or in the three seconds around it if that is more. A light floor is therefore usual and stays as it is.
2. It looks for the seconds with too many flashes. In these the light that is above the usual one is pulled back, and the whole picture gets darker by at most 14 percent. The first comes and goes over 5 pictures, the second over 20, so nobody sees a step.
3. It counts again and pulls harder, a fifth more each time, until nothing flashes too often. When all the light above the usual one is gone and it still flashes, as behind a waterfall, the light parts of the whole picture are pressed down evenly.

There are no blocks: the change is spread over the neighbours of a cell and is smooth between them. A white light that is pulled back takes a little of the colour around it, because grey on a coloured wall looks like a stain. Nothing gets brighter, and the seconds without a change are copied as they are.

When red flashes, all cells of that second get paler, down to a share of 0.65, with half a second before and after it in which the colour goes and comes back.

`part` counts a little more strictly than the limit asks for (a step of 0.085 and not 0.1), because the site packs the film once more for the browser and that moves the numbers a little. It counts the finished file in the same way. When that is not enough, it dims what it has packed once more, in four steps. A part that still flashes more than three times in a second is an error with the code `flashes`.

`avoid` is a list of parts in whole seconds, for example around secrets that the run did not need.

An error has a `code` (`disk`, `film`, `short`, `long`, `flashes`) and a sentence for people.

## The program

`nxfilm` does the same from the command line: `facts`, `raw`, `part` and `pack`. The site's `run-film.mjs` uses `facts` and `raw`. A program that has this crate inside can offer the same words by calling `nxfilm::main()`.

## Foreign files

A film from a stranger is only read by this crate. Sizes are checked before memory is taken, a reader holds one second and three pictures, and a block may only be copied from inside the picture. A second that ends too early or too late is an error. The reader never panics: `TRIES=10000 cargo test --release broken` breaks ten thousand films.

The result is the same on every computer, because all numbers are written out in the code and nothing is fused. The test compares a sum.
