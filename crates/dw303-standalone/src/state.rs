//! The shared state in a file, with durable atomic replacement, outside audio.
use crate::Result;
use dw303_engine::{
    link::{Memory, RandomSettings},
    params,
    state::{self, Session},
};
use std::{
    io::Write,
    path::{Path, PathBuf},
};
/// Per-user state file: Application Support on macOS, `%APPDATA%` on Windows
/// and `$XDG_CONFIG_HOME` (or `~/.config`) elsewhere.
pub(crate) fn path() -> Result<PathBuf> {
    let home = || -> Result<PathBuf> {
        Ok(PathBuf::from(
            std::env::var_os("HOME").ok_or("HOME unavailable")?,
        ))
    };
    let directory = if cfg!(target_os = "macos") {
        home()?.join("Library/Application Support/DW-303")
    } else if cfg!(windows) {
        PathBuf::from(std::env::var_os("APPDATA").ok_or("APPDATA unavailable")?).join("DW-303")
    } else {
        match std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from) {
            Some(config) if config.is_absolute() => config,
            _ => home()?.join(".config"),
        }
        .join("dw-303")
    };
    Ok(directory.join("state.bin"))
}
pub(crate) fn read(path: &Path) -> Result<Session> {
    use std::io::Read;
    let mut bytes = Vec::new();
    std::fs::File::open(path)?
        .take(state::MAXIMUM_BYTES as u64)
        .read_to_end(&mut bytes)?;
    state::decode(&bytes).ok_or_else(|| "Invalid DW-303 state".into())
}
pub(crate) fn write(
    path: &Path,
    values: [f32; params::COUNT],
    memory: &Memory,
    random: RandomSettings,
) -> Result<()> {
    let bytes = state::encode(values, memory, random).ok_or("Invalid DW-303 state")?;
    let parent = path.parent().ok_or("Missing state directory")?;
    std::fs::create_dir_all(parent)?;
    let temporary = parent.join(format!(".state-{}.tmp", std::process::id()));
    let result = (|| -> Result<()> {
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)?;
        file.write_all(&bytes)?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&temporary, path)?;
        // Directories cannot be opened as files on Windows; NTFS journals the rename.
        #[cfg(unix)]
        std::fs::File::open(parent)?.sync_all()?;
        Ok(())
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    result
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn atomic_replacement() {
        let values = *params::schema().unwrap().defaults().values();
        let mut memory = dw303_engine::factory_memory();
        let dir = std::env::temp_dir().join(format!("dw303-state-test-{}", std::process::id()));
        let path = dir.join("state.bin");
        let random = RandomSettings::from_bytes([20, 9, 60, 5, 40, 30, 20, 10]);
        write(&path, values, &memory, RandomSettings::default()).unwrap();
        memory.bank.patterns[0].steps[0].accent = true;
        write(&path, values, &memory, random).unwrap();
        assert_eq!(read(&path).unwrap(), (values, memory, random));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
