use crate::lesson::{MOVES, Move, Stage, Stance};
use fs2::FileExt;
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

static SAVE_SEQUENCE: AtomicU64 = AtomicU64::new(0);

pub const DEFAULT_KEYS: [char; 16] = [
    'j', 'k', 'u', 'i', 'n', 'm', 'w', 's', 'a', 'd', 'f', 'h', 'q', 'e', 'z', 'c',
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Guides {
    pub feet: bool,
    pub head: bool,
    pub punch: bool,
    pub guard: bool,
}

impl Default for Guides {
    fn default() -> Self {
        Self {
            feet: true,
            head: false,
            punch: false,
            guard: false,
        }
    }
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub stance: Stance,
    pub reduced_motion: bool,
    pub keys: [char; 16],
    pub guides: Guides,
    pub speed: usize,
    pub difficulty: usize,
    pub looping: bool,
    pub adaptive: bool,
    pub ghost: bool,
    pub best: [u32; Stage::ALL.len()],
    pub medals: [u8; Stage::ALL.len()],
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            stance: Stance::Orthodox,
            reduced_motion: false,
            keys: DEFAULT_KEYS,
            guides: Guides::default(),
            speed: 2,
            difficulty: 0,
            looping: true,
            adaptive: false,
            ghost: true,
            best: [0; Stage::ALL.len()],
            medals: [0; Stage::ALL.len()],
        }
    }
}

impl Profile {
    pub fn location() -> PathBuf {
        let state = std::env::var_os("XDG_STATE_HOME")
            .filter(|value| !value.is_empty())
            .or_else(|| std::env::var_os("APPDATA").filter(|value| !value.is_empty()))
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
            .or_else(|| {
                std::env::var_os("HOME")
                    .map(PathBuf::from)
                    .filter(|home| home.is_absolute())
                    .map(|home| home.join(".local/state"))
            })
            .unwrap_or_else(std::env::temp_dir);
        state.join("boxingtrainer").join("profile.json")
    }

    pub fn load(path: &Path) -> io::Result<Self> {
        let mut profile: Self = match fs::read(path) {
            Ok(data) => serde_json::from_slice(&data)
                .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(error) => return Err(error),
        };
        if profile
            .keys
            .iter()
            .enumerate()
            .any(|(index, key)| !key.is_ascii_lowercase() || profile.keys[..index].contains(key))
        {
            profile.keys = DEFAULT_KEYS;
        }
        profile.speed = profile.speed.min(2);
        profile.difficulty = profile.difficulty.min(2);
        Ok(profile)
    }

    pub fn save(&mut self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent().filter(|dir| !dir.as_os_str().is_empty()) {
            fs::create_dir_all(dir)?;
        }
        // Lock a separate file so the lock survives replacing the JSON. Merge records from
        // other instances under that lock and leave unreadable profiles intact.
        let lock = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .open(path.with_extension("lock"))?;
        FileExt::lock_exclusive(&lock)?;
        let current = Self::load(path)?;
        for stage in Stage::ALL {
            self.update_record(
                stage,
                current.best[stage as usize],
                current.medals[stage as usize],
            );
        }
        let data = serde_json::to_vec_pretty(self).map_err(io::Error::other)?;
        let temporary = path.with_extension(format!(
            "{}.{}.tmp",
            std::process::id(),
            SAVE_SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ));
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)?;
        let written = file.write_all(&data).and_then(|()| file.sync_all());
        drop(file); // Close the file before renaming it on Windows.
        let result = written.and_then(|()| fs::rename(&temporary, path));
        if result.is_err() {
            let _ = fs::remove_file(&temporary);
        }
        result
    }

    pub fn update_record(&mut self, stage: Stage, score: u32, medal: u8) {
        let index = stage as usize;
        self.best[index] = self.best[index].max(score);
        self.medals[index] = self.medals[index].max(medal.min(3));
    }

    pub fn key_for(&self, action: Move) -> char {
        self.keys[MOVES.iter().position(|&entry| entry == action).unwrap()]
    }

    pub fn bind(&mut self, action: Move, key: char) {
        let key = key.to_ascii_lowercase();
        if !key.is_ascii_lowercase() {
            return;
        }
        let index = MOVES.iter().position(|&entry| entry == action).unwrap();
        if let Some(other) = self.keys.iter().position(|&entry| entry == key) {
            self.keys.swap(index, other);
        } else {
            self.keys[index] = key;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn persists_settings_medals_and_best() {
        let path = std::env::temp_dir().join(format!("boxing-profile-{}.json", std::process::id()));
        let mut profile = Profile {
            stance: Stance::Southpaw,
            reduced_motion: true,
            ..Profile::default()
        };
        profile.bind(Move::Jab, 'K');
        profile.guides.head = true;
        profile.speed = 0;
        profile.difficulty = 2;
        profile.looping = false;
        profile.adaptive = true;
        profile.ghost = false;
        profile.update_record(Stage::Counters, 170, 2);
        profile.update_record(Stage::Counters, 100, 1);
        profile.save(&path).unwrap();
        assert_eq!(Profile::load(&path).unwrap(), profile);
        assert_eq!(profile.key_for(Move::Jab), 'k');
        assert_eq!(profile.key_for(Move::Cross), 'j');
        assert_eq!(profile.best[2], 170);
        fs::remove_file(path.with_extension("lock")).unwrap();
        fs::remove_file(path).unwrap();
    }
    #[test]
    fn stale_instance_keeps_other_instance_records() {
        let path = std::env::temp_dir().join(format!("boxing-stale-{}.json", std::process::id()));
        let mut first = Profile::default();
        let mut second = Profile::default();
        first.update_record(Stage::Footwork, 600, 2);
        first.save(&path).unwrap();
        second.update_record(Stage::Counters, 500, 1);
        second.save(&path).unwrap();

        let stored = Profile::load(&path).unwrap();
        assert_eq!(stored.best, [600, 0, 500, 0]);
        assert_eq!(stored.medals, [2, 0, 1, 0]);
        fs::remove_file(path.with_extension("lock")).unwrap();
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn corrupt_profile_is_not_overwritten() {
        let path = std::env::temp_dir().join(format!("boxing-corrupt-{}.json", std::process::id()));
        fs::write(&path, b"incomplete JSON").unwrap();
        assert_eq!(
            Profile::default().save(&path).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
        assert_eq!(fs::read(&path).unwrap(), b"incomplete JSON");
        fs::remove_file(path.with_extension("lock")).unwrap();
        fs::remove_file(path).unwrap();
    }
}
