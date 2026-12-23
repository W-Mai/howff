use crate::render::motion::timing::{INTERACTIVE, SMOOTH};
use mirui::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(super) enum Platform {
    Unknown,
    Favorites,
    Nes,
    Fds,
    Snes,
    Megadrive,
    Mastersystem,
    Segacd,
    Sega32X,
    Pcengine,
    Arcade,
    Neogeo,
    Cps1,
    Cps2,
    Cps3,
    Psx,
    Gb,
    Gbc,
    Gba,
    Psp,
    Gamegear,
    Lynx,
    Wonderswan,
    Ngp,
    Nds,
    Dreamcast,
    N64,
    Saturn,
    Virtualboy,
    Computer,
    Phone,
    Engine,
    Ports,
}
pub(super) fn caption(id: &str, name: &str) -> String {
    let (base, suffix) = name
        .split_once(" · ")
        .map_or((name, None), |(base, suffix)| (base, Some(suffix)));
    let title = match (id, base) {
        ("nes", "NES / FC" | "FC" | "NES") => "Family Computer",
        ("snes", "SFC" | "SNES") => "Super Famicom",
        ("gba", "GBA") => "Game Boy Advance",
        ("gb", "GB") => "Game Boy",
        ("gbc", "GBC") => "Game Boy Color",
        ("megadrive", "MD") => "Mega Drive",
        ("mastersystem", "SMS") => "Master System",
        _ => return name.to_owned(),
    };
    match suffix {
        Some(suffix) => format!("{title} · {suffix}"),
        None => title.to_owned(),
    }
}
impl Platform {
    pub(super) fn stripe(self) -> mirui::prelude::Color {
        use mirui::prelude::Color;
        match self {
            Self::Arcade | Self::Neogeo | Self::Cps1 | Self::Cps2 | Self::Cps3 => {
                Color::rgb(249, 102, 145)
            }
            Self::Gb | Self::Gbc | Self::Gamegear => Color::rgb(239, 191, 92),
            Self::Gba | Self::Nds => Color::rgb(77, 202, 199),
            Self::Psx | Self::Psp => Color::rgb(164, 150, 242),
            _ => Color::rgb(249, 119, 70),
        }
    }
    // Artwork is shared across hardware variants. Keep the system id when
    // choosing the list label so the variants remain distinguishable.
    pub(super) fn list_label(self, id: &str, name: &str) -> Option<&'static str> {
        let stamp = self.stamp();
        match id {
            "arcade" if name == "Arcade" => Some("街机"),
            "wonderswancolor" => Some("WSC"),
            "ngpc" => Some("NGPC"),
            "n64dd" => Some("64DD"),
            "pspminis" => Some("Minis"),
            "pcenginecd" => Some("PCE CD"),
            "neogeocd" => Some("NEO CD"),
            "snesmsu" | "snesmsu1" => Some("SFC CD"),
            "snes-hacks" => Some("SFC 改"),
            "nes" | "psx" | "snes" | "megadrive" | "mastersystem" | "pcengine" | "segacd"
            | "sega32x" | "neogeo" | "wonderswan" | "atarilynx" | "gamegear" | "dreamcast"
            | "saturn" | "virtualboy" => Some(stamp),
            _ if !stamp.is_empty() && stamp.eq_ignore_ascii_case(id) => Some(stamp),
            _ => None,
        }
    }

    pub(super) fn stamp(self) -> &'static str {
        match self {
            Self::Unknown | Self::Favorites => "",
            Self::Nes => "FC",
            Self::Fds => "FDS",
            Self::Snes => "SFC",
            Self::Megadrive => "MD",
            Self::Mastersystem => "SMS",
            Self::Segacd => "MCD",
            Self::Sega32X => "32X",
            Self::Pcengine => "PCE",
            Self::Arcade => "ARC",
            Self::Neogeo => "NEO",
            Self::Cps1 => "CPS1",
            Self::Cps2 => "CPS2",
            Self::Cps3 => "CPS3",
            Self::Psx => "PS",
            Self::Gb => "GB",
            Self::Gbc => "GBC",
            Self::Gba => "GBA",
            Self::Psp => "PSP",
            Self::Gamegear => "GG",
            Self::Lynx => "LYNX",
            Self::Wonderswan => "WS",
            Self::Ngp => "NGP",
            Self::Nds => "NDS",
            Self::Dreamcast => "DC",
            Self::N64 => "N64",
            Self::Saturn => "SS",
            Self::Virtualboy => "VB",
            Self::Computer => "PC",
            Self::Phone => "MOB",
            Self::Engine => "ENG",
            Self::Ports => "PORT",
        }
    }
    pub(super) fn from_id(id: &str) -> Self {
        match id.to_ascii_lowercase().as_str() {
            "favorites" => Self::Favorites,
            "nes" => Self::Nes,
            "fds" => Self::Fds,
            "snes" => Self::Snes,
            "megadrive" => Self::Megadrive,
            "mastersystem" => Self::Mastersystem,
            "segacd" => Self::Segacd,
            "sega32x" => Self::Sega32X,
            "pcengine" => Self::Pcengine,
            "arcade" => Self::Arcade,
            "neogeo" => Self::Neogeo,
            "cps1" => Self::Cps1,
            "cps2" => Self::Cps2,
            "cps3" => Self::Cps3,
            "psx" => Self::Psx,
            "gb" => Self::Gb,
            "gbc" => Self::Gbc,
            "gba" => Self::Gba,
            "psp" | "ppsspp" | "pspminis" => Self::Psp,
            "gamegear" => Self::Gamegear,
            "atarilynx" => Self::Lynx,
            "wonderswan" | "wonderswancolor" => Self::Wonderswan,
            "ngp" | "ngpc" => Self::Ngp,
            "nds" => Self::Nds,
            "dreamcast" => Self::Dreamcast,
            "n64" | "n64dd" => Self::N64,
            "saturn" => Self::Saturn,
            "virtualboy" => Self::Virtualboy,
            "msx" | "msx2" | "dos" | "msdos" | "amiga" | "amstradcpc" | "apple2" | "bbcmicro"
            | "macintosh" | "vmac" | "atari800" | "atarist" | "c64" | "c16" | "c128" | "vic20"
            | "pc98" | "x68000" | "x1" | "zxspectrum" | "zx81" | "ti99" => Self::Computer,
            "j2me" => Self::Phone,
            "openbor" | "easyrpg" | "pymo" | "pico-8" | "tic-80" | "tic80" | "love2d" | "doom"
            | "wolf" | "scummvm" | "onscripter" | "solarus" | "cavestory" => Self::Engine,
            "ports" => Self::Ports,
            "mame" | "mame2003" | "mame2010" | "hbmame" | "fbneo" | "fbn" | "daphne" | "alg"
            | "atomiswave" | "sega atomiswave" | "naomi" => Self::Arcade,
            "famicom" => Self::Nes,
            "sfc" | "sufami" | "satellaview" | "snesmsu" | "snesmsu1" | "snes-hacks" => Self::Snes,
            "pcenginecd" | "turbografx" | "turbografx16" | "turbografxcd" | "supergrafx" => {
                Self::Pcengine
            }
            "genesis" | "megadrivemsu" | "msumd" => Self::Megadrive,
            "neogeocd" => Self::Neogeo,
            "sgb" => Self::Gb,
            "recent" => Self::Favorites,
            _ => Self::Unknown,
        }
    }
}

pub(super) fn glyph(platform: Platform) -> mirui::render::path::Path {
    use Platform::*;
    match platform {
        Nes | Fds | Snes | Megadrive | Mastersystem | Pcengine | N64 => {
            path!(M 4 2 H 12 V 6 H 16 V 14 H 12 V 12 H 4 V 14 H 0 V 6 H 4 Z M 2 8 V 10 H 14 V 8 Z)
        }
        Arcade | Neogeo | Cps1 | Cps2 | Cps3 => {
            path!(M 2 1 H 14 V 7 H 12 V 10 H 14 V 15 H 2 V 10 H 4 V 7 H 2 Z M 4 3 V 5 H 12 V 3 Z M 6 7 V 9 H 10 V 7 Z M 4 11 V 13 H 12 V 11 Z)
        }
        Gba | Psp | Gamegear | Lynx | Wonderswan | Ngp => {
            path!(M 2 4 H 14 V 6 H 16 V 11 H 14 V 13 H 2 V 11 H 0 V 6 H 2 Z M 4 6 V 11 H 12 V 6 Z)
        }
        Gb | Gbc | Virtualboy | Phone | Nds => {
            path!(M 3 0 H 13 V 14 H 11 V 16 H 3 Z M 5 2 V 8 H 11 V 2 Z M 5 10 V 12 H 7 V 10 Z M 9 10 V 12 H 11 V 10 Z)
        }
        Psx | Dreamcast | Saturn | Segacd | Sega32X => {
            path!(M 2 3 H 14 V 5 H 16 V 11 H 14 V 13 H 2 V 11 H 0 V 5 H 2 Z M 4 5 V 11 H 12 V 5 Z M 7 7 H 9 V 9 H 7 Z)
        }
        Favorites => {
            path!(M 4 1 H 12 V 3 H 14 V 5 H 16 V 11 H 14 V 13 H 12 V 15 H 4 V 13 H 2 V 11 H 0 V 5 H 2 V 3 H 4 Z M 7 3 V 9 H 12 V 7 H 9 V 3 Z)
        }
        _ => {
            path!(M 1 2 H 15 V 12 H 10 V 13 H 13 V 15 H 3 V 13 H 6 V 12 H 1 Z M 3 4 V 10 H 13 V 4 Z)
        }
    }
}

#[cfg(test)]
#[test]
fn shared_machine_art_keeps_distinct_platform_labels() {
    for (base, variant) in [
        ("wonderswan", "wonderswancolor"),
        ("ngp", "ngpc"),
        ("psp", "pspminis"),
        ("n64", "n64dd"),
        ("pcengine", "pcenginecd"),
        ("neogeo", "neogeocd"),
        ("snes", "snesmsu"),
    ] {
        let machine = Platform::from_id(base);
        assert_eq!(machine, Platform::from_id(variant));
        assert_ne!(
            machine.list_label(base, base).unwrap(),
            machine.list_label(variant, variant).unwrap()
        );
    }
}

mod vectors;

use mirui::{
    anim::Spring,
    render::{canvas::Paint, command::DrawCommand, raster::FillRule},
    types::Transform,
    ui::view::PaintCtx,
};

const VIEWBOX: i32 = 160;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct MachinePose {
    pub(super) platform: Platform,
    progress: Fixed,
    side: i32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct PreviewFrame {
    pub(super) arriving: Option<MachinePose>,
    pub(super) leaving: Option<MachinePose>,
}

#[derive(Clone, Copy)]
struct Assembly {
    platform: Platform,
    progress: Spring,
    side: i32,
}

impl Assembly {
    fn pose(self) -> MachinePose {
        MachinePose {
            platform: self.platform,
            progress: self.progress.value(),
            side: self.side,
        }
    }
}

#[derive(Default)]
pub(super) struct PreviewMotion {
    arriving: Option<Assembly>,
    leaving: Option<Assembly>,
    index: usize,
}

impl PreviewMotion {
    pub(super) fn select(&mut self, platform: Option<Platform>, index: usize) {
        let side = if index >= self.index { 1 } else { -1 };
        self.index = index;
        if self.arriving.map(|assembly| assembly.platform) == platform {
            return;
        }
        if platform.is_some() && self.leaving.map(|assembly| assembly.platform) == platform {
            std::mem::swap(&mut self.arriving, &mut self.leaving);
            if let Some(assembly) = &mut self.arriving {
                assembly.progress.retarget(Fixed::ONE, Some(SMOOTH));
            }
        } else {
            if let Some(mut old) = self.arriving.take()
                && self
                    .leaving
                    .is_none_or(|leaving| leaving.progress.value() <= old.progress.value())
            {
                if old.progress.is_settled() {
                    old.side = -side;
                }
                self.leaving = Some(old);
            }
            self.arriving = platform.map(|platform| Assembly {
                platform,
                progress: Spring::preset(Fixed::from_ratio(1, 8), Fixed::ONE, SMOOTH),
                side,
            });
        }
        if let Some(leaving) = &mut self.leaving {
            leaving.progress.retarget(Fixed::ZERO, Some(INTERACTIVE));
        }
    }

    pub(super) fn advance(&mut self, delta: u16) {
        if let Some(assembly) = &mut self.arriving {
            assembly.progress.tick(delta);
        }
        if let Some(assembly) = &mut self.leaving {
            assembly.progress.tick(delta);
            if assembly.progress.is_settled() {
                self.leaving = None;
            }
        }
    }

    pub(super) fn frame(&self) -> PreviewFrame {
        PreviewFrame {
            arriving: self.arriving.map(Assembly::pose),
            leaving: self.leaving.map(Assembly::pose),
        }
    }
}

#[component]
struct ConsoleIcon(Platform);

#[component]
pub(super) struct RowConsole {
    pub(super) row: model!(super::rows::Row),
}

#[view(component = RowConsole, invalidation = Visual)]
pub(super) fn row_console(row: model!(component.row, watch(platform)), paint: paint!()) {
    draw_icon(paint, row.platform);
}

#[compose]
pub(super) fn console(platform: Platform) -> Entity {
    ui! {
        View (grow: 1.0, min_height: 0, min_width: 0) [
            ConsoleIcon(platform),
        ]
    }
}

#[view(component = ConsoleIcon, invalidation = Visual)]
pub(super) fn console_icon(icon: component!(), paint: paint!()) {
    draw_icon(paint, icon.0);
}

fn draw_icon(paint: &mut PaintCtx<'_>, platform: Platform) {
    draw_machine(
        paint,
        MachinePose {
            platform,
            progress: Fixed::ONE,
            side: 0,
        },
        false,
    );
}

#[component]
pub(super) struct ConsolePreview {
    pub(super) state: model!(super::state::DisplayState),
}

#[view(component = ConsolePreview, invalidation = Visual)]
pub(super) fn console_preview(
    preview: model!(component.state, watch(platform_preview_frame)),
    paint: paint!(),
) {
    let frame = preview.platform_preview_frame();
    for pose in [frame.leaving, frame.arriving].into_iter().flatten() {
        draw_machine(paint, pose, true);
    }
}

fn draw_machine(paint: &mut PaintCtx<'_>, pose: MachinePose, staged: bool) {
    let rect = paint.rect();
    let stage = if staged {
        if pose.platform == Platform::Nes {
            rect.w.min(rect.h * 4 / 3)
        } else {
            rect.w.min(rect.h * 5 / 4) * 9 / 10
        }
    } else {
        rect.w.min(rect.h)
    };
    let overall = pose.progress.clamp(Fixed::ZERO, Fixed::ONE);
    let distance = Fixed::ONE - overall;
    let size = stage * (Fixed::ONE - distance / 6);
    let group_offset = if staged {
        distance * (pose.side * 58)
    } else {
        Fixed::ZERO
    };
    let transform = paint
        .transform()
        .compose(&Transform::translate(
            rect.x + (rect.w - size) / 2 + group_offset * stage / VIEWBOX,
            rect.y + (rect.h - size) / 2,
        ))
        .compose(&Transform::scale(size / VIEWBOX, size / VIEWBOX));
    for (index, part) in vectors::machine(pose.platform).iter().enumerate() {
        // The chassis leads. Small parts move across its direction of travel
        // so each reads as a piece rather than a copy of the whole machine.
        let delay = Fixed::from_ratio(index.min(5) as i32, 18);
        let progress = ((overall - delay) / (Fixed::ONE - delay)).clamp(Fixed::ZERO, Fixed::ONE);
        if progress == Fixed::ZERO {
            continue;
        }
        let offset = Fixed::ONE - progress;
        let (x, y) = match index {
            0 => (0, 14),
            1 => (-8, -25),
            _ if index % 2 == 0 => (-23, -38),
            _ => (29, 29),
        };
        use Platform::*;
        // Hinges and display rows are in the same units as the machine paths.
        let hinge = |y: i32| {
            Transform::translate(Fixed::ZERO, offset * y)
                .compose(&Transform::scale(Fixed::ONE, progress))
        };
        let part_pose = match (pose.platform, index) {
            (Gb | Gbc, 4) => hinge(24),
            (Gba, 5) => hinge(46),
            (Psp, 2) => hinge(50),
            (Psx, 3 | 4) => hinge(33),
            (Arcade, 4) => hinge(34),
            (Arcade, 1) => Transform::translate(offset * 46, Fixed::ZERO)
                .compose(&Transform::scale(progress, Fixed::ONE)),
            (Arcade, 8 | 9) => Transform::translate(Fixed::from_int(54), Fixed::from_int(81))
                .compose(&Transform::rotate_deg(offset * 52 * pose.side))
                .compose(&Transform::translate(
                    Fixed::from_int(-54),
                    Fixed::from_int(-81),
                )),
            (Gba, 11) => Transform::translate(offset * (-19), offset * 10),
            (Gba, 12) => Transform::translate(offset * 19, offset * 10),
            (Gba, 6 | 7) | (Psp, 3) => Transform::translate(offset * (-34), Fixed::ZERO),
            (Gba, 8 | 9) | (Psp, 4) => Transform::translate(offset * 34, Fixed::ZERO),
            _ => Transform::translate(offset * x * pose.side, offset * y),
        };
        let position = transform.compose(&part_pose);
        paint.draw(&DrawCommand::FillPath {
            path: &part.path,
            transform: position,
            paint: &Paint::Color(part.color.into()),
            opa: ((progress * 3).min(Fixed::ONE) * 255).round().to_int() as u8,
            fill_rule: FillRule::EvenOdd,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reversing_machine_assembly_preserves_the_displayed_poses() {
        let mut preview = PreviewMotion::default();
        preview.select(Some(Platform::Nes), 0);
        for _ in 0..25 {
            preview.advance(16);
        }
        preview.select(Some(Platform::Snes), 1);
        preview.advance(64);
        let before = preview.frame();
        preview.select(Some(Platform::Nes), 0);
        assert_eq!(before.arriving, preview.frame().leaving);
        assert_eq!(before.leaving, preview.frame().arriving);
        for _ in 0..64 {
            preview.advance(16);
        }
        assert!(preview.frame().leaving.is_none());
        assert_eq!(preview.frame().arriving.unwrap().progress, Fixed::ONE);
    }
}
