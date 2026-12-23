use super::game_power::Channel;
use crate::launcher::power::{Backlight, Key, LevelHold, Phase, PowerHandle};
use crate::model::{Page, View};
use howff_menu::{
    SystemLevel,
    power::{DarkDelay, Input},
};
use howff_platform::cpu::{CpuLimit, Limit};
use howff_platform::device::Status;
use mirui::prelude::Fixed;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read};
use std::os::{fd::AsRawFd, unix::fs::OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub struct Live {
    pub model: PowerHandle,
    light: Option<DisplayPower>,
    cpu: Option<CpuLimit>,
    game: Option<Channel>,
    applied: Limit,
    retry_limit: Option<(Limit, u64)>,
    keys: Keys,
    pressed: Option<(u64, bool)>,
    level_hold: LevelHold,
    sequence: u64,
    suspend: Option<SuspendRequest>,
    dark_delay: DarkDelay,
}

impl Live {
    pub fn new(model: PowerHandle) -> Self {
        Self::open(
            model,
            std::env::var("HOWFF_LAUNCHER_INPUT").as_deref() == Ok("1"),
            None,
        )
    }

    pub fn game(model: PowerHandle) -> io::Result<Self> {
        let session = Self::open(model, false, Some(Channel::start()?));
        if !session.supported() || session.keys.files.is_empty() {
            return Err(io::Error::other("Game power side key is unavailable"));
        }
        Ok(session)
    }

    fn open(model: PowerHandle, launcher: bool, game: Option<Channel>) -> Self {
        let light = (launcher || game.is_some())
            .then(DisplayPower::open)
            .and_then(|result| {
                result
                    .map_err(|error| eprintln!("Backlight control: {error}"))
                    .ok()
            });
        let keys = if light.is_some() {
            Keys::open_for(game.is_some()).unwrap_or_else(|error| {
                eprintln!("Physical input: {error}");
                Keys::default()
            })
        } else {
            Keys::default()
        };
        let cpu = light.as_ref().filter(|_| launcher).and_then(|_| {
            CpuLimit::open("/")
                .map_err(|error| eprintln!("CPU limit: {error}"))
                .ok()
        });
        Self {
            model,
            cpu,
            game,
            applied: Limit::Normal,
            retry_limit: None,
            light,
            keys,
            pressed: None,
            level_hold: LevelHold::default(),
            sequence: 0,
            suspend: None,
            dark_delay: DarkDelay::default(),
        }
    }

    pub fn pause_photo(&mut self) -> Option<image::RgbaImage> {
        self.game.as_mut()?.photo()
    }

    pub fn supported(&self) -> bool {
        self.light.is_some()
    }

    pub fn standby(&self) -> bool {
        matches!(self.model.phase(), Phase::Off | Phase::Suspended)
    }

    pub fn defers_views(&self) -> bool {
        self.standby()
            || matches!(
                self.model.phase(),
                Phase::Charging | Phase::Unlocking | Phase::Unlocked | Phase::Unlatched
            )
    }

    pub fn supply(&self, status: Status, now: u64) {
        if self.supported() {
            self.model.supply(status, now);
        }
    }

    pub fn interval(&self, ordinary: Duration) -> Duration {
        match self.model.phase() {
            Phase::Charging => Duration::from_millis(80),
            Phase::Awake if self.model.backlight() == Backlight::Dim => ordinary * 2,
            _ => ordinary,
        }
    }

    pub fn performance(&mut self, passive: bool, now: u64) {
        let next = match self.model.phase() {
            _ if passive || !self.supported() => Limit::Normal,
            Phase::Off | Phase::Suspended => Limit::Dark,
            Phase::Charging => Limit::Dim,
            Phase::Awake if self.model.backlight() == Backlight::Dim => Limit::Dim,
            _ => Limit::Normal,
        };
        if (self.applied == next && self.retry_limit.is_none())
            || self
                .retry_limit
                .is_some_and(|(limit, at)| limit == next && now < at)
        {
            return;
        }
        if let Some(game) = &mut self.game {
            let result = game.request(match next {
                Limit::Normal => b'N',
                Limit::Dim => b'D',
                Limit::Dark => b'L',
            });
            if result.is_ok_and(|ok| ok) {
                self.applied = next;
                self.retry_limit = None;
            } else {
                self.retry_limit = Some((next, now + 1_000));
            }
            return;
        }
        let Some(cpu) = self.cpu.as_mut() else {
            return;
        };
        let limit = if next != Limit::Normal && !network_idle() {
            Limit::Normal
        } else {
            next
        };
        match cpu.apply(limit) {
            Ok(true) if limit == next => {
                self.applied = next;
                self.retry_limit = None;
            }
            Ok(_) => self.retry_limit = Some((next, now + 1_000)),
            Err(error) => {
                eprintln!("CPU limit: {error}");
                self.cpu = None;
            }
        }
    }

    pub fn update(&mut self, view: &View, now: u64) {
        if !view.launcher.enabled {
            return;
        }
        self.model.configure(view.launcher.power);
        if let Some(reading) = view.launcher.side_level
            && reading.sequence != self.sequence
            && !reading.level.pending
        {
            self.sequence = reading.sequence;
            self.model.set_meter(reading.control, reading.level, now);
        }
    }

    pub fn passive(view: Option<&View>) -> bool {
        view.is_none_or(|view| {
            !matches!(view.page, Page::Games)
                || view.launcher.retained
                || view.busy
                || view
                    .launcher
                    .management
                    .as_ref()
                    .is_some_and(|view| view.busy)
                || view.launcher.saves.as_ref().is_some_and(|view| view.busy)
        })
    }

    pub fn frame(&mut self, rendered: bool, now: u64) {
        let Some(light) = self.light.as_mut() else {
            return;
        };
        if rendered {
            self.model.presented(now);
        }
        if let Err(error) = light.apply_to(
            self.model.backlight(),
            self.model.closure(),
            now,
            self.game.as_mut(),
        ) {
            eprintln!("Backlight: {error}");
            let _ = light.restore_to(self.game.as_mut());
            self.model.fail(now);
            self.light = None;
            self.cpu = None;
            self.game = None;
            self.keys = Keys::default();
            self.level_hold.cancel();
        }
    }

    pub fn suspend_if_due(&mut self, passive: bool, now: u64) {
        let delay = if !passive && self.light.as_ref().is_some_and(|light| light.blank) {
            self.model.dark_suspend_delay()
        } else {
            None
        };
        if self.dark_delay.elapsed(now, delay) {
            self.dark_delay.reset();
            let suspend = match &mut self.game {
                Some(game) => SuspendRequest::request(now, || game.request(b'S').unwrap_or(false)),
                None if network_idle() => SuspendRequest::start(now),
                None => None,
            };
            if let Some(suspend) = suspend {
                self.suspend = Some(suspend);
                self.model.suspend_requested();
            }
        }
    }

    pub fn wake_before_frame(&mut self, now: u64) {
        if let Some(request) = &mut self.suspend
            && let Some(woke) = request.poll(now)
        {
            self.suspend = None;
            if woke {
                self.model.system_woke(now);
            } else {
                self.model.suspend_aborted();
            }
        }
        if self.model.backlight() == Backlight::Wake {
            // KMS may wait for a vblank when the panel is powered down.
            self.frame(false, now);
        }
    }

    pub fn poll(&mut self, function: bool, now: u64) -> io::Result<Vec<Input>> {
        let mut actions = Vec::new();
        for (key, down) in self.keys.poll()? {
            match key {
                SideKey::Power => {
                    if self.model.captures() {
                        self.pressed = None;
                        self.model.edge(Key::POWER, down, now);
                    } else if down {
                        self.model.activity(now);
                        self.pressed = Some((now, function));
                    } else if let Some((at, was_function)) = self.pressed.take() {
                        if was_function || function {
                            actions.push(Input::Poweroff);
                        } else if now.saturating_sub(at) < 900 {
                            self.model.toggle(now);
                        }
                    }
                }
                SideKey::Quieter | SideKey::Louder => {
                    let increase = matches!(key, SideKey::Louder);
                    if self.model.captures() {
                        self.model.edge(Key::volume(increase), down, now);
                    } else if !down {
                        self.level_hold.release(increase);
                    } else if !self.model.captures() {
                        let control = if function {
                            SystemLevel::Brightness
                        } else {
                            SystemLevel::Volume
                        };
                        actions.extend(self.level_hold.press(control, increase, now));
                    }
                }
            }
        }
        if self.model.captures() {
            self.level_hold.cancel();
        } else {
            actions.extend(self.level_hold.tick(now));
            if !actions.is_empty() {
                self.model.activity(now);
            }
        }
        Ok(actions)
    }
}

struct SuspendRequest {
    offset: i64,
    started: u64,
    next_poll: u64,
    resumed: Option<u64>,
}

impl SuspendRequest {
    fn start(now: u64) -> Option<Self> {
        Self::request(now, || {
            std::process::Command::new("systemctl")
                .arg("suspend")
                .status()
                .is_ok_and(|status| status.success())
        })
    }

    fn request(now: u64, command: impl FnOnce() -> bool) -> Option<Self> {
        let offset = sleep_clock_offset();
        if command() {
            Some(Self {
                offset,
                started: now,
                next_poll: now,
                resumed: None,
            })
        } else {
            eprintln!("Could not request system suspend");
            None
        }
    }

    fn poll(&mut self, now: u64) -> Option<bool> {
        if now < self.next_poll {
            return None;
        }
        self.next_poll = now + 150;
        if sleep_clock_offset().saturating_sub(self.offset) >= 100 {
            self.resumed.get_or_insert(now);
        }
        if self.resumed.is_none() && now.saturating_sub(self.started) < 12_000 {
            return None;
        }
        // The firmware's post-resume hook can still overwrite the backlight
        // after the kernel has resumed userspace.
        let service = std::process::Command::new("systemctl")
            .args([
                "show",
                "--property=ActiveState",
                "--value",
                "systemd-suspend.service",
            ])
            .output();
        let complete = service.is_ok_and(|output| {
            output.status.success()
                && matches!(
                    std::str::from_utf8(&output.stdout).map(str::trim),
                    Ok("inactive" | "failed")
                )
        });
        if complete {
            return Some(self.resumed.is_some());
        }
        if self
            .resumed
            .is_some_and(|at| now.saturating_sub(at) >= 12_000)
        {
            return Some(true);
        }
        (self.resumed.is_none() && now.saturating_sub(self.started) >= 25_000).then_some(false)
    }
}

fn sleep_clock_offset() -> i64 {
    fn milliseconds(clock: libc::clockid_t) -> i64 {
        let mut time = libc::timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        // Linux provides both clocks on the handheld. Only BOOTTIME counts suspend.
        unsafe { libc::clock_gettime(clock, &mut time) };
        time.tv_sec * 1_000 + time.tv_nsec / 1_000_000
    }
    milliseconds(libc::CLOCK_BOOTTIME) - milliseconds(libc::CLOCK_MONOTONIC)
}

pub(super) fn network_idle() -> bool {
    match fs::read(howff_platform::arkos::runtime::SESSION.path()) {
        Ok(bytes) => serde_json::from_slice::<serde_json::Value>(&bytes).is_ok_and(|value| {
            value["phase"] == "closed"
                && value["network_restored"] == true
                && value["recovery_errors"]
                    .as_array()
                    .is_some_and(Vec::is_empty)
        }),
        Err(error) => error.kind() == io::ErrorKind::NotFound,
    }
}

pub struct DisplayPower {
    path: PathBuf,
    maximum: u32,
    saved: Option<u32>,
    current: Option<u32>,
    blank: bool,
    last_dim: u64,
}

impl DisplayPower {
    pub fn open() -> io::Result<Self> {
        let mut paths = fs::read_dir("/sys/class/backlight")?;
        let path = paths
            .next()
            .transpose()?
            .ok_or_else(|| io::Error::other("No backlight"))?
            .path();
        if paths.next().is_some() {
            return Err(io::Error::other("Multiple backlights"));
        }
        let maximum = read_level(&path.join("max_brightness"))?;
        if maximum == 0 {
            return Err(io::Error::other("Invalid backlight range"));
        }
        Ok(Self {
            path,
            maximum,
            saved: None,
            current: None,
            blank: false,
            last_dim: 0,
        })
    }

    pub fn switch_path(&self) -> PathBuf {
        self.path.join("bl_power")
    }

    fn apply_to(
        &mut self,
        target: Backlight,
        closure: Fixed,
        now: u64,
        mut game: Option<&mut Channel>,
    ) -> io::Result<()> {
        if target == Backlight::Normal {
            return self.restore_to(game);
        }
        let original = match self.saved {
            Some(original) => original,
            None => {
                let original = read_level(&self.path.join("brightness"))?.min(self.maximum);
                if let Some(channel) = game.as_mut()
                    && !channel.request(b'M')?
                {
                    return Err(io::Error::other("Game backlight lease failed"));
                }
                self.saved = Some(original);
                original
            }
        };
        let dim = original.div_ceil(3).max(1);
        let value = match target {
            Backlight::Dim => {
                if now.saturating_sub(self.last_dim) < 16 {
                    return Ok(());
                }
                self.last_dim = now;
                self.current
                    .unwrap_or(original)
                    .saturating_sub(original.div_ceil(20))
                    .max(dim)
            }
            Backlight::Wake => dim,
            Backlight::Off => 0,
            Backlight::Lock => {
                let delta =
                    Fixed::from_int(original.saturating_sub(dim) as i32) * (Fixed::ONE - closure);
                dim + delta.to_int().max(0) as u32
            }
            Backlight::Normal => original,
        };
        let blank = target == Backlight::Off;
        self.set(value, blank, game)
    }

    fn set(&mut self, value: u32, blank: bool, game: Option<&mut Channel>) -> io::Result<()> {
        if self.current != Some(value) {
            fs::write(self.path.join("brightness"), value.to_string())?;
            self.current = Some(value);
        }
        if self.blank != blank {
            if let Some(game) = game {
                if !game.request(if blank { b'B' } else { b'W' })? {
                    return Err(io::Error::other("Game backlight request failed"));
                }
            } else {
                fs::write(self.switch_path(), if blank { "4" } else { "0" })?;
            }
            self.blank = blank;
        }
        Ok(())
    }

    fn restore(&mut self) -> io::Result<()> {
        self.restore_to(None)
    }

    fn restore_to(&mut self, mut game: Option<&mut Channel>) -> io::Result<()> {
        if let Some(value) = self.saved {
            self.set(value, false, game.as_deref_mut())?;
            if let Some(channel) = game {
                let _ = channel.request(b'C');
            }
            self.saved = None;
            self.current = None;
        }
        Ok(())
    }
}

impl Drop for Live {
    fn drop(&mut self) {
        if let Some(light) = &mut self.light {
            let _ = light.restore_to(self.game.as_mut());
        }
    }
}

impl Drop for DisplayPower {
    fn drop(&mut self) {
        if let Err(error) = self.restore() {
            eprintln!("Restore backlight: {error}");
        }
    }
}

fn read_level(path: &Path) -> io::Result<u32> {
    fs::read_to_string(path)?
        .trim()
        .parse()
        .map_err(io::Error::other)
}

#[derive(Clone, Copy)]
pub enum SideKey {
    Power,
    Quieter,
    Louder,
}

#[derive(Default)]
pub struct Keys {
    files: Vec<File>,
}

impl Keys {
    fn open_for(power_only: bool) -> io::Result<Self> {
        let mut files = Vec::new();
        for device in fs::read_dir("/sys/class/input")? {
            let device = device?;
            let name = device.file_name();
            if !name.to_string_lossy().starts_with("event") {
                continue;
            }
            let Ok(identity) = fs::read_to_string(device.path().join("device/name")) else {
                continue;
            };
            if identity.trim() != "rk8xx_pwrkey"
                && (power_only || identity.trim() != "odroidgo3-keys")
            {
                continue;
            }
            let input = OpenOptions::new()
                .read(true)
                .custom_flags(libc::O_NONBLOCK)
                .open(Path::new("/dev/input").join(name))?;
            // The open file owns the grab, so the firmware receives keys again on handoff.
            if unsafe { libc::ioctl(input.as_raw_fd(), 0x4004_4590 as _, 1) } < 0 {
                return Err(io::Error::last_os_error());
            }
            files.push(input);
        }
        Ok(Self { files })
    }

    pub fn poll(&mut self) -> io::Result<Vec<(SideKey, bool)>> {
        let mut output = Vec::new();
        let mut data = [0_u8; 24];
        for file in &mut self.files {
            loop {
                match file.read(&mut data) {
                    Ok(24) => {}
                    Err(error) if error.kind() == io::ErrorKind::WouldBlock => break,
                    Err(error) => return Err(error),
                    _ => return Err(io::Error::other("Physical input was disconnected")),
                }
                let kind = u16::from_ne_bytes(data[16..18].try_into().unwrap());
                let code = u16::from_ne_bytes(data[18..20].try_into().unwrap());
                let value = i32::from_ne_bytes(data[20..24].try_into().unwrap());
                let key = match code {
                    114 => SideKey::Quieter,
                    115 => SideKey::Louder,
                    116 => SideKey::Power,
                    _ => continue,
                };
                if kind == 1 && matches!(value, 0 | 1) {
                    output.push((key, value == 1));
                }
            }
        }
        Ok(output)
    }
}
