use super::*;

fn long(version: &str) -> Vec<u8> {
    let mut files = sample(version);
    let deep = format!(
        "ember/maps/map_one/{}",
        ["d".repeat(60), "e".repeat(60), "f".repeat(60)].join("/")
    );
    files.insert(2, Raw::stored(&format!("{deep}/far.png"), b"far away"));
    zip(&files)
}

fn part(id: &str, nextural: &str, version: &str, data: &[u8]) -> String {
    let release = release_of(version, data);
    format!(
        "\n[release {id}]\nversion = {version}\nnextural = {nextural}\nmade = 1700000000\nsize = {}\n\
         unpacked = {}\nfiles = {}\nsha256 = {}\ntree = {}\nmanifest = {}\n",
        release.size,
        release.unpacked,
        release.files,
        text(&release.sha256),
        text(&release.tree),
        text(&release.manifest),
    )
}

#[test]
fn the_files_for_the_c_test_are_current() {
    let (old, new) = (long("1.0.0"), long("1.1.0"));
    let body = [
        "format = 1\nserial = 5\nmade = 1700000000\nuntil = 1710000000\n\n[mod ember]\ntitle = Ember\nauthor = Somebody\nabout = A mod for a test.\n".to_owned(),
        part("ember", "1.1.0", "1.1.0", &new)
            + "saves_from = 1.0.0\nrequires = later >= 1.2, base_lib = 2, tools\n",
        part("ember", "1.0.0", "1.0.0", &old),
        "\n[mod later]\ntitle = Later\n".to_owned(),
        part("later", "9.0.0", "1.0.0", &old),
    ]
    .concat();
    let (pair, key) = pair(7);
    on_disk(
        "",
        &[
            ("old.zip".into(), old),
            ("new.zip".into(), new),
            ("list.txt".into(), signed(&pair, body.as_bytes())),
            ("key.bin".into(), key.to_vec()),
        ],
    );
}

#[test]
fn incomplete_mods_for_the_disk_page() {
    let needs = (0..17)
        .map(|i| format!("library{i}"))
        .collect::<Vec<_>>()
        .join(",");
    let archive = |field: &str| {
        let text = format!("format=1\nid=ember\ntitle=Ember\nversion=1.0.1\n{field}\n");
        zip(&[Raw::stored("ember/mod.txt", text.as_bytes())])
    };
    on_disk(
        "",
        &[
            ("missing-map.zip".into(), archive("[map yard]\ntitle=Yard")),
            (
                "missing-episode.zip".into(),
                archive(
                    "[campaign main]\ntitle=Main\nepisode=first\n[episode first]\ntitle=First\nmaps=yard ending",
                ),
            ),
            (
                "missing-script.zip".into(),
                archive("script=scripts/main.luau"),
            ),
            (
                "missing-data.zip".into(),
                archive("gamedata=gamedata/main.gd"),
            ),
            (
                "many-needs.zip".into(),
                archive(&format!("requires={needs}")),
            ),
        ],
    );
}
