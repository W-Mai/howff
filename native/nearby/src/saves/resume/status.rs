use super::{Observation, Receipt, automatic_slot, files, observe, receipt};
use crate::Result;
use crate::configuration::Snapshot;
use crate::context::Context;
use crate::saves::Identity;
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
pub(crate) struct Status {
    game: PathBuf,
    #[serde(default)]
    context: Option<Context>,
    identity: Identity,
    frontend: String,
    sram: PathBuf,
    automatic: Option<PathBuf>,
    observed: Option<Observation>,
    sources: Vec<(PathBuf, Option<SourceRevision>)>,
}

impl Status {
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
        for root in arkos::ROM_ROOTS.iter().map(Path::new) {
            if let Ok(relative) = context.game_path.strip_prefix(root)
                && let Some(platform) = relative.components().next()
            {
                paths.push(root.join(platform).join("gamelist.xml"));
            }
        }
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
        self.current().then_some(self.context).flatten()
    }

    pub(crate) fn available(&self) -> Option<bool> {
        if !self.current() {
            return None;
        }
        if files::stamp(&self.sram).is_ok_and(|item| item.bytes > 0) {
            return Some(true);
        }
        let Some(state) = &self.automatic else {
            return Some(false);
        };
        let Ok(item) = files::stamp(state) else {
            return Some(false);
        };
        let Ok(record): Result<Receipt> = files::read_manifest(&receipt(&self.game)) else {
            return Some(false);
        };
        if item.bytes == 0
            || record.identity != self.identity
            || record.frontend != self.frontend
            || record.game != self.game
            || record.state != *state
        {
            return Some(false);
        }
        if item.revision == record.revision {
            return Some(true);
        }
        self.observed
            .as_ref()
            .filter(|value| value.state_revision == item.revision && value.receipt == record)
            .map(|value| value.confirmed)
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
