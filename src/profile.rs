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

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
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
    pub spoken_coach: bool,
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
            spoken_coach: false,
            best: [0; Stage::ALL.len()],
            medals: [0; Stage::ALL.len()],
        }
    }
}

impl Profile {
    pub fn location() -> PathBuf {
        let absolute = |name| {
            std::env::var_os(name)
                .map(PathBuf::from)
                .filter(|path| path.is_absolute())
        };
        // A relative override should not hide a valid platform profile directory.
        let state = absolute("XDG_STATE_HOME")
            .or_else(|| absolute("APPDATA"))
            .or_else(|| absolute("HOME").map(|home| home.join(".local/state")))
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
        self.persist(path, None)
    }

    pub fn save_changes(&mut self, path: &Path, baseline: &Self) -> io::Result<()> {
        self.persist(path, Some(baseline))
    }

    fn persist(&mut self, path: &Path, baseline: Option<&Self>) -> io::Result<()> {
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
        let mut current = match fs::metadata(path) {
            Ok(_) => {
                let mut current = Self::load(path)?;
                if let Some(baseline) = baseline {
                    self.merge_changes(baseline, &mut current);
                    current
                } else {
                    let mut replacement = self.clone();
                    replacement.merge_records(&current);
                    replacement
                }
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => self.clone(),
            Err(error) => return Err(error),
        };
        current
            .medals
            .iter_mut()
            .for_each(|medal| *medal = (*medal).min(3));
        let data = serde_json::to_vec_pretty(&current).map_err(io::Error::other)?;
        // A crashed process can leave a temporary file behind. A reused PID can
        // skip that name and still save without touching the stale file.
        let (temporary, mut file) = loop {
            let name = path.with_extension(format!(
                "{}.{}.tmp",
                std::process::id(),
                SAVE_SEQUENCE.fetch_add(1, Ordering::Relaxed)
            ));
            match OpenOptions::new().write(true).create_new(true).open(&name) {
                Ok(file) => break (name, file),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(error),
            }
        };
        let written = file.write_all(&data).and_then(|()| file.sync_all());
        drop(file); // Close the file before renaming it on Windows.
        let result = written.and_then(|()| fs::rename(&temporary, path));
        if result.is_err() {
            let _ = fs::remove_file(&temporary);
        } else {
            self.best = current.best;
            self.medals = current.medals;
        }
        result
    }

    fn merge_changes(&self, baseline: &Self, current: &mut Self) {
        // Only write preferences this window actually changed. Treat the entire
        // binding table as one preference so key swaps keep their uniqueness.
        if self.stance != baseline.stance {
            current.stance = self.stance;
        }
        if self.reduced_motion != baseline.reduced_motion {
            current.reduced_motion = self.reduced_motion;
        }
        if self.keys != baseline.keys {
            current.keys = self.keys;
        }
        if self.guides.feet != baseline.guides.feet {
            current.guides.feet = self.guides.feet;
        }
        if self.guides.head != baseline.guides.head {
            current.guides.head = self.guides.head;
        }
        if self.guides.punch != baseline.guides.punch {
            current.guides.punch = self.guides.punch;
        }
        if self.guides.guard != baseline.guides.guard {
            current.guides.guard = self.guides.guard;
        }
        if self.speed != baseline.speed {
            current.speed = self.speed;
        }
        if self.difficulty != baseline.difficulty {
            current.difficulty = self.difficulty;
        }
        if self.looping != baseline.looping {
            current.looping = self.looping;
        }
        if self.adaptive != baseline.adaptive {
            current.adaptive = self.adaptive;
        }
        if self.ghost != baseline.ghost {
            current.ghost = self.ghost;
        }
        if self.spoken_coach != baseline.spoken_coach {
            current.spoken_coach = self.spoken_coach;
        }
        current.merge_records(self);
    }

    fn merge_records(&mut self, source: &Self) {
        for stage in Stage::ALL {
            self.update_record(
                stage,
                source.best[stage as usize],
                source.medals[stage as usize],
            );
        }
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
        profile.spoken_coach = true;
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
        first.save_changes(&path, &Profile::default()).unwrap();
        second.update_record(Stage::Counters, 500, 1);
        second.save_changes(&path, &Profile::default()).unwrap();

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
            Profile::default()
                .save_changes(&path, &Profile::default())
                .unwrap_err()
                .kind(),
            io::ErrorKind::InvalidData
        );
        assert_eq!(fs::read(&path).unwrap(), b"incomplete JSON");
        fs::remove_file(path.with_extension("lock")).unwrap();
        fs::remove_file(path).unwrap();
    }
    #[test]
    fn an_unrelated_save_keeps_another_windows_preference_changes() {
        let path =
            std::env::temp_dir().join(format!("boxing-merge-prefs-{}.json", std::process::id()));
        let original = Profile::default();
        let mut first = original.clone();
        first.guides.head = true;
        first.bind(Move::Jab, 'g');
        first.save_changes(&path, &original).unwrap();

        let mut stale = original.clone();
        stale.guides.guard = true;
        stale.update_record(Stage::Footwork, 500, 2);
        stale.save_changes(&path, &original).unwrap();
        let saved = Profile::load(&path).unwrap();
        assert!(saved.guides.head && saved.guides.guard);
        assert_eq!(saved.key_for(Move::Jab), 'g');
        assert_eq!(saved.best[Stage::Footwork as usize], 500);

        // The stale window can still intentionally make another local preference change.
        let stale_baseline = stale.clone();
        stale.speed = 0;
        stale.save_changes(&path, &stale_baseline).unwrap();
        let saved = Profile::load(&path).unwrap();
        assert_eq!(saved.speed, 0);
        assert!(saved.guides.head && saved.guides.guard);
        fs::remove_file(path.with_extension("lock")).unwrap();
        fs::remove_file(path).unwrap();
    }
}
