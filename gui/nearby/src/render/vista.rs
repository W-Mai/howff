mod details;
use super::shelf::Shelf;
use crate::{settings::Settings, theme::Palette};
use details::{Accent, Detail};
pub(super) use details::{Atmosphere, LIGHT, scenic_detail, shoreline_details};
use mirui::{
    core::resource::{
        FormatMatch, LoadContext, LoadError, LoadInput, Loader, ProbeLoader, ResourceManager,
    },
    prelude::*,
    render::texture::{ColorFormat, Texture, TextureMeta},
    types::Transform,
};

use std::task::Poll;

// Each plane keeps its original vertical registration. A transparent
// gutter around the painted rows accommodates bilinear sampling at the edge.
#[derive(Clone, Copy)]
struct Plane {
    key: &'static str,
    top: i32,
    height: i32,
}

const WIDTH: u16 = 432;
const HEIGHT: u16 = 300;
const PLANES: [Plane; 3] = [
    Plane {
        key: "sky",
        top: 0,
        height: 100,
    },
    Plane {
        key: "far",
        top: 2,
        height: 65,
    },
    Plane {
        key: "near",
        top: 51,
        height: 49,
    },
];

impl Plane {
    fn rows(self) -> std::ops::Range<usize> {
        let start = self.top as usize * HEIGHT as usize / 100;
        start..start + self.height as usize * HEIGHT as usize / 100
    }
}

fn token(palette: Palette, plane: &str) -> String {
    format!("howff/vista/{}/{plane}", palette.id())
}

const SCENES: [(Palette, [&[u8]; 3]); 3] = [
    (
        Palette::Forest,
        [
            include_bytes!("../../assets/vista-0-sky.png"),
            include_bytes!("../../assets/vista-0-far.png"),
            include_bytes!("../../assets/vista-0-near.png"),
        ],
    ),
    (
        Palette::Night,
        [
            include_bytes!("../../assets/vista-1-sky.png"),
            include_bytes!("../../assets/vista-1-far.png"),
            include_bytes!("../../assets/vista-1-near.png"),
        ],
    ),
    (
        Palette::Sunset,
        [
            include_bytes!("../../assets/vista-2-sky.png"),
            include_bytes!("../../assets/vista-2-far.png"),
            include_bytes!("../../assets/vista-2-near.png"),
        ],
    ),
];

// Theme changes and cover loads can evict any plane. Tokens must remain
// resolvable for the lifetime of the image manager.
struct Scenery;

pub(super) const PHOTO_SHADE: &str = "howff/vista/print/shade";

enum Asset {
    Caption,
    Horizon(Palette),
    Layer(Plane, &'static [u8]),
}

impl Asset {
    fn parse(key: &str) -> Result<Self, LoadError> {
        if key == PHOTO_SHADE {
            return Ok(Self::Caption);
        }
        let (theme, name) = key
            .strip_prefix("howff/vista/")
            .and_then(|s| s.split_once('/'))
            .ok_or(LoadError::NotMine)?;
        let &(palette, layers) = SCENES
            .iter()
            .find(|(palette, _)| palette.id() == theme)
            .ok_or(LoadError::NotMine)?;
        if name == "horizon" {
            return Ok(Self::Horizon(palette));
        }
        let index = PLANES
            .iter()
            .position(|plane| plane.key == name)
            .ok_or(LoadError::NotMine)?;
        Ok(Self::Layer(PLANES[index], layers[index]))
    }

    fn meta(&self) -> TextureMeta {
        let (width, height) = match self {
            Self::Caption | Self::Horizon(_) => (1, 64),
            Self::Layer(plane, _) => (WIDTH, plane.rows().len() as u16),
        };
        TextureMeta {
            width,
            height,
            format: ColorFormat::RGBA8888,
        }
    }

    fn load(self) -> Result<Texture<'static>, LoadError> {
        let meta = self.meta();
        let pixels = match self {
            Self::Caption => (0..meta.height)
                .flat_map(|i| [11, 12, 29, ((i * 248) / (meta.height - 1)) as u8])
                .collect(),
            Self::Horizon(palette) => {
                let surface = palette.theme().resolve(super::style::BACKGROUND);
                (0..meta.height)
                    .flat_map(|i| {
                        [
                            surface.r,
                            surface.g,
                            surface.b,
                            (255 * i / (meta.height - 1)) as u8,
                        ]
                    })
                    .collect()
            }
            Self::Layer(plane, data) => {
                let mut reader = png::Decoder::new(std::io::Cursor::new(data))
                    .read_info()
                    .map_err(|_| LoadError::Failed("invalid scenery header"))?;
                let mut bytes = vec![0; reader.output_buffer_size()];
                let frame = reader
                    .next_frame(&mut bytes)
                    .map_err(|_| LoadError::Failed("invalid scenery data"))?;
                if frame.width != u32::from(WIDTH)
                    || frame.height != u32::from(HEIGHT)
                    || frame.line_size != usize::from(WIDTH) * 4
                {
                    return Err(LoadError::Failed("invalid scenery dimensions"));
                }
                let rows = plane.rows();
                if rows.len() == usize::from(HEIGHT) {
                    bytes
                } else {
                    bytes[rows.start * frame.line_size..rows.end * frame.line_size].to_vec()
                }
            }
        };
        Texture::from_vec(pixels, meta.width, meta.height, meta.format)
            .map(super::artwork::cache_texture)
            .map_err(|_| LoadError::Failed("invalid scenery texture"))
    }
}

impl Loader<Texture<'static>> for Scenery {
    type State = ();

    fn recognize(&self, input: LoadInput<'_>) -> FormatMatch {
        match input {
            LoadInput::Token(key) if key.starts_with("howff/vista/") => FormatMatch::Match,
            _ => FormatMatch::NoMatch,
        }
    }

    fn poll_load(
        &self,
        _: &mut (),
        cx: &mut LoadContext<'_>,
    ) -> Poll<Result<Texture<'static>, LoadError>> {
        Poll::Ready(Asset::parse(cx.token())?.load())
    }
}

impl ProbeLoader<Texture<'static>> for Scenery {
    fn poll_probe(
        &self,
        _: &mut (),
        cx: &mut LoadContext<'_>,
    ) -> Poll<Result<TextureMeta, LoadError>> {
        Poll::Ready(Ok(Asset::parse(cx.token())?.meta()))
    }
}

pub(super) fn register(images: &ResourceManager<Texture<'static>>) {
    images.add_probed_loader(Scenery);
}

#[compose]
pub(super) fn horizon(settings: model!(Settings), deck: model!(super::deck::Deck)) -> Entity {
    ui! {
        Column (
            position: Position::Absolute,
            top: 0,
            left: 0,
            width: Dimension::percent(100),
            height: Dimension::percent(100),
            visible: ${ deck.expansion() > Fixed::ZERO },
            transform: ${ Transform::translate(Fixed::ZERO, deck.height() * (Fixed::ONE - deck.expansion())) }
        ) [
            mirui::ui::IgnoreHitTest,
        ] {
            View (height: Dimension::percent(12))
            Image (
                src: ${ token(settings.palette(), "horizon") },
                width: Dimension::percent(100),
                height: Dimension::percent(14)
            )
            View (grow: 1.0, bg_color: super::style::BACKGROUND)
        }
    }
}

// The two cards share one horizon. Keep a narrow gap between their crops
// so the sun, its reflection and the hill line stay in register.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[component]
pub(super) enum Panorama {
    West,
    East,
    Room,
}

impl Panorama {
    pub(super) fn card(index: usize) -> Self {
        if index == 0 { Self::West } else { Self::East }
    }
}

#[compose]
fn plane_image(settings: model!(Settings), key: &'static str, top: i32, height: i32) -> Entity {
    ui! {
        Image (
            position: Position::Absolute,
            top: Dimension::percent(top),
            left: 0,
            width: Dimension::percent(100),
            height: Dimension::percent(height),
            src: ${ token(settings.palette(), key) }
        )
    }
}

#[compose]
pub(super) fn lakeside(view: Panorama) -> Entity {
    // Retained launcher pages have independent displays but share one palette.
    let settings = res!(super::state::DisplayRuntime).with(|runtime| runtime.state.settings());
    let sky = settings.clone();
    let (left, width) = match view {
        Panorama::West => (0, 204),
        Panorama::East => (-104, 204),
        Panorama::Room => (0, 100),
    };
    ui! {
        View (
            position: Position::Absolute,
            left: 0,
            top: 0,
            width: Dimension::percent(100),
            height: Dimension::percent(100),
            container: true,
            clip_children: true,
            bg_color: super::style::SKY
        ) [
            view,
            mirui::ui::IgnoreHitTest,
        ] {
            // The shelf keeps an empty band behind the cartridges. Crop that
            // band out here to leave space for the shoreline and the actors.
            View (
                position: Position::Absolute,
                top: 0,
                left: Dimension::percent(left),
                width: Dimension::percent(width),
                height: Dimension::percent(100)
            ) {
                // Reflection gaps show sky, not the solid part of the ridge.
                View (
                    position: Position::Absolute,
                    top: 0,
                    left: 0,
                    width: Dimension::percent(100),
                    height: Dimension::percent(41),
                    clip_children: true
                ) {
                    Image (
                        position: Position::Absolute,
                        top: 0,
                        left: 0,
                        width: Dimension::percent(100),
                        height: @(width as w, height as h) { (w * i32::from(HEIGHT) / i32::from(WIDTH)).max(h * 2) },
                        src: ${ token(sky.palette(), SKY.key) }
                    )
                    plane_image (settings.clone(), RIDGE.key, 14, 315)
                }
                View (
                    position: Position::Absolute,
                    top: Dimension::percent(40),
                    left: 0,
                    width: Dimension::percent(100),
                    height: Dimension::percent(30),
                    clip_children: true
                ) {
                    plane_image (settings.clone(), SKY.key, -133, 367)
                    plane_image (settings.clone(), RIDGE.key, -210, 310)
                }
                plane_image (settings.clone(), BANK.key, 48, 52)
            }
            Image (
                position: Position::Absolute,
                left: 0,
                width: Dimension::percent(100),
                top: @(height as h) { (h * 65 / 100).min(h - Fixed::from_int(64)).max(Fixed::ZERO) },
                height: @(height as h) { (h * 35 / 100).max(Fixed::from_int(64)).min(h) },
                src: ${ token(settings.palette(), "horizon") }
            )
        }
    }
}

// Keep the list viewport unchanged. Only vacant rows can expose the bank.
#[compose]
pub(super) fn shoreline() -> Entity {
    let settings = res!(super::state::DisplayRuntime).with(|runtime| runtime.state.settings());
    ui! {
        View (
            position: Position::Absolute,
            top: Dimension::percent(58),
            left: 0,
            width: Dimension::percent(100),
            height: Dimension::percent(42),
            clip_children: true
        ) [
            mirui::ui::IgnoreHitTest,
        ] {
            lakeside (Panorama::Room)
            Image (
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::percent(100),
                height: Dimension::percent(86),
                transform: Transform::rotate_deg(180.into()),
                src: ${ token(settings.palette(), "horizon") }
            )
        }
    }
}

// Quantize both sides together so the opaque sky stays on the pixel grid during parallax.
fn overscan(width: Fixed) -> Fixed {
    (width / 25).round()
}

// Slice each plane in its own coordinate space. Static spans share the
// original texture and stay outside the damage of a horizontal shift.
#[derive(Clone, Copy)]
struct Band {
    plane: Plane,
    top: i32,
    end: i32,
    moving: bool,
    inset: i32,
}

const SKY: Plane = PLANES[0];
const RIDGE: Plane = PLANES[1];
const BANK: Plane = PLANES[2];
const BANDS: [Band; 7] = [
    Band::fixed(SKY),
    // Summit margins are transparent. The middle of the ridge is uniform.
    Band::moving(2, 9, 18),
    Band::moving(9, 19, 0),
    Band {
        top: 19,
        end: 45,
        ..Band::fixed(RIDGE)
    },
    Band::moving(45, 63, 0),
    // The opaque bank covers both ends of the reflection.
    Band::moving(63, 67, 30),
    Band::fixed(BANK),
];

impl Band {
    const fn moving(top: i32, end: i32, inset: i32) -> Self {
        Self {
            plane: RIDGE,
            top,
            end,
            inset,
            moving: true,
        }
    }

    const fn fixed(plane: Plane) -> Self {
        Self {
            plane,
            top: plane.top,
            end: plane.top + plane.height,
            moving: false,
            inset: 0,
        }
    }
    fn height(self) -> i32 {
        self.end - self.top
    }
    #[cfg(test)]
    fn contains(self, line: usize) -> bool {
        let percent = line as i32 * 100 / i32::from(HEIGHT);
        (self.top..self.end).contains(&percent)
    }
    fn width(self) -> i32 {
        100 - 2 * self.inset
    }

    // Restore the viewport origin in the narrower clip's coordinate space.
    fn origin(self) -> Dimension {
        Dimension::Percent(Fixed::from_ratio(-100 * self.inset, self.width()))
    }

    fn local(self, percent: i32) -> Dimension {
        Dimension::Percent(Fixed::from_ratio(percent * 100, self.height()))
    }
}

#[compose]
fn strip(settings: model!(Settings), grid: model!(Shelf), band: Band) -> Entity {
    ui! {
        View (
            position: Position::Absolute,
            clip_children: true,
            left: Dimension::percent(band.inset),
            width: Dimension::percent(band.width()),
            top: Dimension::percent(band.top),
            height: Dimension::percent(band.height())
        ) {
            View (
                position: Position::Absolute,
                left: band.origin(),
                width: @(width as w) { w },
                height: Dimension::percent(100)
            ) {
                Image (
                    src: ${ token(settings.palette(), band.plane.key) },
                    position: Position::Absolute,
                    top: band.local(band.plane.top - band.top),
                    height: band.local(band.plane.height),
                    left: @(width as w) { -overscan(w) },
                    width: @(width as w) { w + overscan(w) * 2 },
                    transform: ${
                        if band.moving {
                            Transform::translate(grid.pan(), Fixed::ZERO)
                        } else {
                            Transform::IDENTITY
                        }
                    }
                )
            }
        }
    }
}

#[compose]
fn accent(settings: model!(Settings), grid: model!(Shelf), kind: Accent) -> Entity {
    let (left, top, width, height, depth) = match kind {
        Accent::Sky => (26, 0, 25, 10, 1),
        Accent::Lake => (33, 49, 12, 6, 3),
        Accent::Lookout => (16, 85, 12, 6, 2),
        Accent::Camp => (70, 85, 12, 6, 2),
    };
    ui! {
        View (
            position: Position::Absolute,
            clip_children: true,
            left: Dimension::percent(left),
            top: Dimension::percent(top),
            width: Dimension::percent(width),
            height: Dimension::percent(height),
            transform: ${ Transform::translate(grid.pan() * depth, Fixed::ZERO) }
        ) [
            Detail {
                grid: grid.clone(),
                settings,
                accent: kind,
            },
        ]
    }
}

#[compose]
pub(super) fn landscape(settings: model!(Settings), grid: model!(Shelf)) -> Entity {
    ui! {
        View (
            position: Position::Absolute,
            top: 0,
            left: 0,
            width: Dimension::percent(100),
            height: Dimension::percent(100),
            container: true,
            clip_children: true
        ) [
            mirui::ui::IgnoreHitTest,
        ] {
            walk 0usize..BANDS.len() with i {
                strip (settings, grid, BANDS[i])
            }
            accent (settings, grid, Accent::Sky)
            accent (settings, grid, Accent::Lake)
            accent (settings, grid, Accent::Lookout)
            accent (settings, grid, Accent::Camp)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_theme_reloads_after_texture_and_probe_eviction() {
        use mirui::core::cache::MaxSize;
        let fallback = Texture::owned(1, 1, ColorFormat::RGBA8888).unwrap();
        let images = ResourceManager::new(MaxSize::Count(1), fallback).with_probes(
            MaxSize::Count(1),
            TextureMeta {
                width: 1,
                height: 1,
                format: ColorFormat::RGBA8888,
            },
        );
        register(&images);
        for palette in Palette::ALL
            .into_iter()
            .cycle()
            .take(Palette::ALL.len() * 3)
        {
            for key in PLANES.map(|plane| plane.key).into_iter().chain(["horizon"]) {
                let key = token(palette, key);
                let expected = Asset::parse(&key).unwrap().meta();
                let probe = images.probe(&key).unwrap();
                let texture = images.resolve(&key);
                assert_eq!(
                    (probe.width, probe.height),
                    (expected.width, expected.height)
                );
                assert_eq!(
                    (texture.width(), texture.height()),
                    (expected.width, expected.height)
                );
                assert!(!images.is_failed(&key));
            }
        }
    }

    #[test]
    fn scenery_bands_tile_each_plane_without_gaps() {
        for plane in PLANES {
            let mut cursor = plane.top;
            for band in BANDS.iter().filter(|band| band.plane.key == plane.key) {
                assert_eq!(band.top, cursor);
                assert!(band.height() > 0);
                cursor = band.end;
            }
            assert_eq!(cursor, plane.top + plane.height);
        }
    }

    #[test]
    fn scenery_bounds_include_every_visible_pixel_for_all_palettes() {
        for (_, layers) in SCENES {
            for (plane, data) in PLANES.into_iter().zip(layers) {
                let mut reader = png::Decoder::new(std::io::Cursor::new(data))
                    .read_info()
                    .unwrap();
                let mut pixels = vec![0; reader.output_buffer_size()];
                let frame = reader.next_frame(&mut pixels).unwrap();
                assert_eq!((frame.width, frame.height), (WIDTH.into(), HEIGHT.into()));
                assert_eq!(frame.color_type, png::ColorType::Rgba);
                for (line, bytes) in pixels.chunks_exact(frame.line_size).enumerate() {
                    if plane.key == RIDGE.key
                        && BANDS.iter().any(|band| {
                            band.plane.key == RIDGE.key && !band.moving && band.contains(line)
                        })
                    {
                        assert!(bytes.chunks_exact(4).all(|pixel| pixel == &bytes[..4]));
                    }
                    // Reserve an extra sampling row and horizontal overscan
                    // so a changed theme cannot expose a clipped edge.
                    for band in BANDS.iter().filter(|band| band.inset > 0) {
                        let rows = usize::from(HEIGHT) / 100;
                        let start = band.top as usize * rows;
                        let end = band.end as usize * rows;
                        if !(start - 1..=end).contains(&line) {
                            continue;
                        }
                        let alpha = if end <= BANK.rows().start {
                            if plane.key != RIDGE.key {
                                continue;
                            }
                            0
                        } else {
                            if plane.key != BANK.key {
                                continue;
                            }
                            255
                        };
                        let margin = (band.inset as usize + 5) * usize::from(WIDTH) / 100;
                        let pixels = bytes.chunks_exact(4);
                        assert!(
                            pixels
                                .clone()
                                .take(margin)
                                .chain(pixels.rev().take(margin))
                                .all(|p| p[3] == alpha),
                            "{} row {line}",
                            plane.key
                        );
                    }
                    if !plane.rows().contains(&line) {
                        assert!(
                            bytes.chunks_exact(4).all(|pixel| pixel[3] == 0),
                            "{} row {line}",
                            plane.key
                        );
                    }
                }
            }
        }
    }
}
