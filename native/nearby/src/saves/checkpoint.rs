//! Frontend checkpoints have a separate two-generation ring per compatible game.
use super::{Identity, files, hash};
use crate::{Result, context::Context, game::Settings, require};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Read,
    os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    time::SystemTime,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Mode {
    Solo,
    Host,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub(crate) struct History {
    directory: PathBuf,
    mode: Mode,
    pub core_name: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
struct Commit {
    sequence: u64,
    bytes: u64,
    crc: u32,
    photo: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub(crate) struct Point {
    commit: Commit,
    pub path: PathBuf,
    pub revision: String,
    pub modified: SystemTime,
}

impl Point {
    pub fn frontend_slot(&self) -> i32 {
        -2 - (self.commit.sequence % 2) as i32
    }
    pub fn picture(&self) -> Option<howff_menu::saves::Photograph> {
        let mut picture = super::slot_photo(&self.path)?;
        picture.kind = howff_menu::saves::Kind::Checkpoint;
        if !self.commit.photo {
            picture.path.clear();
            picture.size = (0, 0);
            picture.revision = None;
        }
        Some(picture)
    }
    pub fn key(&self) -> String {
        hash(
            serde_json::to_vec(&(&self.path, &self.commit, &self.revision))
                .expect("checkpoint path"),
        )
    }
    pub fn newer_than(&self, automatic: Option<&Path>) -> bool {
        automatic
            .and_then(|p| fs::metadata(p).ok()?.modified().ok())
            .is_none_or(|t| self.modified > t)
    }
    fn intact(&self) -> bool {
        let check = || -> Result<bool> {
            let mut f = fs::OpenOptions::new()
                .read(true)
                .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
                .open(&self.path)?;
            let m = f.metadata()?;
            if !m.is_file() || m.len() != self.commit.bytes {
                return Ok(false);
            }
            let mut sum = crc32fast::Hasher::new();
            let mut buf = [0; 65536];
            let mut left = self.commit.bytes;
            while left > 0 {
                let n = left.min(buf.len() as u64) as usize;
                f.read_exact(&mut buf[..n])?;
                sum.update(&buf[..n]);
                left -= n as u64;
            }
            Ok(sum.finalize() == self.commit.crc
                && files::stamp(&self.path)?.revision == self.revision)
        };
        check().unwrap_or(false)
    }
}

impl History {
    pub fn for_game(context: &Context, settings: &Settings, mode: Mode) -> Option<Self> {
        if !context.overlay_frontend || mode == Mode::Host && context.link_mode.is_some() {
            return None;
        }
        let id = Identity::from_context(context);
        let key = hash(
            serde_json::to_vec(&(
                mode,
                &id,
                &context.frontend_sha256,
                hash(&settings.options),
                &context.game_path,
            ))
            .ok()?,
        );
        Some(Self {
            directory: howff_platform::arkos::application::SAVE_CHECKPOINTS
                .path()
                .join(key),
            mode,
            core_name: id.name,
        })
    }
    fn point(&self, i: u64) -> Option<Point> {
        let path = self.directory.join(format!("{i}.state"));
        let meta = self.directory.join(format!("{i}.json"));
        if !self.directory.symlink_metadata().ok()?.is_dir() {
            return None;
        }
        let mut data = Vec::new();
        let file = fs::OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(meta)
            .ok()?;
        if !file.metadata().ok()?.is_file() {
            return None;
        }
        file.take(513).read_to_end(&mut data).ok()?;
        if data.len() > 512 {
            return None;
        }
        let commit: Commit = serde_json::from_slice(&data).ok()?;
        let m = path.symlink_metadata().ok()?;
        if commit.sequence % 2 != i
            || commit.sequence == 0
            || commit.sequence >= i64::MAX as u64
            || !m.is_file()
            || m.len() != commit.bytes
            || !(16..=64 * 1024 * 1024).contains(&m.len())
        {
            return None;
        }
        let revision = files::stamp(&path).ok()?.revision;
        Some(Point {
            commit,
            path,
            revision,
            modified: m.modified().ok()?,
        })
    }
    pub fn is_host(&self) -> bool {
        self.mode == Mode::Host
    }
    pub fn sources(&self) -> Vec<PathBuf> {
        [
            "0.json",
            "1.json",
            "0.state",
            "1.state",
            "0.state.png",
            "1.state.png",
        ]
        .map(|name| self.directory.join(name))
        .to_vec()
    }
    pub fn latest(&self) -> Option<Point> {
        self.candidates().into_iter().find(Point::intact)
    }
    fn candidates(&self) -> Vec<Point> {
        let mut points: Vec<_> = (0..2).filter_map(|i| self.point(i)).collect();
        points.sort_by_key(|p| std::cmp::Reverse(p.commit.sequence));
        points
    }
    pub fn points(&self) -> Vec<Point> {
        self.candidates()
            .into_iter()
            .filter(Point::intact)
            .collect()
    }
    pub fn contains(&self, p: &Point) -> bool {
        self.point(p.commit.sequence % 2).as_ref() == Some(p)
    }
    pub fn select(&self, key: &str) -> Result<Point> {
        self.candidates()
            .into_iter()
            .find(|p| p.key() == key && p.intact())
            .ok_or_else(|| "存档已变化或损坏，请重新选择".into())
    }
    pub fn plan(&self, restore: Option<&Point>) -> Result<Plan> {
        let parent = self.directory.parent().ok_or("定时档目录缺失")?;
        // The frontend can traverse these two root-owned directories, but only
        // the game account can read and replace states in the leaf.
        for path in [parent.parent().ok_or("存档目录缺失")?, parent] {
            if !path.try_exists()? {
                fs::create_dir(path)?;
            }
            let metadata = path.symlink_metadata()?;
            require(
                metadata.is_dir()
                    && metadata.uid() == unsafe { libc::geteuid() }
                    && metadata.mode() & 0o022 == 0,
                "定时档目录不可用",
            )?;
            if metadata.mode() & 0o001 == 0 {
                fs::set_permissions(path, fs::Permissions::from_mode(0o711))?;
            }
        }
        let (uid, gid) = crate::game::account()?;
        if !self.directory.try_exists()? {
            fs::create_dir(&self.directory)?;
            fs::set_permissions(&self.directory, fs::Permissions::from_mode(0o700))?;
            crate::game::chown(&self.directory, uid, gid)?;
        }
        let stat = self.directory.symlink_metadata()?;
        require(
            stat.is_dir() && stat.uid() == uid && stat.mode() & 0o077 == 0,
            "定时档目录已变化",
        )?;
        let latest = self.candidates().into_iter().find(Point::intact);
        let mut sequence = latest.map_or(0, |p| p.commit.sequence);
        if let Some(point) = restore {
            require(self.contains(point) && point.intact(), "存档已变化")?;
            // Preserve the selected generation until the next write commits.
            if sequence % 2 != point.commit.sequence % 2 {
                sequence += 1
            }
        }
        Ok(Plan {
            directory: self.directory.clone(),
            sequence,
            host: self.mode == Mode::Host,
            restore: restore.map(|p| (p.path.clone(), p.commit.crc)),
        })
    }
}

#[derive(Serialize, Deserialize)]
pub(crate) struct Plan {
    directory: PathBuf,
    sequence: u64,
    host: bool,
    restore: Option<(PathBuf, u32)>,
}
impl Plan {
    pub fn env(&self) -> Vec<String> {
        let mut args = vec![
            format!("HOWFF_CHECKPOINT_DIR={}", self.directory.display()),
            format!("HOWFF_CHECKPOINT_SEQUENCE={}", self.sequence),
        ];
        if self.host {
            args.push("HOWFF_CHECKPOINT_HOST=1".into())
        }
        if let Some((path, crc)) = &self.restore {
            args.push(format!("HOWFF_CHECKPOINT_LOAD={}", path.display()));
            args.push(format!("HOWFF_CHECKPOINT_CRC={crc}"));
        }
        args
    }
    pub fn write(&self, dir: &Path) -> Result<()> {
        let path = dir.join("checkpoint.json");
        crate::system::write(&path, self)?;
        fs::set_permissions(path, fs::Permissions::from_mode(0o644))?;
        Ok(())
    }
}

pub fn in_game(dir: &Path, slot: i32) -> Result<Option<Point>> {
    require(matches!(slot, -3 | -2), "定时存档位置无效")?;
    let file = dir.join("checkpoint.json");
    if !file.try_exists()? {
        return Ok(None);
    }
    let plan: Plan = crate::system::read(&file)?;
    require(!plan.host, "联机存档由房主管理")?;
    let history = History {
        directory: plan.directory,
        mode: Mode::Solo,
        core_name: String::new(),
    };
    Ok(history
        .candidates()
        .into_iter()
        .filter(Point::intact)
        .nth((-slot - 2) as usize))
}

pub fn restoring(dir: &Path) -> bool {
    crate::system::read::<Plan>(&dir.join("checkpoint.json"))
        .is_ok_and(|plan| plan.restore.is_some())
}
pub fn configure(cmd: &mut std::process::Command, paired: bool) -> Result<()> {
    let mut values = Vec::new();
    if !paired && let Ok(id) = std::env::var("HOWFF_GAME_LAUNCH_ID") {
        let file = crate::launch::path(&id)?.join("checkpoint.json");
        if file.try_exists()? {
            let plan: Plan = crate::system::read(&file)?;
            require(!plan.host, "单机存档来源不符")?;
            values = plan.env();
        }
    }
    for key in ["DIR", "SEQUENCE", "LOAD", "CRC", "HOST"] {
        let key = format!("HOWFF_CHECKPOINT_{key}");
        if !paired {
            cmd.env_remove(key);
        }
    }
    for value in values {
        if let Some((key, value)) = value.split_once('=') {
            cmd.env(key, value);
        }
    }
    Ok(())
}

// Resolve the actual host core selected by the arcade probe, without
// inspecting a second ROM or starting a probe when opening the save list.
#[derive(Serialize, Deserialize)]
struct RoomSource {
    game: PathBuf,
    content: String,
    core_id: String,
    history: History,
}
impl RoomSource {
    fn index(game: &Path) -> PathBuf {
        Path::new(super::ROOT)
            .join("rooms")
            .join(hash(game.as_os_str().as_encoded_bytes()))
    }
    fn read(context: &Context) -> Option<Self> {
        let saved: Self = files::read_manifest(&Self::index(&context.game_path)).ok()?;
        (saved.game == context.game_path
            && saved.content == context.identity.content.sha256
            && saved.history.is_host()
            && saved.history.directory.parent()
                == Some(howff_platform::arkos::application::SAVE_CHECKPOINTS.path()))
        .then_some(saved)
    }
    fn publish(&self) -> Result<()> {
        let index = Self::index(&self.game);
        files::directory(index.parent().ok_or("联机存档目录缺失")?)?;
        crate::system::write(&index, self)
    }
}

pub fn room_history(context: &Context) -> Option<History> {
    RoomSource::read(context).map(|source| source.history)
}

pub fn select_room(context: &mut Context, key: &str) -> Result<()> {
    let source = RoomSource::read(context).ok_or("联机存档来源已变化")?;
    if context.core_id != source.core_id {
        let choice = crate::core_choice::arcade_order(&context.game_path)
            .iter()
            .find(|c| c.id == source.core_id)
            .ok_or("联机存档核心不可用")?;
        *context = context.with_core(*choice)?;
    }
    let history = History::for_game(context, &crate::game::settings(context)?, Mode::Host)
        .ok_or("此联机模式不能载入存档")?;
    require(history == source.history, "联机存档的核心或配置已变化")?;
    let selected = history.select(key)?;
    let stamp = files::stamp(&selected.path)?;
    context.room_checkpoint = Some((key.into(), super::time_label(stamp.modified)));
    Ok(())
}

pub fn prepare_room(context: &Context, settings: &Settings, root: &Path) -> Result<()> {
    let selected = context.room_checkpoint.as_ref();
    let Some(history) = History::for_game(context, settings, Mode::Host) else {
        return require(selected.is_none(), "联机模式已变化");
    };
    let point = selected.map(|(key, _)| history.select(key)).transpose()?;
    let plan = history.plan(point.as_ref())?;
    let source = RoomSource {
        game: context.game_path.clone(),
        content: context.identity.content.sha256.clone(),
        core_id: context.core_id.clone(),
        history,
    };
    source.publish()?;
    crate::system::write(&root.join("host-checkpoint.json"), &plan)
}

pub fn room_env(context: &Context, root: &Path) -> Result<Vec<String>> {
    let path = root.join("host-checkpoint.json");
    if !path.try_exists()? {
        require(context.room_checkpoint.is_none(), "联机存档未就绪")?;
        return Ok(vec![]);
    }
    let plan: Plan = files::read_manifest(&path)?;
    require(
        plan.host && plan.restore.is_some() == context.room_checkpoint.is_some(),
        "联机存档来源不符",
    )?;
    Ok(plan.env())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn committed_generations_survive_incomplete_or_corrupt_writes() {
        let directory = std::env::temp_dir().join(crate::system::random_id().unwrap());
        let h = History {
            directory: directory.clone(),
            mode: Mode::Solo,
            core_name: String::new(),
        };
        fs::create_dir_all(&directory).unwrap();
        let data = b"RASTATE\0MEM 0123456789";
        for sequence in 1..=2 {
            let slot = sequence % 2;
            fs::write(directory.join(format!("{slot}.state")), data).unwrap();
            assert_eq!(h.points().len(), sequence as usize - 1);
            let commit = Commit {
                sequence,
                bytes: data.len() as u64,
                crc: crc32fast::hash(data),
                photo: false,
            };
            crate::system::write(&directory.join(format!("{slot}.json")), &commit).unwrap();
        }
        let points = h.points();
        assert_eq!(points[0].commit.sequence, 2);
        let plan = Plan {
            directory: directory.clone(),
            sequence: 2,
            host: false,
            restore: None,
        };
        plan.write(&directory).unwrap();
        for (slot, generation) in [(-2, 0), (-3, 1)] {
            let in_menu = in_game(&directory, slot).unwrap().unwrap();
            assert_eq!(in_menu, points[generation]);
            assert_eq!(in_menu.frontend_slot(), slot);
        }
        fs::write(&points[0].path, vec![0; data.len()]).unwrap();
        assert!(h.select(&points[0].key()).is_err());
        assert_eq!(h.points(), points[1..]);
        assert_eq!(
            in_game(&directory, -2).unwrap().unwrap().frontend_slot(),
            -3
        );
        assert!(in_game(&directory, -3).unwrap().is_none());
        fs::remove_dir_all(directory).unwrap();
    }
    #[test]
    fn solo_host_and_options_have_disjoint_histories() {
        let mut c = crate::contracts::context();
        c.overlay_frontend = true;
        let mut settings = Settings {
            base: String::new(),
            options: vec![],
            remap: String::new(),
        };
        let solo = History::for_game(&c, &settings, Mode::Solo).unwrap();
        let host = History::for_game(&c, &settings, Mode::Host).unwrap();
        assert_ne!(solo.directory, host.directory);
        settings.options.push(1);
        assert_ne!(solo, History::for_game(&c, &settings, Mode::Solo).unwrap());
    }
}
