use super::checkpoint::{History, Mode};
use super::{Identity, Store, files, hash, launch};
use crate::configuration::Snapshot;
use crate::context::Context;
use crate::game::Settings;
use crate::{Result, require};
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

mod status;
pub(crate) use status::SaveProfile;

#[derive(Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Receipt {
    identity: Identity,
    frontend: String,
    game: PathBuf,
    state: PathBuf,
    revision: String,
    #[serde(default)]
    digest: Option<String>,
}

const TRACKING: &str = "resume.json";

fn receipt(game: &Path) -> PathBuf {
    Path::new(super::ROOT).join("resume").join(format!(
        "{}.json",
        hash(game.as_os_str().as_encoded_bytes())
    ))
}

fn source_file(game: &Path, state: &Path) -> PathBuf {
    if state.extension().is_some_and(|suffix| suffix == "auto") {
        receipt(game)
    } else {
        receipt(game).with_extension(format!(
            "{}.slot",
            hash(state.as_os_str().as_encoded_bytes())
        ))
    }
}

impl Receipt {
    pub(crate) fn pending(
        game: PathBuf,
        frontend: String,
        identity: Identity,
        state: PathBuf,
    ) -> Result<Self> {
        let revision = match state.symlink_metadata() {
            Ok(m) if m.is_file() => files::stamp(&state)?.revision,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            _ => return Err("存档位置不可用".into()),
        };
        Ok(Self {
            game,
            frontend,
            identity,
            state,
            revision,
            digest: None,
        })
    }
    pub(crate) fn acknowledge(directory: &Path, state: &Path) -> Result<()> {
        let pending = directory.join("slot-pending.json");
        let request: Self = files::read_manifest(&pending)?;
        require(
            request.state == state && state.symlink_metadata()?.is_file(),
            "保存目标已变化",
        )?;
        let saved = files::stamp(state)?;
        require(
            saved.bytes > 0
                && saved.bytes <= 256 * 1024 * 1024
                && saved.revision != request.revision,
            "存档未更新",
        )?;
        let digest = crate::content::digest(state)?;
        require(
            files::stamp(state)?.revision == saved.revision,
            "存档已变化",
        )?;
        request.publish(&request.game, state, &digest)?;
        fs::remove_file(pending)?;
        Ok(())
    }

    pub(super) fn for_file(game: &Path, state: &Path, revision: &str) -> Option<Self> {
        let record: Self = files::read_manifest(&source_file(game, state)).ok()?;
        (record.game == game
            && record.state == state
            && (record.revision == revision
                || same_save(state, revision, &record.revision, record.digest.as_deref())))
        .then_some(record)
    }
    pub(super) fn matches(&self, id: &Identity, frontend: &str) -> bool {
        self.identity == *id && self.frontend == frontend
    }
    pub(super) fn same_core(&self, id: &Identity) -> bool {
        self.identity == *id
    }
    pub(super) fn name(&self) -> String {
        self.identity.name.clone()
    }
    pub(super) fn publish(&self, game: &Path, state: &Path, digest: &str) -> Result<()> {
        require(
            self.game == game
                && self.state == state
                && self
                    .digest
                    .as_deref()
                    .is_none_or(|expected| expected == digest),
            "存档来源已变化",
        )?;
        let mut updated = self.clone();
        updated.revision = files::stamp(state)?.revision;
        updated.digest = Some(digest.into());
        let path = source_file(game, state);
        files::directory(path.parent().ok_or("续玩目录缺失")?)?;
        crate::system::write(&path, &updated)
    }
}

fn same_save(path: &Path, revision: &str, previous: &str, digest: Option<&str>) -> bool {
    match digest {
        Some(expected) => crate::content::digest(path).is_ok_and(|actual| actual == expected),
        None => revision == previous,
    }
}

fn automatic_slot(context: &Context, snapshot: &Snapshot) -> Option<PathBuf> {
    if snapshot.saves.slots.entry.is_some()
        || snapshot.enabled("cheevos_enable") && snapshot.enabled("cheevos_hardcore_mode_enable")
        || context.game_path.extension().is_some_and(|ext| ext == "sh")
    {
        return None;
    }
    let path = snapshot.saves.slot_path(-1);
    files::solo(&path).ok().map(|_| path)
}

#[derive(Deserialize, Serialize, PartialEq, Eq)]
struct Observation {
    state_revision: String,
    receipt: Receipt,
    confirmed: bool,
}

fn observe(context: &Context, state: &Path) -> Option<Observation> {
    let item = files::stamp(state).ok()?;
    let record: Receipt = files::read_manifest(&receipt(&context.game_path)).ok()?;
    if item.bytes == 0
        || record.identity != Identity::from_context(context)
        || record.frontend != context.frontend_sha256
        || record.game != context.game_path
        || record.state != state
    {
        return None;
    }
    Some(Observation {
        confirmed: same_save(
            state,
            &item.revision,
            &record.revision,
            record.digest.as_deref(),
        ),
        state_revision: item.revision,
        receipt: record,
    })
}

pub(crate) fn prepare(context: &mut Context, settings: &Settings, directory: &Path) -> Result<()> {
    let snapshot = Snapshot::load(Snapshot::environment(context)?, Default::default(), vec![])?;
    prepare_slot(context, settings, directory, &snapshot, Selection::Default)?;
    Ok(())
}

pub(super) enum Selection<'a> {
    Default,
    Automatic,
    Timed(&'a str),
}

pub(super) fn prepare_slot(
    context: &mut Context,
    settings: &Settings,
    directory: &Path,
    snapshot: &Snapshot,
    selection: Selection<'_>,
) -> Result<bool> {
    let explicitly_selected = matches!(selection, Selection::Automatic);
    let automatic = automatic_slot(context, snapshot);
    let observed = automatic
        .as_deref()
        .and_then(|state| observe(context, state));
    let confirmed = observed.as_ref().is_some_and(|result| result.confirmed);
    let profile = SaveProfile::capture(context, snapshot, automatic.clone(), observed).ok();
    if let Some(profile) = &profile {
        let _ = profile.persist();
    }
    let history = History::for_game(context, settings, Mode::Solo);
    let selected = match selection {
        Selection::Timed(key) => Some(
            history
                .as_ref()
                .ok_or("此核心无法载入定时存档")?
                .select(key)?,
        ),
        _ => None,
    };
    let point = selected.as_ref().or_else(|| {
        profile
            .as_ref()
            .filter(|_| !explicitly_selected)
            .and_then(SaveProfile::resume_point)
    });
    let Some(state) = automatic else {
        require(selected.is_none(), "当前设置不允许载入定时存档")?;
        return Ok(false);
    };
    if let Some(history) = history {
        let prepared = history.plan(point).and_then(|plan| plan.write(directory));
        if point.is_some() {
            prepared?
        } else if let Err(err) = prepared {
            let _ = crate::menu::log(serde_json::json!({"checkpoint_error":err.to_string()}));
        }
    }
    let image = PathBuf::from(format!("{}.png", state.display()));
    match fs::symlink_metadata(&image) {
        Ok(meta) if meta.is_file() => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        _ if point.is_none() => return Ok(false),
        _ => return Err("自动存档截图位置已变化".into()),
    }
    let metadata = fs::symlink_metadata(&state);
    let current = match metadata {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Ok(meta) if meta.is_file() && (confirmed || explicitly_selected) => {
            Some(files::stamp(&state)?)
        }
        Ok(_) if !explicitly_selected => {
            let mut controls = launch::pin_paths(context, &snapshot.saves)?;
            controls.push_str("savestate_auto_load = \"false\"\nsavestate_auto_save = \"false\"\n");
            launch::apply_controls(context, settings, directory, &snapshot.saves, &controls)?;
            return Ok(false);
        }
        _ => return Ok(false),
    };
    let previous = current.as_ref().map(|meta| meta.revision.clone());
    if let Some(previous) = &previous {
        Store::new(
            Path::new(super::ROOT),
            Identity::from_context(context),
            snapshot.saves.clone(),
            String::new(),
        )?
        .with_context(context)
        .protect_automatic(&state, previous, confirmed)?;
    }
    let mut controls = launch::pin_paths(context, &snapshot.saves)?;
    controls.push_str(&format!(
        "savestate_auto_load = \"{}\"\nsavestate_auto_save = \"true\"\n",
        current.is_some() && point.is_none()
    ));
    launch::apply_controls(context, settings, directory, &snapshot.saves, &controls)?;
    let tracking = Receipt {
        identity: Identity::from_context(context),
        frontend: context.frontend_sha256.clone(),
        game: context.game_path.clone(),
        state,
        revision: previous.unwrap_or_default(),
        digest: None,
    };
    crate::system::write(&directory.join(TRACKING), &tracking)?;
    Ok(true)
}

fn exit_saved(mut reader: impl BufRead, path: &Path, replacing: bool) -> bool {
    let name = format!("\"{}\"", path.display());
    let mut line = Vec::new();
    let mut saved = false;
    let mut loaded = !replacing;
    while reader
        .read_until(b'\n', &mut line)
        .is_ok_and(|bytes| bytes > 0)
    {
        let message = String::from_utf8_lossy(&line);
        if let Some((action, result)) = message
            .split_once("[State] ")
            .and_then(|(_, rest)| rest.split_once(&name))
        {
            let succeeded = result.trim() == "succeeded.";
            match action.trim_end() {
                "Auto save state to" | "自动保存状态至" | "自動儲存即時存檔至" => {
                    saved = succeeded
                }
                "Auto-loading save state from" | "自动加载状态存储于" | "自動載入即時存檔從" =>
                {
                    loaded = succeeded;
                }
                _ if message.contains("[ERROR]") => loaded = false,
                _ => {}
            }
        }
        line.clear();
    }
    saved && loaded
}

pub(crate) fn complete(directory: &Path) -> Result<()> {
    let pending = directory.join(TRACKING);
    if !pending.is_file() {
        return Ok(());
    }
    let mut record: Receipt = files::read_manifest(&pending)?;
    match fs::symlink_metadata(&record.state) {
        Ok(meta) if meta.is_file() => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        _ => return Err("自动存档位置已变化".into()),
    }
    let state = files::stamp(&record.state)?;
    if state.bytes == 0 || state.revision == record.revision {
        return Ok(());
    }
    let log = howff_platform::arkos::application::LOGS
        .path()
        .join("launcher-game.log");
    require(
        exit_saved(
            BufReader::new(File::open(log)?),
            &record.state,
            !record.revision.is_empty() && !super::checkpoint::restoring(directory),
        ),
        "自动存档未完成",
    )?;
    File::open(&record.state)?.sync_all()?;
    File::open(record.state.parent().ok_or("存档目录缺失")?)?.sync_all()?;
    let destination = receipt(&record.game);
    files::directory(destination.parent().ok_or("续玩目录缺失")?)?;
    record.digest = Some(crate::content::digest(&record.state)?);
    require(
        files::stamp(&record.state)?.revision == state.revision,
        "自动存档已变化，请重试",
    )?;
    record.revision = state.revision;
    crate::system::write(&destination, &record)
}
