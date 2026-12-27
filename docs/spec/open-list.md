# The open list: mods that anybody can publish

**Uploads are not open yet.** The code here can read this list already, but no released Nextural asks for it.

Once uploads are open, everybody who is signed in on nextural.dev can publish a mod. Such mods stand in a second list, the open list. The owner's list of [get-mods.md](get-mods.md) stays as it is.

| | Owner's list | Open list |
|-|-|-|
| Signed by | the owner's key, on his computer | the site key, on the server |
| Good because | the public half is built into the game | the owner's list names the site key, with an end date |
| Can carry | Nextural itself, mods | mods only, with the limits below |
| Each version is also signed by | nobody | the key of its author's account |
| Loaded by the game | as today | with Get mods, and for updates if a mod from it is installed |

The game checks all of this itself. The website shows the same mods and is not trusted by the game.

## 1. The owner allows a site key

A section in the owner's list, at most twice, anywhere among the other sections:

```
[open <64 hex digits: the public site key>]
until = 1806000000
```

- `until` is required, and at most 100 days after `made` of the list. A longer time refuses the whole owner's list, like every bad value.
- **Withdrawing:** the next owner's list does not have the section. A game that has seen it takes no older one, because it remembers the highest `serial`.
- **Changing:** for a while both keys stand there, the open list carries a signature of each, then the old one goes.
- There is no other statement and no other file. So the owner's key signs only what it signs today, and the protection against old lists is already there.

**Older versions.** 1.0.2 has no Get mods. The readers of 1.1.0-beta.1, beta.2 and the coming beta.3 skip a section with two words that they do not know. That was tried with their code: with none, one and two of these sections, all three read the same mods. They never ask for the open list.

## 2. The list

`GET /api/v1/open`, at most 524,288 bytes, the form of the owner's list with these differences:

```
NXOPEN1
sign = <key id of the site key> <signature>

format = 1
serial = 812
made = 1798290000
until = 1799499600
log = 1290 <64 hex digits>

[mod yard]
title = Yard
author = Rosa
about = A small yard with a lift.
key = <64 hex digits: the public key of the author>

[release yard]
version = 1.0.1
nextural = 1.1.0
made = 1798280000
size = 812345
unpacked = 2212345
files = 41
sha256 = <64 hex digits>
tree = <64 hex digits>
manifest = <64 hex digits>
sign = <128 hex digits: signature of the author's key>
```

| Rule | Reason |
|-|-|
| The signed message is `nextural open list 1\n` and the body | A signature of the one list never counts for the other |
| `until` is at most 15 days after `made`. The server signs the list again every day | An old list that somebody shows again is dead after two weeks |
| At most 256 mods, exactly one release for each. `size` at most 33,554,432, `unpacked` at most 134,217,728, one file at most 33,554,432 | The server must be able to check it |
| `[nextural]`, `[beta]` or `[open]` in it refuses the whole list | Such a list was made by somebody who tries something |
| `author` is the name that the account chose once. It is 3 to 24 letters, digits, spaces, `-`, `_` or `.`, and belongs to one account | What stands in `mod.txt` can be typed by anybody |
| `log` is for the owner's tool. Games skip it, also one that they cannot read | He sees there whether the server left something out |

**The author's signature** is Ed25519 over these 16 lines, each ended by a line feed. The first one is exactly this text, the others hold the value of the key with that name, and an empty line if there is none:

```
nextural mod version 1
key
id
version
nextural
made
size
unpacked
files
sha256
tree
manifest
saves_from
requires
title
about
```

Values stand as in the list, several values joined by a comma without spaces. Numbers and versions have their shortest form, `1.0.1` and never `01.0.1`. An entry of `requires` keeps the spaces it has in the list: `yard >= 1.0,outposts`.

So a signature is good for one purpose, one account, one mod, one version and one archive. A value cannot hold a line feed, so two different versions never give the same text. `author` is left out, because the owner can take a name away. The site makes it from the account.

## 3. What the game checks, in this order

1. The owner's list as today: signature, `serial`, times. No `[open]` section, or its `until` is over: the open list is not loaded, and the page shows the owner's mods only.
2. The size of the open list, then the signature with a key from step 1. At least one line has a known key, and every line with a known key is right.
3. The body with the strict reader and the rules of section 2. One wrong entry refuses the list.
4. `made` and `until` against the clock, `serial` against the highest one that was seen **from this site key**. The number is kept for each key, so a thief who signs with the highest possible number does not lock anybody out after the key was changed.
5. The author's signature of every release. 256 of them take 23 ms on a fast computer, in the background.
6. An entry that looks like the owner's is left out: an id, title or author that is the same as one in the owner's list, or looks the same (section 5), an id beside ids, a title beside titles, a name beside names. So is every id, title or name that is `nextural` or `foehn`, or has `nextural` anywhere in it. So even the server cannot show a mod with the id, the title or the author of the owner's, nor one that section 5 counts as the same. Titles that are only near stay in, for example "Outposts 2" or "The Outposts"; there "by NAME" is the difference. The owner's own account therefore needs another author's name for open mods than the one in his list.
7. When installing: everything of get-mods.md, "Installing". The strict archive takes only the kinds of files that the loader reads, so machine code is refused here whatever the lists say.
8. The author, section 4.

If step 2 to 5 fails, the owner's mods still work, and the page says "Mods by other makers cannot be loaded now."

## 4. What the game remembers

`modsget/makers.txt`, one line for each fact, written before a folder moves in:

```
serial = <site key> 812        (the last four keys)
known = <author's key>
mod = yard <author's key> <tree>
mod = outposts owner <tree>
```

While a new folder waits, a mod has two lines, the newer one first, so that the folder on the disk has its line whenever the game is cut off.

| Case | What happens |
|-|-|
| First mod of an author who is not `known` | One question before the download. Yes writes `known` |
| Newer version, same key, the folder still has the remembered `tree` | Update, with one press |
| Newer version, same key, folder changed | "Yours is different", as today |
| Another key than the remembered one, also from an author to the owner's list or back | Its own state and question. Never an update, never by itself. The old folder goes to `modsget/kept/` |
| No line for an installed mod: copied by hand, or from an older Nextural | "Yours is different", as today, with **Replace mine** |
| The file is gone | Everything asks again. Nothing is taken for known |

**"By itself" on the page Updates covers Nextural and the owner's list only.** Mods from the open list always need a press on a page that names the mod; the question about a new Nextural does not count for them. So nobody who holds the server can put a new version onto a computer without the player. The game looks for such updates when it asks the server for the owner's list, not in the hour after that, and only if an open mod is installed.

| Where | Words, at most 45 letters a line |
|-|-|
| First mod of an author | "Your first mod by NAME." / "nextural.dev checks files, it does not play\nthem. It holds maps, scripts, pictures and\nsounds, never programs." Button **Install**. The **Back** of the page leaves the question |
| Another key | "The maker of this mod is not the one you\ninstalled it from, or has a new key." Button **Take it from NAME** |
| In the list | "by NAME" beside each open mod |

## 5. Ids

- An id belongs to the account that published it first. The place is taken when the first version becomes public, not when it is sent.
- It is never free again, also when the mod is hidden, taken down, or the account is deleted. Otherwise a stranger could follow in the footsteps of a known mod.
- Ids of the owner's list are taken, and so are `foehn`, `mods` and everything with `nextural` in it. Two ids, titles or author names that look the same count as the same: small letters, only letters and digits, `0` as `o`, `1` and `i` as `l`, `3` as `e`, `4` as `a`, `5` as `s`, `7` as `t`, then `rn` as `m` and `vv` as `w`. `alike` in `rust/src/get/open.rs` and `like` in `workers/accounts/src/text.js` of the site do it in the same way, with the same examples in the tests.
- **The name of an author** can be chosen anew only until his first version is public.
- **Giving it on:** the owner of the site does it when the present maker asks for it from his own account. The new maker's next version has his key, and every player who has the mod gets the question above. Until then the list shows the name that belongs to the old key, or the new maker's if the old account is deleted.
- A version number is used once, and the next one is higher, also after a mod was taken down.

## 6. When the server falls into the wrong hands

The keys of the site and of the authors lie on the server, encrypted. The owner's key does not.

**What a broken-in server cannot do to a player:** bring Nextural itself up to a version of its own, install a program or anything outside the kinds of files of a mod, show a mod with the id, title or author of one in the owner's list, or as an update of one that came from there, install or update anything without a press, or go on after the owner has withdrawn the key, except to people from whom it can keep the new list, and to those at most until the end date. A bad mod still runs inside the sandbox of [sandbox.md](sandbox.md).

**What it can do, said plainly:** a player who presses Update for an open mod gets what the thief has signed. The game cannot tell that from the author's own work.

**After a break-in** the owner puts out a list without the section `[open ...]`. From then on every game that gets it takes nothing from the open list.

## 7. Tests that prove it

One file of examples for all three programs, `tests/get/data/open/`, made from throwaway seeds: a good pair of lists, the text that an author signs, and one file for each line here.

| Must be refused | |
|-|-|
| The whole open list | Signature of the owner's key or of another site key; the words of the other list in front; key withdrawn; `until` of the section over; list 16 days long; lower `serial` of the same key; `[nextural]`, `[beta]`, `[open]` in it; two releases; an author's signature from another id, version, key or archive; one changed letter in `title` |
| One entry | An id, title or author of the owner's list, also with `0` for `o`, `rn` for `m` or signs around it, and anything with `nextural` in it |
| Installing | A program in the archive, also with a right signature; a file above 32 MiB |
| By itself | Every open mod, with "By itself" chosen |
| Must work | Highest `serial` of a withdrawn key, then a new key with `serial` 1. Two site keys at once. `makers.txt` missing. The present readers of beta.1, beta.2 and beta.3 on an owner's list with the section |
