#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use serde_json::{Value, json};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

const HOST: &str = r#"#!/bin/sh
cd "$(dirname "$1")" || exit 1
seconds=$(sed -n 's/^seconds = //p' mods/test_run.txt)
cat mods/active.txt mods/test_run.txt > ../seen.txt
for log in mods/loader.log mods/loader-2.log mods/loader-3.log mods/loader-4.log; do
    [ -d "$log" ] || [ -L "$log" ] || { [ -f "$log" ] && [ ! -w "$log" ]; } || break
done
rm -f "$log" || exit 1
printf 'test run: playing demo__yard\nerror: a pretend \033[31mproblem\n' > "$log"
printf '[0.00] info: script says hi\n' > mods/demo/log.txt
cp ../shot.bmp mods/test_shot_1.bmp
printf 'touched by the run\n' > mods/active.txt
echo $$ > ../host.pid
route=$(sed -n 's/^route = //p' mods/test_run.txt)
place="0 0 0" n=0 shots=0
[ "$route" = 0 ] || echo "ready $route 3" > mods/test_steps.log
while [ "$route" != 0 ]; do
    [ -f mods/test_steps.txt ] || { sleep 0.02; continue; }
    mv mods/test_steps.txt ../orders
    cat ../orders >> ../steps.txt
    grep -q "^end" ../orders && break
    while read -r what rest; do
        [ "$what" != keep ] || continue
        n=$((n + 1)) how=done ended=0 foes=
        case $what in
        foes) foes=" 7 900 0 100" ;;
        put) place=$rest ;;
        go) place=$(echo "$rest" | awk '{print $(NF-2), $(NF-1), $NF}') ;;
        shot) shots=$((shots + 1)); cp ../shot.bmp mods/test_shot_$shots.bmp ;;
        use) ended=3 ;;
        esac
        [ "$what" != go ] || [ ! -f ../blocked ] || how=stuck
        [ ! -f ../lies ] || place="nan -inf 1e39 \033[31m"
        echo "$n $how 0 $place 0 180 0 20 $n.5 $ended $shots -1 1 0 0 1 0 0 0 0 0 0 0 40 0 0 0 0 0 0 0 0 0 0 0 0 9 0 0$foes"
        [ $how = done ] || break
    done < ../orders >> mods/test_steps.log
done
while [ "$seconds" = 300 ] && [ "$route" = 0 ]; do sleep 0.1; done
echo 'test run: done' >> "$log"
"#;
const ACTIVE: &str = "format = 1\nenabled = mine\n";

struct Bench {
    root: PathBuf,
}

impl Bench {
    fn new(name: &str) -> Self {
        let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("game/mods")).unwrap();
        fs::write(root.join("game/Zortch.exe"), "stand-in").unwrap();
        fs::write(root.join("game/mods/active.txt"), ACTIVE).unwrap();
        fs::write(root.join("host"), HOST).unwrap();
        fs::set_permissions(root.join("host"), fs::Permissions::from_mode(0o755)).unwrap();
        let mut bmp = vec![0; 54];
        bmp[..2].copy_from_slice(b"BM");
        for (at, value) in [(10, 54u32), (18, 64), (22, 48), (26, 1 | 24 << 16)] {
            bmp[at..at + 4].copy_from_slice(&value.to_le_bytes());
        }
        bmp.extend((0..64 * 48 * 3).map(|i| (i % 251) as u8));
        fs::write(root.join("shot.bmp"), bmp).unwrap();
        Self { root }
    }

    fn mods(&self, name: &str) -> PathBuf {
        self.root.join("game/mods").join(name)
    }

    fn work(&self, name: &str) -> PathBuf {
        self.root.join("work").join(name)
    }

    fn start(&self) -> Session {
        self.start_with(&["--loading", "60"])
    }

    fn start_with(&self, more: &[&str]) -> Session {
        let checker =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../build/tools/nextural-check");
        assert!(
            checker.is_file(),
            "build it with: make build/tools/nextural-check"
        );
        Session::new(self.server().arg("--check").arg(checker).args(more))
    }

    fn server(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_nextural-mcp"));
        command
            .arg("--game")
            .arg(self.root.join("game"))
            .arg("--work")
            .arg(self.root.join("work"))
            .arg("--foehn")
            .arg(self.root.join("host"));
        command
    }

    fn put_right(&self) -> bool {
        let gone = fs::read_to_string(self.root.join("host.pid"))
            .is_ok_and(|pid| !Path::new("/proc").join(pid.trim()).join("exe").exists());
        gone && fs::read_to_string(self.mods("active.txt")).is_ok_and(|t| t == ACTIVE)
            && !self.mods("test_run.lock").exists()
            && !self.mods("test_run.txt").exists()
            && !self.mods("test_shot_1.bmp").exists()
            && !self.mods("test_steps.txt").exists()
            && !self.mods("test_steps.log").exists()
    }

    fn wait_until(&self, what: &str, good: impl Fn(&Self) -> bool) {
        let started = Instant::now();
        while !good(self) {
            assert!(
                started.elapsed() < Duration::from_secs(20),
                "waiting: {what}"
            );
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

struct Session {
    child: Child,
    input: Option<ChildStdin>,
    lines: Receiver<Value>,
    next: u64,
    modern: bool,
}

impl Session {
    fn new(command: &mut Command) -> Self {
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let out = BufReader::new(child.stdout.take().unwrap());
        let (send, lines) = channel();
        std::thread::spawn(move || {
            for line in out.lines().map_while(Result::ok) {
                let message = serde_json::from_str(&line).expect("stdout carries only JSON");
                let _ = send.send(message);
            }
        });
        Self {
            input: child.stdin.take(),
            child,
            lines,
            next: 0,
            modern: true,
        }
    }

    fn raw(&mut self, line: &[u8]) {
        let input = self.input.as_mut().unwrap();
        input.write_all(line).unwrap();
        input.write_all(b"\n").unwrap();
    }

    fn send(&mut self, method: &str, mut params: Value) -> u64 {
        self.next += 1;
        if self.modern && params.get("_meta").is_none() {
            params["_meta"] = json!({
                "io.modelcontextprotocol/protocolVersion": "2026-07-28",
                "io.modelcontextprotocol/clientCapabilities": {},
            });
        }
        let message =
            json!({"jsonrpc": "2.0", "id": self.next, "method": method, "params": params});
        self.raw(message.to_string().as_bytes());
        self.next
    }

    fn receive(&self) -> Value {
        self.lines
            .recv_timeout(Duration::from_secs(90))
            .expect("an answer")
    }

    fn ask(&mut self, method: &str, params: Value) -> Value {
        let id = self.send(method, params);
        let answer = self.receive();
        assert_eq!(answer["id"], id);
        answer
    }

    fn call(&mut self, name: &str, arguments: Value) -> (bool, String, Value) {
        let answer = self.ask("tools/call", json!({"name": name, "arguments": arguments}));
        outcome(&answer)
    }

    fn good(&mut self, name: &str, arguments: Value) -> Value {
        let (good, text, _) = self.call(name, arguments);
        assert!(good, "{name}: {text}");
        serde_json::from_str(&text).unwrap_or(Value::String(text))
    }

    fn bad(&mut self, name: &str, arguments: Value) -> String {
        let (good, text, _) = self.call(name, arguments.clone());
        assert!(!good, "{name} {arguments}: {text}");
        text
    }

    fn make_demo(&mut self) {
        self.good(
            "create_mod",
            json!({"id": "demo", "title": "Demo", "kind": "mod"}),
        );
        self.good("install_mod", json!({"id": "demo"}));
    }

    fn end(mut self) {
        drop(self.input.take());
        let started = Instant::now();
        while self.child.try_wait().unwrap().is_none() {
            assert!(started.elapsed() < Duration::from_secs(20), "server exit");
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn outcome(answer: &Value) -> (bool, String, Value) {
    let result = &answer["result"];
    let text = result["content"][0]["text"]
        .as_str()
        .unwrap_or_else(|| panic!("no text: {answer}"));
    (
        result["isError"] == false,
        text.to_owned(),
        result["content"].clone(),
    )
}

fn plan() -> Value {
    json!({
        "texture": "tile514",
        "start": {"at": [128, 0, 384], "angle": 0},
        "exit": {"kind": "button", "at": [896, 64, 256], "angle": 90},
        "rooms": [
            {"name": "hall", "min": [0, 0, 0], "max": [512, 256, 512]},
            {"name": "yard", "min": [640, 0, 0], "max": [1152, 256, 512]},
        ],
        "corridors": [{"from": "hall", "to": "yard", "width": 128, "height": 192}],
        "lights": [{"at": [256, 200, 256], "radius": 600}],
        "actors": [{"kind": "beast_brute", "at": [900, 0, 100], "angle": 90}],
    })
}

fn with(mut value: Value, key: &str, more: Value) -> Value {
    value[key] = more;
    value
}

#[test]
fn the_guide_answers_common_wishes() {
    let bench = Bench::new("wishes");
    let mut s = bench.start();
    for wish in [
        "waterfall",
        "rising water",
        "two players press two buttons",
        "see-through bars",
        "last run to the exit",
    ] {
        let found = s.good("search_docs", json!({"query": wish}));
        assert!(found.to_string().contains("docs/"), "{wish}: {found}");
    }
    s.end();
}

#[test]
fn speaks_the_current_and_the_older_protocol() {
    let bench = Bench::new("protocol");
    let mut s = bench.start();
    let found = s.ask("server/discover", json!({}));
    let found = &found["result"];
    assert_eq!(found["resultType"], "complete");
    assert_eq!(found["supportedVersions"][0], "2026-07-28");
    assert!(found["ttlMs"].is_u64() && found["cacheScope"] == "public");
    assert_eq!(
        found["_meta"]["io.modelcontextprotocol/serverInfo"]["name"],
        "nextural-mcp"
    );
    let first = s.ask("tools/list", json!({}))["result"]["tools"].clone();
    for tool in first.as_array().unwrap() {
        assert_eq!(tool["inputSchema"]["additionalProperties"], false);
        assert!(tool["description"].as_str().unwrap().len() > 40);
    }
    let resources = s.ask("resources/list", json!({}))["result"]["resources"].clone();
    let uri = resources[0]["uri"].clone();
    let read = s.ask("resources/read", json!({"uri": uri}));
    assert!(read["result"]["contents"][0]["text"].is_string());
    let read = s.ask("resources/read", json!({"uri": "file:///etc/passwd"}));
    assert_eq!(read["error"]["code"], -32602);
    let prompt = s.ask(
        "prompts/get",
        json!({"name": "make_a_mod", "arguments": {"idea": "a flooded lab"}}),
    );
    let text = &prompt["result"]["messages"][0]["content"]["text"];
    assert!(text.as_str().unwrap().contains("a flooded lab"));
    let told = format!("{first} {text}");
    let named = told
        .split(|c: char| !c.is_ascii_alphanumeric() && !"/_.-".contains(c))
        .map(|w| w.trim_end_matches('.'))
        .filter(|w| w.contains('.') && (w.starts_with("docs/") || w.starts_with("examples/")));
    for path in named.clone() {
        let (good, text, _) = s.call("read_doc", json!({"path": path}));
        assert!(good && text.len() > 100, "{path}: {text}");
    }
    assert!(named.count() > 1);
    assert_eq!(s.ask("ping", json!({}))["error"]["code"], -32601);

    let version = |v: &str| json!({"_meta": {"io.modelcontextprotocol/protocolVersion": v}});
    let refused = s.ask("tools/list", version("2031-01-01"));
    assert_eq!(refused["error"]["code"], -32022);
    assert_eq!(refused["error"]["data"]["requested"], "2031-01-01");
    assert_eq!(refused["error"]["data"]["supported"][0], "2026-07-28");
    let refused = s.ask("tools/list", version("2026-07-28"));
    assert_eq!(refused["error"]["code"], -32602);

    s.modern = false;
    assert_eq!(s.ask("tools/list", json!({}))["error"]["code"], -32602);
    for (asked, given) in [
        ("2025-06-18", "2025-06-18"),
        ("2025-11-25", "2025-11-25"),
        ("1999-01-01", "2025-11-25"),
    ] {
        let hello = json!({"protocolVersion": asked, "capabilities": {}, "clientInfo": {"name": "t", "version": "1"}});
        let hello = s.ask("initialize", hello);
        assert_eq!(hello["result"]["protocolVersion"], given);
    }
    s.raw(br#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#);
    assert_eq!(s.ask("ping", json!({}))["result"], json!({}));
    let list = s.ask("tools/list", json!({}));
    assert_eq!(list["result"]["tools"], first);
    assert!(list["result"].get("resultType").is_none());
    s.end();
}

#[test]
fn refuses_broken_messages_and_goes_on() {
    let bench = Bench::new("broken");
    let mut s = bench.start();
    for (line, code) in [
        (r#"{"jsonrpc":"2.0","id":1,"method":"#, -32700),
        ("\u{1}\u{2}", -32700),
        ("[]", -32600),
        (r#"[{"jsonrpc":"2.0","id":1,"method":"ping"}]"#, -32600),
        ("7", -32600),
        (r#"{"id":1,"method":"ping"}"#, -32600),
        (r#"{"jsonrpc":"2.0","id":null,"method":"ping"}"#, -32600),
        (r#"{"jsonrpc":"2.0","id":1.5,"method":"ping"}"#, -32600),
        (r#"{"jsonrpc":"2.0","id":{},"method":"ping"}"#, -32600),
        (r#"{"jsonrpc":"2.0","id":1,"method":5}"#, -32600),
        (
            r#"{"jsonrpc":"2.0","id":1,"method":"ping","params":[1]}"#,
            -32600,
        ),
    ] {
        s.raw(line.as_bytes());
        assert_eq!(s.receive()["error"]["code"], code, "{line}");
    }
    s.raw("[".repeat(100_000).as_bytes());
    assert_eq!(s.receive()["error"]["code"], -32700);
    s.raw(&vec![b'x'; 17 << 20]);
    assert_eq!(s.receive()["error"]["code"], -32600);
    s.raw(br#"{"jsonrpc":"2.0","id":9,"result":{}}"#);
    s.raw(br#"{"jsonrpc":"2.0","method":"notifications/nothing"}"#);
    assert_eq!(s.ask("no/such", json!({}))["error"]["code"], -32601);
    let unknown = s.ask("tools/call", json!({"name": "delete_everything"}));
    assert_eq!(unknown["error"]["code"], -32602);
    assert_eq!(s.ask("tools/call", json!({}))["error"]["code"], -32602);
    assert!(s.ask("tools/list", json!({}))["result"].is_object());
    s.end();
}

#[test]
fn refuses_hostile_arguments() {
    let bench = Bench::new("hostile");
    let mut s = bench.start();
    s.make_demo();
    fs::write(bench.root.join("secret.txt"), "secret").unwrap();
    symlink(
        bench.root.join("secret.txt"),
        bench.work("demo/scripts/a.luau"),
    )
    .unwrap();
    symlink(&bench.root, bench.work("demo/gamedata")).unwrap();
    for path in [
        "../../secret.txt",
        "/etc/hosts.txt",
        "scripts/../../x.luau",
        "scripts\\..\\..\\x.luau",
        "C:\\x.txt",
        "scripts/a.luau",
        "gamedata/x.gd",
        "scripts/x.exe",
        "store.dat",
        "save/demo/slot0.txt",
        "scripts/x\u{0}.luau",
        "",
    ] {
        s.bad(
            "write_file",
            json!({"id": "demo", "path": path, "text": "x"}),
        );
        s.bad("read_mod", json!({"id": "demo", "path": path}));
    }
    assert_eq!(fs::read(bench.root.join("secret.txt")).unwrap(), b"secret");
    for id in [
        "..",
        "../work/demo",
        "demo/scripts",
        "/",
        "Demo",
        "con",
        "nothere",
    ] {
        s.bad(
            "write_file",
            json!({"id": id, "path": "mod.txt", "text": "x"}),
        );
        for tool in ["check_mod", "install_mod", "run_game", "walk_through"] {
            s.bad(tool, json!({"id": id}));
        }
    }
    let file = |more: Value| {
        let mut all = json!({"id": "demo", "path": "scripts/b.luau"});
        for (k, v) in more.as_object().unwrap() {
            all[k] = v.clone();
        }
        all
    };
    let size = 8 * 1024 * 1024 + 1;
    for (tool, arguments, why) in [
        ("write_file", file(json!({})), "either text or base64"),
        (
            "write_file",
            file(json!({"text": "a", "base64": "YQ=="})),
            "either text or base64",
        ),
        (
            "write_file",
            file(json!({"base64": "%%%"})),
            "not valid base64",
        ),
        (
            "write_file",
            file(json!({"text": "a", "mode": 511})),
            "no field mode",
        ),
        ("write_file", file(json!({"text": 5})), "type string"),
        (
            "write_file",
            file(json!({"text": "a".repeat(size)})),
            "at most",
        ),
        (
            "run_game",
            json!({"id": "demo", "seconds": 100_000}),
            "between 1 and 600",
        ),
        (
            "run_game",
            json!({"id": "demo", "seconds": -1}),
            "between 1 and 600",
        ),
        (
            "run_game",
            json!({"id": "demo", "seconds": 1.5}),
            "type integer",
        ),
        (
            "run_game",
            json!({"id": "demo", "screenshots": 1000}),
            "between 0 and 6",
        ),
        (
            "run_game",
            json!({"id": "demo", "skill": "god"}),
            "must be one of",
        ),
        (
            "run_game",
            json!({"id": "demo", "map": "x\nshots = 9"}),
            "letters, digits",
        ),
        (
            "run_game",
            json!({"id": "demo", "host": "/bin/sh"}),
            "no field host",
        ),
        ("run_game", json!({"id": "demo", "steps": []}), "at least 1"),
        (
            "run_game",
            json!({"id": "demo", "steps": vec![json!({"do": "use"}); 101]}),
            "at most 100",
        ),
        (
            "run_game",
            json!({"id": "demo", "steps": [{"do": "keep"}]}),
            "must be one of",
        ),
        (
            "run_game",
            json!({"id": "demo", "steps": ["use\nend"]}),
            "type object",
        ),
        (
            "run_game",
            json!({"id": "demo", "steps": [{"at": [1, 2, 3]}]}),
            "needs do",
        ),
        (
            "run_game",
            json!({"id": "demo", "steps": [{"do": "go", "at": [1, 2]}]}),
            "at least 3",
        ),
        (
            "run_game",
            json!({"id": "demo", "steps": [{"do": "wait", "for": "still\nshot"}]}),
            "must be one of",
        ),
        (
            "run_game",
            json!({"id": "demo", "steps": [{"do": "wait", "seconds": -1e300}]}),
            "between 0 and 600",
        ),
        (
            "run_game",
            json!({"id": "demo", "steps": [{"do": "use", "script": "x"}]}),
            "no field script",
        ),
        (
            "run_game",
            json!({"id": "demo", "steps": [{"do": "use"}], "screenshots": 2}),
            "do\": \"picture",
        ),
        (
            "run_game",
            json!({"id": "demo", "map": "nowhere", "steps": [{"do": "use"}]}),
            "no map called nowhere",
        ),
        (
            "walk_through",
            json!({"id": "demo", "map": "../yard"}),
            "letters, digits",
        ),
        (
            "walk_through",
            json!({"id": "demo", "seconds": 5}),
            "between 10 and 600",
        ),
        (
            "walk_through",
            json!({"id": "demo", "steps": [{"do": "use"}]}),
            "no field steps",
        ),
        (
            "describe_map",
            json!({"map": "../../work/demo", "id": "demo"}),
            "links and special files",
        ),
        (
            "describe_map",
            json!({"map": "e1m1", "at": [1, 2]}),
            "at least 3",
        ),
        (
            "describe_map",
            json!({"map": "e1m1", "at": [1, 2, "x"]}),
            "type number",
        ),
        (
            "describe_map",
            json!({"map": "e1m1", "radius": 1_000_000}),
            "between 64 and 8192",
        ),
        ("list_stock_maps", json!({"game": "/"}), "no field game"),
        (
            "build_map",
            json!({"id": "demo", "map": "../yard", "plan": plan()}),
            "map name",
        ),
        (
            "build_map",
            json!({"id": "nothere", "map": "yard", "plan": plan()}),
            "nothere",
        ),
        (
            "build_map",
            json!({"id": "demo", "map": "yard", "plan": {"rooms": []}}),
            "needs",
        ),
        (
            "build_map",
            json!({"id": "demo", "map": "yard", "plan": with(plan(), "rooms", json!(vec![json!({}); 401]))}),
            "at most 400",
        ),
        (
            "build_map",
            json!({"id": "demo", "map": "yard", "plan": with(plan(), "script", json!("x"))}),
            "script",
        ),
        (
            "build_map",
            json!({"id": "demo", "map": "yard", "plan": with(plan(), "lightmap", json!(65536))}),
            "one of: 128",
        ),
        (
            "build_map",
            json!({"id": "demo", "map": "yard", "plan": with(plan(), "rooms", json!([{"name": "a", "min": [0, 0, 0], "max": [1e30, 1, 1]}]))}),
            "max",
        ),
        ("check_mod", json!({}), "needs id"),
        ("check_mod", json!([]), "type object"),
        (
            "create_mod",
            json!({"id": "two", "title": "T\nscript = x", "kind": "mod"}),
            "one line",
        ),
        (
            "create_mod",
            json!({"id": "two", "title": "T", "kind": "campaign"}),
            "needs maps",
        ),
        (
            "create_mod",
            json!({"id": "two", "title": "T", "kind": "campaign", "maps": ["ending"]}),
            "not a map name",
        ),
        (
            "create_mod",
            json!({"id": "demo", "title": "T", "kind": "mod"}),
            "already a mod",
        ),
    ] {
        let said = s.bad(tool, arguments);
        assert!(said.contains(why), "{tool}: {said}");
    }
    assert!(!bench.work("two").exists());
    assert!(
        s.bad("install_mod", json!({"id": "demo"}))
            .contains("links")
    );
    fs::create_dir(bench.mods("theirs")).unwrap();
    s.good(
        "create_mod",
        json!({"id": "theirs", "title": "T", "kind": "mod"}),
    );
    assert!(
        s.bad("install_mod", json!({"id": "theirs"}))
            .contains("left alone")
    );
    s.end();
}

#[test]
fn makes_checks_installs_and_plays_a_mod() {
    let bench = Bench::new("whole");
    let mut s = bench.start();
    s.good(
        "create_mod",
        json!({"id": "demo", "title": "Demo", "kind": "campaign", "maps": ["yard"]}),
    );
    let found = s.good("check_mod", json!({"id": "demo"}));
    assert_eq!(found["passed"], false);
    assert!(found["problems"].to_string().contains("yard"));
    s.bad("install_mod", json!({"id": "demo"}));
    let endless = "format = 1\nid = demo\ntitle = Demo\nversion = 1.0.0\n[campaign demo]\ntitle = Demo\nendless = 1\nepisode = down\n[episode down]\ntitle = Down\nmaps = yard ending\n";
    s.good(
        "write_file",
        json!({"id": "demo", "path": "mod.txt", "text": endless}),
    );
    let found = s.good("check_mod", json!({"id": "demo"}));
    assert_eq!(found["passed"], true, "{found}");
    let manifest = "format = 1\nid = demo\ntitle = Demo\nversion = 1.0.0\nscript = scripts/main.luau\ngamedata = gamedata/a.gd\n";
    for (path, text) in [
        ("mod.txt", manifest),
        ("scripts/main.luau", "log.info(\"hi\""),
        (
            "gamedata/a.gd",
            "[beast_brute]\nhealth *= 2\nnonsense = 3\n",
        ),
    ] {
        s.good(
            "write_file",
            json!({"id": "demo", "path": path, "text": text}),
        );
    }
    let found = s.good("check_mod", json!({"id": "demo"}))["problems"].to_string();
    assert!(
        found.contains("main.luau") && found.contains("unknown key"),
        "{found}"
    );
    assert!(!found.contains(bench.root.to_str().unwrap()), "{found}");
    s.good(
        "write_file",
        json!({"id": "demo", "path": "scripts/main.luau", "text": "log.info(\"hi\")"}),
    );
    s.good("write_file", json!({"id": "demo", "path": "gamedata/a.gd", "base64": "W2JlYXN0X2JydXRlXQpoZWFsdGggKj0gMgo="}));
    assert_eq!(s.good("check_mod", json!({"id": "demo"}))["passed"], true);
    s.good("install_mod", json!({"id": "demo"}));
    let (good, text, content) = s.call(
        "run_game",
        json!({"id": "demo", "map": "yard", "seconds": 1, "skill": "maxed"}),
    );
    assert!(good, "{text}");
    let report: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(report["result"], "finished", "{text}");
    assert_eq!(report["screenshots"], 1);
    assert_eq!(report["problems"][0], "error: a pretend [31mproblem");
    assert!(
        report["script_log"]
            .as_str()
            .unwrap()
            .contains("script says hi")
    );
    assert_eq!(content[1]["type"], "image");
    assert_eq!(content[1]["mimeType"], "image/png");
    assert!(
        content[1]["data"]
            .as_str()
            .unwrap()
            .starts_with("iVBORw0KGgo")
    );
    let seen = fs::read_to_string(bench.root.join("seen.txt")).unwrap();
    assert!(
        seen.contains("enabled = demo\n") && seen.contains("skill = 5\n"),
        "{seen}"
    );
    bench.wait_until("clean up", Bench::put_right);
    let again = s.good("stop_run", json!({}));
    assert_eq!(again["result"], "finished");
    s.end();

    let saved = bench.root.join("saved/pictures");
    for count in 1..=2 {
        let mut call = bench.server();
        call.arg("--call").arg("--images").arg(&saved);
        call.args(["run_game", r#"{"id": "demo", "seconds": 1}"#]);
        let output = call.output().unwrap();
        assert!(output.status.success(), "{output:?}");
        assert_eq!(fs::read_dir(&saved).unwrap().count(), count);
    }
}

#[test]
fn a_player_walks_a_route_and_through_a_level() {
    let bench = Bench::new("route");
    let mut s = bench.start();
    s.good(
        "create_mod",
        json!({"id": "demo", "title": "Demo", "kind": "campaign", "maps": ["yard"]}),
    );
    s.good(
        "build_map",
        json!({"id": "demo", "map": "yard", "plan": plan()}),
    );
    s.good("install_mod", json!({"id": "demo"}));
    let steps = json!([
        {"do": "go", "at": [900, 0, 400]},
        {"do": "look", "at": [900, 100, 100]},
        {"do": "picture"},
        {"do": "fire", "seconds": 2},
        {"do": "wait", "for": "still"},
        {"do": "fight"},
        {"do": "go", "at": [5000, 0, 5000]},
        {"do": "jump"},
    ]);
    let (good, text, content) = s.call("run_game", json!({"id": "demo", "steps": steps}));
    assert!(good, "{text}");
    let report: Value = serde_json::from_str(&text).unwrap();
    let told = report["steps"].as_array().unwrap();
    assert_eq!(told.len(), 7, "{text}");
    assert_eq!(report["result"], "a step failed", "{text}");
    assert_eq!(told[0]["room"], "yard", "{text}");
    let nobody = told[5]["note"].as_str().unwrap();
    assert!(nobody.contains("No enemy"), "{text}");
    assert_eq!(told[0]["at"], json!([900, 0, 400]), "{text}");
    assert_eq!(told[0]["health"], 180);
    assert_eq!(told[0]["ammo"], "pistol 49");
    assert_eq!(told[0]["keys"], "red");
    assert_eq!(told[2]["picture"], 1);
    assert!(told[6]["failed"].as_str().unwrap().contains("no floor"));
    assert!(report["problem"].as_str().unwrap().contains("Step 7"));
    assert_eq!(content.as_array().unwrap().len(), 3);
    let seen = fs::read_to_string(bench.root.join("steps.txt")).unwrap();
    assert!(
        seen.contains("\nfire 120 \nwait 1200 still\nfight 1200\nshot\nend\n"),
        "{seen}"
    );
    bench.wait_until("clean up", Bench::put_right);

    let (good, text, content) = s.call("walk_through", json!({"id": "demo"}));
    assert!(good, "{text}");
    let report: Value = serde_json::from_str(&text).unwrap();
    let result = report["result"].as_str().unwrap();
    assert!(result.starts_with("reached the exit"), "{text}");
    assert_eq!(report["pictures"].as_array().unwrap().len(), 3, "{text}");
    assert_eq!(report["enemies"]["left_alive"], 1, "{text}");
    assert_eq!(content.as_array().unwrap().len(), 4);

    let report = s.good(
        "run_game",
        json!({"id": "demo", "from": [900, 0, 400], "steps": [{"do": "wait"}, {"do": "use"}, {"do": "wait"}]}),
    );
    assert_eq!(report["steps"][0]["at"], json!([900, 0, 400]), "{report}");
    let missed = report["steps"][1]["failed"].as_str().unwrap();
    assert!(missed.contains("nothing was pressed"), "{report}");
    assert_eq!(report["steps"].as_array().unwrap().len(), 2, "{report}");
    let nowhere = json!({"id": "demo", "from": [9000, 0, 9000], "steps": [{"do": "wait"}]});
    let report = s.good("run_game", nowhere);
    assert!(
        report["problem"].as_str().unwrap().contains("no floor"),
        "{report}"
    );
    s.bad("run_game", json!({"id": "demo", "from": [900, 0, 400]}));
    let report = s.good("walk_through", json!({"id": "demo", "real_health": true}));
    assert!(
        report["about_health"].as_str().unwrap().contains("real"),
        "{report}"
    );

    fs::write(bench.root.join("blocked"), "").unwrap();
    let report = s.good("walk_through", json!({"id": "demo"}));
    assert_eq!(report["result"], "got stuck", "{report}");
    let why = report["stuck"]["why"].as_str().unwrap();
    assert!(
        why.contains("in the way") && why.contains("exitbutton"),
        "{why}"
    );
    fs::write(bench.root.join("lies"), "").unwrap();
    let report = s.good("walk_through", json!({"id": "demo"}));
    assert!(report["result"].is_string(), "{report}");
    let far = json!([{"do": "wait"}, {"do": "look", "at": [1e300, -1e300, 0]}]);
    let report = s.good("run_game", json!({"id": "demo", "steps": far}));
    assert!(!report["steps"].as_array().unwrap().is_empty(), "{report}");
    bench.wait_until("clean up", Bench::put_right);
    s.end();
}

#[test]
fn builds_and_measures_maps() {
    let bench = Bench::new("maps");
    let mut s = bench.start();
    assert!(s.bad("list_stock_maps", json!({})).contains("stock maps"));
    s.good(
        "create_mod",
        json!({"id": "demo", "title": "Demo", "kind": "campaign", "maps": ["yard"]}),
    );
    let made = s.good(
        "build_map",
        json!({"id": "demo", "map": "yard", "plan": plan()}),
    );
    assert!(made["files"].to_string().contains("maps/map_yard/map.mdx4"));
    let checked = s.good("check_mod", json!({"id": "demo"}));
    assert_eq!(checked["passed"], true, "{checked}");

    let folder = bench.work("demo/maps/map_yard");
    let before = fs::read(folder.join("map.mdx4")).unwrap();
    fs::write(folder.join("map.zone"), "from another tool").unwrap();
    fs::write(folder.join("notes.png"), "mine").unwrap();
    let wrong = with(plan(), "corridors", json!([{"from": "hall", "to": "moon"}]));
    s.bad(
        "build_map",
        json!({"id": "demo", "map": "yard", "plan": wrong}),
    );
    assert_eq!(fs::read(folder.join("map.mdx4")).unwrap(), before);
    s.good(
        "build_map",
        json!({"id": "demo", "map": "yard", "plan": plan()}),
    );
    assert_eq!(fs::read(folder.join("notes.png")).unwrap(), b"mine");
    let left: Vec<_> = fs::read_dir(bench.work(".build")).unwrap().collect();
    assert!(left.is_empty(), "{left:?}");

    let paint = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGP4z8AAAAMBAQDJ/pLvAAAAAElFTkSuQmCC";
    for name in [
        "mapskin/moonglass",
        "mapskin/moonglass_add",
        "mapskin/other",
    ] {
        let path = format!("{name}.png");
        s.good(
            "write_file",
            json!({"id": "demo", "path": path, "base64": paint}),
        );
    }
    let turned = json!({"id": "demo", "map": "yard", "change": {"wall": "moonglass"}});
    s.good("build_map", turned);
    assert!(folder.join("moonglass.png").exists() && folder.join("moonglass_add.png").exists());
    assert!(!folder.join("other.png").exists());
    let kept = fs::read_to_string(folder.join("plan.txt")).unwrap();
    assert!(
        kept.contains("moonglass") && kept.contains("\"hall\""),
        "{kept}"
    );
    let own = kept
        .replacen('{', "{\n\n  \"draft\" : true,", 1)
        .replace("600", "6.00e2");
    fs::write(folder.join("plan.txt"), &own).unwrap();
    let change = json!({"wall": "tile157"});
    s.good(
        "build_map",
        json!({"id": "demo", "map": "yard", "change": change}),
    );
    let after = fs::read_to_string(folder.join("plan.txt")).unwrap();
    assert_eq!(after, own.replace("moonglass", "tile157"));
    let change = json!({
        "actors": [{"kind": "beast_brutte", "at": [900, 0, 100]}],
        "blocks": [{"min": [9000, 0, 0], "max": [9100, 64, 64]}],
    });
    let made = s.good(
        "build_map",
        json!({"id": "demo", "map": "yard", "change": change}),
    );
    let told = made["warnings"].to_string();
    assert!(
        told.contains("actors[0] (actor beast_brutte)") && told.contains("blocks[0]: lies outside"),
        "{told}"
    );
    s.good(
        "delete_file",
        json!({"id": "demo", "path": "maps/map_yard/moonglass.png"}),
    );
    s.good(
        "build_map",
        json!({"id": "demo", "map": "yard", "plan": plan()}),
    );
    let both = json!({"id": "demo", "map": "yard", "plan": plan(), "change": {}});
    assert!(s.bad("build_map", both).contains("change"));

    let stock = bench.root.join("game/custom/map_tiny");
    fs::create_dir_all(&stock).unwrap();
    for file in fs::read_dir(&folder).unwrap().flatten() {
        fs::copy(file.path(), stock.join(file.file_name())).unwrap();
    }
    let listed = s.good("list_stock_maps", json!({}));
    assert_eq!(listed["maps"][0]["map"], "tiny");
    assert_eq!(listed["maps"][0]["enemies"], 1);
    let kinds = s.good("list_entities", json!({"search": "enemy"}));
    assert_eq!(kinds["types"][0]["type"], "beast_brute");
    assert!(kinds["types"][0]["health"].is_number());
    for (id, map) in [("", "tiny"), ("demo", "yard")] {
        let mut ask = json!({"map": map});
        if !id.is_empty() {
            ask["id"] = json!(id);
        }
        let told = s.good("describe_map", ask.clone());
        assert_eq!(told["things"]["actor/beast_brute"], 1, "{told}");
        assert_eq!(told["ways_out"].as_array().unwrap().len(), 1, "{told}");
        ask["at"] = json!([256, 100, 256]);
        let told = s.good("describe_map", ask);
        assert_eq!(told["room_height"], 256, "{told}");
        assert_eq!(told["around"][0]["wall_after"], 256, "{told}");
    }

    let told = s.good(
        "describe_map",
        json!({"id": "demo", "map": "yard", "search": "brute"}),
    );
    assert_eq!(told["things"][0]["type"], "beast_brute", "{told}");

    fs::remove_file(folder.join("map.mdx4")).unwrap();
    symlink(stock.join("map.mdx4"), folder.join("map.mdx4")).unwrap();
    let stolen = json!({"id": "demo", "map": "yard", "plan": plan()});
    s.bad("build_map", stolen.clone());
    s.bad("describe_map", json!({"id": "demo", "map": "yard"}));
    fs::remove_dir_all(&folder).unwrap();
    symlink(&stock, &folder).unwrap();
    s.bad("build_map", stolen);
    assert_eq!(fs::read(stock.join("map.mdx4")).unwrap(), before);
    s.end();
}

#[test]
fn a_long_build_ends_when_it_is_cancelled_or_the_client_vanishes() {
    let bench = Bench::new("builds");
    let builders = |s: &Session| -> Vec<PathBuf> {
        fs::read_dir(format!("/proc/{}/task", s.child.id()))
            .unwrap()
            .flatten()
            .filter_map(|task| fs::read_to_string(task.path().join("children")).ok())
            .flat_map(|pids| {
                pids.split_whitespace()
                    .map(|pid| Path::new("/proc").join(pid).join("exe"))
                    .collect::<Vec<_>>()
            })
            .collect()
    };
    let gone = |all: &[PathBuf]| all.iter().all(|exe| !exe.exists());
    let light = json!({"at": [256, 200, 256], "radius": 32000});
    let slow = with(
        with(plan(), "lights", json!(vec![light; 1000])),
        "lightmap",
        json!(4096),
    );
    let slow =
        json!({"name": "build_map", "arguments": {"id": "demo", "map": "yard", "plan": slow}});
    let mut s = bench.start();
    s.make_demo();
    let first = s.send("tools/call", slow.clone());
    bench.wait_until("the builder", |_| builders(&s).len() == 1);
    let builder = builders(&s);
    let limits = builder[0].with_file_name("limits");
    bench.wait_until("the memory limit of the builder", |_| {
        fs::read_to_string(&limits).is_ok_and(|text| {
            text.lines()
                .any(|l| l.starts_with("Max data size") && l.contains(&(1u64 << 30).to_string()))
        })
    });
    let cancel = json!({"jsonrpc": "2.0", "method": "notifications/cancelled", "params": {"requestId": first}});
    s.raw(cancel.to_string().as_bytes());
    bench.wait_until("the end of the builder", |_| gone(&builder));
    s.good(
        "build_map",
        json!({"id": "demo", "map": "yard", "plan": plan()}),
    );
    s.send("tools/call", slow);
    bench.wait_until("the builder", |_| builders(&s).len() == 1);
    let builder = builders(&s);
    s.end();
    bench.wait_until("the end of the builder", |_| gone(&builder));
}

#[test]
fn a_map_made_to_eat_memory_is_refused() {
    let bench = Bench::new("bomb");
    let mut s = bench.start();
    s.good(
        "create_mod",
        json!({"id": "demo", "title": "Demo", "kind": "campaign", "maps": ["yard"]}),
    );
    s.good(
        "build_map",
        json!({"id": "demo", "map": "yard", "plan": plan()}),
    );
    let far = 31000.0f32;
    let corners = [[-far, 0.0, -far], [far, 0.0, far], [far, 0.0, -far]];
    let count = 20_000u32;
    let mut mesh = Vec::new();
    mesh.extend(count.to_le_bytes());
    mesh.extend(3u32.to_le_bytes());
    for number in [1.0, -far, 0.0, -far, far, 0.0, far] {
        mesh.extend(number.to_le_bytes());
    }
    mesh.resize(80, 0);
    for _ in 0..count {
        for corner in 0..3u32 {
            mesh.extend(corner.to_le_bytes());
        }
    }
    for corner in corners {
        for number in corner {
            mesh.extend(number.to_le_bytes());
        }
        mesh.extend([0; 20]);
    }
    let folder = bench.work("demo/maps/map_yard");
    fs::write(folder.join("map.mdx4"), mesh).unwrap();
    s.good(
        "write_file",
        json!({"id": "demo", "path": "maps/map_yard/map.surf", "text": format!(
            "<vecsurf>\n\t<mesh id=\"0\" skin=\"tile17\" spec=\"none\" start=\"0\" num=\"{count}\" x0=\"-31000\" y0=\"0\" z0=\"-31000\" x1=\"31000\" y1=\"0\" z1=\"31000\" />\n</vecsurf>\n"
        )}),
    );
    let checked = s.good("check_mod", json!({"id": "demo"}));
    assert_eq!(checked["passed"], false, "{checked}");
    s.good("list_gameplay_keys", json!({"search": "brute"}));
    s.end();
}

#[test]
fn finds_the_loader_log_after_a_directory() {
    let bench = Bench::new("log-folder");
    fs::create_dir(bench.mods("loader.log")).unwrap();
    fs::write(bench.mods("loader-3.log"), "error: old").unwrap();
    let mut s = bench.start_with(&["--wine", "/bin/false"]);
    s.make_demo();
    let report = s.good("run_game", json!({"id": "demo", "seconds": 1}));
    assert_eq!(report["result"], "finished");
    assert_eq!(report["host"], "Foehn");
    assert_eq!(report["loader_file"], "mods/loader-2.log");
    assert!(
        report["logs"]
            .as_str()
            .unwrap()
            .contains("mods/loader-2.log")
    );
}

#[test]
fn ignores_old_and_linked_loader_logs() {
    let bench = Bench::new("log-old");
    let old = bench.mods("loader.log");
    fs::write(&old, "error: old").unwrap();
    fs::set_permissions(&old, fs::Permissions::from_mode(0o444)).unwrap();
    symlink("loader.log", bench.mods("loader-2.log")).unwrap();
    fs::create_dir(bench.mods("loader-3.log")).unwrap();
    fs::write(bench.mods("loader-4.log"), "error: old").unwrap();
    let mut s = bench.start();
    s.make_demo();
    let report = s.good("run_game", json!({"id": "demo", "seconds": 1}));
    assert_eq!(report["result"], "finished");
    assert_eq!(report["loader_file"], "mods/loader-4.log");
    assert_eq!(report["problems"][0], "error: a pretend [31mproblem");
    assert_eq!(fs::read_to_string(old).unwrap(), "error: old");
    assert!(bench.mods("loader-2.log").is_symlink());
}

#[test]
fn one_run_at_a_time_and_it_can_be_stopped() {
    let bench = Bench::new("turns");
    let mut s = bench.start();
    s.make_demo();
    let long = json!({"name": "run_game", "arguments": {"id": "demo", "seconds": 300}});
    let first = s.send("tools/call", long.clone());
    bench.wait_until("the game", |b| b.root.join("host.pid").exists());
    assert!(
        s.bad("run_game", json!({"id": "demo"}))
            .contains("already going")
    );
    let mut other = bench.start();
    let said = other.bad("run_game", json!({"id": "demo"}));
    assert!(
        said.contains("nother test run") || said.contains("already open"),
        "{said}"
    );
    s.good("read_mod", json!({"id": "demo"}));
    let stop = s.send("tools/call", json!({"name": "stop_run", "arguments": {}}));
    let mut answers = [s.receive(), s.receive()];
    answers.sort_by_key(|a| a["id"].as_u64());
    assert_eq!([&answers[0]["id"], &answers[1]["id"]], [first, stop]);
    for answer in answers {
        let (good, text, content) = outcome(&answer);
        assert!(good && text.contains("\"stopped\""), "{text}");
        assert_eq!(content[1]["type"], "image");
    }
    bench.wait_until("clean up", Bench::put_right);

    fs::remove_file(bench.root.join("host.pid")).unwrap();
    let first = s.send("tools/call", long);
    bench.wait_until("the game", |b| b.root.join("host.pid").exists());
    let cancel = json!({"jsonrpc": "2.0", "method": "notifications/cancelled", "params": {"requestId": first}});
    s.raw(cancel.to_string().as_bytes());
    bench.wait_until("clean up", Bench::put_right);
    assert!(s.ask("tools/list", json!({}))["result"].is_object());
    s.end();
    other.end();
}

#[test]
fn stops_at_the_time_limit() {
    let bench = Bench::new("limit");
    let host = fs::read_to_string(bench.root.join("host")).unwrap();
    let stuck = host.replace("[ \"$seconds\" = 300 ]", "true");
    fs::write(bench.root.join("host"), stuck).unwrap();
    let mut s = bench.start_with(&["--loading", "1"]);
    s.make_demo();
    let report = s.good("run_game", json!({"id": "demo", "seconds": 1}));
    assert_eq!(report["result"], "stopped at the time limit");
    fs::write(bench.root.join("host"), "#!/bin/sh\necho no display >&2\n").unwrap();
    let report = s.good("run_game", json!({"id": "demo", "seconds": 1}));
    assert_eq!(report["result"], "the game did not start");
    assert_eq!(report["script_log"], Value::Null);
    assert_eq!(report["host_output"], "no display\n");
    bench.wait_until("clean up", Bench::put_right);
    s.end();
}

#[test]
fn the_game_stops_when_the_client_or_the_server_vanishes() {
    let long = json!({"name": "run_game", "arguments": {"id": "demo", "seconds": 300}});
    for way in ["input closed", "server killed", "server and watcher killed"] {
        let bench = Bench::new(&way.replace(' ', "-"));
        let mut s = bench.start();
        s.make_demo();
        s.send("tools/call", long.clone());
        bench.wait_until("the game", |b| b.root.join("host.pid").exists());
        let server = s.child.id();
        let watcher = fs::read_to_string(format!("/proc/{server}/task/{server}/children"));
        match way {
            "input closed" => s.end(),
            "server killed" => drop(s),
            _ => {
                let mut pids: Vec<String> = Vec::new();
                for task in fs::read_dir(format!("/proc/{server}/task"))
                    .unwrap()
                    .flatten()
                {
                    let children = fs::read_to_string(task.path().join("children"));
                    pids.extend(
                        children
                            .unwrap_or_default()
                            .split_whitespace()
                            .map(str::to_owned),
                    );
                }
                assert_eq!(pids.len(), 1, "{watcher:?}");
                let name = fs::read_to_string(format!("/proc/{}/comm", pids[0])).unwrap();
                assert!(name.starts_with("nextural"), "{name}");
                drop(s);
                Command::new("kill")
                    .arg("-KILL")
                    .args(&pids)
                    .status()
                    .unwrap();
                std::thread::sleep(Duration::from_millis(500));
                assert!(!bench.put_right());
                bench.start().end();
            }
        }
        bench.wait_until(way, Bench::put_right);
    }
}

#[test]
#[ignore = "needs a real game folder: make test-mcp-game"]
fn plays_a_campaign_in_the_real_game() {
    let from = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("set {name}"));
    let game = PathBuf::from(from("NX_TEST_GAME"));
    let work = Path::new(env!("CARGO_TARGET_TMPDIR")).join("real");
    let _ = fs::remove_dir_all(&work);
    let before = fs::read(game.join("mods/active.txt")).ok();
    let mut command = Command::new(env!("CARGO_BIN_EXE_nextural-mcp"));
    command
        .arg("--game")
        .arg(&game)
        .arg("--work")
        .arg(&work)
        .arg("--check")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../build/tools/nextural-check"));
    let hosts = [("--foehn", "NX_TEST_FOEHN"), ("--wine", "NX_TEST_WINE")];
    let hosts = hosts.map(|(option, name)| Some((option, std::env::var_os(name)?)));
    assert!(
        hosts.iter().any(Option::is_some),
        "set NX_TEST_FOEHN or NX_TEST_WINE"
    );
    for (option, host) in hosts.into_iter().flatten() {
        command.arg(option).arg(host);
    }
    let mut s = Session::new(&mut command);
    let id = format!("trial_{}", std::process::id());
    s.good(
        "create_mod",
        json!({"id": id, "title": "Trial", "kind": "campaign", "maps": ["yard"]}),
    );
    let studied = s.good("describe_map", json!({"map": "e1m1"}));
    assert!(studied["things"]["actor/beast_brute"].is_u64());
    let painted = with(plan(), "floor", json!("no_such_skin"));
    let said = s.bad(
        "build_map",
        json!({"id": id, "map": "yard", "plan": painted}),
    );
    assert!(said.contains("no_such_skin"), "{said}");
    s.good(
        "build_map",
        json!({"id": id, "map": "yard", "plan": plan()}),
    );
    s.good(
        "write_file",
        json!({"id": id, "path": "scripts/main.luau", "text": "on(\"map_start\", function(map)\n    log.info(\"trial saw\", map)\n    ui.message(\"Trial mod\")\nend)\n"}),
    );
    assert_eq!(s.good("check_mod", json!({"id": id}))["passed"], true);
    s.good("install_mod", json!({"id": id}));
    let (good, text, content) = s.call(
        "run_game",
        json!({"id": id, "map": "yard", "seconds": 6, "screenshots": 2}),
    );
    let report: Value = serde_json::from_str(&text).unwrap();
    let log = fs::read_to_string(game.join(report["loader_file"].as_str().unwrap())).unwrap();
    let steps = json!([
        {"do": "wait", "seconds": 0.5},
        {"do": "jump"},
        {"do": "picture"},
    ]);
    let walked = s.good("run_game", json!({"id": id, "steps": steps}));
    let through = s.good("walk_through", json!({"id": id}));
    fs::remove_dir_all(game.join("mods").join(&id)).unwrap();
    println!("{walked:#}\n{through:#}");
    assert!(walked["problem"].is_null() && walked["steps"].as_array().unwrap().len() == 3);
    assert!(
        through["result"]
            .as_str()
            .unwrap()
            .starts_with("reached the exit")
    );
    assert!(good, "{text}");
    let report: Value = serde_json::from_str(&text).unwrap();
    println!("{report:#}");
    assert_eq!(report["result"], "finished");
    assert!(log.contains("mode modded"));
    assert!(report["script_log"].as_str().unwrap().contains("trial saw"));
    assert_eq!(content.as_array().unwrap().len(), 3);
    assert_eq!(fs::read(game.join("mods/active.txt")).ok(), before);
    s.end();
}
