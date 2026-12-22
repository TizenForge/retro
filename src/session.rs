use crate::audio;
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};

const FILE: &str = "session.json";

pub struct Session {
    pub core: PathBuf,
    pub game: PathBuf,
    pub system_dir: PathBuf,
    pub save_dir: PathBuf,
    pub sram: PathBuf,
    pub state: Option<PathBuf>,
    pub options: Vec<(String, String)>,
    pub frames: u64,
    pub dumps: Vec<(u64, PathBuf)>,
    pub stats_every: u64,
    pub audio: audio::Mode,
    pub devices: bool,
    pub replay: Vec<Replay>,
}

pub struct Replay {
    pub frame: u64,
    pub port: usize,
    pub mask: u16,
}

fn read(path: &Path) -> Result<Map<String, Value>, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_slice(&bytes).map_err(|e| format!("{}: {e}", path.display()))
}

fn create(path: &Path) -> Result<(), String> {
    std::fs::create_dir_all(path).map_err(|e| format!("{}: {e}", path.display()))
}

// Some cores write to the system folder, and the package is read-only.
fn copy_firmware(from: &Path, to: &Path) -> Result<(), String> {
    for entry in std::fs::read_dir(from).into_iter().flatten().flatten() {
        let (source, target) = (entry.path(), to.join(entry.file_name()));
        if source.is_dir() {
            create(&target)?;
            copy_firmware(&source, &target)?;
            continue;
        }
        let data = std::fs::read(&source).map_err(|e| format!("{}: {e}", source.display()))?;
        if std::fs::read(&target).ok().as_ref() != Some(&data) {
            std::fs::write(&target, data).map_err(|e| format!("{}: {e}", target.display()))?;
        }
    }
    Ok(())
}

// A state of another core or ROM can crash the core, so the name has the build and the other states go.
fn state_file(dir: &Path, build: &str) -> Result<PathBuf, String> {
    create(dir)?;
    let path = dir.join(format!("{build}.state"));
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        if entry.path() != path {
            log::info!("state: remove {}", entry.path().display());
            let _ = std::fs::remove_file(entry.path());
        }
    }
    Ok(path)
}

impl Session {
    /// Reads the session of the package. The keys of a session file in the data folder replace its keys for one start.
    pub fn load(app_dir: &Path, data_dir: &Path) -> Result<Session, String> {
        let mut json = read(&app_dir.join(FILE))?;
        let extra = data_dir.join(FILE);
        if extra.exists() {
            let keys = read(&extra);
            let _ = std::fs::remove_file(&extra);
            json.extend(keys?);
        }
        let json = Value::Object(json);
        let text = |key: &str| json[key].as_str().ok_or_else(|| format!("session: no {key}"));
        let (system_dir, save_dir) = (data_dir.join("system"), data_dir.join("saves"));
        create(&system_dir)?;
        create(&save_dir)?;
        copy_firmware(&app_dir.join("system"), &system_dir)?;
        let state = match json["resume"].as_bool().unwrap_or(true) {
            true => Some(state_file(&data_dir.join("states"), text("build")?)?),
            false => None,
        };
        let pairs = |key: &str| json[key].as_array().cloned().unwrap_or_default();
        Ok(Session {
            core: app_dir.join(text("core")?),
            game: app_dir.join(text("game")?),
            system_dir,
            sram: save_dir.join("game.srm"),
            save_dir,
            state,
            options: json["options"]
                .as_object()
                .into_iter()
                .flatten()
                .filter_map(|(key, value)| Some((key.clone(), value.as_str()?.to_string())))
                .collect(),
            frames: json["frames"].as_u64().unwrap_or(0),
            dumps: pairs("dump").iter().filter_map(|e| Some((e.get(0)?.as_u64()?, data_dir.join(e.get(1)?.as_str()?)))).collect(),
            stats_every: json["stats_every"].as_u64().unwrap_or(600),
            audio: match &json["audio"] {
                Value::Bool(false) => audio::Mode::Off,
                Value::String(mode) if mode == "silent" => audio::Mode::Silent,
                _ => audio::Mode::On,
            },
            devices: json["devices"].as_bool().unwrap_or(true),
            replay: pairs("input")
                .iter()
                .filter_map(|e| {
                    Some(Replay { frame: e.get(0)?.as_u64()?, port: e.get(1)?.as_u64()? as usize, mask: e.get(2)?.as_u64()? as u16 })
                })
                .collect(),
        })
    }
}
