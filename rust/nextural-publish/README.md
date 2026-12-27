# nextural-publish

Checks a mod, films a run through one of its levels, and publishes both on nextural.dev after the author has pressed **Publish it** in the browser. The editor uses the library, people and agents use the program. Uploads are not open yet: until then `check` and `record` work, and `send` ends at once with the fault `closed`. The site checks every file again before a mod is public.

## The program

```bash
nextural-publish check yard
nextural-publish record yard
nextural-publish pictures yard pictures
nextural-publish part yard 4 40
nextural-publish send yard --say "The second door was missing in 1.0.0."
nextural-publish state yard
```

| Command | What it does |
|-|-|
| `check FOLDER` | What the site would refuse, as far as this computer can know it, each with its file, and what the site will show. It also says whether the site takes mods, and whether this version is public already |
| `record FOLDER` | A test player goes through the first level that has an exit, and the run is filmed. `--level MAP` takes another one, `--skill N` another difficulty. With `--myself` you play, with sound |
| `part FOLDER FROM TO` | Chooses the part that is shown, 2 to 90 whole seconds. After `record` the longest part without a secret is chosen already. Seconds that flash too often are dimmed |
| `pictures FOLDER OUT` | One picture for each second of the part, to look at before you publish |
| `send FOLDER` | Opens the browser and waits for up to ten minutes for the press there. Then it sends the files and waits for the checks, again for up to ten minutes. It ends with the address of the page, or with the reason why the mod is not public. `--no-film` publishes the mod alone, `--say TEXT` adds one line for the owner of the site |
| `state FOLDER` | Whether the version that was sent is public |

`--json` prints one object on each line. The program ends with 0 when it is done, 1 when something is refused, and 2 when it was called wrongly. It never asks for a password: the browser is signed in, the program is not.

The game is taken from the Steam library, or from `--game FOLDER`. The mod is installed there for the film, like a test run of the editor does it. Film and notes are kept in `.publish` of the work folder, `nextural-mods` in the home folder or `--work FOLDER`, and go away when the mod is public. If it is not, the film can be sent again.

If an upload breaks off, the program asks for the same file once more without a body. The site looks at the permission before the length, so its answer names the true reason. Windows drops an answer that comes before the end of an upload.

A mod may have 32 MiB packed, 128 MiB unpacked and 32 MiB in one file.

## The library

```rust
let mut mod_ = Publication::new(&folder, &game, &work)?;
let mut recording = mod_.record(&Take::Pilot { map: "yard__yard".into(), skill: 2 })?;
for event in recording.events() { }
let mut film = mod_.film();
mod_.part(4, 40)?;
let mut sending = mod_.send("", true)?;
for event in sending.events() { }
```

A sending ends with one of three events: `Published` with the address, `Back` with a sentence that says why not, or `Failed`. The fault `waits` means that the checks take longer than ten minutes. The mod may still become public, so say where to look.

`events` never waits, so a drawing loop can call it. `new` reads and compares every file and takes up to a few seconds for a large mod, and `part` can take several seconds when it has to pack again: call both from a thread. The program that uses the library begins `main` with the `--watch` lines of `nxrun`. `folder` is also what `tools/mods` of the site uses, so an author and the owner see the same faults.

A film belongs to exactly the files it was made with. When a file of the mod changes, `run` and `film` give nothing until there is a new one.

## Tests

`make test-publish`. The tests play the site and the browser themselves, on this computer only.
