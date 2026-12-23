use super::{Palette, Panorama, Settings, Shelf};
use mirui::ui::view::PaintCtx;
use mirui::{
    prelude::*,
    render::{command::DrawCommand, raster::FillRule, scene::Paint},
    types::Transform,
};

// Quantized sprite frames share the shelf clock and the cartridge glint.
// In between these events the scenery has no timer of its own.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Atmosphere {
    travel: Option<u8>,
    glint: Option<u8>,
}

impl Atmosphere {
    pub(crate) fn at_rest(self) -> bool {
        self.travel.is_none()
    }
    pub(crate) fn sample(elapsed: Option<u64>, glint: Option<u8>) -> Self {
        const FRAME_MS: u64 = 60;
        const FRAMES: u64 = 16;
        let travel = elapsed
            .map(|ms| ms / FRAME_MS)
            .filter(|frame| *frame < FRAMES)
            .map(|frame| frame as u8);
        Self { travel, glint }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Accent {
    Sky,
    Lake,
    Camp,
    Lookout,
}

#[component]
pub(super) struct Detail {
    pub grid: model!(Shelf),
    pub settings: model!(Settings),
    pub accent: Accent,
}

pub(in crate::render) const LIGHT: Color = Color::rgb(255, 232, 164);
const EMBER: Color = Color::rgb(255, 119, 63);
const FOAM: Color = Color::rgb(255, 250, 220);
const INK: Color = Color::rgb(39, 31, 48);
static SPARK: Path = path!(M 2 0 H 3 V 2 H 5 V 3 H 3 V 5 H 2 V 3 H 0 V 2 H 2 Z);
static PIXEL: Path = path!(M 0 0 H 2 V 2 H 0 Z);

#[view(component=Detail,invalidation=Visual)]
pub(crate) fn scenic_detail(
    detail: component!(),
    grid: model!(component.grid, watch(atmosphere)),
    settings: model!(component.settings, watch(palette)),
    paint: paint!(),
) {
    draw_accent(
        paint,
        paint.rect(),
        detail.accent,
        settings.palette,
        grid.atmosphere,
    );
}

// Room and card accents ride the existing interaction clock. No idle timer
// or independent model subscriptions are required for the shoreline.
pub(crate) fn shoreline_details(
    paint: &mut PaintCtx<'_>,
    palette: Palette,
    view: Panorama,
    age: u16,
) {
    let rect = paint.rect();
    if rect.h < Fixed::from_int(102) || rect.w < Fixed::from_int(152) {
        return;
    }
    let frame = age.min(super::super::motion::timing::SETTLED_MS) * 16
        / super::super::motion::timing::SETTLED_MS;
    let beat = (frame < 16).then_some(frame as u8);
    let motion = Atmosphere {
        travel: beat,
        glint: beat,
    };
    let mut place = |kind, x: i32, y: i32, width: i32| {
        let w = Fixed::from_int(width).min(rect.w / 3);
        let h = match kind {
            Accent::Sky => w * 44 / 144,
            _ => w * 26 / 72,
        };
        let area = Rect::new(
            rect.x + rect.w * x / 100 - w / 2,
            rect.y + rect.h * y / 100 - h / 2,
            w,
            h,
        );
        draw_accent(paint, area, kind, palette, motion);
    };
    if view != Panorama::East {
        place(
            Accent::Sky,
            if view == Panorama::Room { 29 } else { 52 },
            12,
            118,
        );
        if view == Panorama::Room || rect.h >= Fixed::from_int(174) {
            place(
                Accent::Lake,
                if view == Panorama::Room { 36 } else { 69 },
                48,
                52,
            );
        }
    }
    if rect.h >= Fixed::from_int(140) {
        match view {
            Panorama::West => place(Accent::Lookout, 18, 85, 62),
            Panorama::East => place(Accent::Camp, 82, 85, 62),
            Panorama::Room => {
                place(Accent::Lookout, 10, 85, 54);
                place(Accent::Camp, 90, 85, 54);
            }
        }
    }
}

fn draw_accent(
    paint: &mut PaintCtx<'_>,
    rect: Rect,
    accent: Accent,
    palette: Palette,
    motion: Atmosphere,
) {
    let (w, h) = match accent {
        Accent::Sky => (144, 44),
        _ => (72, 26),
    };
    let frame = paint
        .transform()
        .compose(&Transform::translate(rect.x, rect.y))
        .compose(&Transform::scale(rect.w / w, rect.h / h));
    let mut draw = |path: &Path, x: i32, y: i32, color: Color, opa: u8| {
        if opa == 0 {
            return;
        }
        paint.draw(&DrawCommand::FillPath {
            path,
            transform: frame.compose(&Transform::translate(
                Fixed::from_int(x),
                Fixed::from_int(y),
            )),
            paint: &Paint::Color(color.into()),
            opa,
            fill_rule: FillRule::NonZero,
        });
    };
    let step = i32::from(motion.travel.or(motion.glint).unwrap_or_default()).min(15);
    match accent {
        Accent::Sky => sky(&mut draw, palette, motion),
        Accent::Lake => boat(&mut draw, palette, step),
        Accent::Camp | Accent::Lookout => woods(&mut draw, palette, step, accent),
    }
}

type Sprite<'a> = dyn FnMut(&Path, i32, i32, Color, u8) + 'a;

fn sky(draw: &mut Sprite<'_>, palette: Palette, motion: Atmosphere) {
    let t = i32::from(motion.travel.unwrap_or_default());
    let light = motion
        .glint
        .map_or(0, |frame| 6u8.saturating_sub(frame.abs_diff(6)) * 2);
    match palette {
        Palette::Night => {
            static TRAIL: Path = path!(M 0 9 H 5 V 8 H 9 V 7 H 13 V 6 H 17 V 5 H 21 V 4 H 25 V 3 H 29 V 2 H 33 V 1 H 37 V 0 H 41 V 1 H 38 V 2 H 34 V 3 H 30 V 4 H 26 V 5 H 22 V 6 H 18 V 7 H 14 V 8 H 10 V 9 H 6 V 10 H 0 Z);
            for (x, y) in [(13, 14), (42, 5), (116, 34), (131, 6)] {
                draw(&PIXEL, x, y, LIGHT, 120 + light * 10);
                if light > 0 {
                    draw(&SPARK, x - 1, y - 1, FOAM, light * 20);
                }
            }
            if motion.travel.is_some() {
                let x = 94 - 6 * t;
                let y = 9 + 2 * t;
                let fade = ((15 - t).min(t).min(3) * 85) as u8;
                draw(&TRAIL, x + 2, y - 8, Color::rgb(123, 192, 255), fade);
                draw(&TRAIL, x + 8, y - 8, FOAM, fade / 2);
                draw(&SPARK, x, y, FOAM, fade);
                draw(&PIXEL, x + 14, y + 2, LIGHT, fade);
                draw(&PIXEL, x + 22, y - 7, LIGHT, fade / 2);
            }
        }
        Palette::Sunset => {
            static SHADE: Path = path!(M 2 0 H 8 V 2 H 10 V 8 H 8 V 12 H 2 V 8 H 0 V 2 H 2 Z);
            static FLAME: Path = path!(M 3 2 H 7 V 8 H 6 V 10 H 4 V 8 H 3 Z);
            for (x, y) in [(56, 20), (76, 29)] {
                let lift = t.min(16 - t);
                draw(&SHADE, x + lift / 2, y - lift, EMBER, 255);
                draw(&FLAME, x + lift / 2, y - lift, LIGHT, 215 + light * 3);
                draw(&PIXEL, x + 4 + lift / 2, y + 12 - lift, INK, 255);
            }
        }
        Palette::Forest => {
            static HULL: Path =
                path!(M 0 1 H 4 V 5 H 9 V 1 H 19 V 4 H 22 V 8 H 6 V 7 H 2 V 5 H 0 Z);
            static WINGS: Path = path!(M 6 0 H 21 V 2 H 6 Z M 8 8 H 20 V 10 H 8 Z);
            static PROP: Path = path!(M 0 0 H 2 V 10 H 0 Z);
            let x = 54 + t.min(16 - t);
            let y = 11 - t.min(16 - t) / 2;
            draw(&HULL, x, y, Color::rgb(176, 66, 47), 255);
            draw(&WINGS, x, y, INK, 255);
            draw(
                &PROP,
                x + 22,
                y,
                INK,
                if (t + i32::from(motion.glint.unwrap_or_default())) % 2 == 0 {
                    180
                } else {
                    60
                },
            );
            for i in 1..=5 {
                let age = (i * 3 + t) % 16;
                draw(
                    &PIXEL,
                    x - age * 2 - 3,
                    y + 5 + age / 5,
                    FOAM,
                    (16 - age) as u8 * 15,
                );
            }
        }
    }
}

fn boat(draw: &mut Sprite<'_>, palette: Palette, t: i32) {
    static HULL: Path = path!(M 0 14 H 24 V 16 H 21 V 18 H 4 V 16 H 1 Z M 11 14 V 0 H 12 V 14 Z);
    static SAIL: Path = path!(M 10 0 V 11 H 0 V 9 H 2 V 7 H 4 V 5 H 6 V 3 H 8 V 0 Z);
    static WAKE: Path = path!(M 0 0 H 14 V 1 H 0 Z M 10 3 H 18 V 4 H 10 Z M 28 1 H 38 V 2 H 28 Z);
    let bob = i32::from((3..8).contains(&t));
    let glow = match palette {
        Palette::Forest => EMBER,
        Palette::Sunset => LIGHT,
        Palette::Night => FOAM,
    };
    draw(&HULL, 23, 1 - bob, INK, 255);
    draw(&SAIL, 23, 3 - bob, glow, 245);
    draw(&PIXEL, 35, 2 - bob, EMBER, 255);
    draw(&PIXEL, 39, 12 - bob, LIGHT, 255);
    draw(&WAKE, 16 - t, 19, glow, 225 - (t * 13) as u8);
    draw(&WAKE, 16 + (16 - t), 19, glow, (t * 13) as u8);
}

fn woods(draw: &mut Sprite<'_>, palette: Palette, t: i32, accent: Accent) {
    static PINE: Path = path!(M 6 0 H 8 V 4 H 10 V 8 H 12 V 11 H 10 V 13 H 12 V 15 H 14 V 18 H 8 V 21 H 6 V 18 H 0 V 15 H 2 V 13 H 4 V 11 H 2 V 8 H 4 V 4 H 6 Z);
    static TOWER: Path = path!(M 0 6 H 3 V 3 H 7 V 0 H 11 V 3 H 15 V 6 H 18 V 8 H 16 V 12 H 14 V 22 H 11 V 15 H 7 V 22 H 4 V 12 H 2 V 8 H 0 Z);
    static WINDOW: Path = path!(M 4 8 H 8 V 11 H 4 Z M 10 8 H 14 V 11 H 10 Z);
    let pine = match palette {
        Palette::Forest => Color::rgb(85, 70, 78),
        Palette::Night => Color::rgb(8, 15, 32),
        Palette::Sunset => INK,
    };
    if matches!(accent, Accent::Lookout) {
        draw(&PINE, 4, 2, pine, 255);
        draw(&PINE, 14, 5, pine, 255);
        draw(&TOWER, 32, 0, pine, 255);
        draw(&WINDOW, 32, 0, LIGHT, 150 + ((t % 8) * 14) as u8);
        draw(&PINE, 52, 3, pine, 255);
        return;
    }
    draw(&PINE, 7, 1, pine, 255);
    draw(&PINE, 58, 3, pine, 255);
    static TENT: Path =
        path!(M 0 9 H 3 V 6 H 6 V 3 H 10 V 0 H 14 V 3 H 17 V 6 H 20 V 9 H 23 V 12 H 0 Z);
    static DOOR: Path = path!(M 0 7 V 5 H 2 V 2 H 4 V 0 H 6 V 3 H 8 V 7 Z);
    let roof = match palette {
        Palette::Forest => INK,
        Palette::Night => Color::rgb(100, 132, 164),
        Palette::Sunset => Color::rgb(175, 83, 67),
    };
    draw(&TENT, 21, 9, roof, 255);
    draw(&DOOR, 26, 14, LIGHT, 255);
    draw(&SPARK, 48, 16 - (t % 3), EMBER, 255);
    draw(&PIXEL, 49, 17, LIGHT, 255);
    for (x, y) in [(46, 3), (55, 8), (61, 13)] {
        let rise = (y + t) % 16;
        draw(
            &PIXEL,
            x + rise / 3,
            16 - rise,
            LIGHT,
            (16 - rise) as u8 * 14,
        );
    }
}
