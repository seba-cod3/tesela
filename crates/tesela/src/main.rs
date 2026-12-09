//! Tesela: window snapping for macOS.

mod cli;
#[cfg(target_os = "macos")]
mod macos;

use cli::Command;

fn main() {
    let cmd = match cli::parse_args(std::env::args().skip(1)) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(64);
        }
    };
    match cmd {
        Command::Help => print!("{}", cli::USAGE),
        Command::Version => println!("tesela {}", env!("CARGO_PKG_VERSION")),
        Command::PrintConfig => print!("{}", tesela_core::config::default_config_toml()),
        Command::ConfigPath => match cli::default_config_path() {
            Some(p) => println!("{}", p.display()),
            None => {
                eprintln!("no se pudo determinar HOME");
                std::process::exit(1);
            }
        },
        Command::CheckConfig(path) => {
            let Some(path) = path.or_else(cli::default_config_path) else {
                eprintln!("no se pudo determinar la ruta de configuración");
                std::process::exit(2);
            };
            let (code, msg) = cli::check_config(&path);
            if code == 0 {
                println!("{msg}");
            } else {
                eprintln!("{msg}");
            }
            std::process::exit(code);
        }
        Command::Run => run(),
    }
}

#[cfg(target_os = "macos")]
fn run() {
    macos::run();
}

#[cfg(not(target_os = "macos"))]
fn run() {
    eprintln!(
        "Tesela solo funciona en macOS. En esta plataforma podés usar --print-config, \
         --check-config y correr los tests (cargo test)."
    );
    std::process::exit(1);
}
