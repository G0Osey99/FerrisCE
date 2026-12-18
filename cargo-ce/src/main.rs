use std::{env, fs, path::Path, process::Command};

const HELP: &str = "FerrisCE 0.4
  cargo ce native build       Compile the current SDK app with forked rustc
  cargo ce native test        Run on TI-OS (SDK root also runs native fixtures)
  cargo ce native bench       Compare slices with C and the bridge (SDK root)
  cargo ce bench              Compare Rust and C on TI-OS (SDK root)
  cargo ce probe              Check pinned rustc target support
  cargo ce new NAME           Create a local project (1-8 ASCII letters/digits)
  cargo ce build [--release]  Build a size-optimized program
  cargo ce run                Build and capture the CEmu display
  cargo ce test               Check the program result and emulator exit";

type ResultBox = Result<(), Box<dyn std::error::Error>>;

fn sdk() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap()
}

fn valid(name: &str) -> bool {
    (1..=8).contains(&name.len())
        && name.as_bytes()[0].is_ascii_uppercase()
        && name
            .bytes()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
}

fn new_project(folder: &str) -> ResultBox {
    let name = folder.to_ascii_uppercase();
    if !valid(&name) {
        return Err(HELP.into());
    }
    let dir = Path::new(folder);
    fs::create_dir(dir)?;
    fs::create_dir(dir.join("src"))?;
    let library = sdk().join("ferrisce");
    fs::write(
        dir.join("Cargo.toml"),
        format!(
            r#"[workspace]

[package]
name = "ce-{}"
edition = "2021"
version = "0.1.0"
publish = false

[dependencies]
ferrisce = {{ path = {:?} }}

[profile.release]
opt-level = "z"
panic = "abort"
codegen-units = 1
"#,
            name.to_ascii_lowercase(),
            library
        ),
    )?;
    fs::write(dir.join("CE.name"), format!("{name}\n"))?;
    fs::write(dir.join("src/lib.rs"), include_str!("../template/lib.rs"))?;
    fs::write(dir.join(".gitignore"), "/target/\n/build/\n*.rom\n")?;
    println!("Created {folder}. Enter the folder and run cargo ce test.");
    Ok(())
}

fn address(map: &str, symbol: &str) -> Result<String, Box<dyn std::error::Error>> {
    for line in map.lines() {
        let mut fields = line.split_whitespace();
        if let (Some(addr), Some(sym)) = (fields.next(), fields.next()) {
            if sym == symbol {
                return Ok(format!(
                    "{:06X}",
                    u32::from_str_radix(addr.trim_start_matches("0x"), 16)?
                ));
            }
        }
    }
    Err(format!("missing {symbol} in linker map").into())
}

fn verify(log: &str, pc: &str, tios: bool) -> Result<(), String> {
    let prefix = format!("[headless] break 3 at {pc}:");
    let mut calls = log.lines().filter(|line| line.starts_with(&prefix));
    let mut crc = 0u8;
    for byte in b'1'..=b'9' {
        let stack = calls
            .next()
            .and_then(|line| line.split_once("stack: "))
            .ok_or_else(|| format!("missing crc_step call for {}", byte as char))?
            .1;
        // ADL uses three-byte stack slots, starting with the return address.
        let slots: Vec<_> = stack.split_whitespace().collect();
        if slots.len() < 7 || slots[3] != format!("{crc:02X}") || slots[6] != format!("{byte:02X}")
        {
            return Err(format!(
                "unexpected arguments for {}: {stack}",
                byte as char
            ));
        }
        crc = ferris_crc(crc, byte);
    }
    if calls.next().is_some() || crc != 0xf4 {
        return Err("unexpected call count, CRC or program exit".into());
    }
    if !tios
        && fs::read("build/screen.png").map_err(|e| e.to_string())?
            != include_bytes!("../../tests/pass.png").as_slice()
    {
        return Err(
            "CEmu display differs from verified PASS screen. Inspect build/screen.png".into(),
        );
    }
    Ok(())
}

fn ferris_crc(mut crc: u8, byte: u8) -> u8 {
    crc ^= byte;
    for _ in 0..8 {
        crc = if crc >= 128 { (crc << 1) ^ 7 } else { crc << 1 };
    }
    crc
}

fn execute() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = env::args().skip(1).collect::<Vec<_>>();
    if args.first().map(String::as_str) == Some("ce") {
        args.remove(0);
    }
    let native = args.first().map(String::as_str) == Some("native");
    if native {
        args.remove(0);
    }
    let unit = if native { "adl" } else { "rust" };
    let mode = match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        [] | ["--help" | "-h" | "help"] => {
            println!("{HELP}");
            return Ok(());
        }
        [command @ ("bench" | "probe")] => {
            if env::current_dir()? != sdk() {
                return Err("Run from the FerrisCE SDK root".into());
            }
            if !Command::new("python3")
                .arg(if native && *command == "bench" {
                    "tools/native_bench.py".to_string()
                } else {
                    format!("tools/{command}.py")
                })
                .status()?
                .success()
            {
                return Err("FerrisCE tool failed".into());
            }
            return Ok(());
        }
        ["new", folder] if !native => return new_project(folder),
        ["build"] | ["build", "--release"] => "build",
        ["test"] => "test",
        ["run"] => "run",
        _ => return Err(HELP.into()),
    };
    let config =
        fs::read_to_string("CE.name").map_err(|_| "run inside a FerrisCE project with CE.name")?;
    let name = config.trim();
    if !valid(name) {
        return Err("invalid CE.name".into());
    }
    let demo = env::current_dir()? == sdk();
    if native && mode != "build" && env::var_os("FERRISCE_ROM").is_none_or(|s| s.is_empty()) {
        return Err("Native emulator tests need FERRISCE_ROM".into());
    }
    let builder = if native {
        "compiler/app.sh"
    } else {
        "build.sh"
    };
    if !Command::new(sdk().join(builder))
        .arg(mode)
        .status()?
        .success()
    {
        return Err("CE build failed".into());
    }
    if mode == "build" {
        return Ok(());
    }
    let map = fs::read_to_string(format!("build/{unit}/bin/{name}.map"))?;
    let finish = address(&map, "_ce_finish")?;
    let mut breaks = format!("break {finish}; ");
    let mut checks = vec![];
    if demo {
        for (sym, count) in [
            ("_crc_step", 9),
            ("_mix16", 2),
            ("_mix32", 2),
            ("_ce_write", 3),
            ("_ce_read", 3),
            ("_ce_index", 32),
            ("_ce_store", 1),
        ] {
            let pc = address(&map, sym)?;
            breaks.push_str(&format!("break {pc}; "));
            checks.push((pc, sym, count));
        }
    }
    let script = format!("{breaks}wait 800; shot build/screen.png; tap enter; wait 200");
    if Path::new("build/screen.png").exists() {
        fs::remove_file("build/screen.png")?;
    }
    let tios = env::var_os("FERRISCE_ROM").is_some_and(|s| !s.is_empty());
    let output = if tios {
        println!("Running CEmu with a temporary TI-OS copy");
        Command::new("python3")
            .arg(sdk().join("tios.py"))
            .args([
                breaks.as_str(),
                mode,
                name,
                if demo { "demo" } else { "app" },
                unit,
            ])
            .output()?
    } else {
        println!("Running CEmu with OpenROM");
        Command::new(env::var_os("CE_RUN").unwrap_or_else(|| "ce-run".into()))
            .args([
                "--no-clibs",
                "-o",
                &format!("build/{name}.rom"),
                "-e",
                &script,
                &format!("build/{unit}/bin/{name}.8xp"),
            ])
            .output()
            .map_err(|e| format!("set CE_RUN to the OpenROM ce-run executable ({e})"))?
    };
    fs::write("build/cemu.log", &output.stdout)?;
    eprint!("{}", String::from_utf8_lossy(&output.stderr));
    if !output.status.success() || !Path::new("build/screen.png").is_file() {
        return Err("CEmu failed. See build/cemu.log".into());
    }
    if mode == "test" {
        let log = String::from_utf8_lossy(&output.stdout);
        let hits = |pc: &str| {
            log.lines()
                .filter(|line| line.starts_with(&format!("[headless] break 3 at {pc}:")))
                .count()
        };
        for (pc, sym, n) in &checks {
            if hits(pc) != *n {
                return Err(format!("expected {n} calls to {sym}, saw {}", hits(pc)).into());
            }
        }
        let result = log
            .lines()
            .find(|l| l.starts_with(&format!("[headless] break 3 at {finish}:")))
            .and_then(|l| l.split_once("stack: "))
            .and_then(|(_, s)| s.split_whitespace().nth(3));
        if result != Some("00") || hits(&finish) != 1 {
            return Err(format!("expected one successful return, result {result:?}").into());
        }
        if !tios && !log.contains(&format!("prgm{name} exited normally")) {
            return Err("abnormal exit".into());
        }
        if demo {
            verify(&log, &checks[0].0, tios)?;
            println!("Verified CRC, u16/u32 arithmetic and bounded 24-bit memory accesses");
        }
        println!("PASS: {name} returned zero and exited after Enter");
    }
    if native && demo && mode == "test" {
        fs::copy("build/screen.png", "build/adl/screen.png")?;
        if !Command::new("compiler/test.sh").status()?.success() {
            return Err("Native fixture failure".into());
        }
    }
    println!("CEmu capture: build/screen.png (trace in build/cemu.log)");
    Ok(())
}

fn main() {
    if let Err(error) = execute() {
        eprintln!("cargo-ce: {error}");
        std::process::exit(1);
    }
}
