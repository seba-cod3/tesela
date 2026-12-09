//! Command line handling (platform independent, so it is tested on Linux).

use std::path::{Path, PathBuf};

use tesela_core::config::{default_config_toml, Config};

pub const USAGE: &str = "\
Tesela: acomoda ventanas en mitades, tercios o cuartos (macOS).

Uso:
  tesela                      Inicia la app (icono en la barra de menú)
  tesela --print-config       Muestra la configuración por defecto
  tesela --check-config [RUTA] Valida un archivo de configuración
  tesela --config-path        Muestra la ruta del archivo de configuración
  tesela --version | --help

Variables de entorno:
  TESELA_CONFIG   Ruta alternativa del archivo de configuración
";

#[derive(Debug, PartialEq)]
pub enum Command {
    Run,
    PrintConfig,
    CheckConfig(Option<PathBuf>),
    ConfigPath,
    Version,
    Help,
}

pub fn parse_args<I: IntoIterator<Item = String>>(args: I) -> Result<Command, String> {
    let args: Vec<String> = args.into_iter().collect();
    // macOS adds -psn_* when launched from Finder on old systems; ignore it.
    let args: Vec<&str> = args
        .iter()
        .map(String::as_str)
        .filter(|a| !a.starts_with("-psn_"))
        .collect();
    match args.as_slice() {
        [] => Ok(Command::Run),
        ["--print-config"] => Ok(Command::PrintConfig),
        ["--check-config"] => Ok(Command::CheckConfig(None)),
        ["--check-config", p] => Ok(Command::CheckConfig(Some(PathBuf::from(p)))),
        ["--config-path"] => Ok(Command::ConfigPath),
        ["--version" | "-V"] => Ok(Command::Version),
        ["--help" | "-h"] => Ok(Command::Help),
        other => Err(format!(
            "argumentos no reconocidos: {}\n\n{USAGE}",
            other.join(" ")
        )),
    }
}

/// `$TESELA_CONFIG`, else `~/.config/tesela/config.toml`.
pub fn config_path(env_override: Option<&str>, home: Option<&Path>) -> Option<PathBuf> {
    if let Some(p) = env_override.filter(|p| !p.is_empty()) {
        return Some(PathBuf::from(p));
    }
    home.map(|h| h.join(".config").join("tesela").join("config.toml"))
}

pub fn default_config_path() -> Option<PathBuf> {
    let env = std::env::var("TESELA_CONFIG").ok();
    let home = std::env::var_os("HOME").map(PathBuf::from);
    config_path(env.as_deref(), home.as_deref())
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
/// Loads the config, creating the file with defaults if it does not exist.
/// Returns the config and an optional warning to show the user (invalid
/// file: defaults are used instead so the app still starts).
pub fn load_or_create(path: &Path) -> (Config, Option<String>) {
    match std::fs::read_to_string(path) {
        Ok(text) => match Config::from_toml(&text) {
            Ok(c) => (c, None),
            Err(e) => (Config::default(), Some(format!("{}: {e}", path.display()))),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let warn = path
                .parent()
                .map(std::fs::create_dir_all)
                .transpose()
                .and_then(|_| std::fs::write(path, default_config_toml()))
                .err()
                .map(|e| format!("no se pudo crear {}: {e}", path.display()));
            (Config::default(), warn)
        }
        Err(e) => (
            Config::default(),
            Some(format!("no se pudo leer {}: {e}", path.display())),
        ),
    }
}

/// Implements `--check-config`. Returns the process exit code.
pub fn check_config(path: &Path) -> (i32, String) {
    match std::fs::read_to_string(path) {
        Err(e) => (2, format!("no se pudo leer {}: {e}", path.display())),
        Ok(text) => match Config::from_toml(&text) {
            Ok(c) => {
                let n = c.bindings().map(|b| b.len()).unwrap_or(0);
                (0, format!("OK: {} columnas, {n} atajos activos", c.columns))
            }
            Err(e) => (1, e.to_string()),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn parses_commands() {
        assert_eq!(parse_args(args(&[])), Ok(Command::Run));
        assert_eq!(parse_args(args(&["-psn_0_12345"])), Ok(Command::Run));
        assert_eq!(
            parse_args(args(&["--print-config"])),
            Ok(Command::PrintConfig)
        );
        assert_eq!(
            parse_args(args(&["--check-config"])),
            Ok(Command::CheckConfig(None))
        );
        assert_eq!(
            parse_args(args(&["--check-config", "/tmp/x.toml"])),
            Ok(Command::CheckConfig(Some("/tmp/x.toml".into())))
        );
        assert_eq!(parse_args(args(&["-V"])), Ok(Command::Version));
        assert_eq!(parse_args(args(&["--help"])), Ok(Command::Help));
        assert!(parse_args(args(&["--nope"])).is_err());
    }

    #[test]
    fn config_path_resolution() {
        let home = Path::new("/Users/ana");
        assert_eq!(
            config_path(None, Some(home)),
            Some(PathBuf::from("/Users/ana/.config/tesela/config.toml"))
        );
        assert_eq!(
            config_path(Some("/tmp/c.toml"), Some(home)),
            Some(PathBuf::from("/tmp/c.toml"))
        );
        assert_eq!(
            config_path(Some(""), Some(home)),
            config_path(None, Some(home))
        );
        assert_eq!(config_path(None, None), None);
    }

    fn tmp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tesela-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn creates_default_file() {
        let dir = tmp("create");
        let path = dir.join("nested").join("config.toml");
        let (cfg, warn) = load_or_create(&path);
        assert_eq!(cfg, Config::default());
        assert_eq!(warn, None);
        assert!(path.exists());
        assert_eq!(check_config(&path).0, 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn invalid_file_falls_back_to_defaults() {
        let dir = tmp("invalid");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(&path, "columns = 9").unwrap();
        let (cfg, warn) = load_or_create(&path);
        assert_eq!(cfg, Config::default());
        assert!(warn.unwrap().contains("columns"));
        let (code, msg) = check_config(&path);
        assert_eq!(code, 1);
        assert!(msg.contains("columns"));
        assert_eq!(check_config(&dir.join("missing.toml")).0, 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn loads_valid_file() {
        let dir = tmp("valid");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(&path, "columns = 4\ngap = 6").unwrap();
        let (cfg, warn) = load_or_create(&path);
        assert_eq!((cfg.columns, cfg.gap, warn), (4, 6.0, None));
        let (code, msg) = check_config(&path);
        assert_eq!(code, 0);
        assert!(msg.contains("4 columnas"), "{msg}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
