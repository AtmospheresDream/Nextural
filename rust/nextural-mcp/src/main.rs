mod apart;
mod check;
mod client;
mod docs;
mod image;
mod maps;
mod pilot;
mod rpc;
mod run;
mod system;
mod textures;
mod tools;
mod validate;
mod watch;
mod workspace;

use run::{Host, Runner};
use std::env;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Mutex;
use tools::Tools;
use workspace::Workspace;

pub const VERSION: &str = include_str!("../../../VERSION").trim_ascii();
const USAGE: &str = "nextural-mcp: tools for making Zortch mods, over the Model Context Protocol

It speaks JSON-RPC on standard input and output. An MCP client starts it.

  --game DIR     the folder that holds Zortch.exe (default: the one this program lies in)
  --work DIR     where mods are made (default: nextural-mods in your home folder)
  --check FILE   the nextural-check program (default: beside this program)
  --foehn FILE   the Foehn host (default: beside this program, then on PATH)
  --wine FILE    the Wine program (default: on PATH, when there is no Foehn)
  --prefix DIR   the Wine folder (default: WINEPREFIX, then .wine in the work folder)
  --loading N    seconds the game may take to start and load a map (default: 180)
  --call [--images DIR] [TOOL [JSON|@FILE|-]]
                 act as a client: call one tool, print the answer, save pictures.
                 Without a tool, list the tools. Must be the last option.
  --version, --help";

struct Options {
    game: Option<PathBuf>,
    work: Option<PathBuf>,
    check: Option<PathBuf>,
    host: Host,
}

fn game_folder(given: Option<PathBuf>) -> Result<Option<PathBuf>, String> {
    let near = || {
        let me = env::current_exe().ok()?;
        me.ancestors()
            .skip(1)
            .take(2)
            .find(|d| d.join("Zortch.exe").is_file())
            .map(PathBuf::from)
    };
    let asked = given.is_some();
    let Some(game) = given.or_else(near) else {
        return Ok(None);
    };
    if asked && !game.join("Zortch.exe").is_file() {
        return Err(format!("There is no Zortch.exe in {}.", game.display()));
    }
    system::real_path(&game)
        .map(Some)
        .map_err(|e| e.to_string())
}

fn server(options: Options) -> Result<Tools, String> {
    let work = options
        .work
        .or_else(|| Some(env::home_dir()?.join("nextural-mods")))
        .ok_or("There is no home folder. Use --work.")?;
    let work = std::path::absolute(work).map_err(|e| e.to_string())?;
    let workspace = Workspace {
        work: system::real_path(&work).unwrap_or(work),
        game: game_folder(options.game)?,
    };
    if let Ok(mods) = workspace.mods()
        && let Ok(note) = watch::note(&workspace.work, &mods)
    {
        watch::recover(&mods, &note);
    }
    Ok(Tools {
        workspace,
        checker: options.check,
        runner: Runner::new(options.host),
        maps: maps::Maps::default(),
        changes: Mutex::default(),
    })
}

fn start() -> Result<ExitCode, String> {
    let mut options = Options {
        game: None,
        work: None,
        check: None,
        host: Host::default(),
    };
    let all: Vec<_> = env::args_os().skip(1).collect();
    let mut left = all.iter();
    while let Some(word) = left.next() {
        let slot = match word.to_str() {
            Some("--watch") => {
                watch::main();
                return Ok(ExitCode::SUCCESS);
            }
            Some("--apart") => return apart::main(),
            Some("--call") => {
                let before = all.len() - left.len() - 1;
                return client::main(all.get(..before).unwrap_or_default(), left.as_slice());
            }
            Some("--help") => {
                println!("{USAGE}");
                return Ok(ExitCode::SUCCESS);
            }
            Some("--version") => {
                println!("nextural-mcp {}", VERSION);
                return Ok(ExitCode::SUCCESS);
            }
            Some("--game") => &mut options.game,
            Some("--work") => &mut options.work,
            Some("--check") => &mut options.check,
            Some("--foehn") => &mut options.host.foehn,
            Some("--wine") => &mut options.host.wine,
            Some("--prefix") => &mut options.host.prefix,
            Some("--loading") => {
                let n = left.next().and_then(|v| v.to_str()?.parse().ok());
                options.host.loading = Some(n.ok_or("--loading needs a number of seconds.")?);
                continue;
            }
            Some("--images") => {
                return Err("--images goes after --call, and with tools/mcp-call after --.".into());
            }
            _ => return Err(format!("Unknown option {}. Try --help.", word.display())),
        };
        let value = left
            .next()
            .ok_or_else(|| format!("{} needs a value.", word.display()))?;
        *slot = Some(PathBuf::from(value));
    }
    rpc::Server::new(server(options)?).serve();
    Ok(ExitCode::SUCCESS)
}

fn main() -> ExitCode {
    start().unwrap_or_else(|e| {
        eprintln!("nextural-mcp: {e}");
        ExitCode::from(2)
    })
}
