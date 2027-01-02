use super::{Command, ExitCode, Source};
use enterprise_codegen::TARGET;
use std::{
    env, fs,
    hash::{DefaultHasher, Hash, Hasher},
    path::{Path, PathBuf},
    process::Command as Process,
};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
#[derive(clap::ValueEnum, Clone, Copy, PartialEq)]
enum Emit {
    Mir,
    Clif,
    Obj,
}
#[derive(clap::Args)]
pub struct Build {
    file: PathBuf,
    #[arg(long)]
    release: bool,
    #[arg(long, conflicts_with = "output")]
    emit: Option<Emit>,
    #[arg(long)]
    output: Option<PathBuf>,
}

fn runtime() -> Result<PathBuf> {
    let path = env::current_exe()?.with_file_name("enterprise_runtime.lib");
    if !path.is_file() {
        return Err(format!("Нет {}. Выполните cargo build --workspace", path.display()).into());
    }
    Ok(path)
}
const LIBS: &str = "kernel32.lib ntdll.lib userenv.lib ws2_32.lib dbghelp.lib synchronization.lib msvcrt.lib ucrt.lib vcruntime.lib";
fn linker() -> Result<Process> {
    let msvc = find_msvc_tools::find(TARGET, "link.exe");
    if let Some(path) = env::var_os("ENTERPRISE_LINKER") {
        if !Path::new(&path).is_file() {
            return Err(
                "E0410: ENTERPRISE_LINKER должен указывать на link.exe или lld-link.exe".into(),
            );
        }
        let mut cmd = Process::new(path);
        if let Some(tool) = msvc {
            for (k, v) in tool.get_envs() {
                if let Some(v) = v {
                    cmd.env(k, v);
                }
            }
        }
        return Ok(cmd);
    }
    if let Some(cmd) = msvc {
        return Ok(cmd);
    }
    for dir in env::split_paths(&env::var_os("PATH").unwrap_or_default()) {
        let path = dir.join("lld-link.exe");
        if path.is_file() {
            return Ok(Process::new(path));
        }
    }
    Err("E0410: требуется Visual Studio Build Tools x64 с Windows SDK или lld-link и LIB".into())
}
fn doctor() -> Result<()> {
    println!(
        "Enterprise {} / {TARGET} / COFF / Windows x64",
        env!("CARGO_PKG_VERSION")
    );
    println!("Разработка компилятора требует Rust. Для запуска EXE Rust не требуется.");
    if !enterprise_codegen::available() {
        return Err("Нет Cranelift x64".into());
    }
    println!("Cranelift OK");
    let lib = runtime();
    println!("Runtime {lib:?}");
    let cmd = linker()?;
    println!("Linker {:?}", cmd.get_program());
    let paths = cmd
        .get_envs()
        .find(|(k, _)| k.eq_ignore_ascii_case("LIB"))
        .and_then(|(_, v)| v.map(|s| s.to_owned()))
        .or_else(|| env::var_os("LIB"))
        .unwrap_or_default();
    let mut ok = true;
    for name in LIBS.split_whitespace() {
        let found = env::split_paths(&paths).any(|p| p.join(name).is_file());
        println!("SDK/CRT {name} {found}");
        ok &= found
    }
    lib?;
    if !ok {
        return Err("Не хватает библиотек SDK/CRT".into());
    }
    Ok(())
}
fn fingerprint(p: &Path) -> Result<String> {
    let mut h = DefaultHasher::new();
    fs::read(p)?.hash(&mut h);
    Ok(h.finish().to_string())
}
fn mark(p: &Path) -> Result<()> {
    fs::write(p.with_added_extension("enterprise"), fingerprint(p)?)?;
    Ok(())
}
fn clean() -> Result<()> {
    for dir in ["build/debug", "build/release"] {
        if !Path::new(dir).is_dir() {
            continue;
        }
        if fs::canonicalize(dir)? != env::current_dir()?.canonicalize()?.join(dir) {
            return Err("Ссылка на внешний каталог сборки".into());
        }
        for e in fs::read_dir(dir)? {
            let path = e?.path();
            if !matches!(
                path.extension().and_then(|s| s.to_str()),
                Some("exe" | "obj" | "mir" | "clif")
            ) || !path.symlink_metadata()?.is_file()
            {
                continue;
            }
            let marker = path.with_added_extension("enterprise");
            if marker.is_file() && fs::read_to_string(&marker)? == fingerprint(&path)? {
                fs::remove_file(path)?;
                fs::remove_file(marker)?
            }
        }
    }
    Ok(())
}
pub fn run(cmd: Command) -> ExitCode {
    match execute(cmd) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
fn execute(cmd: Command) -> Result<()> {
    let run = matches!(cmd, Command::Run { .. });
    let show = matches!(cmd, Command::Mir { .. });
    let Build {
        file,
        release,
        emit,
        output,
    } = match cmd {
        Command::Doctor => return doctor(),
        Command::Clean => return clean(),
        Command::Build(b) => b,
        Command::Run { file, release } | Command::Mir { file, release } => Build {
            file,
            release,
            emit: None,
            output: None,
        },
        _ => unreachable!(),
    };
    if !file
        .extension()
        .is_some_and(|s| s.eq_ignore_ascii_case("ebsl"))
    {
        return Err("Требуется .ebsl".into());
    }
    let text = fs::read_to_string(&file)?;
    let src = Source::new(&text);
    let (a, issues) = super::analysis::frontend(&text);
    for d in &issues {
        let pos = src.position(d.span.start);
        eprintln!(
            "{}:{}:{} [{}] {}",
            file.display(),
            pos.line,
            pos.column,
            d.code,
            d.message
        )
    }
    if issues.iter().any(|d| !d.warning) {
        return Err("Ошибка frontend".into());
    }
    let mir = enterprise_mir::lower(&a)
        .and_then(|mut m| {
            if release {
                m.optimize()?
            } else {
                m.validate()?
            }
            Ok(m)
        })
        .map_err(|e| {
            let p = src.position(e.span.start);
            format!(
                "{}:{}:{} [{}] {}",
                file.display(),
                p.line,
                p.column,
                e.code,
                e.message
            )
        })?;
    if show {
        println!("{mir:#?}");
        return Ok(());
    }
    let dir = Path::new(if release {
        "build/release"
    } else {
        "build/debug"
    });
    fs::create_dir_all(dir)?;
    let artifact = |ext: &str| dir.join(file.file_name().unwrap()).with_extension(ext);
    let save = |ext: &str, bytes: &[u8]| -> Result<PathBuf> {
        let p = artifact(ext);
        fs::write(&p, bytes)?;
        mark(&p)?;
        if !run {
            println!("{}", p.display());
        }
        Ok(p)
    };
    if emit == Some(Emit::Mir) {
        save("mir", format!("{mir:#?}").as_bytes())?;
        return Ok(());
    }
    let (bytes, dump) = enterprise_codegen::compile(&mir, release, |offset| {
        let p = src.position(offset);
        (p.line, p.column)
    })?;
    if emit == Some(Emit::Clif) {
        save("clif", dump.as_bytes())?;
        return Ok(());
    }
    let obj = save("obj", &bytes)?;
    if emit.is_some() {
        return Ok(());
    }
    let managed = output.is_none();
    let exe = output.unwrap_or_else(|| artifact("exe"));
    if !exe
        .extension()
        .is_some_and(|s| s.eq_ignore_ascii_case("exe"))
    {
        return Err("Требуется расширение .exe".into());
    }
    let exe = env::current_dir()?.join(exe);
    fs::create_dir_all(exe.parent().unwrap())?;
    // Publish only the output of this invocation. Keep an existing EXE on failure.
    let staging = tempfile::Builder::new()
        .prefix(".enterprise-")
        .tempdir_in(exe.parent().unwrap())?;
    let linked = staging.path().join("program.exe");
    let result = linker()?
        .args([
            "/nologo",
            "/machine:x64",
            "/subsystem:console",
            "/incremental:no",
            "/opt:ref",
        ])
        .arg(format!("/out:{}", linked.display()))
        .arg(obj.canonicalize()?)
        .arg(runtime()?)
        .args(LIBS.split_whitespace())
        .output()?;
    if !result.status.success() || !linked.is_file() {
        return Err(format!(
            "E0411: ошибка компоновки {} {} {}",
            result.status,
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        )
        .into());
    }
    fs::rename(linked, &exe)?;
    if managed {
        mark(&exe)?
    }
    if run {
        std::process::exit(Process::new(exe).status()?.code().unwrap_or(1))
    }
    println!("{}", exe.display());
    Ok(())
}
