use std::cell::RefCell;
use std::io::{self, BufRead, Read, Write};
use std::os::fd::{FromRawFd, RawFd};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::rc::Rc;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use mirui::prelude::*;
use mirui::render::factory::{RendererFactory, SwRendererFactory};
use mirui::render::texture::AlphaMode;
use mirui::render::{RenderError, SwRenderer};
use mirui::surface::FramebufferAccess;
use mirui::surface::framebuf::FramebufSurface;
use mirui::types::Viewport;
use mirui::ui::widgets::TextAlign;
use serde::Deserialize;

use super::{
    deck::ActionLayout,
    dialog::{FOOT_SHADOW, HEADING_HEIGHT, button, heading, line},
    focus_surface::{self, Cue, focus_shadow},
    material::PanelMotion,
    style::*,
};
use crate::launcher::power::{Key, Phase, Power, Tone};
use crate::launcher::{confirmation::Symbol, popup::Track};
use crate::model::Action;
use crate::platform::power::Live;
use game_surface::GameSurface;

#[path = "../game_surface.rs"]
mod game_surface;

const PRESENT_INTERVAL: Duration = Duration::from_nanos(1_000_000_000 / 60);
const POWER_POLL: Duration = Duration::from_millis(24);
const SUPPLY_POLL: Duration = Duration::from_millis(250);
const ROW_HEIGHT: i32 = 36;
const ROW_GAP: i32 = 6;
const INSET: i32 = 12;

#[derive(Default)]
struct OverlayRenderer(SwRendererFactory);

impl mirui::core::cache::InspectCaches for OverlayRenderer {}

impl<B: FramebufferAccess> RendererFactory<B> for OverlayRenderer {
    type Renderer<'a>
        = SwRenderer<'a>
    where
        B: 'a;

    fn make<'a>(&'a mut self, surface: &'a mut B, viewport: &Viewport) -> SwRenderer<'a> {
        self.0
            .make(surface, viewport)
            .with_alpha_mode(AlphaMode::Blend)
    }

    fn prepare_text_raster_scratch(
        &mut self,
        viewport: &Viewport,
        width: u16,
        height: u16,
        count: usize,
    ) -> Result<(), RenderError> {
        <SwRendererFactory as RendererFactory<B>>::prepare_text_raster_scratch(
            &mut self.0,
            viewport,
            width,
            height,
            count,
        )
    }
}

#[derive(Deserialize)]
#[serde(tag = "operation", rename_all = "snake_case", deny_unknown_fields)]
enum Command {
    Show { title: String, paired: bool },
    Select { index: usize },
    Hide,
}

enum Input {
    End,
    View(Command),
    Pad(u8),
    PadEdge(u8, bool),
    StateResult(u32, bool),
    SaveGuard(StateRequest, i16, bool),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum StateRequest {
    Inspect,
    Save,
    Load,
}

pub(crate) struct Control {
    connection: UnixStream,
    title: String,
    paired: bool,
    request: u32,
    pending: Option<(u32, StateRequest)>,
    launch: Option<String>,
    guarding: bool,
}

impl Control {
    pub fn open(descriptor: RawFd, title: String, paired: bool) -> Result<Self, String> {
        if descriptor < 3 {
            return Err("Invalid game control descriptor".into());
        }
        // The session owner supplies this connected socket to the UI process.
        if unsafe { libc::fcntl(descriptor, libc::F_SETFD, libc::FD_CLOEXEC) } < 0 {
            return Err(io::Error::last_os_error().to_string());
        }
        let connection = unsafe { UnixStream::from_raw_fd(descriptor) };
        connection.peer_addr().map_err(|error| error.to_string())?;
        Ok(Self {
            connection,
            title,
            paired,
            request: 0,
            pending: None,
            launch: std::env::var("HOWFF_GAME_LAUNCH_ID").ok(),
            guarding: false,
        })
    }

    fn send(&self, bytes: &[u8]) -> Result<(), String> {
        (&self.connection)
            .write_all(bytes)
            .map_err(|error| error.to_string())
    }

    fn request_slot(
        &mut self,
        operation: StateRequest,
        slot: i16,
        results: &mpsc::Sender<Result<Input, String>>,
    ) -> Result<(), String> {
        let Some(launch) = self.launch.clone() else {
            return self.send_state(operation, slot);
        };
        self.guarding = true;
        let results = results.clone();
        std::thread::spawn(move || {
            let command = if operation == StateRequest::Load {
                "load"
            } else {
                "save"
            };
            let ok = std::process::Command::new("sudo")
                .args([
                    "-n",
                    "--",
                    howff_platform::arkos::application::EXECUTABLE.as_str(),
                    "guard-game-save",
                    &launch,
                    command,
                    &slot.to_string(),
                ])
                .status()
                .is_ok_and(|status| status.success());
            let _ = results.send(Ok(Input::SaveGuard(operation, slot, ok)));
        });
        Ok(())
    }

    fn busy(&self) -> bool {
        self.guarding || self.pending.is_some()
    }

    fn send_state(&mut self, operation: StateRequest, slot: i16) -> Result<(), String> {
        self.request = self.request.wrapping_add(1);
        let mut message = [0; 7];
        message[0] = match operation {
            StateRequest::Inspect => b'I',
            StateRequest::Save => b'S',
            StateRequest::Load => b'L',
        };
        message[1..5].copy_from_slice(&self.request.to_le_bytes());
        message[5..].copy_from_slice(&slot.to_le_bytes());
        self.connection
            .write_all(&message)
            .map_err(|error| error.to_string())?;
        self.pending = Some((self.request, operation));
        Ok(())
    }
}

#[model]
#[derive(Default)]
pub(super) struct Overlay {
    #[observe]
    shown: bool,
    #[observe]
    pub(super) progress: Fixed,
    presence: Option<Track>,
    #[observe]
    title: String,
    #[observe]
    paired: bool,
    #[observe]
    selected: usize,
    #[observe]
    confirm_exit: bool,
    #[observe]
    ready: bool,
    #[observe]
    states_available: bool,
    #[observe]
    choose_slot: Option<StateRequest>,
    #[observe]
    slot: i16,
    #[observe]
    confirm_slot: bool,
    #[observe]
    slot_status: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Menu {
    Confirm,
    Paired,
    Solo,
    Preview,
    Slot,
    ConfirmSlot,
}

#[model]
impl Overlay {
    fn present(&mut self, shown: bool, now: u64) {
        let presence = self.presence.get_or_insert_with(Track::visibility);
        presence.show(shown);
        let progress = presence.tick(now);
        if self.progress != progress {
            self.progress = progress;
        }
        let shown = presence.visible();
        if self.shown != shown {
            self.shown = shown;
        }
    }

    fn show(&mut self, title: String, paired: bool) {
        self.title = title;
        self.paired = paired;
        self.selected = 0;
        self.confirm_exit = false;
        self.choose_slot = None;
        self.confirm_slot = false;
        self.slot_status.clear();
    }

    fn select(&mut self, index: usize) {
        self.selected = index.min(self.rows() - 1);
    }

    fn move_focus(&mut self, down: bool) {
        if let Some(operation) = self.choose_slot
            && !self.confirm_slot
        {
            let minimum = if operation == StateRequest::Load {
                -1
            } else {
                0
            };
            self.slot = (self.slot + if down { 1 } else { -1 }).clamp(minimum, 999);
            self.slot_status.clear();
            return;
        }
        let rows = self.rows();
        let offset = if down { 1 } else { rows - 1 };
        self.selected = (self.selected + offset) % rows;
    }

    fn exit_prompt(&mut self, show: bool) {
        self.confirm_exit = show;
        self.selected = usize::from(!show) * (self.rows() - 1);
    }

    fn set_control_ready(&mut self, ready: bool) {
        self.ready = ready;
    }

    fn enable_states(&mut self) {
        self.states_available = true;
    }

    fn change_slot_menu(&mut self, operation: Option<StateRequest>) {
        self.selected = match self.choose_slot {
            Some(StateRequest::Load) => 2,
            Some(StateRequest::Save) => 1,
            _ => 0,
        };
        self.choose_slot = operation;
        if let Some(operation) = operation {
            self.slot = if operation == StateRequest::Load {
                -1
            } else {
                0
            };
            self.selected = 0;
        }
        self.confirm_slot = false;
        self.slot_status.clear();
    }

    fn slot_prompt(&mut self, confirm: bool) {
        self.confirm_slot = confirm;
        self.selected = 0;
        self.slot_status.clear();
    }

    fn show_slot_status(&mut self, message: String) {
        self.slot_status = message;
    }

    #[observe]
    fn menu(&self) -> Menu {
        match (
            self.confirm_exit,
            self.paired,
            self.choose_slot,
            self.ready,
            self.states_available,
        ) {
            (true, _, _, _, _) => Menu::Confirm,
            (_, true, _, _, _) => Menu::Paired,
            (_, _, Some(_), _, _) if self.confirm_slot => Menu::ConfirmSlot,
            (_, _, Some(_), _, _) => Menu::Slot,
            (_, _, _, true, false) => Menu::Solo,
            _ => Menu::Preview,
        }
    }

    #[observe]
    fn slot_title(&self) -> String {
        if self.slot < 0 {
            "自动存档".into()
        } else {
            format!("槽位 {}", self.slot)
        }
    }

    #[observe]
    fn slot_message(&self) -> String {
        if !self.slot_status.is_empty() {
            return self.slot_status.clone();
        }
        match self.choose_slot {
            Some(StateRequest::Load) => "↑ ↓ 选档  A 载入",
            _ => "↑ ↓ 选槽  A 保存",
        }
        .into()
    }

    #[observe]
    fn confirm_state_label(&self) -> String {
        match self.choose_slot {
            Some(StateRequest::Load) => "载入这个存档",
            _ => "覆盖这个存档",
        }
        .into()
    }

    #[observe]
    fn confirm_label(&self) -> String {
        if self.paired {
            "确认离开联机"
        } else {
            "确认退出游戏"
        }
        .into()
    }

    #[observe]
    fn rows(&self) -> usize {
        if self.menu() == Menu::Preview { 4 } else { 2 }
    }
}

#[compose]
fn action(state: model!(Overlay), index: usize, title: prop!(String), metrics: Metrics) -> Entity {
    let selected = state.clone();
    let layout = ActionLayout::Grid;
    let cue = Cue::Depth;
    ui! {
        Column (height: ROW_HEIGHT + metrics.shadow_height(), min_width: 0, shrink: 0.0) {
            button (title, ${ if selected.selected() == index { ACCENT } else { DIVIDER } }, index, layout, ROW_HEIGHT, false)
            focus_shadow (${ state.selected() == index }, cue, metrics)
        }
    }
}

#[compose]
fn menu_layer(state: model!(Overlay), metrics: Metrics) -> Entity {
    ui! {
        View (
            position: Position::Absolute, left: 0, top: 0,
            width: Dimension::percent(100), height: Dimension::percent(100),
        ) {
            if ${ state.shown() } {
                panel (state, metrics)
            }
        }
    }
}

#[compose]
fn panel(state: model!(Overlay), metrics: Metrics) -> Entity {
    let symbol = Symbol::Settings;
    let align = TextAlign::Center;
    let motion = PanelMotion::in_game(state.clone());
    let extent = ROW_HEIGHT + metrics.shadow_height() + ROW_GAP;
    let frame_height = HEADING_HEIGHT + 1 + 2 * (INSET + 1) + FOOT_SHADOW;
    ui! {
        Column (
            width: Dimension::percent(100), height: Dimension::percent(100),
            justify: JustifyContent::Center, align: AlignItems::Center,
            bg_color: ${ Color::rgba(8, 9, 12, (state.progress() * 154).to_int() as u8) }
        ) {
            Column (
                width: Dimension::percent(84), max_width: 416,
                height: ${ frame_height + state.rows() as i32 * extent },
                shrink: 0.0,
            ) [motion, mirui::ui::OffscreenRender::default().with_opacity(0)] {
                Column (grow: 1.0, min_width: 0, min_height: 0, padding: Padding::all(INSET), row_gap: ROW_GAP,
                    border_width: 1, border_color: DIVIDER, bg_color: DIALOG_SURFACE) {
                    heading (${ state.title() }, symbol)
                    match ${ state.menu() } {
                        Menu :: Confirm => {
                            action (state, 0, "返回".to_owned(), metrics)
                            action (state, 1, ${ state.confirm_label() }, metrics)
                        }
                        Menu :: Paired => {
                            action (state, 0, "返回游戏".to_owned(), metrics)
                            action (state, 1, "离开联机".to_owned(), metrics)
                        }
                        Menu :: Solo => {
                            action (state, 0, "继续游戏".to_owned(), metrics)
                            action (state, 1, "退出游戏".to_owned(), metrics)
                        }
                        Menu :: Preview => {
                            action (state, 0, "继续游戏".to_owned(), metrics)
                            action (state, 1, "保存进度".to_owned(), metrics)
                            action (state, 2, "载入存档".to_owned(), metrics)
                            action (state, 3, "退出游戏".to_owned(), metrics)
                        }
                        Menu :: Slot => {
                            action (state, 0, ${ state.slot_title() }, metrics)
                            line (${ state.slot_message() }, SECONDARY, BODY_SIZE, ROW_HEIGHT, align)
                        }
                        Menu :: ConfirmSlot => {
                            action (state, 0, "返回".to_owned(), metrics)
                            action (state, 1, ${ state.confirm_state_label() }, metrics)
                        }
                    }
                }
                View (height: FOOT_SHADOW, bg_color: DIALOG_SHADOW, shrink: 0.0)
            }
        }
    }
}

fn power_key(index: u8) -> Option<Key> {
    let action = match index {
        0 => Action::Back,
        1 => Action::Confirm,
        2 => Action::Refresh,
        3 => Action::Auxiliary,
        4 | 6 => Action::PageUp,
        5 | 7 => Action::PageDown,
        8 => Action::Up,
        9 => Action::Down,
        10 => Action::Left,
        11 => Action::Right,
        12 => Action::LauncherHome,
        13 => Action::Start,
        _ => return None,
    };
    Some(Key::gamepad(u16::from(index) + 2048, action))
}

pub(crate) fn run(
    path: &Path,
    width: u16,
    height: u16,
    mut control: Option<Control>,
) -> Result<(), String> {
    let game = Rc::new(RefCell::new(
        GameSurface::create(path, width, height).map_err(|error| error.to_string())?,
    ));
    let target = game.clone();
    let framebuffer = FramebufSurface::new(width, height, move |_, area| {
        target.borrow_mut().damage(area)
    });
    let mut app = App::with_factory(framebuffer, OverlayRenderer::default());
    app.with_default_widgets().with_default_systems();
    app.with_offscreen_pool_budget(super::WIDGET_OUTPUT_BUDGET);
    app.with_widget(super::power::aperture::view());
    app.with_widget(super::material::panel_motion::view());
    app.with_widget(focus_surface::edge::view());
    app.add_plugin(mirui::app::plugins::StdInstantClockPlugin);
    let palette = std::env::var("HOWFF_THEME")
        .ok()
        .and_then(|value| crate::theme::Palette::parse(&value))
        .unwrap_or_else(|| crate::theme::Palette::load(Path::new(crate::theme::SETTINGS)));
    app.with_theme(palette.theme());
    super::font::install(&mut app)?;
    let state = app.add_model(Overlay::default()).finish();
    state.set_control_ready(control.is_some());
    let root = app.spawn_root().bg_color(Color::rgba(0, 0, 0, 0)).id();
    app.compose(root, menu_layer(state.clone(), Metrics::for_height(height)));
    let paired = control.as_ref().is_some_and(|control| control.paired);
    let mut power = if control.is_some() && std::env::var("HOWFF_GAME_POWER").as_deref() == Ok("1")
    {
        use howff_platform::arkos::application;
        let model = app.add_model(Power::default()).finish();
        model.configure(
            std::fs::read(application::POWER.path())
                .ok()
                .and_then(|bytes| serde_json::from_slice(&bytes).ok())
                .unwrap_or_default(),
        );
        match Live::game(model.clone()) {
            Ok(hardware) => {
                if std::fs::read(crate::settings::SOUND_FILE).is_ok() {
                    crate::sound::install(&mut app);
                    if let Some(audio) = app.audio() {
                        model
                            .on_effect(move |tone: &Tone| {
                                crate::sound::play(&audio, Some((*tone).into()))
                            })
                            .map_err(|error| format!("Game power feedback: {error:?}"))?;
                    }
                }
                app.compose(root, super::power::layer(model, power_metrics(height)));
                Some(hardware)
            }
            Err(error) => {
                eprintln!("Game power hardware: {error}");
                None
            }
        }
    } else {
        None
    };
    let status_source = howff_platform::device::LinuxStatus::new("/");
    let mut next_supply = Instant::now();
    let mut locked = false;
    let mut function = false;
    let mut painted_overlay = false;

    let (commands, input) = mpsc::channel();
    let local_results = control.as_ref().map(|_| commands.clone());
    if let Some(session) = &control {
        let mut socket = session
            .connection
            .try_clone()
            .map_err(|error| error.to_string())?;
        std::thread::spawn(move || {
            let mut key = [0];
            while socket.read_exact(&mut key).is_ok() {
                let event = if key[0] == b'e' {
                    let mut edge = [0; 2];
                    if socket.read_exact(&mut edge).is_err() {
                        break;
                    }
                    Input::PadEdge(edge[0], edge[1] == 1)
                } else if key[0] == b'r' {
                    let mut result = [0; 5];
                    if socket.read_exact(&mut result).is_err() {
                        break;
                    }
                    let [a, b, c, d, ok] = result;
                    Input::StateResult(u32::from_le_bytes([a, b, c, d]), ok == 1)
                } else {
                    Input::Pad(key[0])
                };
                if commands.send(Ok(event)).is_err() {
                    return;
                }
            }
            let _ = commands.send(Ok(Input::End));
        });
    } else {
        std::thread::spawn(move || {
            for line in io::stdin().lock().lines() {
                let delivered = line.map_err(|error| error.to_string()).and_then(|line| {
                    serde_json::from_str::<Command>(&line)
                        .map(Input::View)
                        .map_err(|error| error.to_string())
                });
                if commands.send(delivered).is_err() {
                    break;
                }
            }
        });
    }

    let mut visible = false;
    let mut after_close = None;
    loop {
        let now = super::now(&app);
        if let Some(power) = &mut power {
            if Instant::now() >= next_supply {
                next_supply = Instant::now() + SUPPLY_POLL;
                power.supply(status_source.read(), now);
            }
            power.model.tick(now, true);
            power.wake_before_frame(now);
            for action in power
                .poll(function, now)
                .map_err(|error| error.to_string())?
            {
                if matches!(action, howff_menu::power::Input::Poweroff) {
                    let _ = std::process::Command::new("sudo")
                        .args(["-n", "/bin/systemctl", "poweroff"])
                        .spawn();
                }
            }
            let capture = power.model.captures();
            if locked != capture
                && let Some(control) = &control
            {
                control.send(if capture { b"P" } else { b"R" })?;
                locked = capture;
            }
            power.performance(paired, now);
        }
        let power_visible = power
            .as_ref()
            .is_some_and(|power| power.model.captures() && !power.standby());
        let command = if visible || state.shown() || power.is_some() {
            match input.recv_timeout(if visible || state.shown() || power_visible {
                PRESENT_INTERVAL
            } else {
                POWER_POLL
            }) {
                Ok(command) => Some(command?),
                Err(mpsc::RecvTimeoutError::Timeout) => None,
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        } else {
            match input.recv() {
                Ok(command) => Some(command?),
                Err(_) => break,
            }
        };
        match command {
            Some(Input::End) => break,
            Some(Input::View(Command::Show { title, paired })) => {
                state.show(title, paired);
                visible = true;
            }
            Some(Input::View(Command::Select { index })) if visible => {
                state.select(index);
            }
            Some(Input::View(Command::Hide)) => visible = false,
            Some(Input::StateResult(request, success)) => {
                let Some(control) = &mut control else {
                    continue;
                };
                let Some((pending, operation)) = control.pending else {
                    continue;
                };
                if request != pending {
                    continue;
                }
                control.pending = None;
                match (operation, success) {
                    (StateRequest::Inspect, true) => state.slot_prompt(true),
                    (StateRequest::Inspect, false) => {
                        state.show_slot_status("正在保存".into());
                        control.request_slot(
                            StateRequest::Save,
                            state.slot(),
                            local_results.as_ref().expect("game result channel"),
                        )?;
                    }
                    (StateRequest::Save, ok) => {
                        state.slot_prompt(false);
                        state.show_slot_status(if ok { "已保存" } else { "保存失败" }.into());
                    }
                    (StateRequest::Load, true) => {
                        visible = false;
                        after_close = Some(b'h');
                    }
                    (StateRequest::Load, false) => {
                        state.slot_prompt(false);
                        state.show_slot_status("载入失败".into());
                    }
                }
            }
            Some(Input::SaveGuard(operation, slot, ok)) => {
                if let Some(control) = &mut control {
                    control.guarding = false;
                    if ok {
                        control.send_state(operation, slot)?;
                    } else {
                        state.show_slot_status("无法保护原进度".into());
                    }
                }
            }
            Some(Input::PadEdge(index, pressed)) => {
                if index == 16 {
                    function = pressed;
                }
                if let Some(power) = &power {
                    if let Some(key) = power_key(index) {
                        power.model.edge(key, pressed, now);
                    } else if index == 16 && pressed && !locked {
                        power.model.activity(now);
                    }
                }
            }
            Some(Input::Pad(key)) => {
                let Some(control) = &mut control else {
                    continue;
                };
                if ((locked || after_close.is_some()) && key != b'v') || control.busy() {
                    continue;
                }
                let response = match (visible, key) {
                    (_, b'v') => {
                        state.enable_states();
                        None
                    }
                    (false, b'o') => {
                        state.show(control.title.clone(), control.paired);
                        visible = true;
                        None
                    }
                    (true, b'u' | b'd') => {
                        state.move_focus(key == b'd');
                        None
                    }
                    (true, b'x') => Some(b'h'),
                    (true, b'b') if state.confirm_slot() => {
                        state.slot_prompt(false);
                        None
                    }
                    (true, b'b') if state.choose_slot().is_some() => {
                        state.change_slot_menu(None);
                        None
                    }
                    (true, b'b') if !state.confirm_exit() => Some(b'h'),
                    (true, b'b') => {
                        state.exit_prompt(false);
                        None
                    }
                    (true, b'a') if state.confirm_exit() && state.selected() == 1 => Some(b'q'),
                    (true, b'a') if state.confirm_exit() => {
                        state.exit_prompt(false);
                        None
                    }
                    (true, b'a') if state.confirm_slot() => {
                        let accepted = state.selected() == 1;
                        state.slot_prompt(false);
                        if accepted && let Some(operation) = state.choose_slot() {
                            state.show_slot_status(
                                if operation == StateRequest::Load {
                                    "正在载入"
                                } else {
                                    "正在保存"
                                }
                                .into(),
                            );
                            control.request_slot(
                                operation,
                                state.slot(),
                                local_results.as_ref().expect("game result channel"),
                            )?;
                        }
                        None
                    }
                    (true, b'a') if state.choose_slot() == Some(StateRequest::Save) => {
                        state.show_slot_status("正在检查槽位".into());
                        control.send_state(StateRequest::Inspect, state.slot())?;
                        None
                    }
                    (true, b'a') if state.choose_slot() == Some(StateRequest::Load) => {
                        state.slot_prompt(true);
                        None
                    }
                    (true, b'a') if state.selected() == 0 => Some(b'h'),
                    (true, b'a')
                        if !state.paired() && state.states_available() && state.selected() < 3 =>
                    {
                        state.change_slot_menu(Some(if state.selected() == 1 {
                            StateRequest::Save
                        } else {
                            StateRequest::Load
                        }));
                        None
                    }
                    (true, b'a') => {
                        state.exit_prompt(true);
                        None
                    }
                    _ => None,
                };
                if let Some(response) = response {
                    visible = false;
                    after_close = Some(response);
                }
            }
            _ => {}
        }
        state.present(visible, now);
        let display_overlay =
            !power.as_ref().is_some_and(Live::standby) && (state.shown() || power_visible);
        if display_overlay {
            if app.tick() {
                break;
            }
            let frame = app.backend.framebuffer();
            let pixels = frame.read_pixels().map_err(|error| format!("{error:?}"))?;
            let mut target = game.borrow_mut();
            target.publish(pixels.bytes());
            target.set_visible(true);
            painted_overlay = true;
        } else if painted_overlay {
            painted_overlay = false;
            game.borrow().set_visible(false);
        }
        if !state.shown()
            && let Some(response) = after_close.take()
            && let Some(control) = &control
        {
            control.send(&[response])?;
        }
        if let Some(power) = &mut power {
            let final_close = power.model.phase() == Phase::Closing
                && power.model.closure() == Fixed::ONE
                && game.borrow().latest_was_presented();
            power.frame(final_close, now);
            power.suspend_if_due(paired || control.as_ref().is_some_and(Control::busy), now);
        }
    }
    Ok(())
}

fn power_metrics(height: u16) -> Metrics {
    let tiny = height <= 320;
    Metrics {
        compact: tiny,
        tiny,
        title: TITLE_SIZE,
        body: BODY_SIZE,
        small: BODY_SIZE,
        row_title: BODY_SIZE,
        row_detail: BODY_SIZE,
        gap: ROW_GAP,
        inset: INSET,
    }
}
