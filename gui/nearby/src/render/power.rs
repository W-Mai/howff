use super::{style::*, widgets::text_block};
use crate::launcher::power::{Phase, Power, PowerHandle};
use mirui::prelude::*;
use mirui::render::{command::DrawCommand, path::Path, raster::FillRule, scene::Paint};
use mirui::types::{Point, Transform};
use mirui::ui::widgets::TextAlign::Center;

const BLACK: Color = Color::rgb(12, 13, 15);
const LIP: Color = Color::rgb(202, 131, 86);
const OUTER_LIP: Color = Color::rgb(89, 62, 52);
const PIXEL: i32 = 4;
const EDGE_PROFILE: [i32; 14] = [0, 0, 1, -1, 1, 1, -2, 0, 2, 0, -1, -1, 1, 0];
const CELL_COUNT: u8 = 6;
const CELL_COLOR: Color = Color::rgb(168, 196, 121);
const CELL_SHADE: Color = Color::rgb(112, 134, 84);
const CELL_EMPTY: Color = Color::rgb(61, 65, 49);
const CHARGE_LIGHT: Color = Color::rgb(244, 201, 130);
const CHARGE_INK: Color = Color::rgb(250, 229, 179);
const CHARGE_SHELL: Color = Color::rgb(85, 82, 67);
const CHARGE_INTERIOR: Color = Color::rgb(37, 38, 30);
const LOCK_FACE: Color = Color::rgb(20, 21, 23);
const LOCK_INK: Color = Color::rgb(238, 234, 225);
const LOCK_ACCENT: Color = Color::rgb(255, 156, 120);
const LOCK_EDGE: Color = Color::rgb(105, 101, 95);
const LOCK_TRACK: Color = Color::rgb(41, 42, 43);

pub(super) struct Runtime(pub PowerHandle);

#[compose]
pub(super) fn layer(state: model!(Power), metrics: Metrics) -> Entity {
    let left = state.clone();
    let right = state.clone();
    let aperture = state.clone();
    let charging = state.clone();
    ui! {
        View (
            position: Position::Absolute,
            top: 0,
            left: 0,
            width: Dimension::percent(100),
            height: Dimension::percent(100),
            container: true
        ) [
            mirui::ui::IgnoreHitTest,
        ] {
            if ${ state.left().is_some() && state.phase() == Phase::Awake } {
                meter (left, metrics, false)
            }
            if ${ state.right().is_some() && state.phase() == Phase::Awake } {
                meter (right, metrics, true)
            }
            if ${
                matches!(
                    state.phase(), Phase::Closing | Phase::Off | Phase::Suspended | Phase::Opening
                )
            } {
                View (
                    position: Position::Absolute,
                    left: 0,
                    top: 0,
                    width: Dimension::percent(100),
                    height: Dimension::percent(100)
                ) [
                    Aperture { state: aperture },
                ]
            }
            if ${ state.phase() == Phase::Charging } {
                charging_screen (charging)
            }
            if ${ matches!(state.phase(), Phase::Unlocking | Phase::Unlocked | Phase::Unlatched) } {
                challenge (state)
            }
        }
    }
}

#[component]
struct Aperture {
    state: model!(Power),
}

#[derive(Clone, Copy)]
struct Opening {
    columns: i32,
    rows: i32,
    radius: i32,
}

impl Opening {
    fn span(self, row: i32, rim: i32) -> (i32, i32) {
        let depth = (2 * row + 1 - self.rows).abs();
        let radius = (self.radius + rim) * 2;
        let variation = EDGE_PROFILE[row as usize % EDGE_PROFILE.len()] * self.radius.min(8) / 8;
        let half = (radius * radius - depth * depth).max(0).isqrt() * 145 / 200;
        let half = if half == 0 {
            0
        } else {
            (half + variation).max(0)
        };
        let middle = self.columns / 2 + variation / 2;
        ((middle - half).max(0), (middle + half).min(self.columns))
    }

    fn trace(self, path: &mut Path, rim: i32) {
        let Some(first) = (0..self.rows).find(|row| {
            let (left, right) = self.span(*row, rim);
            left < right
        }) else {
            return;
        };
        let last = (first..self.rows)
            .rfind(|row| {
                let (left, right) = self.span(*row, rim);
                left < right
            })
            .unwrap_or(first);
        let point = |x, y| Point::new(Fixed::from_int(x), Fixed::from_int(y));
        let (mut left, _) = self.span(first, rim);
        path.move_to(point(left, first));
        for row in first + 1..=last {
            let next = self.span(row, rim).0;
            if next != left {
                path.line_to(point(left, row)).line_to(point(next, row));
                left = next;
            }
        }
        let mut right = self.span(last, rim).1;
        path.line_to(point(left, last + 1))
            .line_to(point(right, last + 1));
        for row in (first..last).rev() {
            let next = self.span(row, rim).1;
            if next != right {
                path.line_to(point(right, row + 1))
                    .line_to(point(next, row + 1));
                right = next;
            }
        }
        path.line_to(point(right, first)).close();
    }
}

#[view(component = Aperture, invalidation = Visual)]
pub(super) fn aperture(state: model!(component.state, watch(closure)), paint: paint!()) {
    let closure = state.closure;
    let bounds = paint.rect();
    if closure == Fixed::ZERO || bounds.w <= Fixed::ZERO || bounds.h <= Fixed::ZERO {
        return;
    }
    let columns = (bounds.w.to_int() / PIXEL).max(1);
    let rows = (bounds.h.to_int() / PIXEL).max(1);
    let half_width = columns * 100 / 290;
    let extent = (half_width * half_width + rows * rows / 4).isqrt() + 15;
    let radius = ((Fixed::ONE - closure) * extent).to_int();
    let shape = Opening {
        columns,
        rows,
        radius,
    };
    let transform = paint
        .transform()
        .compose(&Transform::translate(bounds.x, bounds.y))
        .compose(&Transform::scale(bounds.w / columns, bounds.h / rows));
    let mut draw = |path: &Path, color: Color| {
        paint.draw(&DrawCommand::FillPath {
            path,
            paint: &Paint::Color(color.into()),
            transform,
            opa: 255,
            fill_rule: FillRule::EvenOdd,
        })
    };
    let mut background = Path::rect(
        Fixed::ZERO,
        Fixed::ZERO,
        Fixed::from_int(columns),
        Fixed::from_int(rows),
    );
    if radius > 0 {
        shape.trace(&mut background, 2);
    }
    draw(&background, BLACK);
    if radius > 0 {
        for (rim, color) in [(2, OUTER_LIP), (1, LIP)] {
            let mut edge = Path::new();
            shape.trace(&mut edge, rim);
            shape.trace(&mut edge, rim - 1);
            draw(&edge, color);
        }
    }
}

#[compose]
fn charging_screen(state: model!(Power)) -> Entity {
    ui! {
        Column (
            id: "charging-standby",
            position: Position::Absolute,
            left: 0,
            top: 0,
            width: Dimension::percent(100),
            height: Dimension::percent(100),
            bg_color: BLACK,
            align: AlignItems::Center,
            justify: JustifyContent::Center,
            row_gap: 14
        ) {
            View (width: 172, height: 64, shrink: 0.0, container: true) {
                View (
                    width: 132,
                    height: 56,
                    position: Position::Absolute,
                    left: 8,
                    top: 4,
                    bg_color: CHARGE_SHELL
                )
                Row (
                    width: 148,
                    height: 48,
                    position: Position::Absolute,
                    top: 8,
                    left: 0,
                    align: AlignItems::Center
                ) {
                    Row (
                        width: 140,
                        height: 48,
                        shrink: 0.0,
                        bg_color: CHARGE_SHELL,
                        justify: JustifyContent::Center,
                        align: AlignItems::Center,
                        column_gap: 4
                    ) {
                        walk 0..CELL_COUNT with index {
                            charge_cell (state, index)
                        }
                    }
                    View (width: 8, height: 22, shrink: 0.0, bg_color: CHARGE_LIGHT)
                }
                View (
                    width: 124,
                    height: 2,
                    position: Position::Absolute,
                    left: 8,
                    top: 4,
                    bg_color: CHARGE_LIGHT
                )
                Image (
                    width: 25,
                    height: 25,
                    position: Position::Absolute,
                    left: 148,
                    top: 19,
                    color: CHARGE_INK,
                    viewbox: 16,
                    src: super::device_status::PLUG_GLYPH,
                    transform: ${ Transform::translate(Fixed::from_int(state.charging().connector), Fixed::ZERO) }
                )
            }
            Text (
                text: ${ state.charging().percent.map_or_else(|| "—".into(), |value| format!("{value}%")) },
                font: TITLE_FONT,
                font_size: TITLE_SIZE,
                text_color: CHARGE_INK,
                height: 32,
                width: 172,
                paragraph: super::widgets::paragraph(Center, 1)
            ) [
                FONT_PAINT,
            ]
        }
    }
}

#[compose]
fn charge_cell(state: model!(Power), index: u8) -> Entity {
    ui! {
        Column (
            width: 18,
            height: 34,
            shrink: 0.0,
            justify: JustifyContent::FlexEnd,
            bg_color: ${ cell_color(state.charging(), index) }
        ) {
            View (width: 18, height: 4, bg_color: CHARGE_INTERIOR)
            View (
                width: 18,
                height: 3,
                bg_color: ${ if cell_filled(state.charging(), index) { CELL_SHADE } else { CHARGE_INTERIOR } }
            )
        }
    }
}

fn cell_filled(frame: crate::launcher::power::Charging, index: u8) -> bool {
    let filled = match frame.percent {
        Some(100) => CELL_COUNT,
        Some(percent) if percent > 0 => ((u16::from(percent) * u16::from(CELL_COUNT) + 50) / 100)
            .clamp(1, u16::from(CELL_COUNT - 1)) as u8,
        _ => 0,
    };
    index < filled
}

fn cell_color(frame: crate::launcher::power::Charging, index: u8) -> Color {
    if !cell_filled(frame, index) {
        CELL_EMPTY
    } else if frame.segment == Some(index) {
        CHARGE_INK
    } else {
        CELL_COLOR
    }
}

#[compose]
fn lock_glyph(state: model!(Power)) -> Entity {
    // Transforms rotate around the image center. The hinge is at the right leg.
    let hinge_x = Fixed::from_int(6);
    let hinge_y = Fixed::from_int(-1);
    ui! {
        View (width: 27, height: 27, shrink: 0.0, container: true) {
            Image (
                src: path!(M 8 2 H 16 V 4 H 18 V 11 H 16 V 5 H 14 V 4 H 10 V 5 H 8 V 11 H 6 V 4 H 8 Z),
                position: Position::Absolute,
                left: 0,
                top: 0,
                width: 27,
                height: 27,
                color: LOCK_ACCENT,
                viewbox: 24,
                transform: ${
                    Transform::translate(hinge_x, hinge_y)
                        .compose(&Transform::rotate_deg(state.latch() * 28))
                        .compose(&Transform::translate(-hinge_x, -hinge_y))
                }
            )
            Image (
                src: path!(M 3 10 H 21 V 22 H 3 Z M 11 14 V 18 H 13 V 14 Z),
                position: Position::Absolute,
                left: 0,
                top: 0,
                width: 27,
                height: 27,
                color: LOCK_ACCENT,
                viewbox: 24
            )
        }
    }
}

#[compose]
fn challenge(state: model!(Power)) -> Entity {
    ui! {
        Column (
            position: Position::Absolute,
            left: 0,
            top: 0,
            width: Dimension::percent(100),
            height: Dimension::percent(100),
            align: AlignItems::Center,
            justify: JustifyContent::Center,
            row_gap: 12,
            bg_color: LOCK_FACE,
            container: true
        ) {
            lock_glyph (state)
            Text (
                "连按同一键三次",
                width: Dimension::percent(100),
                height: 28,
                font: TITLE_FONT,
                font_size: 21,
                text_color: LOCK_INK,
                paragraph: super::widgets::paragraph(Center, 1)
            ) [
                FONT_PAINT,
            ]
            Text (
                text: ${ if state.key().is_empty() { "—".into() } else { state.key() } },
                min_width: 38,
                width: Dimension::Content,
                height: 35,
                padding: Padding {
                    left: 7.into(),
                    right: 7.into(),
                    ..Default::default()
                },
                bg_color: LOCK_TRACK,
                border_width: 1,
                border_color: LOCK_EDGE,
                font: TITLE_FONT,
                font_size: 19,
                text_color: LOCK_INK,
                paragraph: super::widgets::paragraph(Center, 1)
            ) [
                FONT_PAINT,
            ]
            Row (
                width: Dimension::percent(100),
                height: 8,
                justify: JustifyContent::Center,
                column_gap: 5
            ) {
                walk 0_u8..3 with index {
                    View (
                        width: 26,
                        height: 8,
                        border_width: 1,
                        bg_color: ${ if index < state.taps() { LOCK_ACCENT } else { LOCK_TRACK } },
                        border_color: ${ if index < state.taps() { LOCK_ACCENT } else { LOCK_EDGE } },
                        transform: ${
                            if index + 1 == state.taps() {
                                Transform::scale(Fixed::ONE, state.pip())
                            } else {
                                Transform::IDENTITY
                            }
                        }
                    )
                }
            }
        }
    }
}

fn reading(state: &PowerHandle, volume: bool) -> Option<crate::launcher::power::Meter> {
    if volume { state.right() } else { state.left() }
}

#[compose]
fn meter(state: model!(Power), metrics: Metrics, volume: bool) -> Entity {
    let position = state.clone();
    let fill = state.clone();
    let number = state.clone();
    let badge = state.clone();
    let inset = metrics.gap;
    ui! {
        Column (
            position: Position::Absolute,
            left: if volume { Dimension::percent(100) } else { inset.into() },
            top: Dimension::percent(50),
            width: 54,
            height: 132,
            align: AlignItems::Center,
            justify: JustifyContent::Center,
            row_gap: 5,
            bg_color: BACKGROUND,
            border_width: 1,
            border_color: DIVIDER,
            transform: ${
                Transform::translate(
                    (Fixed::ONE - reading(&position, volume).map_or(Fixed::ZERO, |m| m.position))
                        * if volume { 66 } else { -66 }
                        - if volume { Fixed::from_int(54 + inset) } else { Fixed::ZERO },
                    Fixed::from_int(-66),
                )
            }
        ) {
            if volume {
                Row (height: 19, column_gap: 2) {
                    Image (
                        src: path!(M 1 5 H 4 L 9 1 V 15 L 4 11 H 1 Z),
                        width: 17,
                        height: 17,
                        color: FOREGROUND,
                        viewbox: 16
                    )
                    if ${ reading(&badge, volume).is_some_and(|m| m.level.muted || m.level.value == Some(0)) } {
                        Image (
                            src: path!(
                                M 1 3 L 3 1 L 8 6 L 13 1 L 15 3 L 10 8 L 15 13 L 13 15 L 8 10 L 3 15 L 1 13 L 6 8
                                Z
                            ),
                            width: 9,
                            height: 9,
                            color: ACCENT,
                            viewbox: 16
                        )
                    }
                }
            } else {
                Image (
                    src: path!(
                        M 7 0 H 9 V 3 H 7 Z M 7 13 H 9 V 16 H 7 Z M 0 7 H 3 V 9 H 0 Z M 13 7 H 16 V 9 H
                        13 Z M 5 5 H 11 V 11 H 5 Z
                    ),
                    width: 19,
                    height: 19,
                    color: FOREGROUND,
                    viewbox: 16
                )
            }
            Column (width: 10, height: 69, bg_color: PANEL, justify: JustifyContent::FlexEnd) {
                View (
                    width: 10,
                    height: ${ Dimension::Percent(reading(&fill, volume).map_or(Fixed::ZERO, |m| m.fill) * 100) },
                    bg_color: ACCENT
                )
            }
            text_block (
                ${
                    reading(&number, volume)
                        .and_then(|m| m.level.value)
                        .map_or_else(String::new, |value| value.to_string())
                },
                FOREGROUND,
                TITLE_SIZE,
                Center,
                0,
                1
            )
        }
    }
}
