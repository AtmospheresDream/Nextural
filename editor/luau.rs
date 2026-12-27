use std::env::var;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::SystemTime;

const PARTS: [&str; 7] = [
    "Common", "Ast", "Bytecode", "Compiler", "VM", "Config", "Analysis",
];
const VENDOR: &str = "third_party/luau";
const BRIDGE: &str = "editor/src/code/bridge.cpp";

fn walk(folder: &Path, ending: &str, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            walk(&path, ending, out);
        } else if path.extension().is_some_and(|e| e == ending) {
            out.push(path);
        }
    }
}

fn time(path: &Path) -> SystemTime {
    let meta = fs::metadata(path).and_then(|m| m.modified());
    meta.unwrap_or(SystemTime::UNIX_EPOCH)
}

fn run(command: &mut Command) -> Result<(), String> {
    match command.output() {
        Ok(out) if out.status.success() => Ok(()),
        Ok(out) => Err(format!(
            "{command:?}\n{}",
            String::from_utf8_lossy(&out.stderr)
        )),
        Err(why) => Err(format!("{command:?}: {why}")),
    }
}

pub fn build() {
    let of = |name: &str| var(name).unwrap_or_default();
    let root = PathBuf::from(of("CARGO_MANIFEST_DIR")).join("..");
    let windows = of("CARGO_CFG_TARGET_OS") == "windows";
    let wide = of("CARGO_CFG_TARGET_POINTER_WIDTH") == "64";
    let head = match (windows, wide) {
        (false, _) => "",
        (true, true) => "x86_64-w64-mingw32-",
        (true, false) => "i686-w64-mingw32-",
    };
    let compiler = format!("{head}g++");
    let out = PathBuf::from(of("OUT_DIR"));
    let shared = out.ancestors().nth(4).unwrap_or(&out);
    let folder = shared.join("luau").join(of("TARGET"));

    let mut heads = vec![];
    let mut sources = vec![PathBuf::from(BRIDGE)];
    for part in PARTS {
        let from = root.join(VENDOR).join(part);
        println!("cargo:rerun-if-changed={}", from.display());
        walk(&from, "h", &mut heads);
        let mut own = vec![];
        walk(&from.join("src"), "cpp", &mut own);
        sources.extend(
            own.iter()
                .filter_map(|p| Some(p.strip_prefix(&root).ok()?.into())),
        );
    }
    sources.sort();
    println!("cargo:rerun-if-changed={}", root.join(BRIDGE).display());
    println!("cargo:rerun-if-changed=luau.rs");
    heads.push("luau.rs".into());
    let newest = heads.iter().map(|p| time(p)).max();
    let newest = newest.unwrap_or(SystemTime::UNIX_EPOCH);

    let flags = |to: &mut Command| {
        to.current_dir(&root);
        to.args(["-std=c++17", "-O2", "-DNDEBUG", "-w"]);
        to.args(["-ffunction-sections", "-fdata-sections"]);
        if windows && !wide {
            to.args(["-msse2", "-mfpmath=sse"]);
        }
        for part in PARTS {
            to.arg(format!("-I{VENDOR}/{part}/include"));
        }
        to.arg(format!("-I{VENDOR}/VM/src"));
    };
    let next = AtomicUsize::new(0);
    let jobs = of("NUM_JOBS").parse().unwrap_or(4).clamp(1, 8);
    let object = |source: &Path| folder.join(source).with_extension("o");
    let work = || -> Result<(), String> {
        while let Some(source) = sources.get(next.fetch_add(1, Ordering::Relaxed)) {
            let to = object(source);
            if time(&to) > newest.max(time(&root.join(source))) {
                continue;
            }
            fs::create_dir_all(to.parent().unwrap_or(&folder)).map_err(|e| e.to_string())?;
            let half = to.with_extension(format!("{}.half", std::process::id()));
            let mut command = Command::new(&compiler);
            flags(&mut command);
            run(command.arg("-c").arg("-o").arg(&half).arg(source))?;
            fs::rename(&half, &to).map_err(|e| e.to_string())?;
        }
        Ok(())
    };
    let results: Vec<Result<(), String>> = thread::scope(|scope| {
        let all: Vec<_> = (0..jobs).map(|_| scope.spawn(work)).collect();
        all.into_iter()
            .map(|t| t.join().unwrap_or(Err("a compiler thread stopped".into())))
            .collect()
    });
    let library = out.join("libquarry_luau.a");
    let _ = fs::remove_file(&library);
    let mut pack = Command::new(format!("{head}ar"));
    pack.arg("rcs")
        .arg(&library)
        .args(sources.iter().map(|s| object(s)));
    let done = results
        .into_iter()
        .collect::<Result<(), String>>()
        .and_then(|()| run(&mut pack));
    if let Err(why) = done {
        eprintln!("{why}");
        std::process::exit(1);
    }

    let asked = Command::new(&compiler)
        .arg("-print-file-name=libstdc++.a")
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
        .unwrap_or_default();
    if let Some(beside) = Path::new(&asked).parent().filter(|p| p.is_dir()) {
        println!("cargo:rustc-link-search=native={}", beside.display());
    }
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-lib=static:-bundle=quarry_luau");
    println!("cargo:rustc-link-lib=static:-bundle=stdc++");
}
