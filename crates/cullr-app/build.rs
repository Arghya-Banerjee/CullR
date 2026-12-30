//! Compile the Explorer icon into the Windows MSVC executable.

use std::env;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};

#[allow(
    clippy::print_stdout,
    reason = "Cargo reads build instructions from stdout"
)]
fn main() -> io::Result<()> {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed=assets/cullr.rc");
    println!("cargo::rerun-if-changed=assets/cullr.ico");
    for name in [
        "CULLR_RC",
        "WindowsSdkVerBinPath",
        "ProgramFiles(x86)",
        "ProgramFiles",
    ] {
        println!("cargo::rerun-if-env-changed={name}");
    }

    if !cfg!(windows)
        || env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows")
        || env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc")
    {
        return Ok(());
    }

    let out_dir =
        env::var_os("OUT_DIR").ok_or_else(|| io::Error::other("Cargo must set OUT_DIR"))?;
    let resource = PathBuf::from(out_dir).join("cullr.res");
    let status = if let Some(rc) = env::var_os("CULLR_RC") {
        compile_resource(Path::new(&rc), &resource)?
    } else {
        match compile_resource(Path::new("rc.exe"), &resource) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                let rc = sdk_resource_compiler().ok_or_else(|| {
                    io::Error::other(
                        "Windows SDK resource compiler not found; use Developer PowerShell or set CULLR_RC",
                    )
                })?;
                compile_resource(&rc, &resource)?
            }
            result => result?,
        }
    };
    if !status.success() {
        return Err(io::Error::other(format!(
            "Windows resource compiler exited with {status}"
        )));
    }

    println!("cargo::rustc-link-arg-bin=cullr={}", resource.display());
    Ok(())
}

fn compile_resource(rc: &Path, output: &Path) -> io::Result<ExitStatus> {
    Command::new(rc)
        .current_dir("assets")
        .arg("/fo")
        .arg(output)
        .arg("cullr.rc")
        .status()
}

fn sdk_resource_compiler() -> Option<PathBuf> {
    let host = match env::consts::ARCH {
        "x86_64" => "x64",
        "aarch64" => "arm64",
        _ => "x86",
    };
    let compiler = |bin: &Path| bin.join(host).join("rc.exe");
    if let Some(path) = env::var_os("WindowsSdkVerBinPath")
        .map(|bin| compiler(Path::new(&bin)))
        .filter(|path| path.is_file())
    {
        return Some(path);
    }

    let program_files = env::var_os("ProgramFiles(x86)").or_else(|| env::var_os("ProgramFiles"))?;
    let sdk_bin = PathBuf::from(program_files)
        .join("Windows Kits")
        .join("10")
        .join("bin");
    sdk_bin
        .read_dir()
        .ok()?
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let version = entry
                .file_name()
                .to_str()?
                .split('.')
                .map(str::parse::<u32>)
                .collect::<Result<Vec<_>, _>>()
                .ok()?;
            let path = compiler(&entry.path());
            path.is_file().then_some((version, path))
        })
        .max()
        .map(|(_, path)| path)
}
