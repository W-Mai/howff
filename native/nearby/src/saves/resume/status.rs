use super::{Observation, Receipt, automatic_slot, files, observe, receipt};
use crate::Result;
use crate::configuration::Snapshot;
use crate::context::Context;
use crate::saves::Identity;
use crate::saves::checkpoint::{History, Mode, Point};
use howff_platform::arkos;
use serde::{Deserialize, Serialize};
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

#[derive(Deserialize, Serialize, PartialEq, Eq)]
struct SourceRevision {
    device: u64,
    inode: u64,
    size: u64,
    modified: (i64, i64),
    changed: (i64, i64),
}

impl SourceRevision {
    fn read(path: &Path) -> std::io::Result<Option<Self>> {
        match fs::metadata(path) {
            Ok(meta) => Ok(Some(Self {
                device: meta.dev(),
                inode: meta.ino(),
                size: meta.len(),
                modified: (meta.mtime(), meta.mtime_nsec()),
                changed: (meta.ctime(), meta.ctime_nsec()),
            })),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }
}

#[derive(Deserialize, Serialize, PartialEq, Eq)]
pub(crate) struct SaveProfile {
    game: PathBuf,
    #[serde(default)]
    context: Option<Context>,
    identity: Identity,
    frontend: String,
    sram: PathBuf,
    automatic: Option<PathBuf>,
    observed: Option<Observation>,
    #[serde(default)]
    progress: Option<(String, bool)>,
    #[serde(default)]
    checkpoint: Option<Point>,
    #[serde(default)]
    indexed: bool,
    sources: Vec<(PathBuf, Option<SourceRevision>)>,
}

fn progress(path: &Path) -> Option<(String, bool)> {
    use std::io::Read;
    let item = files::stamp(path).ok()?;
    let mut file = fs::File::open(path).ok()?;
    let mut block = [0u8; 8192];
    let mut zeros = true;
    let mut erased = true;
    while zeros || erased {
        let n = file.read(&mut block).ok()?;
        if n == 0 {
            break;
        }
        zeros &= block[..n].iter().all(|&b| b == 0);
        erased &= block[..n].iter().all(|&b| b == 0xff);
    }
    Some((item.revision, !zeros && !erased))
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Resume {
    Start,
    Progress,
    Automatic,
    Checkpoint,
}

impl SaveProfile {
    pub(crate) fn cached(game: &Path) -> Option<Self> {
        let game = game.canonicalize().ok()?;
        let status: Self = files::read_manifest(&Self::path(&game)).ok()?;
        (status.game == game).then_some(status)
    }

    pub(crate) fn resolve(context: &Context, snapshot: &Snapshot) -> Result<Self> {
        let automatic = automatic_slot(context, snapshot);
        let observed = automatic
            .as_deref()
            .and_then(|state| observe(context, state));
        Self::capture(context, snapshot, automatic, observed)
    }

    pub(super) fn capture(
        context: &Context,
        snapshot: &Snapshot,
        automatic: Option<PathBuf>,
        observed: Option<Observation>,
    ) -> Result<Self> {
        let mut paths: Vec<_> = snapshot.graph.inputs.keys().cloned().collect();
        paths.extend([
            context.game_path.clone(),
            context.core_path.clone(),
            context.frontend_path.clone(),
            arkos::home::ES_SETTINGS.as_str().into(),
            arkos::home::ES_SYSTEMS.as_str().into(),
            arkos::firmware::ES_SYSTEMS.into(),
        ]);
        if let Some(name) = context.frontend_path.file_name() {
            paths.push(
                arkos::application::ASSETS
                    .path()
                    .join("retroarch")
                    .join(name),
            );
        }
        for root in arkos::ROM_ROOTS.iter().map(Path::new) {
            if let Ok(relative) = context.game_path.strip_prefix(root)
                && let Some(platform) = relative.components().next()
            {
                paths.push(root.join(platform).join("gamelist.xml"));
            }
        }
        let settings = crate::game::effective_settings(context, false, snapshot.settings())?;
        let history = automatic
            .as_ref()
            .and_then(|_| History::for_game(context, &settings, Mode::Solo));
        let checkpoint = history.and_then(|h| {
            paths.extend(h.sources());
            h.latest()
        });
        paths.sort_unstable();
        paths.dedup();
        let sources = paths
            .into_iter()
            .map(|path| SourceRevision::read(&path).map(|revision| (path, revision)))
            .collect::<std::io::Result<_>>()?;
        Ok(Self {
            game: context.game_path.clone(),
            context: Some(context.clone()),
            identity: Identity::from_context(context),
            frontend: context.frontend_sha256.clone(),
            sram: snapshot.saves.sram.clone(),
            automatic,
            checkpoint,
            indexed: true,
            progress: progress(&snapshot.saves.sram),
            observed,
            sources,
        })
    }

    fn current(&self) -> bool {
        self.sources
            .iter()
            .all(|(path, recorded)| SourceRevision::read(path).as_ref().ok() == Some(recorded))
    }

    pub(crate) fn resolved_context(self) -> Option<Context> {
        (self.indexed && self.current())
            .then_some(self.context)
            .flatten()
    }

    pub(crate) fn photograph(&self) -> Option<howff_menu::saves::Photograph> {
        let choice = self.decision()?;
        if choice == Resume::Checkpoint {
            return self.checkpoint.as_ref()?.picture();
        }
        (choice == Resume::Automatic)
            .then(|| super::super::slot_photo(self.automatic.as_deref()?))
            .flatten()
    }

    pub(crate) fn available(&self) -> Option<bool> {
        self.decision().map(|kind| kind != Resume::Start)
    }

    fn decision(&self) -> Option<Resume> {
        if !self.current() || !self.indexed {
            return None;
        }
        if self.resume_point().is_some() {
            return Some(Resume::Checkpoint);
        }
        if let Some(state) = &self.automatic
            && let Ok(item) = files::stamp(state)
            && self.confirmed(state, &item)?
        {
            return Some(Resume::Automatic);
        }
        if let Ok(item) = files::stamp(&self.sram)
            && item.bytes > 0
        {
            let (_, valid) = self
                .progress
                .as_ref()
                .filter(|(revision, _)| *revision == item.revision)?;
            if *valid {
                return Some(Resume::Progress);
            }
        }
        Some(Resume::Start)
    }

    pub(super) fn resume_point(&self) -> Option<&Point> {
        let verified = self.automatic.as_deref().filter(|path| {
            files::stamp(path)
                .ok()
                .is_some_and(|item| self.confirmed(path, &item) == Some(true))
        });
        self.checkpoint
            .as_ref()
            .filter(|point| point.newer_than(verified))
    }
    fn confirmed(&self, state: &Path, item: &files::Stamp) -> Option<bool> {
        let Ok(record): Result<Receipt> = files::read_manifest(&receipt(&self.game)) else {
            return Some(false);
        };
        if item.bytes == 0
            || record.identity != self.identity
            || record.frontend != self.frontend
            || record.game != self.game
            || record.state != state
        {
            return Some(false);
        }
        if let Some(observed) = self
            .observed
            .as_ref()
            .filter(|v| v.state_revision == item.revision && v.receipt == record)
        {
            return Some(observed.confirmed);
        }
        if item.revision == record.revision {
            return Some(true);
        }
        None
    }

    fn path(game: &Path) -> PathBuf {
        receipt(game).with_extension("status")
    }

    pub(crate) fn persist(&self) -> Result<()> {
        if Self::cached(&self.game).as_ref() == Some(self) {
            return Ok(());
        }
        let path = Self::path(&self.game);
        files::directory(path.parent().ok_or("续玩目录缺失")?)?;
        crate::system::write(&path, self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn blank_memory_is_not_resume_evidence() {
        let file = std::env::temp_dir().join(crate::system::random_id().unwrap());
        for value in [0u8, 255] {
            fs::write(&file, [value; 16384]).unwrap();
            assert!(!progress(&file).unwrap().1);
        }
        fs::write(&file, [0, 1, 2]).unwrap();
        assert!(progress(&file).unwrap().1);
        fs::remove_file(file).unwrap();
    }
}
