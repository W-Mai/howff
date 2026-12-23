mod network;

use super::{
    motion::{self, Frame, anchors, timing},
    state::DisplayState,
    style::*,
};
use crate::{
    model::{Page, Phase},
    theme::actor,
};
use mirui::prelude::*;
use mirui::render::{command::DrawCommand, raster::FillRule, scene::Paint};
use mirui::types::Transform;
use mirui::ui::theme::{Theme, ThemedColor};
use mirui::ui::view::PaintCtx;

// Local pixel outlines, positioned from each artwork's ground anchor.
static TREE_CANOPY: Path = path!(
    M 4 0 H 6 V 2 H 7 V 4 H 8 V 6 H 9 V 8 H 10 V 10
    H 0 V 8 H 1 V 6 H 2 V 4 H 3 V 2 H 4 Z
);
static TENT_SHELL: Path = path!(
    M 7 0 H 9 V 1 H 10 V 2 H 11 V 3 H 12 V 4
    H 13 V 5 H 14 V 6 H 15 V 7 H 16 V 8 H 0
    V 7 H 1 V 6 H 2 V 5 H 3 V 4 H 4
    V 3 H 5 V 2 H 6 V 1 H 7 Z
);
static TENT_LIGHT: Path = path!(
    M 5 0 H 6 V 6 H 0 V 5 H 1 V 4 H 2 V 3 H 3 V 2 H 4 V 1 H 5 Z
);

#[derive(Clone, Copy, Debug)]
pub(super) enum Kind {
    Choice {
        index: usize,
        mode: bool,
    },
    Walker,
    Session,
    Signal {
        index: usize,
        strength: u8,
        available: bool,
    },
    Search,
}

#[component]
pub(super) struct ChoiceSprite {
    pub state: model!(DisplayState),
    pub index: usize,
    pub mode: bool,
}

#[component]
pub(super) struct WalkerSprite {
    pub state: model!(DisplayState),
}

#[component]
pub(super) struct ActorSprite {
    pub status: model!(super::device_status::DeviceStatus),
    pub state: model!(DisplayState),
    pub actions: model!(crate::launcher::Launcher),
}

#[component]
pub(super) struct SessionSprite {
    pub state: model!(DisplayState),
}

#[component]
pub(super) struct SignalSprite {
    pub state: model!(DisplayState),
    pub row: model!(super::rows::Row),
}

#[component]
pub(super) struct SearchSprite {
    pub state: model!(DisplayState),
}

#[component]
pub(super) enum Trim {
    Spine,
    Body,
    Fasteners,
    Rivet,
}

// These details are part of the case and never participate in layout or hit testing.
#[view(component=Trim,priority=60,invalidation=Visual)]
pub(super) fn trim(component: component!(), paint: paint!(), theme: res!(Theme)) {
    static GRIP: Path = path!(M 0 0 H 3 V 3 H 0 Z M 0 6 H 3 V 9 H 0 Z M 0 12 H 3 V 15 H 0 Z
        M 0 18 H 3 V 21 H 0 Z M 0 24 H 3 V 27 H 0 Z);
    static SCREW: Path = path!(M 1 0 H 5 V 1 H 6 V 5 H 5 V 6 H 1 V 5 H 0 V 1 H 1 Z);
    static SLOT: Path = path!(M 1 4 L 4 1 H 5 V 2 L 2 5 H 1 Z);
    let rect = paint.rect();
    let (w, h) = (rect.w.to_int(), rect.h.to_int());
    let mut p = Painter {
        theme: &theme,
        emit: |cmd: DrawCommand<'_>| draw_in_view(paint, cmd),
        width: w,
        height: h,
        unit: 1,
    };
    match component {
        Trim::Spine if w >= 22 && h >= 40 => {
            static ARROW: Path = path!(M 0 2 H 3 V 0 H 5 V 2 H 8 V 3 H 7 V 4 H 6 V 5 H 5 V 6 H 3 V 5 H 2 V 4 H 1 V 3 H 0 Z);
            let grip = super::rack::GRIP;
            p.fill(5, 5, w - 10, 2, Color::rgb(138, 142, 151));
            let inset = 5 + (w - 10) / 10;
            for y in [9, 13, 17] {
                p.fill(inset, y, w - 2 * inset, 2, grip);
            }
            p.fill((w - 22) / 2, h - 19, 22, 5, grip);
            p.contour(&ARROW, (w - 8) / 2, h - 12, 1, grip);
        }
        Trim::Body if w >= 16 && h >= 20 => {
            if w > 98 {
                p.fill(42, 6, w - 96, 2, CARTRIDGE_RECESS);
                p.fill(42, 9, w - 96, 1, CARTRIDGE_RIM);
            }
            if h >= 46 {
                for x in [0, w - 3] {
                    p.contour(&GRIP, x, (h - 27) / 2 + 5, 1, CARTRIDGE_TRIM);
                }
            }
        }
        Trim::Fasteners | Trim::Rivet if w >= 6 && h >= 6 => {
            let mut screw = |x| {
                p.contour(&SCREW, x, (h - 6) / 2, 1, CARTRIDGE_RECESS);
                p.contour(&SLOT, x, (h - 6) / 2, 1, CARTRIDGE_RIM);
            };
            if matches!(component, Trim::Rivet) {
                screw(0)
            } else if w >= 18 {
                screw(w / 20 - 3);
                screw(w - w / 20 - 3);
            }
        }
        _ => {}
    }
}

#[derive(Clone, Copy, Debug)]
#[component]
pub(super) enum Scenery {
    Logo,
    Map,
    Margins,

    Landscape,
    Ridge,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Character {
    Host,
    Guest,
    HostSignal { lift: i32, reach: i32 },
    GuestCatch { lift: i32, reach: i32 },
}

impl Character {
    fn host(frame: Frame) -> Self {
        let (age, lift, reach) = if let Some(age) = frame.relay_age {
            if frame.page == Page::Joined {
                return Self::Host;
            }
            (age, 8, 12)
        } else if frame.phase == Phase::Starting {
            (frame.phase_age, 7, 12)
        } else {
            (frame.host_ack_age, 14, 6)
        };
        if age == 0 || age >= timing::HOP_MS {
            return Self::Host;
        }
        let lift = -motion::hop(age, lift as f32);
        let reach = -motion::hop(age, reach as f32);
        Self::HostSignal { lift, reach }
    }
}

struct Painter<'a, F> {
    theme: &'a Theme,
    emit: F,
    width: i32,
    height: i32,
    unit: i32,
}

// Local artwork pixels include the full actor, jump, shadow and particle envelope.
const ACTOR_SIDE_CLEARANCE: i32 = 48;

fn stage_position(width: i32, position: Fixed) -> i32 {
    ACTOR_SIDE_CLEARANCE + (Fixed::from_int(width - ACTOR_SIDE_CLEARANCE * 2) * position).to_int()
}

impl<F: FnMut(DrawCommand<'_>)> Painter<'_, F> {
    fn contour(
        &mut self,
        path: &Path,
        x: i32,
        y: i32,
        scale: i32,
        color: impl Into<ThemedColor>,
    ) -> bool {
        let color = color.into().resolve(self.theme);
        // Preserve Fill's whole-pixel coverage and translucent blending on reduced grids.
        if scale % self.unit != 0 || color.a != 255 {
            return false;
        }
        let scale = Fixed::from_int(scale / self.unit);
        (self.emit)(DrawCommand::FillPath {
            path,
            transform: Transform::translate(
                Fixed::from_int(x / self.unit),
                Fixed::from_int(y / self.unit),
            )
            .compose(&Transform::scale(scale, scale)),
            paint: &Paint::Color(color.into()),
            opa: 255,
            fill_rule: FillRule::NonZero,
        });
        true
    }

    fn tree(&mut self, x: i32, y: i32, scale: i32, color: impl Into<ThemedColor> + Copy) {
        self.fill(x - scale, y - 3 * scale, 2 * scale, 3 * scale, DEEP);
        if !self.contour(&TREE_CANOPY, x - 5 * scale, y - 12 * scale, scale, color) {
            for row in 0..5 {
                self.fill(
                    x - (row + 1) * scale,
                    y - (12 - row * 2) * scale,
                    (row * 2 + 2) * scale,
                    2 * scale,
                    color,
                );
            }
        }
    }
    fn tent(&mut self, x: i32, y: i32, scale: i32) {
        if !self.contour(&TENT_SHELL, x - 8 * scale, y - 8 * scale, scale, CLAY) {
            for row in 0..8 {
                self.fill(
                    x - (row + 1) * scale,
                    y - (8 - row) * scale,
                    (row * 2 + 2) * scale,
                    scale,
                    CLAY,
                );
            }
        }
        if !self.contour(&TENT_LIGHT, x - 6 * scale, y - 6 * scale, scale, WARNING) {
            for row in 0..6 {
                self.fill(
                    x - (row + 1) * scale,
                    y - (6 - row) * scale,
                    (row + 1) * scale,
                    scale,
                    WARNING,
                );
            }
        }
        self.fill(x, y - 4 * scale, 3 * scale, 4 * scale, DEEP);
        self.fill(x - 9 * scale, y, 18 * scale, scale, DEEP);
    }
    fn mountain(
        &mut self,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        color: impl Into<ThemedColor> + Copy,
    ) {
        for row in (0..height).step_by(4) {
            let span = (width * (row + 4).min(height) / height).min(self.width);
            self.fill(
                (x - span / 2).clamp(0, self.width - span),
                y - height + row,
                span,
                4.min(height - row),
                color,
            );
        }
    }
    fn scenery(&mut self, kind: Scenery) {
        let (w, h) = (self.width, self.height);
        match kind {
            Scenery::Logo => {
                let scale = (w.min(h) / 24).max(1);
                self.tent(w / 2, h / 2 + 6 * scale, scale);
            }

            Scenery::Map | Scenery::Margins | Scenery::Ridge => {}
            Scenery::Landscape => {
                let floor = h - 10;
                self.fill(0, 0, w, floor, SKY);
                self.mountain(w / 3, floor, w * 2 / 3, (floor - 4).min(60), PANEL);
                self.mountain(w * 3 / 4, floor, w / 2, (floor - 4).min(44), HILL);
                self.tree(20, floor, 2, ACCENT);
                self.tree(w - 20, floor, 2, ACCENT);
                self.tree(w - 38, floor, 1, HILL);
                self.fill(0, floor, w, 4, HILL);
                for x in (10..w - 6).step_by(32) {
                    self.fill(x, floor + 6, 6, 2, DIVIDER);
                }
                self.fill(20, 14, 32, 3, BACKGROUND);
                self.fill(28, 11, 16, 3, BACKGROUND);
            }
        }
    }
    fn fill(&mut self, x: i32, y: i32, w: i32, h: i32, color: impl Into<ThemedColor>) {
        if w <= 0 || h <= 0 {
            return;
        }
        #[cfg(test)]
        assert!(
            x >= 0 && y >= 0 && x + w <= self.width && y + h <= self.height,
            "Sprite primitive ({x}, {y}, {w}, {h}) exceeds {}×{}",
            self.width,
            self.height
        );
        (self.emit)(DrawCommand::Fill {
            area: Rect::new(
                x / self.unit,
                y / self.unit,
                (w / self.unit).max(1),
                (h / self.unit).max(1),
            ),
            color: color.into().resolve(self.theme),
            transform: Transform::IDENTITY,
            quad: None,
            radius: Fixed::ZERO,
            opa: 255,
        });
    }
    fn alpha(&self, token: ColorToken, alpha: u8) -> Color {
        let color = self.theme.resolve(token);
        Color::rgba(color.r, color.g, color.b, alpha)
    }
    fn person(&mut self, x: i32, y: i32, character: Character, step: u16, facing_left: bool) {
        let guest = matches!(character, Character::Guest | Character::GuestCatch { .. });
        // Rectangles below are local pixel-art data; stage placement is layout-derived.
        let color = if guest { actor::GUEST } else { actor::HOST };
        let light = if guest {
            actor::GUEST_LIGHT
        } else {
            actor::HOST_LIGHT
        };
        let boots = actor::BOOTS;
        let f = step / timing::WALK_FRAME_MS % 4;
        // A walking player crosses the stage edge one pixel column at a time.
        let mut stripe = |x: i32, y: i32, width: i32, height: i32, color: ColorToken| {
            let left = x.clamp(0, self.width);
            let right = (x + width).clamp(0, self.width);
            self.fill(left, y, right - left, height, color);
        };
        stripe(x - 13, y + 34, 28, 3, DIVIDER);
        for (dx, dy, w, h) in [(-8, 0, 16, 6), (-12, 6, 24, 4), (-8, 19, 16, 10)] {
            stripe(x + dx, y + dy, w, h, color);
        }
        for (left, dx, dy) in [
            (true, -12, 20 + i32::from(f % 2) * 2),
            (false, 8, 20 - i32::from(f % 2) * 2),
        ] {
            if let Character::HostSignal { lift, reach } | Character::GuestCatch { lift, reach } =
                character
                && left == facing_left
            {
                for joint in 0..=3 {
                    let offset = 8 + reach * joint / 3;
                    let arm_x = if left { -offset - 4 } else { offset };
                    stripe(
                        x + arm_x,
                        y + dy + (4 - lift) * joint / 3,
                        4,
                        4,
                        if joint == 3 { actor::SKIN } else { color },
                    );
                }
            } else {
                stripe(x + dx, y + dy, 4, 8, color);
            }
        }
        stripe(x - 7, y, 14, 2, light);
        stripe(x - 8, y + 19, 3, 10, light);
        stripe(x - 8, y + 10, 16, 9, actor::SKIN);
        stripe(x + if facing_left { -6 } else { 3 }, y + 12, 3, 3, boots);
        stripe(x - 8 + if f == 1 { 3 } else { 0 }, y + 29, 6, 5, boots);
        stripe(x + 2 - if f == 3 { 3 } else { 0 }, y + 29, 6, 5, boots);
        if guest {
            stripe(
                x + if facing_left { 8 } else { -12 },
                y + 4,
                4,
                8,
                actor::PACK,
            );
            stripe(
                x + if facing_left { 12 } else { -16 },
                y + 6,
                4,
                4,
                actor::PACK,
            );
        }
    }
    fn flag(&mut self, x: i32, y: i32, age: u16) {
        let h = (56.0 * timing::progress(age, timing::FLAG_RISE_MS)).round() as i32;
        self.fill(x, y - h, 3, h, FOREGROUND);
        if h > 22 {
            self.fill(x + 3, y - h, 29, 17, ACCENT);
            self.fill(x + 27, y - h + 13, 8, 4, PANEL);
        }
        self.fill(x - 8, y, 19, 4, DIVIDER);
    }
    fn campfire(&mut self, x: i32, y: i32, wave: Option<u16>) {
        let beat = wave.unwrap_or(0);
        let sway = match beat / 115 % 4 {
            0 => -3,
            2 => 3,
            _ => 0,
        };
        let spark = i32::from(beat / 70 % 4) * 3;
        self.fill(x - 18, y - 4, 36, 4, CARTRIDGE_RECESS);
        self.fill(x - 14, y - 8, 28, 4, CLAY);
        self.fill(x - 10, y - 17, 20, 13, ACCENT);
        self.fill(x - 6 + sway, y - 23, 12, 13, ACCENT);
        self.fill(x - 2 + sway, y - 28, 5, 8, ACCENT);
        self.fill(x - 5, y - 14, 10, 10, CARTRIDGE_REFLECTION);
        self.fill(x - 2, y - 18, 5, 11, CARTRIDGE_REFLECTION);
        self.fill(x + 8 - sway, y - 23 - spark, 3, 3, CARTRIDGE_REFLECTION);
        if let Some(age) = wave {
            let reach = (x / 2 - 2).min(56);
            let travel = i32::from(age % timing::WAVE_MS) * reach / i32::from(timing::WAVE_MS);
            let tint = self.alpha(ACCENT, ((reach - travel) * 180 / reach.max(1)) as u8);
            for sign in [-1, 1] {
                let x = x / 2 + sign * travel;
                self.fill(x - 1, y - 21, 3, 13, tint);
                self.fill(x - 1 - sign * 4, y - 26, 3, 5, tint);
                self.fill(x - 1 - sign * 4, y - 8, 3, 5, tint);
            }
        }
    }
    fn beacon(&mut self, x: i32, y: i32, wave: Option<u16>) {
        self.fill(x - 10, y - 12, 20, 12, FOREGROUND);
        self.fill(x - 4, y - 26, 8, 14, ACCENT);
        self.fill(x - 2, y - 30, 4, 4, WARNING);
        if let Some(wave) = wave {
            let reach = (y - 28).min(x - 2).min(self.width - x - 2).clamp(0, 48);
            for index in 0..timing::WAVE_COUNT {
                let p = timing::progress(
                    (wave + index * (timing::WAVE_MS / timing::WAVE_COUNT)) % timing::WAVE_MS,
                    timing::WAVE_MS,
                );
                let r = 12 + (p * (reach - 12).max(0) as f32).round() as i32;
                if reach < 12 {
                    continue;
                }
                let color = self.alpha(ACCENT, ((1.0 - p) * 150.0) as u8);
                for (dx, dy, w, h) in [
                    (-r, -22 - r, 4, 12),
                    (r - 4, -22 - r, 4, 12),
                    (-r + 4, -26 - r, 12, 4),
                    (r - 16, -26 - r, 12, 4),
                ] {
                    self.fill(x + dx, y + dy, w, h, color);
                }
            }
        }
    }
    fn dust(&mut self, x: i32, y: i32, age: u16) {
        if !(timing::HOP_MS..timing::HOP_MS + timing::DUST_MS).contains(&age) {
            return;
        }
        let p = timing::progress(age - timing::HOP_MS, timing::DUST_MS);
        for i in 0..6 {
            let side = if i % 2 == 0 { -1.0 } else { 1.0 };
            let dx = (side * (8.0 + (i + 1) as f32 * 6.0 * p)).round() as i32;
            let dy = -(p * std::f32::consts::PI)
                .sin()
                .mul_add((3 + i * 2) as f32, 0.0)
                .round() as i32;
            self.fill(
                x + dx,
                y + dy,
                3,
                3,
                self.alpha(SECONDARY, ((1.0 - p) * 180.0) as u8),
            );
        }
    }
    fn stars(&mut self, x: i32, y: i32, age: u16) {
        if age >= timing::STARS_MS {
            return;
        }
        let p = timing::progress(age, timing::STARS_MS);
        for i in 0..8 {
            let a = i as f32 * std::f32::consts::FRAC_PI_4;
            let reach = (x - 4)
                .min(self.width - x - 6)
                .min(y - 2)
                .min(self.height - y - 6)
                .clamp(0, 26) as f32;
            let r = reach * (0.35 + 0.65 * (1.0 - (1.0 - p).powi(3)));
            self.fill(
                x + (a.cos() * r).round() as i32,
                y + (a.sin() * r).round() as i32,
                4,
                4,
                self.alpha(ACCENT, ((1.0 - p) * 255.0) as u8),
            );
        }
    }
    fn room_emblem(&mut self, mid: i32, y: i32, frame: Frame) {
        use Phase::*;
        static BEACON: Path = path!(M 1 4 H 3 V 10 H 1 Z M 4 5 H 6 V 9 H 4 Z M 7 6 H 9 V 8 H 7 Z M 7 9 H 9 V 14 H 7 Z M 10 5 H 12 V 9 H 10 Z M 13 4 H 15 V 10 H 13 Z);
        static GATE: Path = path!(M 1 3 H 6 V 5 H 3 V 11 H 6 V 13 H 1 Z M 10 3 H 15 V 13 H 10 V 11 H 13 V 5 H 10 Z M 7 6 H 9 V 10 H 7 Z);
        static SCAN: Path = path!(M 1 2 H 6 V 4 H 3 V 7 H 1 Z M 10 2 H 15 V 7 H 13 V 4 H 10 Z M 1 9 H 3 V 12 H 6 V 14 H 1 Z M 13 9 H 15 V 14 H 10 V 12 H 13 Z M 5 7 H 11 V 9 H 5 Z);
        static LOCKED: Path = path!(M 1 8 L 4 5 L 7 8 L 12 3 L 15 6 L 7 14 Z);
        static PLAY: Path = path!(M 3 2 L 14 8 L 3 14 Z);
        static SPLIT: Path =
            path!(M 4 2 H 7 V 6 H 5 V 8 H 2 V 5 H 4 Z M 9 8 H 13 V 10 H 11 V 14 H 8 V 10 H 9 Z);
        let (glyph, color) = match frame.phase {
            Creating | WaitingPeer | Connecting | NetworkReconnecting => (&BEACON, SHELL_TEXT),
            ApprovalPending | ApprovalPendingClient => (&GATE, WARNING),
            PeerPreparing | Checking | Notifying | NetworkConfirming => (&SCAN, SHELL_TEXT),
            HostReady | WaitingStart | NetworkConnected => (&LOCKED, ON_ACCENT),
            Starting => (&PLAY, ON_ACCENT),
            Leaving | Closed | Failed | RestoreFailed => (&SPLIT, WARNING),
            _ => return,
        };
        // The center seam is clear of both nameplates and both characters.
        let lift = motion::hop(frame.phase_age, 6.0);
        let y = y + lift;
        let latched = matches!(
            frame.phase,
            HostReady | WaitingStart | NetworkConnected | Starting
        );
        self.fill(mid - 18, y + 3, 36, 32, DIVIDER);
        self.fill(mid - 18, y, 36, 32, if latched { ACCENT } else { SHELL });
        self.contour(glyph, mid - 16, y, 2, color);
    }

    fn room_link(&mut self, ends: [i32; 2], y: i32, hops: [i32; 2], frame: Frame) {
        use Phase::*;
        let [left, right] = ends;
        let mid = (left + right) / 2;
        let tick = i32::from(frame.wave.unwrap_or(frame.phase_age));
        let cycle = i32::from(timing::WAVE_MS);
        let arrival = i32::from(frame.phase_age.min(320));
        let tip = |x| mid + (x - mid) * arrival / 320;
        let scan = |x| x + (mid - x) * (tick % cycle) / cycle;
        match frame.phase {
            Creating | WaitingPeer | Connecting | NetworkReconnecting => {
                for (end, side) in [(left, -1), (right, 1)] {
                    let x = scan(end);
                    self.fill(x - 3, y - 2, 6, 4, ACCENT);
                    self.fill(x + side * 8, y - 1, 4, 2, DIVIDER);
                }
            }
            ApprovalPending | ApprovalPendingClient => {
                for (end, side) in [(left, -1), (right, 1)] {
                    let x = mid + side * 9 + (end - tip(end)) / 2;
                    self.fill(x - 2, y - 9, 4, 18, WARNING);
                    self.fill(x.min(x + side * 6), y - 9, 8, 3, WARNING);
                    self.fill(x.min(x + side * 6), y + 6, 8, 3, WARNING);
                }
            }
            Checking | PeerPreparing | Notifying | NetworkConfirming => {
                self.fill(left, y, right - left, 2, DIVIDER);
                for x in ends.map(scan) {
                    self.fill(x - 2, y - 4, 4, 10, ACCENT);
                }
                // Contacts meet at the hub only after the peers finish matching.
                for (end, side) in [(left, 1), (right, -1)] {
                    let plug = end + side * 8;
                    self.fill(plug - 5, y - 6, 10, 14, SHELL);
                    self.fill(plug - 3, y - 4, 6, 6, TICKET);
                    for pin in [-3, 0, 3] {
                        self.fill(plug + pin - 1, y + 4, 2, 3, WARNING);
                    }
                }
                self.fill(mid - 3, y - 5, 6, 12, WARNING);
            }
            HostReady | WaitingStart | NetworkConnected | Starting => {
                if let Some(age) = frame.relay_age {
                    self.relay(ends, y, frame.page, age);
                    return;
                }
                let [a, b] = ends.map(tip);
                self.fill(a, y, b - a + 1, 3, ACCENT);
                // Each tip rises with its player's hand as the ready animation lands.
                for (x, hop) in [(a, hops[0]), (b, hops[1])] {
                    self.fill(x - 1, y + hop, 3, 3 - hop, ACCENT);
                }
                if arrival == 320 && !frame.network_only {
                    for (end, side) in [(a, 1), (b, -1)] {
                        let plug = end + side * 9;
                        self.fill(plug - 4, y - 2, 8, 7, SHELL);
                        self.fill(plug - 2, y, 4, 3, WARNING);
                        if frame.wave.is_some() {
                            let packet = scan(plug);
                            self.fill(packet - 3, y - 1, 6, 5, WARNING);
                            self.fill(packet - 1, y, 2, 3, TICKET);
                        }
                    }
                }
                if frame.phase == Starting {
                    for i in 0..3 {
                        let x = mid - 15 + (i * 12 + tick * 36 / cycle) % 36;
                        self.fill(x, y - 6, 3, 4, WARNING);
                        self.fill(x + 3, y - 3, 3, 4, WARNING);
                    }
                } else {
                    self.fill(mid - 5, y - 3, 10, 8, SHELL);
                    self.fill(mid - 2, y - 1, 4, 4, WARNING);
                }
            }
            Leaving | Closed | Failed | RestoreFailed => {
                for (end, side) in [(left, -1), (right, 1)] {
                    let x = mid + side * 3 + (tip(end) - mid) / 2;
                    self.fill(x - 5, y - 2, 10, 3, CLAY);
                }
            }
            _ => {}
        }
    }

    fn relay(&mut self, [left, right]: [i32; 2], y: i32, page: Page, age: u16) {
        // Two local halves of the same throw. The guest stays idle until its
        // worker has received the host's signal for this game and player.
        self.fill(left, y, right - left + 1, 2, DIVIDER);
        let sending = page == Page::Host;
        let travel = if sending {
            timing::progress(
                age.saturating_sub(timing::RELAY_LIFT_MS),
                timing::RELAY_FLIGHT_MS,
            )
        } else {
            0.58 + 0.42 * timing::progress(age, timing::RELAY_CATCH_MS)
        };
        let end = if sending {
            timing::RELAY_RELEASE_MS
        } else {
            timing::RELAY_CATCH_MS
        };
        if age > end {
            if !sending {
                self.stars(right, y - 3, age - end);
            }
            return;
        }
        let advance = travel * (2.0 - travel);
        let x = left + (advance * (right - left) as f32).round() as i32;
        let arc = (4.0 * advance * (1.0 - advance) * 9.0).round() as i32;
        let y = y - arc;
        let tail = (x - left).min(12);
        self.fill(x - tail, y - 1, tail, 3, ACCENT);
        self.fill(x - 2, y - 4, 5, 9, WARNING);
        self.fill(x - 4, y - 2, 9, 5, WARNING);
        self.fill(x - 1, y - 1, 3, 3, ON_ACCENT);
    }

    fn session(&mut self, w: i32, h: i32, frame: Frame) {
        let floor = h - 12;
        let position = |value: Fixed| (Fixed::from_int(w) * value).to_int();
        // Leave space for the host's outstretched hand beyond the left edge.
        let host = -24 + (frame.host_presence * (position(frame.host) + 24)).to_int();
        // The pack extends sixteen art pixels beyond the player center.
        let outside = w + 16;
        let guest = outside + (frame.guest_presence * (position(frame.guest) - outside)).to_int();
        let ready = if frame.network_only {
            frame.connected
        } else {
            frame.ready
        };
        let celebrate = ready
            && frame.phase_age < timing::SETTLED_MS
            && matches!(
                frame.phase,
                Phase::HostReady | Phase::WaitingStart | Phase::NetworkConnected
            );
        self.fill(16, floor, w - 32, 2, DIVIDER);
        for x in (24..w - 20).step_by(22) {
            self.fill(x, floor + 4, 8, 2, DIVIDER);
        }
        let host_seat = position(anchors::HOST_HOME);
        let seat = position(anchors::GUEST_HOME);
        let hops = if celebrate {
            [
                motion::hop(
                    frame.phase_age.saturating_sub(timing::HOST_HOP_DELAY_MS),
                    7.0,
                ),
                motion::hop(frame.phase_age, 11.0),
            ]
        } else {
            [0, 0]
        };
        // Unoccupied seats anchor discovery. A live link follows the inward sleeves.
        let (source, destination) = if frame.visitor && frame.host_presence > Fixed::ZERO {
            (host, guest)
        } else {
            (host_seat, seat)
        };
        let left = (source + 10).clamp(18, w - 18);
        let right = (destination - 10).clamp(left, w - 18);
        if frame.network_only {
            self.network_link(floor - 12, frame);
        } else {
            self.room_link([left, right], floor - 12, hops, frame);
            if self.unit == 1 && w >= 200 && h >= 80 {
                self.room_emblem((left + right) / 2, (floor - 54).max(8), frame);
            }
        }
        let doorway = position(anchors::GUEST_GATE);
        let vacancy =
            Fixed::from_ratio((guest - seat).max(0), (doorway - seat).max(1)).min(Fixed::ONE);
        if vacancy > Fixed::ZERO
            && !matches!(
                frame.phase,
                Phase::Starting
                    | Phase::Leaving
                    | Phase::Closed
                    | Phase::Failed
                    | Phase::RestoreFailed
            )
        {
            // Keep the landing mark visible until the player reaches it.
            let ink = self.alpha(SHELL_EDGE, (vacancy * 255).to_int() as u8);
            let y = floor - 22;
            let half_cycle = i32::from(timing::WAVE_MS) / 2;
            let beat = (i32::from(frame.wave.unwrap_or(0)) - half_cycle).abs();
            let spread = 11 + 6 * beat / half_cycle;
            for side in [-1, 1] {
                self.fill(seat + side * spread - 1, y - 7, 3, 14, ink);
            }
            self.fill(seat - 5, y - 1, 11, 3, ink);
            self.fill(seat - 1, y - 5, 3, 11, ink);
        }
        if !frame.external_actor {
            self.person(
                host,
                floor - 34 + hops[0],
                Character::host(frame),
                if frame.host_walking {
                    frame.phase_age
                } else {
                    0
                },
                frame.host_facing_left,
            );
        }
        if frame.visitor {
            self.person(
                guest,
                floor - 34 + hops[1],
                if frame.page == Page::Joined
                    && let Some(age) = frame.relay_age.filter(|age| *age <= timing::RELAY_CATCH_MS)
                {
                    Character::GuestCatch {
                        lift: -motion::hop(age, 6.0),
                        reach: -motion::hop(age, 9.0),
                    }
                } else {
                    Character::Guest
                },
                if frame.guest_walking {
                    frame.phase_age
                } else {
                    0
                },
                frame.guest_facing_left
                    || frame.page == Page::Joined
                        && frame
                            .relay_age
                            .is_some_and(|age| age <= timing::RELAY_CATCH_MS),
            );
        }
        self.fill(
            host_seat - 20,
            floor + 7,
            40,
            4,
            if ready { ACCENT } else { ACCENT_DIM },
        );
        self.fill(
            seat - 20,
            floor + 7,
            40,
            4,
            if ready { ACCENT } else { DIVIDER },
        );
        if celebrate {
            self.stars(seat, floor - 30, frame.phase_age);
            self.dust(seat, floor, frame.phase_age);
        }
    }
}

#[view(component = ChoiceSprite, priority = 60)]
pub(super) fn choice_sprite(
    component: component!(),
    state: model!(component.state, watch(choice_motion)),
    paint: paint!(),
    theme: res!(Theme),
) {
    let rect = paint.rect();
    draw(
        Kind::Choice {
            index: component.index,
            mode: component.mode,
        },
        rect.w.to_int(),
        rect.h.to_int(),
        state.choice_motion(),
        &theme,
        |command| {
            draw_in_view(paint, command);
        },
    );
}

#[view(component = WalkerSprite, priority = 60)]
pub(super) fn walker_sprite(
    state: model!(component.state, watch(walker_motion)),
    paint: paint!(),
    theme: res!(Theme),
) {
    let mut frame = state.walker_motion();
    frame.external_actor = true;
    let rect = paint.rect();
    draw(
        Kind::Walker,
        rect.w.to_int(),
        rect.h.to_int(),
        frame,
        &theme,
        |command| {
            draw_in_view(paint, command);
        },
    );
}

#[view(component = SessionSprite, priority = 60)]
pub(super) fn session_sprite(
    state: model!(component.state, watch(session_motion)),
    paint: paint!(),
    theme: res!(Theme),
) {
    let rect = paint.rect();
    let frame = state.session_motion();
    draw(
        Kind::Session,
        rect.w.to_int(),
        rect.h.to_int(),
        frame,
        &theme,
        |command| {
            draw_in_view(paint, command);
        },
    );
}

#[view(component = ActorSprite, priority = 60)]
pub(super) fn actor_sprite(
    device: model!(component.status, watch(low_battery)),
    state: model!(component.state, watch(actor_motion, looking)),
    actions: model!(
        component.actions,
        watch(menu_selection, selection_age, equipment)
    ),
    paint: paint!(),
    theme: res!(Theme),
) {
    let rect = paint.rect();
    let frame = cursor_frame(
        state.actor_motion(),
        actions.menu_selection(),
        actions.selection_age,
    );
    let session = matches!(frame.page, Page::Host | Page::Joined | Page::Leaving);
    let celebrate = session
        && (frame.ready || frame.connected)
        && matches!(
            frame.phase,
            Phase::HostReady | Phase::WaitingStart | Phase::NetworkConnected
        );
    let hop = if celebrate {
        motion::hop(
            frame.phase_age.saturating_sub(timing::HOST_HOP_DELAY_MS),
            7.0,
        )
    } else if session {
        0
    } else {
        motion::hop(frame.selection, 4.0)
    };
    let mut painter = Painter {
        theme: &theme,
        emit: |command: DrawCommand<'_>| draw_in_view(paint, command),
        width: rect.w.to_int(),
        height: rect.h.to_int(),
        unit: 1,
    };
    painter.person(
        rect.w.to_int() / 2,
        rect.h.to_int() - 38 + hop,
        if session {
            Character::host(frame)
        } else {
            Character::Host
        },
        if session && frame.host_walking {
            frame.phase_age
        } else if frame.walking {
            frame.selection
        } else {
            0
        },
        if session {
            frame.host_facing_left
        } else {
            frame.selected == Some(0)
        },
    );
    if !session && painter.width >= 30 && painter.height >= 38 {
        let x = painter.width / 2;
        let y = painter.height - 38 + hop;
        if y < 0 {
            return;
        }
        use howff_menu::MenuAction::*;
        if device.low_battery() {
            painter.fill(x - 14, y + 18, 8, 12, SHELL_EDGE);
            painter.fill(x - 12, y + 20, 4, 8, TICKET);
            painter.fill(x - 12, y + 25, 4, 3, CLAY);
        }
        match actions
            .equipment()
            .or_else(|| state.looking().then_some(OpenWifi))
        {
            Some(ShowSaveManager | ShowSaveDetails) => {
                painter.fill(x + 3, y + 19, 11, 11, SHELL_EDGE);
                painter.fill(x + 5, y + 20, 6, 3, TICKET);
                painter.fill(x + 5, y + 26, 7, 3, WARNING);
            }
            Some(ShowGameSettings | ShowTools | ShowControls | ShowDevice) => {
                painter.fill(x + 9, y + 16, 3, 13, SHELL_EDGE);
                painter.fill(x + 6, y + 15, 9, 5, SECONDARY);
                painter.fill(x + 6, y + 12, 3, 4, SECONDARY);
                painter.fill(x + 12, y + 12, 3, 4, SECONDARY);
            }
            Some(Volume | ToggleSound) => {
                painter.fill(x - 8, y, 16, 3, SHELL_EDGE);
                for dx in [-11, 6] {
                    painter.fill(x + dx, y + 2, 4, 10, SHELL_EDGE);
                    painter.fill(x + dx, y + 10, 5, 7, WARNING);
                }
            }
            Some(OpenWifi | ManageNetwork | Multiplayer) => {
                painter.fill(x + 5, y + 10, 9, 6, SHELL_EDGE);
                painter.fill(x + 7, y + 11, 6, 2, WARNING);
                painter.fill(x + 10, y + 17, 3, 8, actor::HOST);
            }
            _ => {}
        }
    }
}

pub(super) fn cursor_frame(mut frame: Frame, selected: Option<usize>, age: u16) -> Frame {
    if let Some(selected) = selected {
        frame.selected = Some(selected);
        frame.selection = age;
        frame.walking = frame.selection < timing::TRAVEL.duration_ms;
    }
    frame
}

#[view(component = SignalSprite, priority = 60)]
pub(super) fn signal_sprite(
    row: model!(component.row, watch(index, strength, available)),
    state: model!(component.state, watch(signal_motion)),
    paint: paint!(),
    theme: res!(Theme),
) {
    let rect = paint.rect();
    draw(
        Kind::Signal {
            index: row.index,
            strength: row.strength,
            available: row.available,
        },
        rect.w.to_int(),
        rect.h.to_int(),
        state.signal_motion(),
        &theme,
        |command| {
            draw_in_view(paint, command);
        },
    );
}

#[view(component = SearchSprite, priority = 60)]
pub(super) fn search_sprite(
    state: model!(component.state, watch(search_motion)),
    paint: paint!(),
    theme: res!(Theme),
) {
    let rect = paint.rect();
    draw(
        Kind::Search,
        rect.w.to_int(),
        rect.h.to_int(),
        state.search_motion(),
        &theme,
        |command| {
            draw_in_view(paint, command);
        },
    );
}

#[view(component = Scenery, priority = 50)]
pub(super) fn scenery(component: component!(), paint: paint!(), theme: res!(Theme)) {
    let rect = paint.rect();
    draw_scenery(
        *component,
        rect.w.to_int(),
        rect.h.to_int(),
        &theme,
        |command| draw_in_view(paint, command),
    );
}

fn draw_in_view(paint: &mut PaintCtx<'_>, mut command: DrawCommand<'_>) {
    let rect = paint.rect();
    let parent = paint
        .transform()
        .compose(&Transform::translate(rect.x, rect.y));
    match &mut command {
        DrawCommand::Fill {
            area,
            transform,
            quad,
            ..
        } => {
            *transform = parent.compose(transform);
            if !matches!(
                transform.classify(),
                mirui::types::TransformClass::Identity | mirui::types::TransformClass::Translate
            ) {
                *quad = Some(transform.apply_rect(*area));
            }
        }
        DrawCommand::FillPath { transform, .. } => {
            *transform = parent.compose(transform);
        }
        _ => unreachable!("Pixel artwork emits fills and contours"),
    }
    paint.draw_clipped(&command, paint.transform().apply_rect_bbox(rect));
}

fn draw_scenery(
    kind: Scenery,
    width: i32,
    height: i32,
    theme: &Theme,
    emit: impl FnMut(DrawCommand<'_>),
) {
    if width <= 0 || height <= 0 {
        return;
    }
    let (mw, mh) = match kind {
        Scenery::Logo => (48, 48),
        Scenery::Landscape | Scenery::Ridge => (112, 40),
        _ => (32, 16),
    };
    let unit = ((mw + width - 1) / width)
        .max((mh + height - 1) / height)
        .max(1);
    Painter {
        theme,
        emit,
        width: width * unit,
        height: height * unit,
        unit,
    }
    .scenery(kind);
}

fn draw(
    kind: Kind,
    width: i32,
    height: i32,
    frame: Frame,
    theme: &Theme,
    emit: impl FnMut(DrawCommand<'_>),
) {
    if width <= 0 || height <= 0 {
        return;
    }
    // Each stage includes the full jump, shadow and particle envelope.
    let (min_width, min_height) = match kind {
        Kind::Choice { .. } => (112, 80),
        Kind::Walker => (112, 38),
        Kind::Session => (160, 60),
        Kind::Search => (112, 42),
        Kind::Signal { .. } => (30, 26),
    };
    let unit = ((min_width + width - 1) / width)
        .max((min_height + height - 1) / height)
        .max(1);
    let (w, h) = (width * unit, height * unit);
    let mut p = Painter {
        theme,
        emit,
        width: w,
        height: h,
        unit,
    };
    match kind {
        Kind::Choice { index, mode } => {
            let age = if frame.selected == Some(index) {
                frame.selection
            } else {
                timing::SETTLED_MS
            };
            let jump = motion::hop(age, 10.0);
            let y = h - 10;
            p.fill(8, y, w - 16, 2, DIVIDER);
            if mode && index == 1 {
                p.fill(w / 2 - 26, y - 45 + jump, 52, 30, FOREGROUND);
                p.fill(w / 2 - 20, y - 39 + jump, 40, 18, BACKGROUND);
                p.fill(w / 2 - 16, y - 14 + jump, 4, 10, ACCENT);
                p.fill(w / 2 - 19, y - 11 + jump, 10, 4, ACCENT);
                p.fill(w / 2 + 12, y - 11 + jump, 5, 5, ACCENT);
            } else if index == 0 && !mode {
                p.tent(w / 2 - 12, y + jump, 2);
                p.flag(w / 2 + 20, y + jump, timing::SETTLED_MS)
            } else {
                p.beacon(
                    w / 2,
                    y - 12 + jump,
                    (age < timing::CHOICE_WAVE_MS).then_some(age),
                );
            }
            p.dust(w / 2, y, age);
        }
        Kind::Walker => {
            let x = stage_position(w, frame.walker);
            if !frame.external_actor {
                p.person(
                    x,
                    h - 38
                        + if frame.selection >= timing::TRAVEL.duration_ms {
                            motion::hop(
                                frame.selection - timing::TRAVEL.duration_ms,
                                (h - 38).min(4) as f32,
                            )
                        } else {
                            0
                        },
                    Character::Host,
                    if frame.walking { frame.selection } else { 0 },
                    frame.selected == Some(0),
                );
            }
            p.dust(
                x,
                h - 4,
                frame.selection.saturating_sub(timing::TRAVEL.duration_ms),
            );
        }
        Kind::Session => {
            p.session(w, h, frame);
        }
        Kind::Search => p.campfire(w / 2, h - 6, frame.wave),
        Kind::Signal {
            index,
            strength,
            available,
        } => {
            for i in 0..4 {
                let age = if let Some(wave) = frame.wave {
                    wave.saturating_sub(i * timing::SIGNAL_STAGGER_MS)
                } else if frame.selected == Some(index) {
                    frame
                        .selection
                        .saturating_sub(i * timing::SIGNAL_STAGGER_MS)
                } else {
                    timing::SETTLED_MS
                };
                let hbar = 6 + i32::from(i) * 4;
                p.fill(
                    i32::from(i) * 7 + 2,
                    h - hbar - 2 + motion::hop(age, 3.0),
                    4,
                    hbar,
                    if available && u16::from(strength) > i * 25 {
                        ACCENT
                    } else {
                        DIVIDER
                    },
                );
            }
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Stage {
    Walker,
    Search,
    Session,
}

#[compose]
pub(super) fn art(state: model!(DisplayState), kind: Stage, height: i32) -> Entity {
    let scenery = if matches!(kind, Stage::Session) {
        Scenery::Landscape
    } else {
        Scenery::Map
    };
    ui! {
        View (
            height: height,
            min_height: 0,
            shrink: 1.0,
            width: Dimension::percent(100),
            clip_children: true
        ) [
            scenery,
            super::deck::ActorAnchor(kind),
        ] {
            match kind {
                Stage::Walker => {
                    View (grow: 1.0, width: Dimension::percent(100)) [
                        WalkerSprite {
                            state: state.clone(),
                        },
                    ]
                }
                Stage::Search => {
                    View (grow: 1.0, width: Dimension::percent(100)) [
                        SearchSprite {
                            state: state.clone(),
                        },
                    ]
                }
                Stage::Session => {
                    View (grow: 1.0, width: Dimension::percent(100)) [
                        SessionSprite {
                            state: state.clone(),
                        },
                    ]
                }
            }
        }
    }
}

#[compose]
pub(super) fn backdrop(kind: Scenery) -> Entity {
    ui! {
        View (
            position: Position::Absolute,
            left: 0,
            top: 0,
            width: Dimension::percent(100),
            height: Dimension::percent(100)
        ) [
            kind,
            super::cache::GpuLayerCache,
            mirui::ui::IgnoreHitTest,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn motion_projections_preserve_every_artwork_command() {
        let theme = crate::theme::Palette::Forest.theme();
        let commands = |kind, frame| {
            let mut commands = Vec::new();
            draw(kind, 320, 160, frame, &theme, |command| {
                commands.push(match command {
                    DrawCommand::Fill {
                        area,
                        color,
                        transform,
                        ..
                    } => format!("{area:?} {color:?} {transform:?}"),
                    DrawCommand::FillPath {
                        path,
                        transform,
                        paint: Paint::Color(color),
                        ..
                    } => format!("{:?} {transform:?} {:?}", path.commands(), color),
                    _ => unreachable!("Artwork emits colored fills"),
                });
            });
            commands
        };
        for phase in [
            Phase::Creating,
            Phase::Checking,
            Phase::HostReady,
            Phase::Starting,
            Phase::Leaving,
            Phase::Failed,
        ] {
            for age in (0..=800).step_by(32) {
                let frame = Frame {
                    phase,
                    phase_age: age,
                    selection: age,
                    selected: Some(1),
                    wave: Some(age),
                    ready: true,
                    connected: true,
                    visitor: true,
                    guest_presence: Fixed::from_ratio(i32::from(age % 256), 255),
                    guest_facing_left: age % 64 == 0,
                    network_only: age % 64 == 0,
                    walking: true,
                    host_walking: true,
                    guest_walking: true,
                    host_presence: Fixed::from_ratio(i32::from(age % 256), 255),
                    host_facing_left: age % 64 != 0,
                    host_ack_age: age,
                    walker: Fixed::HALF,
                    ..Frame::default()
                };
                for (kind, projected) in [
                    (
                        Kind::Choice {
                            index: 0,
                            mode: false,
                        },
                        frame.choice(),
                    ),
                    (
                        Kind::Choice {
                            index: 1,
                            mode: true,
                        },
                        frame.choice(),
                    ),
                    (Kind::Walker, frame.walker()),
                    (Kind::Session, frame.session()),
                    (Kind::Search, frame.search()),
                    (
                        Kind::Signal {
                            index: 1,
                            strength: 75,
                            available: true,
                        },
                        frame.signal(),
                    ),
                ] {
                    assert_eq!(
                        commands(kind, frame),
                        commands(kind, projected),
                        "{kind:?} {phase:?} {age}"
                    );
                }
            }
        }
    }

    fn bounds(command: &DrawCommand<'_>) -> Rect {
        match command {
            DrawCommand::Fill {
                area, transform, ..
            } => transform.apply_rect_bbox(*area),
            DrawCommand::FillPath {
                path, transform, ..
            } => mirui::render::path::bbox_of_cmds_transformed(path.commands(), Some(transform))
                .expect("Artwork contours have bounds"),
            _ => unreachable!("Pixel artwork emits fills and contours"),
        }
    }

    #[test]
    fn scenery_stays_in_bounds_and_character_colors_are_theme_independent() {
        let mut reference = None;
        for palette in crate::theme::Palette::ALL {
            let theme = palette.theme();
            for (token, rgb) in actor::COLORS {
                assert_eq!(
                    theme.resolve(token),
                    Color::rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
                );
            }
            for kind in [
                Scenery::Logo,
                Scenery::Map,
                Scenery::Margins,
                Scenery::Landscape,
                Scenery::Ridge,
            ] {
                for (width, height) in [
                    (1, 1),
                    (30, 26),
                    (42, 42),
                    (120, 24),
                    (240, 80),
                    (592, 68),
                    (640, 480),
                ] {
                    draw_scenery(kind, width, height, &theme, |command| {
                        let rect = bounds(&command);
                        assert!(
                            rect.x >= Fixed::ZERO
                                && rect.y >= Fixed::ZERO
                                && rect.x + rect.w <= Fixed::from_int(width)
                                && rect.y + rect.h <= Fixed::from_int(height)
                        );
                    });
                }
            }
            let mut colors = Vec::new();
            for guest in [false, true] {
                let mut sprite = Vec::new();
                Painter {
                    theme: &theme,
                    emit: |command: DrawCommand<'_>| match command {
                        DrawCommand::Fill { color, .. } => sprite.push(color),
                        _ => unreachable!("Characters use rectangle primitives"),
                    },
                    width: 120,
                    height: 60,
                    unit: 1,
                }
                .person(
                    60,
                    10,
                    if guest {
                        Character::Guest
                    } else {
                        Character::Host
                    },
                    0,
                    false,
                );
                colors.extend(sprite.into_iter().skip(1));
            }
            if let Some(reference) = &reference {
                assert_eq!(&colors, reference);
            } else {
                reference = Some(colors);
            }
        }
    }

    #[test]
    fn motion_envelopes_fit_their_allocated_stages() {
        let kinds = [
            Kind::Choice {
                index: 0,
                mode: false,
            },
            Kind::Choice {
                index: 1,
                mode: false,
            },
            Kind::Choice {
                index: 0,
                mode: true,
            },
            Kind::Choice {
                index: 1,
                mode: true,
            },
            Kind::Walker,
            Kind::Session,
            Kind::Search,
            Kind::Signal {
                index: 0,
                strength: 100,
                available: true,
            },
        ];
        for kind in kinds {
            for (w, h) in [
                (30, 26),
                (120, 24),
                (120, 32),
                (180, 40),
                (240, 64),
                (240, 80),
                (550, 120),
                (720, 200),
            ] {
                for phase in [
                    Phase::Creating,
                    Phase::WaitingPeer,
                    Phase::ApprovalPending,
                    Phase::ApprovalPendingClient,
                    Phase::PeerPreparing,
                    Phase::Connecting,
                    Phase::Checking,
                    Phase::Notifying,
                    Phase::HostReady,
                    Phase::WaitingStart,
                    Phase::NetworkConnected,
                    Phase::NetworkConfirming,
                    Phase::NetworkReconnecting,
                    Phase::Starting,
                    Phase::Leaving,
                    Phase::Closed,
                    Phase::Failed,
                    Phase::RestoreFailed,
                ] {
                    for age in (0..=1200).step_by(16) {
                        for selected in [0, 1] {
                            let frame = Frame {
                                selected: Some(selected),
                                phase,
                                phase_age: age,
                                selection: age,
                                wave: Some(age),
                                ready: true,
                                visitor: true,
                                guest_presence: Fixed::from_ratio(i32::from(age % 256), 255),
                                guest_facing_left: selected == 0,
                                host: Fixed::from_ratio(i32::from(100 + age.min(800) / 2), 1000),
                                guest: Fixed::from_ratio(i32::from(980 - age.min(800)), 1000),
                                walker: if selected == 0 {
                                    anchors::CHOICE_LEFT
                                } else {
                                    anchors::CHOICE_RIGHT
                                },
                                ..Frame::default()
                            };
                            draw(
                                kind,
                                w,
                                h,
                                frame,
                                &crate::theme::Palette::Forest.theme(),
                                |command| {
                                    let rect = bounds(&command);
                                    assert!(
                                        rect.x >= Fixed::ZERO
                                            && rect.y >= Fixed::ZERO
                                            && rect.x + rect.w <= Fixed::from_int(w)
                                            && rect.y + rect.h <= Fixed::from_int(h),
                                        "{kind:?} {phase:?} {age}: {rect:?} outside {w}×{h}"
                                    );
                                },
                            );
                        }
                    }
                }
            }
        }
    }
}

#[component]
pub(super) struct PaletteWave {
    state: model!(crate::settings::Settings),
}

#[compose]
pub(super) fn palette_layer(state: model!(crate::settings::Settings)) -> Entity {
    ui! {
        View (
            position: Position::Absolute,
            left: 0,
            top: 0,
            width: Dimension::percent(100),
            height: Dimension::percent(100),
            visible: ${ state.ripple().is_some() }
        ) [
            PaletteWave {
                state: state.clone(),
            },
            mirui::ui::IgnoreHitTest,
        ]
    }
}

#[view(component=PaletteWave,invalidation=Visual)]
pub(super) fn palette_wave(
    state: model!(component.state, watch(ripple)),
    paint: paint!(),
    theme: res!(Theme),
) {
    let Some((origin, step)) = state.ripple else {
        return;
    };
    let bounds = paint.rect();
    let w = bounds.w.to_int();
    let h = bounds.h.to_int();
    if w <= 0 || h <= 0 {
        return;
    }
    let cell = (h / 24).max(1);
    let cx = origin.x.to_int().clamp(0, w) / cell;
    let cy = origin.y.to_int().clamp(0, h) / cell;
    let reach = cx.max(w / cell - cx) + cy.max(h / cell - cy) + 5;
    let radius = reach * step / 64;
    let color = theme.resolve(ACCENT);
    // Two runs per scanline, independent of horizontal resolution.
    for row in 0..=(h - 1) / cell {
        let dx = radius - (cy - row).abs();
        if dx < 0 {
            continue;
        }
        for (a, b) in [
            (cx - dx, cx - (dx - 2).max(0)),
            (cx + (dx - 2).max(0), cx + dx + 1),
        ] {
            let x = (a * cell).max(0);
            let width = (b * cell).min(w) - x;
            if width > 0 {
                let y = row * cell;
                draw_in_view(
                    paint,
                    DrawCommand::Fill {
                        area: Rect::new(x, y, width, cell.min(h - y)),
                        color,
                        transform: Transform::IDENTITY,
                        quad: None,
                        radius: Fixed::ZERO,
                        opa: 90,
                    },
                );
            }
        }
    }
}
