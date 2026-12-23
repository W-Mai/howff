use howff_platform::arkos;
use std::fs;
use std::io;
use std::os::fd::AsRawFd;
use std::os::unix::fs::{DirBuilderExt, MetadataExt};
use std::os::unix::net::UnixStream;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::menu::OwnedChild;
use crate::{Result, require};

const STARTUP_LIMIT: Duration = Duration::from_secs(2);

pub(crate) fn companion(frontend: &Path) -> Option<PathBuf> {
    let name = frontend.file_name()?.to_str()?;
    if !matches!(name, "retroarch" | "retroarch32") {
        return None;
    }
    let path = arkos::application::ASSETS
        .path()
        .join("retroarch")
        .join(name);
    let file = path.symlink_metadata().ok()?;
    (file.is_file() && file.uid() == 0 && file.mode() & 0o022 == 0 && file.mode() & 0o111 != 0)
        .then_some(path)
}

const GAME_TITLE: &str = "HOWFF_GAME_TITLE";

pub(crate) fn title_env(title: &str) -> String {
    let title = crate::flow::label(&title.chars().take(256).collect::<String>());
    format!("{GAME_TITLE}={title}")
}

const SAVE_CONTEXT: &str = "ingame-save.json";

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SaveContext {
    game: PathBuf,
    frontend: String,
    identity: crate::saves::Identity,
    paths: crate::configuration::ResolvedSavePaths,
    title: String,
}

pub(crate) fn prepare_saves(context: &crate::context::Context, directory: &Path) -> Result<()> {
    let snapshot = crate::configuration::Snapshot::load(
        crate::configuration::Snapshot::environment(context)?,
        Default::default(),
        vec![],
    )?;
    crate::system::private_write(
        &directory.join(SAVE_CONTEXT),
        &serde_json::to_vec(&SaveContext {
            game: context.game_path.clone(),
            frontend: context.frontend_sha256.clone(),
            identity: crate::saves::Identity::from_context(context),
            paths: snapshot.saves,
            title: context.title.clone(),
        })?,
    )
}

fn save_context(launch: &str) -> Result<SaveContext> {
    require(
        unsafe { libc::geteuid() } == 0,
        "In-game save protection requires the system account",
    )?;
    let directory = crate::launch::path(launch)?;
    let root = directory.symlink_metadata()?;
    let path = directory.join(SAVE_CONTEXT);
    let config = path.symlink_metadata()?;
    require(
        root.is_dir()
            && root.uid() == 0
            && root.mode() & 0o022 == 0
            && config.is_file()
            && config.uid() == 0
            && config.mode() & 0o077 == 0
            && config.len() <= 64 * 1024,
        "In-game save context ownership differs",
    )?;
    crate::system::read(&path)
}

pub fn manual_slots(launch: &str) -> Result<Vec<i32>> {
    Ok(save_context(launch)?
        .paths
        .state_files()?
        .into_iter()
        .filter_map(|(slot, _)| (slot >= 0).then_some(slot))
        .collect())
}

pub fn preview_slot(launch: &str, slot: i32) -> Result<Option<howff_menu::saves::Photograph>> {
    require((-3..=999).contains(&slot), "Invalid in-game save slot")?;
    let context = save_context(launch)?;
    if slot < -1 {
        return Ok(
            crate::saves::checkpoint::in_game(&crate::launch::path(launch)?, slot)?
                .and_then(|p| p.picture()),
        );
    }
    Ok(crate::saves::slot_photo(&context.paths.slot_path(slot)))
}

pub fn commit_save(launch: &str, slot: i32) -> Result<()> {
    require((0..=999).contains(&slot), "Invalid in-game save slot")?;
    let context = save_context(launch)?;
    crate::saves::resume::Receipt::acknowledge(
        &crate::launch::path(launch)?,
        &context.paths.slot_path(slot),
    )
}

pub fn guard_save(launch: &str, loading: bool, slot: i32) -> Result<i32> {
    require(
        ((if loading { -3 } else { 0 })..=999).contains(&slot),
        "Invalid in-game save slot",
    )?;
    let context = save_context(launch)?;
    let dir = crate::launch::path(launch)?;
    let frontend_slot = if slot < -1 {
        crate::saves::checkpoint::in_game(&dir, slot)?
            .ok_or("没有可载入的定时存档")?
            .frontend_slot()
    } else {
        slot
    };
    let pending = if !loading {
        Some(crate::saves::resume::Receipt::pending(
            context.game.clone(),
            context.frontend.clone(),
            context.identity.clone(),
            context.paths.slot_path(slot),
        )?)
    } else {
        None
    };
    let store = crate::saves::Store::new(
        Path::new(crate::saves::ROOT),
        context.identity,
        context.paths,
        context.title,
    )?
    .with_origin(context.game, context.frontend);
    store.guard_in_game(slot, loading)?;
    if let Some(pending) = pending {
        crate::system::write(&dir.join("slot-pending.json"), &pending)?;
    }
    Ok(frontend_slot)
}

struct OwnedDirectory(PathBuf);

impl OwnedDirectory {
    fn create() -> Result<Self> {
        let directory =
            std::env::temp_dir().join(format!("howff-game-{}", crate::system::random_id()?));
        fs::DirBuilder::new().mode(0o700).create(&directory)?;
        Ok(Self(directory))
    }
}

impl Drop for OwnedDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn inherit(command: &mut Command, stream: &UnixStream) {
    let descriptor = stream.as_raw_fd();
    // The descriptor belongs to this child. Keep the parent's copy close-on-exec.
    unsafe {
        command.pre_exec(move || {
            if libc::fcntl(descriptor, libc::F_SETFD, 0) < 0 {
                Err(io::Error::last_os_error())
            } else {
                Ok(())
            }
        });
    }
}

fn viewport() -> [u16; 2] {
    fs::read_to_string("/sys/class/graphics/fb0/virtual_size")
        .ok()
        .and_then(|text| {
            let (w, h) = text.trim().split_once(',')?;
            let dimensions: [u16; 2] = [w.parse().ok()?, h.parse().ok()?];
            matches!(dimensions, [480, 320] | [640, 480]).then_some(dimensions)
        })
        .unwrap_or([640, 480])
}

pub fn run(frontend: &Path, paired: bool, args: &[String]) -> Result<i32> {
    require(
        frontend.is_absolute() && !args.is_empty() && unsafe { libc::geteuid() } != 0,
        "Game overlay must run as the game account",
    )?;
    let Some(build) = companion(frontend) else {
        return fallback(frontend, paired, args);
    };
    let directory = OwnedDirectory::create()?;
    let surface = directory.0.join("surface");
    let (game, interface) = UnixStream::pair()?;
    let catalog_title = std::env::var(GAME_TITLE).ok();
    let title = catalog_title
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| {
            args.iter().rev().find_map(|arg| {
                let path = Path::new(arg);
                path.is_file().then(|| path.file_stem()?.to_str()).flatten()
            })
        })
        .unwrap_or("游戏");
    let [width, height] = viewport().map(|side| side.to_string());
    let mode = if paired { "1" } else { "0" };
    let mut ui = Command::new(arkos::application::GUI.as_str());
    ui.arg("--game-overlay")
        .arg(&surface)
        .args([
            &width,
            &height,
            title,
            mode,
            &interface.as_raw_fd().to_string(),
        ])
        .env("HOWFF_GAME_POWER", "1")
        .env_remove("LD_PRELOAD")
        .env_remove("LD_LIBRARY_PATH")
        .stdin(Stdio::null())
        .stdout(Stdio::null());
    inherit(&mut ui, &interface);
    let mut ui = match ui.spawn() {
        Ok(process) => OwnedChild(process),
        Err(error) => {
            eprintln!("Game overlay startup: {error}");
            drop(directory);
            return fallback(frontend, paired, args);
        }
    };
    drop(interface);

    let deadline = Instant::now() + STARTUP_LIMIT;
    loop {
        if ui.0.try_wait()?.is_some() || Instant::now() >= deadline {
            drop(ui);
            drop(directory);
            return fallback(frontend, paired, args);
        }
        let ready = fs::File::open(&surface).is_ok_and(|mut file| {
            use std::io::Read;
            let mut magic = [0; 4];
            file.read_exact(&mut magic).is_ok() && magic == *b"HWO1"
        });
        if ready {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let mut game_process = Command::new(build);
    game_process
        .args(args)
        .env("HOWFF_GAME_SURFACE", &surface)
        .env("HOWFF_GAME_CONTROL_FD", game.as_raw_fd().to_string())
        .env("HOWFF_GAME_PAIRED", mode)
        .env("HOWFF_GAME_POWER", "1");
    crate::saves::checkpoint::configure(&mut game_process, paired)?;
    inherit(&mut game_process, &game);
    let mut game_process = OwnedChild(game_process.spawn()?);
    drop(game);
    let status = game_process.0.wait()?;
    let _ = ui.0.wait();
    Ok(status
        .code()
        .unwrap_or_else(|| 128 + status.signal().unwrap_or(1)))
}

fn fallback(frontend: &Path, paired: bool, args: &[String]) -> Result<i32> {
    require(!paired, "The agreed game frontend is unavailable")?;
    if let Ok(id) = std::env::var("HOWFF_GAME_LAUNCH_ID") {
        require(
            !crate::saves::checkpoint::restoring(&crate::launch::path(&id)?),
            "当前前端无法载入定时存档",
        )?;
    }
    Err(Command::new(frontend).args(args).exec().into())
}
