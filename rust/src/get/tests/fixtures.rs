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
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../tests/get/data");
    for (name, data) in [
        ("old.zip", old),
        ("new.zip", new),
        ("list.txt", signed(&pair, body.as_bytes())),
        ("key.bin", key.to_vec()),
    ] {
        let path = format!("{folder}/{name}");
        if std::env::var_os("NX_GET_WRITE").is_some() {
            std::fs::create_dir_all(folder).unwrap();
            std::fs::write(&path, &data).unwrap();
        }
        assert!(
            std::fs::read(&path).is_ok_and(|found| found == data),
            "{path}"
        );
    }
}
