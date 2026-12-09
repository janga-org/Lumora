//! Lumora — a GPU-accelerated terminal emulator for macOS and Linux.

mod app;
mod config;
#[cfg(target_os = "linux")]
mod fb;
mod font;
mod graphics;
mod gui;
mod i18n;
mod input;
mod mux;
mod pty;
mod render;
mod scene;
mod term;
mod ui;
mod vector;

use std::path::PathBuf;

const HELP: &str = "\
Lumora — GPU terminal emulator

USAGE:
    lumora [OPTIONS] [-e PROGRAM [ARGS...]]

OPTIONS:
    -e, --command PROGRAM...   Run PROGRAM instead of the login shell
    --config FILE              Use FILE instead of ~/.config/lumora/lumora.toml
    --renderer auto|gpu|cpu    Choose the renderer (default: auto)
    --fb [DEVICE]              Linux: draw on the framebuffer (default /dev/fb0)
    --print-config             Print a commented default configuration
    -V, --version              Print version
    -h, --help                 Print this help
";

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();
    let mut args = std::env::args().skip(1);
    let mut config_path: Option<PathBuf> = None;
    let mut renderer: Option<String> = None;
    let mut fb: Option<String> = None;
    let mut command: Vec<String> = Vec::new();
    while let Some(a) = args.next() {
        match a.as_str() {
            "-h" | "--help" => {
                print!("{}", HELP);
                return;
            }
            "-V" | "--version" => {
                println!("lumora {}", env!("CARGO_PKG_VERSION"));
                return;
            }
            "--print-config" => {
                print!("{}", config::default_config_text());
                return;
            }
            "--config" => config_path = args.next().map(PathBuf::from),
            "--renderer" => renderer = args.next(),
            "--fb" => fb = Some("/dev/fb0".into()),
            s if s.starts_with("--fb=") => fb = Some(s[5..].to_string()),
            "-e" | "--command" => {
                command = args.by_ref().collect();
                break;
            }
            other => {
                eprintln!("lumora: unknown option {:?}\n\n{}", other, HELP);
                std::process::exit(2);
            }
        }
    }

    let mut cfg = config::Config::load(config_path);
    if let Some(r) = renderer {
        cfg.renderer = r;
    }
    let (program, prog_args) = if let Some((p, rest)) = command.split_first() {
        (p.clone(), rest.to_vec())
    } else if let Some(s) = cfg.shell.clone() {
        (s, cfg.shell_args.clone())
    } else {
        (pty::default_shell(), Vec::new())
    };

    let result = if let Some(dev) = fb {
        #[cfg(target_os = "linux")]
        {
            fb::run(cfg, &dev, program, prog_args)
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = dev;
            Err("framebuffer mode is only available on Linux".to_string())
        }
    } else {
        gui::run(cfg, gui::Launch { program, args: prog_args })
    };
    if let Err(e) = result {
        eprintln!("lumora: {}", e);
        std::process::exit(1);
    }
}
