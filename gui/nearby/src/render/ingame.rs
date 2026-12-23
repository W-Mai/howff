use std::cell::RefCell;
use std::io::{self, BufRead, Read, Write};
use std::os::fd::{FromRawFd, RawFd};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::rc::Rc;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use mirui::core::resource::ResourceManager;
use mirui::prelude::*;
use mirui::render::factory::{RendererFactory, SwRendererFactory};
use mirui::render::texture::{AlphaMode, ColorFormat, Texture};
use mirui::render::{RenderError, SwRenderer};
use mirui::surface::FramebufferAccess;
use mirui::surface::framebuf::FramebufSurface;
use mirui::types::Viewport;
use mirui::ui::widgets::TextAlign;
use serde::Deserialize;

use super::cartridge::rivet;
use super::device_status::indicators;
use super::motion::timing::SNAPPY;
use super::saves::{PrintKind, caption_shade, clock, counter, legend, print_face, turn_arrow};
use super::widgets::paragraph;
use super::{
    dialog::{FOOT_SHADOW, HEADING_HEIGHT},
    focus_surface::{self, Cue, focus_shadow},
    style::*,
};
use crate::launcher::power::{Key, Phase, Power, Tone};
use crate::launcher::{confirmation::Symbol, popup::Track};
use crate::model::Action;
use crate::platform::power::Live;
use crate::sound::Cue as SoundCue;
use game_surface::GameSurface;
use mirui::{anim::Spring, types::Transform};

#[path = "../game_surface.rs"]
mod game_surface;

const PRESENT_INTERVAL: Duration = Duration::from_nanos(1_000_000_000 / 60);
const POWER_POLL: Duration = Duration::from_millis(24);
const SUPPLY_POLL: Duration = Duration::from_millis(250);
fn row_height(metrics: Metrics) -> i32 {
    if metrics.tiny {
        30
    } else if metrics.compact {
        34
    } else {
        50
    }
}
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

#[derive(Default)]
struct SlotReader {
    selected: Option<i16>,
    generation: u64,
    busy: bool,
    deadline: Option<u64>,
    queue: std::collections::VecDeque<i16>,
}
impl SlotReader {
    fn select(&mut self, slot: Option<i16>, now: u64, state: &OverlayHandle) {
        if self.selected != slot {
            self.selected = slot;
            self.generation = self.generation.wrapping_add(1);
            self.queue.clear();
            if let Some(center) = slot {
                for index in [center, center - 1, center + 1, center - 2, center + 2] {
                    if (state.minimum()..=999).contains(&index) && !state.known(index) {
                        self.queue.push_back(index);
                    }
                }
            }
            self.deadline = slot.map(|_| now.saturating_add(85));
        }
    }

    fn poll(&mut self, now: u64, control: &Control, sender: &mpsc::Sender<Result<Input, String>>) {
        let (Some(_), Some(launch), Some(deadline)) =
            (self.selected, control.launch.as_ref(), self.deadline)
        else {
            return;
        };
        if self.busy || control.busy() || now < deadline {
            return;
        }
        let Some(slot) = self.queue.pop_front() else {
            self.deadline = None;
            return;
        };
        self.busy = true;
        self.deadline = Some(now.saturating_add(55));
        let id = self.generation;
        let launch = launch.clone();
        let sender = sender.clone();
        std::thread::spawn(move || {
            let photo = std::process::Command::new("sudo")
                .args([
                    "-n",
                    "--",
                    howff_platform::arkos::application::EXECUTABLE.as_str(),
                    "preview-game-slot",
                    &launch,
                    &slot.to_string(),
                ])
                .output()
                .ok()
                .filter(|result| result.status.success())
                .and_then(|result| serde_json::from_slice(&result.stdout).ok())
                .flatten();
            let _ = sender.send(Ok(Input::Photo(id, slot, photo)));
        });
    }
}
enum Input {
    Photo(u64, i16, Option<howff_menu::saves::Photograph>),
    Backdrop(u64, usize, image::RgbaImage),
    End,
    View(Command),
    Pad(u8),
    PadEdge(u8, bool),
    StateResult(u32, bool),
    SaveGuard(StateRequest, Option<i16>),
    Recorded(bool),
    Slots(Vec<i16>),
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

fn guard_command(launch: &str, action: &str, slot: i16) -> Option<std::process::Output> {
    std::process::Command::new("sudo")
        .args([
            "-n",
            "--",
            howff_platform::arkos::application::EXECUTABLE.as_str(),
            "guard-game-save",
            launch,
            action,
            &slot.to_string(),
        ])
        .output()
        .ok()
        .filter(|output| output.status.success())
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
            let checked = guard_command(&launch, command, slot)
                .and_then(|out| {
                    std::str::from_utf8(&out.stdout)
                        .ok()?
                        .trim()
                        .parse::<i16>()
                        .ok()
                })
                .filter(|&checked| checked == slot || slot < -1 && matches!(checked, -3 | -2));
            let _ = results.send(Ok(Input::SaveGuard(operation, checked)));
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
    framed: bool,
    #[observe]
    viewport_height: i32,
    pending_sound: Option<SoundCue>,
    cursor: Option<Spring>,
    slide: Option<Spring>,
    frame_time: Option<u64>,
    #[observe]
    cursor_y: Fixed,
    #[observe]
    offset: Fixed,
    #[observe]
    last_written: Option<i16>,
    #[observe]
    shown: bool,
    #[observe]
    progress: Fixed,
    #[observe]
    lift: Fixed,
    #[observe]
    closing: bool,
    opening: Option<Spring>,
    #[observe]
    diffusion: Fixed,
    developing: Option<Track>,
    #[observe]
    plates: usize,
    #[observe]
    epoch: u64,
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
    indexed: bool,
    slots: std::collections::BTreeSet<i16>,
    #[observe]
    slot: i16,
    #[observe]
    confirm_slot: bool,
    #[observe]
    slot_status: String,
    film: model!(owned crate::launcher::saves::Film),
    second: model!(owned crate::launcher::saves::Film),
    third: model!(owned crate::launcher::saves::Film),
    fourth: model!(owned crate::launcher::saves::Film),
    fifth: model!(owned crate::launcher::saves::Film),
    photos: std::collections::BTreeMap<i16, Option<howff_menu::saves::Photograph>>,
    #[observe]
    revision: u64,
    #[observe]
    width: Fixed,
    #[observe]
    zoom: Fixed,
    zoom_track: Option<Track>,
    #[observe]
    elapsed: u64,
    #[observe]
    loading: bool,
    #[observe]
    receipt: Fixed,
    beat: Option<Spring>,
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
    fn feedback(&mut self, cue: SoundCue) {
        self.pending_sound = Some(cue);
    }

    #[effects]
    fn take_sound(&mut self) -> Option<SoundCue> {
        self.pending_sound.take()
    }

    fn known(&self, slot: i16) -> bool {
        self.photos.contains_key(&slot)
            || (self.indexed && slot >= 0 && !self.slots.contains(&slot))
    }
    fn show_photo(&mut self, slot: i16, photo: Option<howff_menu::saves::Photograph>) {
        self.photos.retain(|key, _| key.abs_diff(self.slot) <= 4);
        self.photos.insert(slot, photo);
        self.revision = self.revision.wrapping_add(1);
    }
    fn snapshot(&self, slot: i16) -> Option<howff_menu::saves::Photograph> {
        self.photos.get(&slot).cloned().flatten()
    }
    fn occupied(&self, slot: i16) -> bool {
        self.slots.contains(&slot) || self.photos.get(&slot).is_some_and(Option::is_some)
    }
    fn resize(&mut self, w: Fixed) {
        self.width = w;
    }
    fn loading_game(&mut self) {
        self.loading = true;
    }
    #[observe]
    fn minimum(&self) -> i16 {
        if self.choose_slot == Some(StateRequest::Load) {
            -3
        } else {
            0
        }
    }
    #[observe]
    fn maximum(&self) -> i16 {
        let _ = self.revision;
        self.slot
            .max(self.next_slot())
            .max(self.slots.last().copied().unwrap_or(0))
            .min(999)
    }
    fn present(&mut self, shown: bool, now: u64) {
        let dt = self
            .frame_time
            .replace(now)
            .map_or(0, |t| now.saturating_sub(t).min(32) as u16);
        self.elapsed = now / 1000;
        let switch = self.zoom_track.get_or_insert_with(Track::visibility);
        switch.show(self.choose_slot.is_some());
        self.zoom = switch.tick(now);
        if let Some(beat) = &mut self.beat {
            beat.tick(dt);
            self.receipt = beat.value();
            if beat.is_settled() {
                self.beat = None;
                self.receipt = Fixed::ZERO;
            }
        }
        if let Some(spring) = &mut self.opening {
            super::motion::advance_spring(spring, dt);
            self.lift = spring.value();
            if spring.is_settled() {
                self.lift = Fixed::ONE;
                self.opening = None;
            }
        }
        if let Some(blur) = &mut self.developing {
            blur.show(shown);
            self.diffusion = blur.tick(now);
        }
        let target = Fixed::from_int(self.selected as i32);
        let cursor = self
            .cursor
            .get_or_insert_with(|| Spring::preset(target, target, SNAPPY));
        if cursor.target != target {
            cursor.retarget(target, None);
        }
        if !cursor.is_settled() {
            cursor.tick(dt);
        }
        self.cursor_y = cursor.value();
        if let Some(slide) = &mut self.slide {
            slide.tick(dt);
            self.offset = slide.value();
            if slide.is_settled() {
                self.slide = None;
                self.offset = Fixed::ZERO;
            }
        }
        self.closing = !shown;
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

    fn frame_game(&mut self, ready: bool) {
        self.framed = ready;
        self.plates = 0;
        self.diffusion = Fixed::ZERO;
        self.developing = None;
    }

    fn develop(&mut self, index: usize) {
        self.plates = index + 1;
        self.developing.get_or_insert_with(Track::visibility);
    }

    #[observe]
    fn focus_plane(&self) -> usize {
        let index = (self.diffusion * (PLATES.len() - 1) as i32)
            .round()
            .to_int() as usize;
        index.min(self.plates.saturating_sub(1))
    }

    fn arrive(&mut self, start: Fixed) {
        self.lift = start;
        self.opening = Some(Spring::preset(
            start,
            Fixed::ONE,
            mirui::anim::SpringConfig {
                duration_ms: 390,
                bounce: Fixed::from_ratio(1, 4),
            },
        ));
        self.frame_time = None;
    }

    fn show(&mut self, title: String, paired: bool) {
        self.cursor = None;
        self.epoch = self.epoch.wrapping_add(1);
        self.arrive(Fixed::ZERO);
        self.title = title;
        self.loading = false;
        self.photos.clear();
        self.revision = self.revision.wrapping_add(1);
        self.zoom_track = None;
        self.zoom = Fixed::ZERO;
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

    fn inventory(&mut self, slots: Vec<i16>) {
        self.indexed = true;
        self.revision = self.revision.wrapping_add(1);
        self.slots
            .extend(slots.into_iter().filter(|s| (0..=999).contains(s)));
    }

    fn saved(&mut self) {
        self.photos.remove(&self.slot);
        self.revision = self.revision.wrapping_add(1);
        self.last_written = Some(self.slot);
        self.receipt = Fixed::ONE;
        self.beat = Some(Spring::preset(Fixed::ONE, Fixed::ZERO, SNAPPY));
        self.slots.insert(self.slot);
        let next = self.next_slot();
        self.offset = Fixed::from_int(i32::from(next - self.slot).clamp(-1, 1));
        self.slide = Some(Spring::preset(self.offset, Fixed::ZERO, SNAPPY));
        self.slot = next;
    }

    fn next_slot(&self) -> i16 {
        match self.slots.last() {
            None => 0,
            Some(&last) if last < 999 => last + 1,
            _ => (0..=999).find(|s| !self.slots.contains(s)).unwrap_or(999),
        }
    }

    fn move_focus(&mut self, down: bool) {
        if let Some(operation) = self.choose_slot
            && !self.confirm_slot
        {
            let minimum = if operation == StateRequest::Load {
                -3
            } else {
                0
            };
            let slot = (self.slot + if down { -1 } else { 1 }).clamp(minimum, 999);
            if slot != self.slot {
                self.feedback(SoundCue::Focus);
                let direction = Fixed::from_int(i32::from(slot - self.slot));
                self.offset = (self.offset + direction).clamp(-Fixed::ONE, Fixed::ONE);
                self.slide = Some(Spring::preset(self.offset, Fixed::ZERO, SNAPPY));
            }
            self.slot = slot;
            self.slot_status.clear();
            return;
        }
        let rows = self.rows();
        let offset = if down { 1 } else { rows - 1 };
        self.selected = (self.selected + offset) % rows;
        self.feedback(SoundCue::Focus);
    }

    fn exit_prompt(&mut self, show: bool) {
        self.cursor = None;
        self.arrive(Fixed::from_ratio(3, 4));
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
        self.cursor = None;
        if operation.is_none() {
            self.arrive(Fixed::from_ratio(2, 3));
        }
        self.choose_slot = operation;
        self.offset = Fixed::ZERO;
        self.slide = None;
        if let Some(operation) = operation {
            self.slot = if operation == StateRequest::Load {
                -1
            } else {
                self.next_slot()
            };
            self.selected = 0;
        }
        self.confirm_slot = false;
        self.slot_status.clear();
    }

    fn slot_prompt(&mut self, confirm: bool) {
        self.cursor = None;
        if confirm {
            self.arrive(Fixed::from_ratio(3, 4));
        }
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
    fn slot_message(&self) -> String {
        if !self.slot_status.is_empty() {
            if self.slot_status == "已保存"
                && let Some(slot) = self.last_written
            {
                return format!("已保存至槽位 {slot}");
            }
            return self.slot_status.clone();
        }
        String::new()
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
        if matches!(self.menu(), Menu::Preview | Menu::Slot) {
            4
        } else {
            2
        }
    }
}

#[compose]
fn action(state: model!(Overlay), index: usize, title: prop!(String), metrics: Metrics) -> Entity {
    let pose = state.clone();

    let align = TextAlign::Start;
    ui! {
        Column (
            height: row_height(metrics) + metrics.shadow_height(),
            min_width: 0,
            shrink: 0.0,
            transform: ${ Transform::translate(Fixed::ZERO, -strength(pose.cursor_y(), index) * 2) }
        ) {
            Row (
                height: row_height(metrics),
                container: true,
                bg_color: ${ if state.selected() == index { DIALOG_SURFACE } else { PANEL } },
                border_width: 1,
                border_color: DIVIDER,
                align: AlignItems::Center,
                column_gap: 7,
                padding: Padding {
                    left: 10.into(),
                    right: 4.into(),
                    ..Default::default()
                }
            ) {
                if ${ state.selected() == index } {
                    Image (
                        width: 22,
                        height: 22,
                        shrink: 0.0,
                        viewbox: 24,
                        src: ${ action_icon(state.menu(), index) },
                        color: ACCENT
                    )
                } else {
                    Image (
                        width: 22,
                        height: 22,
                        shrink: 0.0,
                        viewbox: 24,
                        src: ${ action_icon(state.menu(), index) },
                        color: SECONDARY
                    )
                }
                Text (
                    text: ${ title.get() },
                    grow: 1.0,
                    min_width: 0,
                    font: TITLE_FONT,
                    font_size: if metrics.compact { 20 } else { 22 },
                    text_color: FOREGROUND,
                    paragraph: super::widgets::paragraph(align, 1)
                )
            }
            focus_shadow (${ state.selected() == index }, Cue::Depth, metrics)
        }
    }
}

fn strength(cursor: Fixed, index: usize) -> Fixed {
    (Fixed::ONE - (cursor - Fixed::from_int(index as i32)).abs()).max(Fixed::ZERO)
}

fn action_icon(menu: Menu, index: usize) -> mirui::ui::widgets::image::ImageSource {
    match (menu,index) {
        (Menu::Preview | Menu::Solo | Menu::Paired,0) =>
            path!(M 6 3 H 9 V 5 H 12 V 7 H 15 V 9 H 18 V 11 H 21 V 14 H 18 V 16 H 15 V 18 H 12 V 20 H 9 V 22 H 6 Z).into(),
        (Menu::ConfirmSlot | Menu::Confirm,0) =>
            path!(M 2 11 L 10 3 V 8 H 20 V 10 H 22 V 18 H 20 V 20 H 12 V 16 H 18 V 12 H 10 V 18 Z).into(),
        (Menu::Preview,1) | (Menu::Slot,_) => super::dialog::icon(Symbol::Save),
        (Menu::Preview,2) => super::dialog::icon(Symbol::Update),
        (Menu::ConfirmSlot,_) => super::dialog::icon(Symbol::Guard),
        _ => super::dialog::icon(Symbol::Home),
    }
}

#[compose]
fn menu_layer(state: model!(Overlay), metrics: Metrics) -> Entity {
    ui! {
        View (
            position: Position::Absolute,
            left: 0,
            top: 0,
            width: Dimension::percent(100),
            height: Dimension::percent(100)
        ) {
            if ${ state.shown() } {
                panel (state, metrics)
            }
        }
    }
}

impl OverlayHandle {
    fn window(&self) -> std::ops::RangeInclusive<i16> {
        let center = self.slot() - self.offset().round().to_int() as i16;
        (center - 2).max(self.minimum())..=(center + 2).min(self.maximum())
    }
    fn picture(&self, slot: i16) -> (String, (u32, u32)) {
        self.revision();
        let p = self.snapshot(slot).unwrap_or_default();
        (super::save_image_source(p.path, p.revision), p.size)
    }
    fn caption(&self, slot: i16) -> (String, String) {
        self.revision();
        let title = match slot {
            -3 => "上次定时存档".into(),
            -2 => "定时存档".into(),
            -1 => "自动存档".into(),
            _ => format!("槽位 {slot}"),
        };
        let stamp = self.snapshot(slot).map(|p| p.time).unwrap_or_else(|| {
            if !self.known(slot) || self.occupied(slot) {
                String::new()
            } else if self.choose_slot() == Some(StateRequest::Save) {
                "新槽位".into()
            } else {
                "空槽位".into()
            }
        });
        (title, stamp)
    }
    fn pose(&self, slot: i16) -> Transform {
        let d = Fixed::from_int(i32::from(slot - self.slot())) + self.offset();
        let entering = Fixed::ONE - self.zoom();
        let reading = if self.loading() {
            Fixed::ONE - self.progress()
        } else {
            Fixed::ZERO
        };
        let growth = Fixed::ONE - entering / 4 + reading * 2;
        let scale = if self.last_written() == Some(slot) {
            growth + self.receipt() / 8
        } else {
            growth
        };
        Transform::translate(-entering * self.width() / 5, entering * 12)
            .compose(&Transform::scale(scale, scale))
            .compose(&crate::launcher::saves::print_pose(d, self.width()))
    }
}

#[compose]
fn slot_print(state: model!(Overlay), slot: i16, metrics: Metrics) -> Entity {
    let film = match slot.rem_euclid(5) {
        0 => state.film(),
        1 => state.second(),
        2 => state.third(),
        3 => state.fourth(),
        _ => state.fifth(),
    };
    ui! {
        Column (
            position: Position::Absolute,
            left: Dimension::percent(23),
            top: Dimension::percent(11),
            width: Dimension::percent(54),
            height: Dimension::percent(77),
            min_height: 0,
            min_width: 0,
            container: true,
            transform: ${ state.pose(slot) }
        ) {
            print_face (
                film,
                i32::from(slot),
                ${ state.picture(slot) },
                ${ state.caption(slot) },
                ${ state.slot() == slot },
                ${
                    state.revision();
                    if state.occupied(slot) { PrintKind::Disk } else { PrintKind::Empty }
                },
                metrics
            )
            if ${ state.slot() == slot } {
                View (
                    position: Position::Absolute,
                    top: -12,
                    left: Dimension::percent(86),
                    width: 17,
                    height: 23
                ) {
                    traveler ()
                }
            }
        }
    }
}

#[compose]
fn traveler() -> Entity {
    ui! {
        View (width: 16, height: 22, container: true) {
            Image (
                position: Position::Absolute,
                top: 0,
                width: 16,
                height: 16,
                viewbox: 16,
                color: ACCENT,
                src: path!(M 3 0 H 13 V 4 H 16 V 6 H 0 V 4 H 3 Z M 2 11 H 14 V 16 H 2 Z)
            )
            View (
                position: Position::Absolute,
                left: 3,
                top: 6,
                width: 10,
                height: 5,
                bg_color: Color::rgb(255, 207, 141)
            )
            View (
                position: Position::Absolute,
                left: 10,
                top: 7,
                width: 2,
                height: 2,
                bg_color: Color::rgb(35, 28, 40)
            )
            View (
                position: Position::Absolute,
                left: 2,
                top: 15,
                width: 12,
                height: 2,
                bg_color: Color::rgb(132, 48, 30)
            )
            View (
                position: Position::Absolute,
                left: 3,
                top: 17,
                width: 4,
                height: 4,
                bg_color: Color::rgb(35, 28, 40)
            )
            View (
                position: Position::Absolute,
                left: 9,
                top: 17,
                width: 4,
                height: 4,
                bg_color: Color::rgb(35, 28, 40)
            )
        }
    }
}

#[compose]
fn slot_album(state: model!(Overlay), metrics: Metrics) -> Entity {
    ui! {
        Column (grow: 1.0, min_height: 0, min_width: 0, container: true) {
            View (grow: 1.0, min_height: 0, min_width: 0, container: true, clip_children: true) {
                walk ${ state.window() } with slot by slot {
                    slot_print (state, slot, metrics)
                }
                if ${ state.slot() > state.minimum() } {
                    turn_arrow (false)
                }
                if ${ state.slot() < state.maximum() } {
                    turn_arrow (true)
                }
            } on SizeChanged { state.resize(event.new.width); }
            Row (
                height: 22,
                shrink: 0.0,
                justify: JustifyContent::Center,
                align: AlignItems::Center,
                column_gap: 8
            ) {
                if ${ state.slot_status().is_empty() } {
                    counter (
                        ${ (state.slot() - state.minimum()) as usize },
                        ${ (state.maximum() - state.minimum() + 1) as usize }
                    )
                } else {
                    Row (
                        height: 22,
                        align: AlignItems::Center,
                        column_gap: 6,
                        padding: Padding {
                            left: 8.into(),
                            right: 8.into(),
                            ..Default::default()
                        },
                        bg_color: Color::rgba(17, 16, 33, 230)
                    ) {
                        Image (
                            width: 14,
                            height: 14,
                            viewbox: 24,
                            color: Color::rgb(255, 180, 88),
                            src: ${
                                action_icon(
                                    Menu::Preview,
                                    if state.choose_slot() == Some(StateRequest::Load) { 2 } else { 1 },
                                )
                            }
                        )
                        Text (
                            text: ${ state.slot_message() },
                            font: TITLE_FONT,
                            font_size: 18,
                            text_color: CARTRIDGE_PAPER,
                            paragraph: paragraph(TextAlign::Center, 1)
                        )
                    }
                }
            }
        }
    }
}

fn trace(index: usize, count: usize) -> mirui::ui::widgets::image::ImageSource {
    match (index, count) {
        (0, 4) => path!(M 0 30 H 4 L 14 15 H 32 V 17 H 15 L 5 32 H 0 Z).into(),
        (3, 4) => path!(M 0 0 H 5 L 15 15 H 32 V 17 H 14 L 4 2 H 0 Z).into(),
        (0, _) | (1, 4) => path!(M 0 22 L 14 15 H 32 V 17 H 14 L 0 24 Z).into(),
        _ => path!(M 0 8 L 14 15 H 32 V 17 H 14 L 0 10 Z).into(),
    }
}

const STILL: &str = "howff://pause/frame";
const PLATES: [&str; 9] = [
    "howff://pause/0",
    "howff://pause/1",
    "howff://pause/2",
    "howff://pause/3",
    "howff://pause/4",
    "howff://pause/5",
    "howff://pause/6",
    "howff://pause/7",
    "howff://pause/8",
];

fn texture(frame: image::RgbaImage) -> Option<Texture<'static>> {
    let (w, h) = frame.dimensions();
    Texture::from_vec(frame.into_raw(), w as u16, h as u16, ColorFormat::RGBA8888)
        .map(super::artwork::cache_texture)
        .ok()
}

// Emit progressively softer, opaque planes. At half the viewport size
// each can use the software renderer's 2x blit without a full-screen blend.
// The same bounded sequence runs backwards on close.
fn develop_planes(
    photo: &image::RgbaImage,
    width: u16,
    height: u16,
    mut emit: impl FnMut(usize, image::RgbaImage) -> bool,
) {
    use image::imageops::{FilterType, blur, resize};
    let small = resize(photo, 128, 96, FilterType::Triangle);
    for index in 0..PLATES.len() {
        let fraction = index as f32 / (PLATES.len() - 1) as f32;
        let mut plate = blur(&small, 0.32 + fraction * 2.28);
        let tint = (106.0 * fraction).round() as u16;
        for pixel in plate.pixels_mut() {
            for (channel, ink) in pixel.0.iter_mut().zip([12u16, 13, 32]) {
                *channel = ((u16::from(*channel) * (256 - tint) + ink * tint) >> 8) as u8;
            }
        }
        let plate = resize(
            &plate,
            u32::from(width) / 2,
            u32::from(height) / 2,
            FilterType::Triangle,
        );
        if !emit(index, plate) {
            break;
        }
    }
}

#[compose]
fn pause_card(state: model!(Overlay), metrics: Metrics) -> Entity {
    let extent = row_height(metrics) + metrics.shadow_height() + ROW_GAP;
    let frame = HEADING_HEIGHT + 2 * INSET + FOOT_SHADOW;
    // Start beyond the lower edge even on a taller viewport.
    let travel = state.viewport_height();
    ui! {
        Column (
            width: Dimension::percent(89),
            max_width: 570,
            height: ${ frame + state.rows() as i32 * extent },
            min_width: 0,
            shrink: 0.0,
            transform: ${
                let arrival = state.lift();
                let position = if state.closing() { arrival * state.progress() } else { arrival };
                Transform::translate(Fixed::ZERO, ((Fixed::ONE - position) * travel).round())
            }
        ) {
            Row (
                height: HEADING_HEIGHT,
                align: AlignItems::Center,
                column_gap: 8,
                shrink: 0.0,
                padding: Padding {
                    left: 6.into(),
                    right: 6.into(),
                    ..Default::default()
                },
                bg_color: DIALOG_SURFACE
            ) {
                rivet ()
                Image (
                    width: 16,
                    height: 16,
                    viewbox: 16,
                    color: ACCENT,
                    src: path!(M 2 1 H 6 V 15 H 2 Z M 10 1 H 14 V 15 H 10 Z)
                )
                Text (
                    text: ${ state.title() },
                    font: TITLE_FONT,
                    font_size: TITLE_SIZE,
                    grow: 1.0,
                    min_width: 0,
                    text_color: FOREGROUND,
                    paragraph: paragraph(TextAlign::Start, 1)
                )
                Row (width: 46, height: 9, column_gap: 3) {
                    walk 0..6 with _i {
                        View (width: 5, height: 9, bg_color: DIVIDER)
                    }
                }
                rivet ()
            }
            Row (grow: 1.0, min_height: 0, min_width: 0) {
                View (width: INSET, bg_color: DIALOG_SURFACE)
                Column (
                    width: Dimension::percent(41),
                    min_width: 0,
                    min_height: 0,
                    border_width: 3,
                    border_color: SHELL_EDGE,
                    container: true,
                    justify: JustifyContent::FlexEnd,
                    clip_children: true
                ) {
                    if ${ state.framed() } {
                        View (
                            position: Position::Absolute,
                            left: 0,
                            top: 0,
                            width: Dimension::percent(100),
                            height: Dimension::percent(100),
                            bg_color: Color::rgb(13, 14, 30)
                        )
                        Image (
                            position: Position::Absolute,
                            left: @(width as w, height as h) { (w - h * 4 / 3).max(Fixed::ZERO) / 2 },
                            top: 0,
                            width: @(width as w, height as h) { w.min(h * 4 / 3) },
                            height: @(width as w, height as h) { (w * 3 / 4).min(h) },
                            src: STILL.to_owned()
                        )
                    }
                    caption_shade ()
                    Column (
                        height: 54,
                        shrink: 0.0,
                        padding: Padding {
                            left: 9.into(),
                            ..Default::default()
                        }
                    ) {
                        Text (
                            text: ${ if state.paired() { "联机中".to_owned() } else { "已暂停".to_owned() } },
                            font: TITLE_FONT,
                            font_size: 20,
                            height: 27,
                            text_color: CARTRIDGE_PAPER,
                            paragraph: paragraph(TextAlign::Start, 1)
                        )
                        Row (height: 18, column_gap: 5, align: AlignItems::Center) {
                            clock ()
                            Text (
                                text: ${
                                    let secs = state.elapsed();
                                    format!("{:02}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60)
                                },
                                font: FONT,
                                font_size: 16,
                                text_color: CARTRIDGE_PAPER
                            )
                        }
                    }
                }
                Column (
                    width: if metrics.compact { 24 } else { 32 },
                    bg_color: DIALOG_SURFACE,
                    justify: JustifyContent::Center
                ) {
                    walk ${ 0..state.rows() } with index by index {
                        Row (height: extent, align: AlignItems::Center) {
                            if ${ state.selected() == index } {
                                Image (
                                    width: if metrics.compact { 24 } else { 32 },
                                    height: 32,
                                    viewbox: 32,
                                    src: ${ trace(index, state.rows()) },
                                    color: ACCENT
                                )
                            } else {
                                Image (
                                    width: if metrics.compact { 24 } else { 32 },
                                    height: 32,
                                    viewbox: 32,
                                    src: ${ trace(index, state.rows()) },
                                    color: DIVIDER
                                )
                            }
                        }
                    }
                }
                Column (
                    grow: 1.0,
                    min_width: 0,
                    row_gap: ROW_GAP,
                    container: true,
                    bg_color: DIALOG_SURFACE
                ) {
                    match ${ state.menu() } {
                        Menu::Confirm => {
                            action (state, 0, "返回".to_owned(), metrics)
                            action (state, 1, ${ state.confirm_label() }, metrics)
                        }
                        Menu::Paired => {
                            action (state, 0, "返回游戏".to_owned(), metrics)
                            action (state, 1, "离开联机".to_owned(), metrics)
                        }
                        Menu::Solo => {
                            action (state, 0, "继续游戏".to_owned(), metrics)
                            action (state, 1, "退出游戏".to_owned(), metrics)
                        }
                        Menu::Preview => {
                            action (state, 0, "继续游戏".to_owned(), metrics)
                            action (state, 1, "保存进度".to_owned(), metrics)
                            action (state, 2, "载入存档".to_owned(), metrics)
                            action (state, 3, "退出游戏".to_owned(), metrics)
                        }
                        Menu::Slot => {
                            View (height: 1)
                        }
                        Menu::ConfirmSlot => {
                            action (state, 0, "返回".to_owned(), metrics)
                            action (state, 1, ${ state.confirm_state_label() }, metrics)
                        }
                    }
                    View (
                        position: Position::Absolute,
                        left: 0,
                        top: -2,
                        width: Dimension::percent(100),
                        height: row_height(metrics),
                        border_width: 2,
                        border_color: ACCENT,
                        container: true,
                        transform: ${ Transform::translate(Fixed::ZERO, state.cursor_y() * extent) }
                    ) [
                        mirui::ui::IgnoreHitTest,
                    ] {
                        View (
                            position: Position::Absolute,
                            top: -14,
                            left: Dimension::percent(86),
                            width: 18,
                            height: 23
                        ) {
                            traveler ()
                        }
                    }
                }
                View (width: INSET, bg_color: DIALOG_SURFACE)
            }
            Row (
                height: 2 * INSET,
                justify: JustifyContent::SpaceBetween,
                padding: Padding::all(6),
                align: AlignItems::Center,
                bg_color: DIALOG_SURFACE
            ) {
                rivet ()
                rivet ()
            }
            Row (
                height: FOOT_SHADOW,
                shrink: 0.0,
                bg_color: DIALOG_SHADOW,
                justify: JustifyContent::Center,
                column_gap: 2
            ) {
                walk 0..12 with _i {
                    View (width: 10, height: FOOT_SHADOW, bg_color: WARNING)
                }
            }
        }
    }
}

#[compose]
fn panel(state: model!(Overlay), metrics: Metrics) -> Entity {
    ui! {
        Column (
            width: Dimension::percent(100),
            height: Dimension::percent(100),
            container: true,
            bg_color: Color::rgba(0, 0, 0, 0)
        ) {
            if ${ state.plates() > 0 } {
                Image (
                    position: Position::Absolute,
                    left: 0,
                    top: 0,
                    width: Dimension::percent(100),
                    height: Dimension::percent(100),
                    src: ${ PLATES[state.focus_plane()].to_owned() }
                )
            } else {
                View (
                    position: Position::Absolute,
                    left: 0,
                    top: 0,
                    width: Dimension::percent(100),
                    height: Dimension::percent(100),
                    bg_color: ${
                        Color::rgba(
                            12,
                            13,
                            32,
                            (state.progress() * if state.framed() { 48 } else { 170 }).to_int() as u8,
                        )
                    }
                )
            }
            Row (
                height: 36,
                shrink: 0.0,
                padding: Padding {
                    left: 12.into(),
                    right: Dimension::percent(12),
                    ..Default::default()
                },
                align: AlignItems::Center,
                bg_color: Color::rgba(10, 11, 30, 188),
                column_gap: 9,
                transform: ${ Transform::translate(Fixed::ZERO, (state.progress() - Fixed::ONE) * 38) }
            ) {
                if ${ state.menu() == Menu::Slot } {
                    Image (
                        width: 22,
                        height: 22,
                        viewbox: 24,
                        color: WARNING,
                        src: ${
                            action_icon(
                                Menu::Preview,
                                if state.choose_slot() == Some(StateRequest::Load) { 2 } else { 1 },
                            )
                        }
                    )
                    Text (
                        text: ${
                            if state.choose_slot() == Some(StateRequest::Load) {
                                "载入存档".to_owned()
                            } else {
                                "保存进度".to_owned()
                            }
                        },
                        font: TITLE_FONT,
                        font_size: TITLE_SIZE,
                        text_color: CARTRIDGE_PAPER
                    )
                    View (width: 1, height: 18, bg_color: CARTRIDGE_PAPER)
                    Text (
                        text: ${ state.title() },
                        font: FONT,
                        font_size: 18,
                        grow: 1.0,
                        min_width: 0,
                        text_color: CARTRIDGE_PAPER,
                        paragraph: paragraph(TextAlign::Start, 1)
                    )
                } else {
                    View (grow: 1.0)
                }
                indicators (SHELL_TEXT)
            }
            Column (grow: 1.0, min_height: 0, min_width: 0) {
                if ${ state.menu() == Menu::Slot } {
                    slot_album (state, metrics)
                } else {
                    Column (
                        grow: 1.0,
                        min_height: 0,
                        min_width: 0,
                        justify: JustifyContent::Center,
                        align: AlignItems::Center
                    ) {
                        pause_card (state, metrics)
                    }
                }
            }
            Row (
                height: 34,
                bg_color: Color::rgba(10, 11, 30, 220),
                shrink: 0.0,
                column_gap: 6,
                padding: Padding {
                    left: 10.into(),
                    right: 10.into(),
                    ..Default::default()
                },
                align: AlignItems::Center,
                transform: ${ Transform::translate(Fixed::ZERO, (Fixed::ONE - state.progress()) * 32) }
            ) {
                legend (
                    true,
                    "A",
                    ${
                        if state.menu() != Menu::Slot {
                            "确认"
                        } else if state.choose_slot() == Some(StateRequest::Load) {
                            "载入"
                        } else {
                            "保存"
                        }
                            .to_owned()
                    }
                )
                legend (true, "B", "返回".to_owned())
                View (grow: 1.0)
                if ${ state.menu() == Menu::Slot } {
                    legend (true, "方向键", "选槽".to_owned())
                    legend (true, "L/R", "选槽".to_owned())
                } else {
                    legend (true, "上下", "选择".to_owned())
                }
            }
        }
    }
}

fn pad_action(index: u8) -> Option<Action> {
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
    Some(action)
}

fn power_key(index: u8) -> Option<Key> {
    Some(Key::gamepad(u16::from(index) + 2048, pad_action(index)?))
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
    let mut app = App::builder(framebuffer)
        .with_factory(OverlayRenderer::default())
        .with_config(super::APP_CONFIG)
        .build();
    app.with_default_systems();
    super::artwork::install_images(&mut app);
    app.with_widget(super::power::aperture::view());
    app.with_widget(super::pixel::trim::view());
    app.with_widget(focus_surface::edge::view());
    app.add_plugin(mirui::app::plugins::StdInstantClockPlugin);
    let palette = std::env::var("HOWFF_THEME")
        .ok()
        .and_then(|value| crate::theme::Palette::parse(&value))
        .unwrap_or_else(|| crate::theme::Palette::load(Path::new(crate::theme::SETTINGS)));
    app.with_theme(palette.theme());
    super::font::install(&mut app)?;
    let state = app
        .add_model(Overlay {
            viewport_height: i32::from(height),
            ..Default::default()
        })
        .finish();
    state.set_control_ready(control.is_some());
    let device = app
        .add_model(super::device_status::DeviceStatus::default())
        .finish();
    app.add_resource(super::device_status::Runtime(device.clone()));
    let model = app.add_model(Power::default()).finish();
    app.add_resource(super::power::Runtime(model.clone()));
    let root = app.spawn_root().bg_color(Color::rgba(0, 0, 0, 0)).id();
    app.compose(root, menu_layer(state.clone(), Metrics::for_height(height)));
    let paired = control.as_ref().is_some_and(|control| control.paired);
    let mut power = if control.is_some() && std::env::var("HOWFF_GAME_POWER").as_deref() == Ok("1")
    {
        use howff_platform::arkos::application;
        model.configure(
            std::fs::read(application::POWER.path())
                .ok()
                .and_then(|bytes| serde_json::from_slice(&bytes).ok())
                .unwrap_or_default(),
        );
        match Live::game(model.clone()) {
            Ok(hardware) => {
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
    if let Some(launch) = control
        .as_ref()
        .filter(|c| !c.paired)
        .and_then(|c| c.launch.clone())
    {
        let events = commands.clone();
        std::thread::spawn(move || {
            let slots = std::process::Command::new("sudo")
                .args([
                    "-n",
                    "--",
                    howff_platform::arkos::application::EXECUTABLE.as_str(),
                    "list-game-slots",
                    &launch,
                ])
                .output()
                .ok()
                .filter(|o| o.status.success())
                .and_then(|o| serde_json::from_slice(&o.stdout).ok());
            // An unavailable inventory must not suppress preview lookups.
            if let Some(slots) = slots {
                let _ = events.send(Ok(Input::Slots(slots)));
            }
        });
    }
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

    let mut reader = SlotReader::default();
    let mut visible = false;
    let mut after_close = None;
    let mut deadline = Instant::now();
    loop {
        let now = super::now(&app);
        if Instant::now() >= next_supply && (power.is_some() || visible) {
            next_supply = Instant::now() + SUPPLY_POLL;
            let status = status_source.read();
            if visible {
                device.present(crate::platform::status::local_time(), status);
            }
            if let Some(power) = &mut power {
                power.supply(status, now);
            }
        }
        if let Some(power) = &mut power {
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
                deadline.saturating_duration_since(Instant::now())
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
        // The overlay process starts before RetroArch. Let the game open its
        // output first, then attach feedback on the first menu or lock.
        if control.is_some()
            && (power_visible || matches!(command, Some(Input::Pad(b'o'))))
            && app.audio().is_none()
        {
            crate::sound::install(&mut app);
            let audio = app.audio().ok_or("Audio plugin is unavailable")?;
            if let Some(live) = &power {
                let output = audio.clone();
                let overlay = state.clone();
                live.model
                    .on_effect(move |tone: &Tone| {
                        // Hidden gameplay does not tick the overlay's audio bus.
                        if *tone != Tone::Charge || overlay.shown() {
                            crate::sound::play(&output, Some((*tone).into()));
                        }
                    })
                    .map_err(|error| format!("Game power feedback: {error:?}"))?;
                if live.model.phase() == Phase::Closing {
                    crate::sound::play(&audio, Some(SoundCue::Lock));
                }
            }
            state
                .on_effect(move |cue: &SoundCue| crate::sound::play(&audio, Some(*cue)))
                .map_err(|error| format!("Game menu feedback: {error:?}"))?;
        }
        match command {
            Some(Input::Slots(slots)) => {
                reader.select(None, now, &state);
                state.inventory(slots);
            }
            Some(Input::Backdrop(id, index, frame)) => {
                if visible
                    && state.framed()
                    && id == state.epoch()
                    && let Some(images) = app.world.resource::<ResourceManager<Texture<'static>>>()
                    && let Some(image) = texture(frame)
                {
                    images.add_resident(PLATES[index], image);
                    state.develop(index);
                }
            }
            Some(Input::Photo(id, slot, photo)) => {
                reader.busy = false;
                if reader.generation == id {
                    state.show_photo(slot, photo);
                }
            }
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
                        state.feedback(if ok { SoundCue::Save } else { SoundCue::Error });
                        if ok {
                            reader.select(None, now, &state);
                        }
                        state.slot_prompt(false);
                        if ok && let Some(launch) = control.launch.clone() {
                            control.guarding = true;
                            let slot = state.slot();
                            state.saved();
                            let results =
                                local_results.as_ref().expect("game result channel").clone();
                            std::thread::spawn(move || {
                                let written = guard_command(&launch, "commit", slot).is_some();
                                let _ = results.send(Ok(Input::Recorded(written)));
                            });
                        } else {
                            if ok {
                                state.saved();
                            }
                            state.show_slot_status(if ok { "已保存" } else { "保存失败" }.into());
                        }
                    }
                    (StateRequest::Load, true) => {
                        state.loading_game();
                        state.feedback(SoundCue::Load);
                        visible = false;
                        after_close = Some(b'h');
                    }
                    (StateRequest::Load, false) => {
                        state.feedback(SoundCue::Error);
                        state.slot_prompt(false);
                        state.show_slot_status("载入失败".into());
                    }
                }
            }
            Some(Input::Recorded(written)) => {
                if let Some(control) = &mut control {
                    control.guarding = false;
                    state.show_slot_status(
                        if written {
                            "已保存"
                        } else {
                            "已保存，核心未记录"
                        }
                        .into(),
                    );
                }
            }
            Some(Input::SaveGuard(operation, slot)) => {
                if let Some(control) = &mut control {
                    control.guarding = false;
                    if let Some(slot) = slot {
                        control.send_state(operation, slot)?;
                    } else {
                        state.feedback(SoundCue::Error);
                        state.show_slot_status(
                            if operation == StateRequest::Load {
                                "存档不可用或无法备份"
                            } else {
                                "无法备份原存档"
                            }
                            .into(),
                        );
                    }
                }
            }
            Some(Input::PadEdge(index, pressed)) => {
                if pressed
                    && visible
                    && !locked
                    && !function
                    && after_close.is_none()
                    && control.as_ref().is_some_and(|c| !c.busy())
                    && state.menu() == Menu::Slot
                {
                    match pad_action(index) {
                        Some(Action::Left | Action::PageUp) => state.move_focus(true),
                        Some(Action::Right | Action::PageDown) => state.move_focus(false),
                        _ => {}
                    }
                }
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
                        state.frame_game(false);
                        if !control.paired
                            && let Some(photo) = power.as_mut().and_then(Live::pause_photo)
                            && let Some(images) =
                                app.world.resource::<ResourceManager<Texture<'static>>>()
                            && let Some(sharp) = texture(photo.clone())
                            && let Some(sender) = local_results.clone()
                        {
                            images.add_resident(STILL, sharp);
                            state.frame_game(true);
                            let epoch = state.epoch();
                            let _ = std::thread::Builder::new().name("pause-blur".into()).spawn(
                                move || {
                                    develop_planes(&photo, width, height, |index, frame| {
                                        sender
                                            .send(Ok(Input::Backdrop(epoch, index, frame)))
                                            .is_ok()
                                    });
                                },
                            );
                        }
                        state.feedback(SoundCue::Pause);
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
                    state.feedback(if response == b'h' {
                        SoundCue::Resume
                    } else {
                        SoundCue::Confirm
                    });
                    visible = false;
                    after_close = Some(response);
                } else if visible && key == b'b' {
                    state.feedback(SoundCue::Back);
                } else if visible && key == b'a' {
                    state.feedback(SoundCue::Confirm);
                }
            }
            _ => {}
        }
        if let (Some(session), Some(sender)) = (&control, &local_results)
            && !session.paired
        {
            reader.select(
                (visible && state.menu() == Menu::Slot && !session.busy()).then(|| state.slot()),
                now,
                &state,
            );
            reader.poll(now, session, sender);
        }
        deadline = Instant::now() + PRESENT_INTERVAL;
        state.present(visible, super::now(&app));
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
            if state.framed() {
                state.frame_game(false);
                if let Some(images) = app.world.resource::<ResourceManager<Texture<'static>>>() {
                    images.remove_token(STILL);
                    for token in PLATES {
                        images.remove_token(token);
                    }
                }
            }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pause_layers_share_the_visible_lifetime_and_reopen_from_clear() {
        let mut panel = Overlay::default();
        panel.show("Title".into(), false);
        panel.frame_game(true);
        panel.present(true, 1000);
        assert!(panel.shown && panel.lift == Fixed::ZERO);
        panel.develop(PLATES.len() - 1);
        for step in 1..=10 {
            panel.present(true, 1000 + step * 16);
        }
        assert!(
            panel.lift > Fixed::ZERO
                && panel.diffusion > Fixed::ZERO
                && panel.diffusion < Fixed::ONE
        );
        for step in 11..=40 {
            panel.present(true, 1000 + step * 16);
        }
        assert_eq!(panel.diffusion, Fixed::ONE);
        panel.present(false, 1660);
        panel.present(false, 1760);
        assert!(panel.shown && panel.diffusion > Fixed::ZERO && panel.diffusion < Fixed::ONE);
        panel.present(false, 1900);
        assert!(!panel.shown);
        panel.frame_game(false);
        assert!(panel.plates == 0 && panel.diffusion == Fixed::ZERO);
    }

    #[test]
    fn focus_planes_have_bounded_geometry_and_use_opaque_pixels() {
        let mut count = 0;
        develop_planes(
            &image::RgbaImage::from_pixel(256, 192, image::Rgba([230, 190, 170, 255])),
            640,
            480,
            |i, frame| {
                assert_eq!(count, i);
                assert_eq!(frame.dimensions(), (320, 240));
                assert!(frame.pixels().all(|p| p[3] == 255));
                count += 1;
                true
            },
        );
        assert_eq!(count, PLATES.len());
    }

    #[test]
    fn pause_controls_fit_between_status_and_shortcuts() {
        for height in [320, 480] {
            let metrics = Metrics::for_height(height);
            let menu = 4 * (row_height(metrics) + metrics.shadow_height() + ROW_GAP)
                + HEADING_HEIGHT
                + 2 * INSET
                + FOOT_SHADOW;
            assert!(menu + 36 + 34 <= i32::from(height));
        }
    }

    #[test]
    fn only_indexed_empty_manual_slots_skip_photo_lookup() {
        let mut panel = Overlay::default();
        assert!(!panel.known(1));
        panel.inventory(vec![0, 3]);
        assert!(panel.known(1));
        assert!(!panel.known(-1) && !panel.known(-2) && !panel.known(0));
        panel.slot = 1;
        panel.saved();
        assert!(!panel.known(1));
        assert!(panel.known(2));
    }

    #[test]
    fn manual_writes_advance_without_moving_the_high_water_mark_backwards() {
        let mut overlay = Overlay::default();
        overlay.inventory(vec![-3, -1, 0, 4]);
        overlay.change_slot_menu(Some(StateRequest::Save));
        assert_eq!(overlay.slot, 5);
        overlay.move_focus(true);
        assert_eq!(overlay.slot, 4);
        overlay.saved();
        assert_eq!(overlay.slot, 5);
        overlay.saved();
        assert_eq!(overlay.slot, 6);
        overlay.move_focus(false);
        assert_eq!(overlay.slot, 7);
        overlay.inventory(vec![999]);
        assert_eq!(overlay.next_slot(), 1);
        overlay.inventory((0..1000).collect());
        assert_eq!(overlay.next_slot(), 999);
        overlay.change_slot_menu(Some(StateRequest::Load));
        assert_eq!(overlay.slot, -1);
    }
}
