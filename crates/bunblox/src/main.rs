use bunblox_core::macho;
use std::{env, ffi::OsString, fs::File, path::Path, process::ExitCode};

fn inspect(path: &Path) -> Result<macho::Image, String> {
    let mut file = File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    macho::inspect(&mut file)
}

#[cfg(unix)]
fn gpu_probe(path: &Path) -> Result<(), String> {
    use bunblox_protocol::{read_message, write_message, Message};
    use std::{os::unix::net::UnixStream, time::Duration};
    let mut stream = UnixStream::connect(path).map_err(|e| e.to_string())?;
    stream
        .set_read_timeout(Some(Duration::from_secs(3)))
        .map_err(|e| e.to_string())?;
    stream
        .set_write_timeout(Some(Duration::from_secs(3)))
        .map_err(|e| e.to_string())?;
    write_message(&mut stream, Message::Hello).map_err(|e| e.to_string())?;
    match read_message(&mut stream).map_err(|e| e.to_string())? {
        Message::BackendUnavailable => {
            Err("handshake OK; Metal/Vulkan backend is not implemented".into())
        }
        _ => Err("unexpected gpu-host response".into()),
    }
}
#[cfg(not(unix))]
fn gpu_probe(_: &Path) -> Result<(), String> {
    Err("Unix sockets required".into())
}

fn run(args: Vec<OsString>) -> Result<(), String> {
    let command = args.first().and_then(|s| s.to_str()).unwrap_or("--help");
    match (command, args.len()) {
        ("--help" | "-h", 0 | 1) => {
            println!(
                "BunBlox 0.1.0 — non-executing compatibility prototype

Commands:
  doctor                 Report build host and implementation status
  inspect <Mach-O>        Inspect thin ARM64 or fat32 metadata
  run <Mach-O>            Explain execution blockers (always fails)
  gpu-probe <socket>     Check diagnostic bridge (backend unavailable)

.app bundles: pass Contents/MacOS/<executable>, not the directory."
            );
            Ok(())
        }
        ("doctor", 1) => {
            println!(
                "BunBlox 0.1.0
Build target: {} / {}",
                env::consts::OS,
                env::consts::ARCH
            );
            println!(
                "Native ARM64 host candidate: {}",
                cfg!(all(
                    target_arch = "aarch64",
                    any(target_os = "linux", target_os = "android")
                ))
            );
            println!(
                "Kernel/seccomp/GPU capabilities: NOT probed
Mach-O inspection: available
Guest loader / Darwin execution / frameworks: NOT implemented
GPU bridge: diagnostic handshake only
Roblox Studio: NOT runnable
Android APK: NOT implemented"
            );
            Ok(())
        }
        ("inspect", 2) => {
            let image = inspect(Path::new(&args[1]))?;
            println!(
                "ARM64 Mach-O (metadata only)
Slice offset: {}
Slice bytes: {}
File type: {}
Load commands: {}
Flags: {:#x}
LC_MAIN file offset: {:?}",
                image.slice_offset,
                image.slice_size,
                image.file_type,
                image.command_count,
                image.flags,
                image.entry_file_offset
            );
            Ok(())
        }
        ("run", 2) => {
            inspect(Path::new(&args[1]))?;
            Err("execution unavailable: missing Mach-O loader/dyld, Darwin trap backend, Mach IPC semantics and macOS frameworks; seccomp-unotify alone cannot supply the Darwin ABI".into())
        }
        ("gpu-probe", 2) => gpu_probe(Path::new(&args[1])),
        _ => Err("invalid command or arguments; use bunblox --help".into()),
    }
}

fn main() -> ExitCode {
    match run(env::args_os().skip(1).collect()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("bunblox: {error}");
            ExitCode::from(1)
        }
    }
}
