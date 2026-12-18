use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
    time::UNIX_EPOCH,
};

const HELP: &str = "FerrisCE 0.9
  cargo ce new NAME        Create a native project (1-8 ASCII letters/digits)
  cargo ce build           Compile with the eZ80 Rust compiler through Cargo
  cargo ce run             Build, run in CEmu, save build/screen.png
  cargo ce test            Build, run in CEmu, require exit status zero and
                           passing ferrisce::testing tests
  cargo ce size [COUNT]    Build, then list bytes by kind, crate and function
  cargo ce where ADDRESS   Name the function at an address from a panic screen
  cargo ce selftest        Run the whole SDK suite (SDK root)
  cargo ce bench | probe   SDK measurements (SDK root)
  cargo ce bridge build|run|test|bench
                           The 0.3 path: host IR lowered by bridge.py
Outputs: target/ez80-none-elf/release/ce/NAME.8xp (plus NAME.8xp.N.8xv
AppVars for programs over 64 KiB), NAME.map and NAME.s.
Emulator runs use FERRISCE_ROM and FERRISCE_CEMU (see env.sh).";

type Res<T = ()> = Result<T, Box<dyn std::error::Error>>;

fn sdk() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap()
}

fn valid(name: &str) -> bool {
    (1..=8).contains(&name.len())
        && name.as_bytes()[0].is_ascii_uppercase()
        && name.bytes().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
}

fn ce_name() -> Res<String> {
    let config =
        fs::read_to_string("CE.name").map_err(|_| "run inside a FerrisCE project with CE.name")?;
    let name = config.trim().to_string();
    if !valid(&name) {
        return Err("invalid CE.name".into());
    }
    Ok(name)
}

fn new_project(folder: &str) -> Res {
    let name = folder.to_ascii_uppercase();
    if !valid(&name) {
        return Err(HELP.into());
    }
    let dir = Path::new(folder);
    fs::create_dir(dir)?;
    fs::create_dir(dir.join("src"))?;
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

[profile.dev]
opt-level = "z"
panic = "abort"
codegen-units = 1

[lints.rust]
unexpected_cfgs = {{ level = "warn", check-cfg = ['cfg(target_arch, values("ez80"))'] }}
"#,
            name.to_ascii_lowercase(),
            sdk().join("ferrisce")
        ),
    )?;
    fs::write(dir.join("CE.name"), format!("{name}\n"))?;
    fs::write(dir.join("src/main.rs"), include_str!("../template/main.rs"))?;
    fs::write(dir.join(".gitignore"), "/target/\n/build/\n*.rom\n")?;
    println!("Created {folder}. Enter the folder and run cargo ce test.");
    Ok(())
}

/// A fingerprint of the compiler, sysroot, code generator, assembly runtime
/// and code generation settings. Cargo tracks none of these, so a change
/// must change RUSTFLAGS to force a rebuild and relink.
fn toolchain_stamp() -> Res<u64> {
    let mut files: Vec<PathBuf> = [
        ".tools/rustc-ce/target/debug/rustc-main",
        ".tools/sysroot/lib/rustlib/ez80-none-elf/lib/libcore.rlib",
        ".tools/sysroot/lib/rustlib/ez80-none-elf/lib/liballoc.rlib",
        ".tools/sysroot/lib/rustlib/ez80-none-elf/lib/libcompiler_builtins.rlib",
        ".tools/llvm-ce/out/bin/llc",
        ".tools/llvm-ce/out/bin/opt",
        "compiler/ferrisce-ld",
        "compiler/rustc-dispatch",
        ".tools/ce-opt",
        ".tools/CEdev/meta/makefile.mk",
    ]
    .iter()
    .map(|p| sdk().join(p))
    .collect();
    if let Ok(dir) = fs::read_dir(sdk().join("compiler/rt")) {
        let mut rt: Vec<PathBuf> = dir.filter_map(|e| e.ok().map(|e| e.path())).collect();
        rt.sort();
        files.extend(rt);
    }
    let mut h = files
        .iter()
        .filter_map(|p| fs::metadata(p).and_then(|m| m.modified()).ok())
        .filter_map(|t| t.duration_since(UNIX_EPOCH).ok())
        .fold(0u64, |h, d| h.wrapping_mul(1_000_003) ^ d.as_nanos() as u64);
    for var in ["FERRISCE_FAST_F32", "FERRISCE_CODEGEN", "FERRISCE_LLC_FLAGS"] {
        for b in env::var(var).unwrap_or_default().bytes().chain([0]) {
            h = h.wrapping_mul(1_000_003) ^ b as u64;
        }
    }
    // Hash the names and contents of the inputs Cargo cannot see. Sorting
    // also makes additions, removals and renames deterministic.
    use std::hash::{Hash, Hasher};
    let mut inputs = vec![sdk().join("ce.mk"), PathBuf::from("CE.name")];
    // The assembly runtime is copied into every link.
    for entry in fs::read_dir(sdk().join("compiler/rt"))? {
        let path = entry?.path();
        if path.extension().and_then(|s| s.to_str()) == Some("s") {
            inputs.push(path);
        }
    }
    if Path::new("csrc").try_exists()? {
        for entry in fs::read_dir("csrc")? {
            let path = entry?.path();
            if matches!(path.extension().and_then(|s| s.to_str()), Some("c" | "h" | "s" | "asm")) {
                inputs.push(path);
            }
        }
    }
    inputs.sort();
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    h.hash(&mut hash);
    fast_f32().hash(&mut hash);
    for path in inputs {
        path.hash(&mut hash);
        fs::read(path)?.hash(&mut hash);
    }
    Ok(hash.finish())
}

/// `[package.metadata.ferrisce] float = "ti-os"` in Cargo.toml (or
/// FERRISCE_FAST_F32=1) selects the TI-OS f32 routines CEdev C uses: faster,
/// but without NaN, infinities, subnormals or correct rounding.
fn fast_f32() -> bool {
    env::var("FERRISCE_FAST_F32").as_deref() == Ok("1") || setting("float").as_deref() == Some("ti-os")
}

/// A string value from `[package.metadata.ferrisce]` in Cargo.toml.
fn setting(name: &str) -> Option<String> {
    let toml = fs::read_to_string("Cargo.toml").ok()?;
    let mut section = String::new();
    for line in toml.lines().map(str::trim) {
        if line.starts_with('[') {
            section = line.trim_matches(|c| c == '[' || c == ']').trim().to_string();
        } else if section == "package.metadata.ferrisce" {
            if let Some((key, value)) = line.split_once('=') {
                if key.trim() == name {
                    return Some(value.split('#').next().unwrap_or("").trim().trim_matches('"').to_string());
                }
            }
        }
    }
    None
}

/// Build the current package for eZ80 and return its ce/ output folder.
fn native_build() -> Res<PathBuf> {
    let name = ce_name()?;
    let cargo = env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    // panic = "exit" leaves out the panic screen (about 400 bytes): a panic
    // or trap still restores the screen and keypad and exits with status 0xFF.
    let panic_exit = match setting("panic").as_deref() {
        None | Some("screen") => "",
        Some("exit") => " --cfg=ferrisce_panic_exit",
        Some(other) => return Err(format!("unknown panic setting {other:?}: use \"screen\" or \"exit\"").into()),
    };
    let flags = format!(
        "-Clinker-plugin-lto --cfg=ferrisce_sysroot=\"{}\" --check-cfg=cfg(ferrisce_sysroot,values(any())) \
         --check-cfg=cfg(ferrisce_panic_exit){panic_exit}",
        toolchain_stamp()?
    );
    let output = Command::new(cargo)
        .args(["build", "--release", "--target", "ez80-none-elf"])
        .arg("--message-format=json-render-diagnostics")
        .env("FERRISCE_NAME", &name)
        .env("FERRISCE_FAST_F32", if fast_f32() { "1" } else { "0" })
        .env("RUSTC", sdk().join("compiler/rustc-dispatch"))
        .env("CARGO_TARGET_EZ80_NONE_ELF_LINKER", sdk().join("compiler/ferrisce-ld"))
        .env("CARGO_TARGET_EZ80_NONE_ELF_RUSTFLAGS", flags)
        .stderr(std::process::Stdio::inherit())
        .output()?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    for line in stdout.lines() {
        if let Some(message) = line.split_once("\"rendered\":\"") {
            let text = message.1.split("\",\"").next().unwrap_or("");
            eprint!("{}", text.replace("\\n", "\n").replace("\\\"", "\""));
        }
    }
    if !output.status.success() {
        return Err("native build failed".into());
    }
    let exe = stdout
        .lines()
        .filter_map(|l| l.split_once("\"executable\":\"").map(|(_, rest)| rest))
        .filter_map(|rest| rest.split('"').next())
        .last()
        .ok_or("Cargo built no executable. FerrisCE programs are binaries using ferrisce::entry!")?;
    let dir = Path::new(exe).parent().unwrap().join("ce");
    let program = dir.join(format!("{name}.8xp"));
    let mut bytes = fs::metadata(&program)
        .map_err(|e| format!("missing program {} ({e}), rebuild with cargo clean", program.display()))?
        .len();
    if bytes == 0 {
        return Err("empty calculator program".into());
    }
    for entry in fs::read_dir(&dir)? {
        let file = entry?;
        let part = file.file_name();
        let part = part.to_string_lossy();
        if part.starts_with(&format!("{name}.8xp.")) && part.ends_with(".8xv") {
            bytes += file.metadata()?.len();
        }
    }
    println!("Built {} ({bytes} bytes)", dir.join(format!("{name}.8xp")).display());
    if bytes > RAM_BUDGET {
        eprintln!(
            "warning: {name} is {bytes} bytes. Programs run from free user RAM (about \
             {RAM_BUDGET} bytes on an empty calculator), so this one will not start. \
             See `cargo ce size` for what is large."
        );
    }
    Ok(dir)
}

/// Free user RAM on a TI-84 Plus CE with nothing else in RAM, rounded down.
/// Large programs ship as AppVars, but CEdev's loader copies them into RAM.
const RAM_BUDGET: u64 = 150_000;

fn python(script: &str) -> Command {
    let mut cmd = Command::new("python3");
    cmd.arg(sdk().join(script));
    cmd
}

/// Run the program in CEmu with the personal ROM, or OpenROM through CE_RUN.
fn emulate(dir: &Path, test: bool) -> Res {
    let name = ce_name()?;
    let program = dir.join(format!("{name}.8xp"));
    fs::create_dir_all("build")?;
    let tios = env::var_os("FERRISCE_ROM").is_some_and(|s| !s.is_empty());
    if tios {
        println!("Running CEmu with a temporary TI-OS copy");
        let mut cmd = python("tools/device.py");
        cmd.arg(&program).arg(&name);
        cmd.args(["--screen", "build/screen.png", "--log", "build/cemu.log"]);
        if Path::new("host-values.txt").exists() {
            cmd.args(["--values", "host-values.txt"]);
        }
        if !test {
            cmd.arg("--allow-fail");
        }
        if !cmd.status()?.success() {
            return Err("CEmu run failed. See build/cemu.log and build/screen.png".into());
        }
    } else {
        println!("Running CEmu with OpenROM (no TI-OS; LibLoad libraries unavailable)");
        let map = fs::read_to_string(dir.join(format!("{name}.map")))?;
        let exit = address(&map, "_ferrisce_exit")?;
        let script = format!("break {exit}; wait 1500; shot build/screen.png; tap enter; wait 500");
        let out = Command::new(env::var_os("CE_RUN").unwrap_or_else(|| "ce-run".into()))
            .args(["--no-clibs", "-o", &format!("build/{name}.rom"), "-e", &script])
            .arg(&program)
            .output()
            .map_err(|e| format!("set CE_RUN to the OpenROM ce-run executable ({e})"))?;
        let log = String::from_utf8_lossy(&out.stdout);
        fs::write("build/cemu.log", log.as_bytes())?;
        let status = log
            .lines()
            .find(|l| l.starts_with(&format!("[headless] break 3 at {exit}:")))
            .and_then(|l| l.split_once("stack: "))
            .and_then(|(_, s)| s.split_whitespace().nth(3).map(str::to_string));
        if test && status.as_deref() != Some("00") {
            return Err(format!("expected exit status 00, saw {status:?}").into());
        }
    }
    println!("CEmu capture: build/screen.png (trace in build/cemu.log)");
    Ok(())
}

fn address(map: &str, symbol: &str) -> Res<String> {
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

fn sdk_tool(script: &str) -> Res {
    if env::current_dir()? != sdk() {
        return Err("Run from the FerrisCE SDK root".into());
    }
    if !python(script).status()?.success() {
        return Err(format!("{script} failed").into());
    }
    Ok(())
}

fn execute() -> Res {
    let mut args = env::args().skip(1).collect::<Vec<_>>();
    if args.first().map(String::as_str) == Some("ce") {
        args.remove(0);
    }
    // 0.4 spelled the native path "cargo ce native ..."; it is now the default.
    if args.first().map(String::as_str) == Some("native") {
        args.remove(0);
    }
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let at_root = env::current_dir()? == sdk();
    match words.as_slice() {
        [] | ["--help" | "-h" | "help"] => println!("{HELP}"),
        ["new", folder] => new_project(folder)?,
        ["probe"] => sdk_tool("tools/probe.py")?,
        ["bench"] => sdk_tool("tools/native_bench.py")?,
        ["selftest"] => sdk_tool("tools/selftest.py")?,
        ["test"] if at_root => sdk_tool("tools/selftest.py")?,
        ["build"] | ["build", "--release"] => {
            native_build()?;
        }
        ["size"] | ["size", _] => {
            let dir = native_build()?;
            let mut report = python("tools/size.py");
            report.arg(dir.join(format!("{}.map", ce_name()?))).args(&words[1..]);
            if !report.status()?.success() {
                return Err("size report failed".into());
            }
        }
        ["where", address] => {
            let map = Path::new("target/ez80-none-elf/release/ce").join(format!("{}.map", ce_name()?));
            if !map.exists() {
                return Err(format!("missing {}; run cargo ce build first", map.display()).into());
            }
            if !python("tools/where.py").arg(&map).arg(address).status()?.success() {
                return Err("address lookup failed".into());
            }
        }
        ["run"] => emulate(&native_build()?, false)?,
        ["test"] => emulate(&native_build()?, true)?,
        ["bridge", "bench"] => sdk_tool("tools/bench.py")?,
        ["bridge", rest @ ..] => bridge::execute(rest)?,
        _ => return Err(HELP.into()),
    }
    Ok(())
}

mod bridge;

fn main() {
    if let Err(error) = execute() {
        eprintln!("cargo-ce: {error}");
        std::process::exit(1);
    }
}
