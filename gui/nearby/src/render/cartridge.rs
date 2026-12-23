use mirui::anim::{Spring, SpringConfig};
use mirui::prelude::*;
use mirui::render::command::DrawCommand;
use mirui::types::{Transform, TransformClass};

use super::{
    artwork::photograph,
    library::{
        cartridge_content, cartridge_frame, cartridge_source, departing_cartridge_content,
        library_icon,
    },
    reading::cartridge_title,
    shelf::{CARD_INSET, LABEL_HEIGHT, WINDOW_BUDGET},
    style::*,
};
use mirui::ui::{Prop, theme::ThemedColor};

const ARRIVAL_DELAY_MS: u64 = 86;
const PULL_OUT: SpringConfig = SpringConfig {
    duration_ms: 375,
    bounce: Fixed::from_ratio(1, 8),
};
const PUSH_IN: SpringConfig = SpringConfig {
    duration_ms: 305,
    bounce: Fixed::from_ratio(1, 20),
};
const REFLECTION_PERIOD_MS: u64 = 3800;
const REFLECTION_START_MS: u64 = 800;
const REFLECTION_DURATION_MS: u64 = 640;
const CONTACT_HEIGHT: i32 = SHELL_FOOT_INSET + SHELL_LIFT;
pub(super) const CONTACT_COUNT: usize = 12;
const FRAME_GAP: i32 = 3;
const SHELL_LIFT_ROOM: i32 = 7;
const SHELL_LIFT: i32 = 4;
const TINY_SHELL_LIFT: i32 = 3;
const SHELL_SIDE_CLEARANCE: i32 = 2;
const ENGRAVING_WIDTH: i32 = 50;
const ENGRAVING_HEIGHT: i32 = 8;
const ENGRAVING_TOP: i32 = 1;
const ENGRAVING_CUT: i32 = 5;
const ENGRAVING_HIGHLIGHT: i32 = 12;
const SHELL_FOOT_INSET: i32 = 2;

pub(super) struct SlotLayout {
    pub frame_height: i32,
    shell: Rect,
}

impl SlotLayout {
    pub fn new(plan: super::shelf::Plan, stroke: i32) -> Self {
        let frame_height = plan.card_height - super::shelf::SHADOW;
        let inset = stroke + FRAME_GAP;
        let shell_left = stroke + SHELL_SIDE_CLEARANCE;
        let shell_top = inset + SHELL_LIFT_ROOM;
        let contacts_floor = frame_height - inset;
        Self {
            frame_height,
            shell: Rect::new(
                shell_left,
                shell_top,
                (plan.card_width - 2 * shell_left).max(0),
                (contacts_floor - SHELL_FOOT_INSET - shell_top).max(0),
            ),
        }
    }

    pub fn shell_rect(&self) -> Rect {
        self.shell
    }
}

#[component]
#[derive(Clone, Copy)]
pub(super) enum Shell {
    Grid,
    Rack,
}

fn molded(paint: &mut mirui::ui::view::PaintCtx<'_>) {
    use mirui::render::{raster::FillRule, scene::Paint};
    static SHELL: Path = path!(M 10 0 H 290 V 10 H 300 V 249 H 291 V 258 H 9 V 249 H 0 V 10 H 10 Z);
    static SHADE: Path = path!(M 292 10 H 300 V 249 H 291 V 258 H 9 V 249 H 292 Z);
    static RIM: Path =
        path!(M 10 0 H 290 V 4 H 14 V 13 H 5 V 249 H 0 V 10 H 10 Z M 9 249 H 291 V 252 H 9 Z);
    static GRILLE: Path = path!(
        M 33 11 H 116 V 14 H 33 Z M 33 17 H 116 V 20 H 33 Z M 33 23 H 116 V 26 H 33 Z
        M 184 11 H 267 V 14 H 184 Z M 184 17 H 267 V 20 H 184 Z M 184 23 H 267 V 26 H 184 Z
        M 105 235 H 110 V 244 H 105 Z M 112 235 H 117 V 244 H 112 Z
        M 119 235 H 124 V 244 H 119 Z M 126 235 H 131 V 244 H 126 Z
        M 169 235 H 174 V 244 H 169 Z M 176 235 H 181 V 244 H 176 Z
        M 183 235 H 188 V 244 H 183 Z M 190 235 H 195 V 244 H 190 Z
        M 141 235 H 159 L 150 245 Z
        M 135 23 V 20 H 138 V 17 H 141 V 14 H 144 V 17 H 147 V 20 H 150 V 23 H 145 L 142 19 L 140 23 Z
        M 153 14 H 155 V 18 H 158 V 14 H 160 V 23 H 158 V 20 H 155 V 23 H 153 Z
        M 162 14 H 168 V 16 H 164 V 18 H 167 V 20 H 164 V 23 H 162 Z
        M 17 15 H 19 V 13 H 25 V 15 H 27 V 22 H 25 V 24 H 19 V 22 H 17 Z
        M 273 15 H 275 V 13 H 281 V 15 H 283 V 22 H 281 V 24 H 275 V 22 H 273 Z
    );
    static SLOTS: Path = path!(M 18 20 L 24 14 L 26 16 L 20 22 Z M 274 20 L 280 14 L 282 16 L 276 22 Z
        M 42 258 H 254 V 266 H 42 Z);
    static PINS: Path = path!(
        M 45 258 H 56 V 266 H 45 Z M 58 258 H 69 V 266 H 58 Z M 71 258 H 82 V 266 H 71 Z M 84 258 H 95 V 266 H 84 Z
        M 97 258 H 108 V 266 H 97 Z M 110 258 H 121 V 266 H 110 Z M 123 258 H 134 V 266 H 123 Z M 136 258 H 147 V 266 H 136 Z
        M 149 258 H 160 V 266 H 149 Z M 162 258 H 173 V 266 H 162 Z M 175 258 H 186 V 266 H 175 Z M 188 258 H 199 V 266 H 188 Z
        M 201 258 H 212 V 266 H 201 Z M 214 258 H 225 V 266 H 214 Z M 227 258 H 238 V 266 H 227 Z M 240 258 H 251 V 266 H 240 Z
    );
    static RAILS: Path = path!(
        M 8 33 H 10 V 228 H 8 Z M 290 33 H 292 V 228 H 290 Z
        M 14 56 H 20 V 58 H 14 Z M 14 62 H 20 V 64 H 14 Z M 14 68 H 20 V 70 H 14 Z
        M 280 56 H 286 V 58 H 280 Z M 280 62 H 286 V 64 H 280 Z M 280 68 H 286 V 70 H 280 Z
        M 14 193 H 20 V 195 H 14 Z M 14 199 H 20 V 201 H 14 Z M 14 205 H 20 V 207 H 14 Z
        M 280 193 H 286 V 195 H 280 Z M 280 199 H 286 V 201 H 280 Z M 280 205 H 286 V 207 H 280 Z
    );
    let rect = paint.rect();
    let transform = paint
        .transform()
        .compose(&Transform::translate(rect.x, rect.y))
        .compose(&Transform::scale(rect.w / 300, rect.h / 266));
    let light = Color::rgb(255, 251, 237);
    for (path, color, offset) in [
        (&SHELL, Color::rgb(219, 216, 208), 0),
        (&SHADE, Color::rgb(117, 117, 129), 0),
        (&RIM, light, 0),
        (&RAILS, light, 2),
        (&RAILS, Color::rgb(164, 160, 154), 0),
        (&GRILLE, light, 2),
        (&GRILLE, Color::rgb(118, 119, 130), 0),
        (&SLOTS, Color::rgb(53, 46, 50), 0),
        (&PINS, Color::rgb(251, 196, 100), 0),
    ] {
        paint.draw(&DrawCommand::FillPath {
            path,
            transform: transform
                .compose(&Transform::translate(Fixed::ZERO, Fixed::from_int(offset))),
            paint: &Paint::Color(color.into()),
            opa: 255,
            fill_rule: FillRule::NonZero,
        });
    }
}

#[view(component=Shell,priority=60,invalidation=Visual)]
pub(super) fn housing(shell: component!(), paint: paint!(), theme: res!(mirui::ui::theme::Theme)) {
    if matches!(shell, Shell::Rack) {
        return molded(paint);
    }
    use mirui::render::{raster::FillRule, scene::Paint};
    static SEAM: Path = path!(M 0 5 L 5 0 H 139 L 144 5 V 108 L 136 116 H 8 L 0 108 Z);
    static LIP: Path = path!(M 0 5 L 5 0 H 139 L 144 5 V 106 L 136 114 H 8 L 0 106 Z);
    static BODY: Path = path!(M 1 5 L 6 0 H 138 L 143 5 V 105 L 136 112 H 8 L 1 105 Z);
    static BEVEL: Path = path!(M 1 5 L 6 0 H 138 L 143 5 V 7 L 138 2 H 6 L 2 6 V 104 L 1 103 Z);
    static WELLS: Path = path!(M 0 32 L 5 37 V 64 L 0 69 Z M 144 32 L 139 37 V 64 L 144 69 Z);
    let rect = paint.rect();
    let transform = paint
        .transform()
        .compose(&Transform::translate(rect.x, rect.y))
        .compose(&Transform::scale(rect.w / 144, rect.h / 116));
    for (path, token) in [
        (&SEAM, CARTRIDGE_RECESS),
        (&LIP, TICKET),
        (&BODY, CARTRIDGE_BODY),
        (&BEVEL, CARTRIDGE_RIM),
        (&WELLS, CARTRIDGE_RECESS),
    ] {
        paint.draw(&DrawCommand::FillPath {
            path,
            transform,
            paint: &Paint::Color(theme.resolve(token).into()),
            opa: 255,
            fill_rule: FillRule::NonZero,
        });
    }
}

#[component]
pub(super) struct Seat {
    pub grid: model!(super::shelf::Shelf),
    pub row: model!(super::rows::Row),
    pub stroke: i32,
}

#[view(component = Seat, priority = 50, invalidation = Visual)]
pub(super) fn seat(
    seat: component!(),
    grid: model!(component.grid, watch(plan)),
    row: model!(component.row, watch(pose)),
    theme: res!(mirui::ui::theme::Theme),
    paint: paint!(),
) {
    let layout = SlotLayout::new(grid.plan, seat.stroke);
    let pose = row.pose;
    let shell = layout.shell_rect();
    let rect = paint.rect();
    let transform = paint.transform();
    let complex = !matches!(
        transform.classify(),
        TransformClass::Identity | TransformClass::Translate
    );

    let mut fill = |area: Rect, color, radius| {
        paint.draw(&DrawCommand::Fill {
            area,
            transform,
            quad: complex.then(|| transform.apply_rect(area)),
            color,
            radius,
            opa: 255,
        });
    };
    let clearance = pose.clearance();
    let shadow = Rect::new(
        rect.x + shell.x + Fixed::from_int(7) - clearance * 2,
        rect.y + shell.y + shell.h - Fixed::ONE,
        (shell.w - Fixed::from_int(14) + clearance * 4).max(Fixed::ZERO),
        Fixed::from_int(3) + clearance * 3,
    );
    fill(shadow, theme.resolve(CARTRIDGE_PENUMBRA), 2.into());
    fill(
        Rect::new(
            shadow.x + Fixed::from_int(3),
            shadow.y + Fixed::ONE,
            (shadow.w - Fixed::from_int(6)).max(Fixed::ZERO),
            2,
        ),
        theme.resolve(CARTRIDGE_SHADOW),
        Fixed::ONE,
    );
}

#[derive(Clone, Copy)]
enum Edge {
    Plate,
    Contacts,
}

#[derive(Clone)]
#[component]
struct Hardware {
    edge: Edge,
    grid: model!(super::shelf::Shelf),
    row: model!(super::rows::Row),
    small: bool,
}

#[view(component = Hardware, invalidation = Visual)]
pub(super) fn hardware(
    contact: component!(),
    grid: model!(component.grid, watch(plan)),
    row: model!(component.row, watch(pose)),
    theme: res!(mirui::ui::theme::Theme),
    paint: paint!(),
) {
    let pose = row.pose;
    if matches!(contact.edge, Edge::Plate) {
        plate(paint, &theme, pose, pose.engraving_rise(contact.small));
        return;
    }
    let height = pose.exposed_contacts(contact.small);
    contacts(
        paint,
        &theme,
        pose,
        height,
        Fixed::from_int(grid.plan.card_width),
    );
}

#[component]
struct CapturedContacts(Pose, bool);

#[view(component=CapturedContacts,invalidation=Visual)]
pub(super) fn captured_contacts(
    part: component!(),
    theme: res!(mirui::ui::theme::Theme),
    paint: paint!(),
) {
    let width = paint.rect().w;
    contacts(
        paint,
        &theme,
        part.0,
        part.0.exposed_contacts(part.1),
        width,
    );
}

fn contacts(
    paint: &mut mirui::ui::view::PaintCtx<'_>,
    theme: &mirui::ui::theme::Theme,
    pose: Pose,
    height: Fixed,
    width: Fixed,
) {
    const GAP: Fixed = Fixed::from_int(2);
    const COUNT: i32 = CONTACT_COUNT as i32;
    let shell = paint.rect();
    let width = width * 64 / 100;
    let area = Rect::new(shell.x + (shell.w - width) / 2, shell.y, width, height);
    let metal_width = area.w - GAP * (COUNT - 1);
    if height <= Fixed::ZERO || metal_width <= Fixed::ZERO {
        return;
    }

    let transform = paint.transform();
    let complex = !matches!(
        transform.classify(),
        TransformClass::Identity | TransformClass::Translate
    );
    let mut fill = |area: Rect, color| {
        paint.draw(&DrawCommand::Fill {
            area,
            transform,
            quad: complex.then(|| transform.apply_rect(area)),
            color,
            radius: Fixed::ZERO,
            opa: 255,
        });
    };
    fill(area, theme.resolve(CARTRIDGE_RECESS));
    for index in 0..COUNT {
        let start = metal_width * index / COUNT;
        let end = metal_width * (index + 1) / COUNT;
        let color = if pose.reflection() == Some(index as u8) {
            CARTRIDGE_REFLECTION
        } else {
            CARTRIDGE_BRASS
        };
        fill(
            Rect::new(area.x + start + GAP * index, area.y, end - start, height),
            color,
        );
    }
}

#[derive(Clone)]
pub(super) struct Label {
    title: Prop<String>,
    paper: Prop<Fixed>,
    scroll: Prop<bool>,
    ink: Prop<ThemedColor>,
}

impl Label {
    pub fn new(
        row: super::rows::RowHandle,
        state: super::state::DisplayHandle,
        departing: bool,
    ) -> Self {
        let title = row.clone();
        let paper = row.clone();
        let ink = row.clone();
        Self {
            title: Prop::new(move || title.label(true)),
            paper: Prop::new(move || paper.pose().paper()),
            scroll: Prop::new(move || {
                !departing && !row.directory() && state.selected() == Some(row.index())
            }),
            ink: Prop::new(move || {
                ThemedColor::from(if ink.available() {
                    TICKET_TEXT
                } else {
                    DIVIDER
                })
            }),
        }
    }

    pub fn captured(title: String, paper: Fixed) -> Self {
        Self {
            title: title.into(),
            paper: paper.into(),
            scroll: false.into(),
            ink: ThemedColor::from(TICKET_TEXT).into(),
        }
    }
}

pub(super) enum CartridgeFace {
    Live(
        super::state::DisplayHandle,
        super::rows::RowHandle,
        mirui::core::model::ModelItemId,
    ),
    Departing(super::state::DisplayHandle, super::rows::RowHandle),
    Flip,
    Jacket,
}

fn visibility(face: &CartridgeFace, card: super::material::CardFaceHandle) -> Prop<bool> {
    if let CartridgeFace::Live(_, row, _) = face {
        let row = row.clone();
        Prop::new(move || {
            card.flight()
                .and_then(|flight| flight.shelf_index)
                .is_none_or(|index| index != row.index())
        })
    } else {
        true.into()
    }
}

#[compose]
pub(super) fn rack_front(
    bounds: model!(super::artwork::CoverBounds),
    platform: prop!(super::consoles::Platform),
    face: CartridgeFace,
    directory: prop!(bool),
    metrics: Metrics,
    label: Label,
) -> Entity {
    let visible = visibility(
        &face,
        res!(super::state::DisplayRuntime).with(|r| r.card_face.clone()),
    );
    let tag = directory.clone();
    let favorite = directory.clone();
    let stamp = platform.clone();
    let compact = metrics.compact;
    let inset = Dimension::percent(8);
    let edge = Dimension::percent(13);
    let gap = if compact { 2 } else { 3 };
    let title = label.title;
    let scroll = label.scroll;
    let ink = ThemedColor::from(CARTRIDGE_INK);
    let paper = ThemedColor::from(CARTRIDGE_PAPER);
    ui! {
        Column (
            grow: 1.0,
            width: Dimension::percent(100),
            height: Dimension::percent(100),
            min_width: 0,
            min_height: 0,
            container: true,
            visible: ${ visible.get() },
            padding: Padding {
                left: inset,
                right: inset,
                top: edge,
                bottom: Dimension::percent(14),
            }
        ) [
            Shell::Rack,
        ] {
            Column (
                grow: 1.0,
                min_width: 0,
                min_height: 0,
                bg_color: super::rack::INK,
                padding: Padding::all(gap),
                row_gap: gap
            ) {
                if ${ directory.get() } {
                    library_icon (metrics)
                } else {
                    View (grow: 1.0, min_width: 0, min_height: 0, clip_children: true) {
                        match face {
                            CartridgeFace::Live(state, row, member) => {
                                cartridge_content (state, row, member, Shell::Rack)
                            }
                            _ => {
                                carried_cover (bounds, platform, Shell::Rack)
                            }
                        }
                    }
                }
                Row (
                    shrink: 0.0,
                    height: if compact { 28 } else { 38 },
                    align: AlignItems::Center,
                    column_gap: 5,
                    padding: Padding {
                        left: 6.into(),
                        right: 6.into(),
                        ..Default::default()
                    },
                    bg_color: CARTRIDGE_PAPER
                ) {
                    Row (
                        visible: ${ !tag.get() },
                        bg_color: super::rack::INK,
                        align: AlignItems::Center,
                        height: 18,
                        padding: Padding::all(2)
                    ) {
                        Text (
                            text: ${ stamp.get().stamp().to_owned() },
                            font: FONT,
                            font_size: BODY_SIZE,
                            text_color: CARTRIDGE_PAPER
                        )
                    }
                    cartridge_title (title, scroll, ink, paper)
                    Image (
                        visible: ${ !favorite.get() },
                        width: if compact { 13 } else { 18 },
                        height: if compact { 13 } else { 18 },
                        viewbox: 16,
                        color: Color::rgb(234, 87, 37),
                        src: path!(
                            M 7 0 H 9 V 3 H 10 V 5 H 16 V 7 H 14 V 9 H 12 V 12 H 13 V 16 H 11 V 14 H 9 V 13 H
                            7 V 14 H 5 V 16 H 3 V 12 H 4 V 9 H 2 V 7 H 0 V 5 H 6 V 3 H 7 Z
                        )
                    )
                }
            }
        }
    }
}

#[compose]
#[allow(clippy::too_many_arguments)]
pub(super) fn front(
    placement: Option<Prop<Rect>>,
    shell: prop!(Transform),
    pose: prop!(Pose),
    bounds: model!(super::artwork::CoverBounds),
    platform: prop!(super::consoles::Platform),
    face: CartridgeFace,
    directory: prop!(bool),
    metrics: Metrics,
    label: Label,
) -> Entity {
    let on_shelf = placement.is_some();
    let measure = matches!(&face, CartridgeFace::Live(..));
    let visible = visibility(
        &face,
        res!(super::state::DisplayRuntime).with(|r| r.card_face.clone()),
    );
    let contact = match &face {
        CartridgeFace::Live(state, row, _) | CartridgeFace::Departing(state, row) => {
            Some(Hardware {
                edge: Edge::Contacts,
                grid: state.shelf(),
                row: row.clone(),
                small: metrics.tiny,
            })
        }
        CartridgeFace::Flip | CartridgeFace::Jacket => None,
    };
    let cover = pose.clone();
    let shade = pose.clone();
    let placement = placement.unwrap_or_else(|| Rect::ZERO.into());
    let left = placement.clone();
    let top = placement.clone();
    let width = placement.clone();
    ui! {
        Column (
            visible: ${ visible.get() },
            position: if on_shelf { Position::Absolute } else { Position::Flex },
            grow: if on_shelf { 0.0 } else { 1.0 },
            top: ${ top.get().y },
            left: ${ left.get().x },
            width: ${ if on_shelf { Dimension::Px(width.get().w) } else { Dimension::Auto } },
            height: ${ if on_shelf { Dimension::Px(placement.get().h) } else { Dimension::Auto } },
            min_width: 0,
            min_height: 0,
            container: true,
            padding: Padding::all(CARD_INSET),
            transform: ${ shell.get() }
        ) [
            Shell::Grid,
        ] {
            if measure {
                View (position: Position::Absolute, width: 0, height: 0) [
                    super::material::MeasureCard(true),
                    mirui::ui::IgnoreHitTest,
                ]
            }
            if ${ directory.get() } {
                library_icon (metrics)
            } else {
                View (grow: 1.0, min_width: 0, min_height: 0, clip_children: true) {
                    Column (
                        grow: 1.0,
                        min_width: 0,
                        min_height: 0,
                        transform: ${ cover.get().cover() }
                    ) {
                        match face {
                            CartridgeFace::Live(state, row, member) => {
                                cartridge_content (state, row, member, Shell::Grid)
                            }
                            CartridgeFace::Departing(_state, row) => {
                                departing_cartridge_content (row)
                            }
                            CartridgeFace::Jacket => {
                                cartridge_frame (None, platform)
                            }
                            CartridgeFace::Flip => {
                                carried_cover (bounds, platform, Shell::Grid)
                            }
                        }
                    }
                }
                View (
                    position: Position::Absolute,
                    top: 0,
                    left: 0,
                    width: Dimension::percent(100),
                    height: Dimension::percent(100),
                    padding: super::library::window_insets()
                ) [
                    mirui::ui::IgnoreHitTest,
                ] {
                    View (
                        grow: 1.0,
                        bg_color: ${
                            Color::rgba(
                                12,
                                16,
                                28,
                                ((Fixed::ONE - shade.get().clearance()) * 52).to_int().clamp(0, 52) as u8,
                            )
                        }
                    )
                }
                match contact.clone() {
                    Some(live) => {
                        View (
                            position: Position::Absolute,
                            left: 0,
                            top: PLATE_TOP,
                            width: Dimension::percent(100),
                            height: PLATE_BOUNDS
                        ) [
                            Hardware {
                                edge: Edge::Plate,
                                ..live
                            },
                            mirui::ui::IgnoreHitTest,
                        ]
                    }
                    None => {
                        View (
                            position: Position::Absolute,
                            left: 0,
                            top: PLATE_TOP,
                            width: Dimension::percent(100),
                            height: PLATE_BOUNDS
                        ) [
                            CapturedPlate(pose.get()),
                            mirui::ui::IgnoreHitTest,
                        ]
                        View (
                            position: Position::Absolute,
                            left: 0,
                            top: Dimension::percent(100),
                            width: Dimension::percent(100),
                            height: CONTACT_HEIGHT
                        ) [
                            CapturedContacts(pose.get(), metrics.tiny),
                            mirui::ui::IgnoreHitTest,
                        ]
                    }
                }
                walk contact.into_iter() with contact {
                    View (
                        position: Position::Absolute,
                        left: 0,
                        top: Dimension::percent(100),
                        width: Dimension::percent(100),
                        height: CONTACT_HEIGHT
                    ) [
                        contact,
                        mirui::ui::IgnoreHitTest,
                    ]
                }
            }
            cartridge_label (label, metrics)
        }
    }
}

#[compose]
fn carried_cover(
    bounds: model!(super::artwork::CoverBounds),
    platform: prop!(super::consoles::Platform),
    shell: Shell,
) -> Entity {
    let launcher = res!(super::state::DisplayRuntime).with(|runtime| runtime.state.launcher());
    let photo = (launcher.shutter() > Fixed::ZERO)
        .then(|| launcher.photograph())
        .filter(|s| !s.is_empty());
    ui! {
        Column (grow: 1.0, min_width: 0, min_height: 0, container: true) {
            cartridge_source (bounds, platform, shell)
            walk photo.into_iter() with token {
                photograph (launcher.clone(), token, Some(shell))
            }
        }
    }
}

// Include the entire spring excursion in the damage rectangle.
const PLATE_TOP: i32 = -SHELL_LIFT_ROOM;
const PLATE_BOUNDS: i32 = ENGRAVING_HEIGHT + ENGRAVING_TOP - PLATE_TOP;

#[component]
struct CapturedPlate(Pose);

#[view(component=CapturedPlate,invalidation=Visual)]
pub(super) fn captured_plate(
    captured: component!(),
    paint: paint!(),
    theme: res!(mirui::ui::theme::Theme),
) {
    plate(paint, &theme, captured.0, Fixed::ZERO);
}

fn plate(
    paint: &mut mirui::ui::view::PaintCtx<'_>,
    theme: &mirui::ui::theme::Theme,
    pose: Pose,
    rise: Fixed,
) {
    use mirui::render::{raster::FillRule, scene::Paint};
    static RIM: Path = path!(M 0 4 L 4 0 H 46 L 50 4 V 8 H 0 Z);
    static BASE: Path = path!(M 1 4.5 L 4.5 1 H 45.5 L 49 4.5 V 7 H 1 Z);
    static STRIPES: Path =
        path!(M 3 2 H 16 L 13 6 H 0 Z M 20 2 H 29 L 26 6 H 17 Z M 33 2 H 39 L 36 6 H 30 Z);
    static GLINT: Path = path!(M 3 2 H 11 L 8 6 H 0 Z);
    let rect = paint.rect();
    let frame = paint.transform().compose(&Transform::translate(
        rect.x + rect.w - Fixed::from_int(ENGRAVING_WIDTH + 4),
        rect.y + Fixed::from_int(ENGRAVING_TOP - PLATE_TOP),
    ));
    let mut layer = |path: &Path, local: Transform, color: Color| {
        paint.draw(&DrawCommand::FillPath {
            path,
            transform: frame.compose(&local),
            paint: &Paint::Color(color.into()),
            opa: 255,
            fill_rule: FillRule::NonZero,
        })
    };
    let backing = Transform::translate(Fixed::ZERO, -rise).compose(&Transform::scale(
        Fixed::ONE,
        Fixed::ONE + rise / ENGRAVING_HEIGHT,
    ));
    layer(&RIM, backing, theme.resolve(CARTRIDGE_RIM));
    layer(&BASE, backing, theme.resolve(CARTRIDGE_RECESS));
    layer(
        &STRIPES,
        backing.compose(&Transform::translate(
            pose.clearance() * ENGRAVING_CUT,
            Fixed::ZERO,
        )),
        theme.resolve(if pose.clearance() >= Fixed::from_ratio(1, 2) {
            ACCENT
        } else {
            CARTRIDGE_RIM
        }),
    );
    if let Some(phase) = pose.reflection() {
        let offset = Fixed::from_ratio(
            i32::from(phase) * (ENGRAVING_WIDTH - ENGRAVING_HIGHLIGHT),
            CONTACT_COUNT as i32 - 1,
        );
        layer(
            &GLINT,
            backing.compose(&Transform::translate(offset, Fixed::ZERO)),
            CARTRIDGE_REFLECTION,
        );
    }
}

#[component]
pub(super) struct PaperCorner;

#[compose]
fn cartridge_label(label: Label, metrics: Metrics) -> Entity {
    let Label {
        title,
        paper,
        scroll,
        ink,
    } = label;
    let paper_title = title.clone();
    let visibility = paper.clone();
    let inset = metrics.cartridge_title_padding();
    let shell = ThemedColor::from(TICKET);
    let paper_color = ThemedColor::from(CARTRIDGE_PAPER);
    let paper_ink = ThemedColor::from(CARTRIDGE_INK);
    ui! {
        Row (
            height: LABEL_HEIGHT,
            shrink: 0.0,
            min_width: 0,
            container: true,
            justify: JustifyContent::Center
        ) {
            Row (
                width: Dimension::percent(82),
                height: LABEL_HEIGHT - 2,
                container: true,
                padding: inset,
                bg_color: TICKET
            ) {
                cartridge_title (title, scroll.clone(), ink, shell)
                View (
                    position: Position::Absolute,
                    top: 0,
                    left: 0,
                    width: Dimension::percent(100),
                    height: Dimension::percent(100),
                    visible: ${ visibility.get() > Fixed::ZERO }
                ) {
                    Row (
                        position: Position::Absolute,
                        top: 0,
                        left: 0,
                        width: ${ Dimension::Percent(paper.get() * 100) },
                        height: Dimension::percent(100),
                        clip_children: true
                    ) {
                        Row (
                            position: Position::Absolute,
                            top: 0,
                            left: 0,
                            width: @(width as full) { full },
                            height: Dimension::percent(100),
                            padding: inset,
                            bg_color: CARTRIDGE_PAPER
                        ) {
                            cartridge_title (paper_title, scroll, paper_ink, paper_color)
                            Image (
                                src: path!(M 0 0 H 4 V 4 Z),
                                viewbox: 4,
                                position: Position::Absolute,
                                top: 0,
                                left: @(width as full) { full - Fixed::from_int(4) },
                                width: 4,
                                height: 4,
                                color: CARTRIDGE_BODY
                            ) [
                                mirui::ui::IgnoreHitTest,
                                PaperCorner,
                            ]
                        }
                    }
                }
            }
            View (
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::percent(100),
                height: Dimension::percent(100)
            ) [
                super::pixel::Trim::Fasteners,
                mirui::ui::IgnoreHitTest,
            ]
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Pose {
    pull: Fixed,
    side: i32,
    shimmer: Option<u8>,
}

fn settled_lift(small: bool) -> i32 {
    if small { TINY_SHELL_LIFT } else { SHELL_LIFT }
}

fn ease(from: i32, to: i32, position: Fixed) -> Fixed {
    let from = Fixed::from_ratio(from, 100);
    let to = Fixed::from_ratio(to, 100);
    super::motion::smoothstep((position - from) / (to - from))
}

impl Pose {
    pub(super) fn assembled() -> Self {
        Self {
            pull: Fixed::ONE,
            ..Self::default()
        }
    }

    pub fn shell(self, small: bool) -> Transform {
        // Keep the cached cover and its clip axis-aligned throughout the spring.
        let swing = self.swing();
        let scale = Fixed::from_ratio(94, 100) + self.clearance() * Fixed::from_ratio(6, 100);
        Transform::translate(swing * self.side / 2, -self.lift(small))
            .compose(&Transform::scale(scale, scale))
    }

    pub fn cover(self) -> Transform {
        let clearance = self.clearance();
        let scale = Fixed::ONE + clearance / 20;
        Transform::translate((clearance + self.swing() / 2) * self.side, Fixed::ZERO)
            .compose(&Transform::scale(scale, scale))
    }

    fn engraving_rise(self, small: bool) -> Fixed {
        self.clearance() * (ENGRAVING_TOP + SHELL_LIFT_ROOM - settled_lift(small))
    }

    pub fn paper(self) -> Fixed {
        ease(33, 78, self.pull)
    }

    fn press(self) -> Fixed {
        ease(0, 16, self.pull) * (Fixed::ONE - ease(16, 43, self.pull))
    }

    fn lift(self, small: bool) -> Fixed {
        self.clearance() * settled_lift(small) + self.swing() * 2
            - self.press() * Fixed::from_ratio(4, 5)
    }

    fn exposed_contacts(self, small: bool) -> Fixed {
        (self.lift(small) + self.clearance() * SHELL_FOOT_INSET).clamp(
            Fixed::ZERO,
            Fixed::from_int(SHELL_FOOT_INSET + settled_lift(small)),
        )
    }

    pub fn frozen(mut self) -> Self {
        self.shimmer = None;
        self
    }

    pub fn reflection(self) -> Option<u8> {
        self.shimmer
    }

    pub(super) fn clearance(self) -> Fixed {
        ease(15, 92, self.pull)
    }

    fn swing(self) -> Fixed {
        ease(14, 60, self.pull) * (Fixed::ONE - ease(62, 100, self.pull))
    }
}

#[derive(Clone, Copy)]
struct Travel {
    spring: Spring,
    side: i32,
    moving: bool,
}

impl Travel {
    fn seated() -> Self {
        Self {
            spring: Spring::preset(Fixed::ZERO, Fixed::ZERO, PUSH_IN),
            side: 1,
            moving: false,
        }
    }

    fn aim(&mut self, target: Fixed, config: SpringConfig) {
        if self.spring.target != target {
            self.spring.retarget(target, Some(config));
            self.moving = true;
        }
    }
}

pub(super) struct Cartridges {
    slots: [Travel; WINDOW_BUDGET],
    selection: Option<(usize, usize)>,
    count: usize,
    engage_at: u64,
    held_since: Option<u64>,
}

impl Default for Cartridges {
    fn default() -> Self {
        Self {
            slots: [Travel::seated(); WINDOW_BUDGET],
            selection: None,
            count: 0,
            engage_at: 0,
            held_since: None,
        }
    }
}

impl Cartridges {
    pub fn settled(&self) -> bool {
        self.selection.is_some_and(|(_, selected)| {
            self.slots[selected].spring.target == Fixed::ONE
                && self.slots[..self.count].iter().all(|slot| !slot.moving)
        })
    }

    pub fn set_count(&mut self, count: usize) {
        let count = count.min(self.slots.len());
        if count < self.count {
            self.slots[count..self.count].fill(Travel::seated());
            if self
                .selection
                .is_some_and(|(_, selected)| selected >= count)
            {
                self.selection = None;
            }
        }
        self.count = count;
    }

    pub fn select(&mut self, page: usize, index: usize, now: u64) -> bool {
        if index >= self.slots.len() || self.selection == Some((page, index)) {
            return false;
        }
        let next = &mut self.slots[index];
        self.held_since = None;
        self.engage_at = now;
        if let Some((_, old_index)) = self.selection.filter(|(old_page, _)| *old_page == page) {
            if !next.moving {
                self.engage_at += ARRIVAL_DELAY_MS;
                next.side = if index < old_index { -1 } else { 1 };
            }
            self.slots[old_index].aim(Fixed::ZERO, PUSH_IN);
        } else {
            self.slots[..self.count].fill(Travel::seated());
            self.slots[index].spring = Spring::preset(Fixed::ONE, Fixed::ONE, PULL_OUT);
        }
        self.selection = Some((page, index));
        true
    }

    pub fn step(&mut self, now: u64, dt: u16, reflect: bool) -> [Pose; WINDOW_BUDGET] {
        let mut poses = [Pose::default(); WINDOW_BUDGET];
        let Some((_, selected)) = self.selection else {
            return poses;
        };
        if now >= self.engage_at {
            self.slots[selected].aim(Fixed::ONE, PULL_OUT);
        }
        for (i, (slot, pose)) in self.slots[..self.count]
            .iter_mut()
            .zip(&mut poses)
            .enumerate()
        {
            if slot.moving {
                slot.spring.tick(dt);
                slot.moving = !slot.spring.is_settled();
                if !slot.moving {
                    let endpoint = slot.spring.target;
                    slot.spring = Spring::preset(endpoint, endpoint, PUSH_IN);
                }
            }
            let pull = if slot.moving {
                slot.spring.position
            } else {
                slot.spring.target
            };
            if pull > Fixed::ZERO {
                *pose = Pose {
                    pull,
                    side: slot.side,
                    shimmer: None,
                };
            }
            if i == selected && reflect && slot.spring.target == Fixed::ONE && !slot.moving {
                let elapsed = (now - *self.held_since.get_or_insert(now)) % REFLECTION_PERIOD_MS;
                if (REFLECTION_START_MS..REFLECTION_START_MS + REFLECTION_DURATION_MS)
                    .contains(&elapsed)
                {
                    let phase = ((elapsed - REFLECTION_START_MS) * CONTACT_COUNT as u64
                        / REFLECTION_DURATION_MS) as u8;
                    pose.shimmer = Some(phase);
                }
            } else if i == selected {
                self.held_since = None;
            }
        }
        poses
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seated_hardware_retracts_and_focused_hardware_shares_one_frame_inset() {
        for small in [false, true] {
            let stroke = if small { 3 } else { 4 };
            let plan = super::super::shelf::Plan {
                card_width: 186,
                card_height: 170,
                ..Default::default()
            };
            let slot = SlotLayout::new(plan, stroke);
            let shell = slot.shell_rect();
            let parked = Pose::default();
            assert_eq!(parked.engraving_rise(small), Fixed::ZERO);
            assert_eq!(parked.exposed_contacts(small), Fixed::ZERO);

            let selected = Pose {
                pull: Fixed::ONE,
                ..parked
            };
            let shift = selected.shell(small).ty;
            let leading_edge =
                shell.y + Fixed::from_int(ENGRAVING_TOP) + shift - selected.engraving_rise(small);
            let trailing_edge = shell.y + shell.h + shift + selected.exposed_contacts(small);
            let inset = Fixed::from_int(stroke + FRAME_GAP);
            assert_eq!(leading_edge, inset);
            assert_eq!(Fixed::from_int(slot.frame_height) - trailing_edge, inset);
        }
    }

    #[test]
    fn clipped_covers_stay_axis_aligned_across_the_entire_pull() {
        for side in [-1, 1] {
            for step in -5..=110 {
                let pose = Pose {
                    pull: Fixed::from_ratio(step, 100),
                    side,
                    ..Pose::default()
                };
                for small in [false, true] {
                    let cover = pose.shell(small).compose(&pose.cover());
                    assert!(matches!(
                        cover.classify(),
                        TransformClass::Identity
                            | TransformClass::Translate
                            | TransformClass::AxisAlignedScale
                    ));
                }
            }
        }
    }

    #[test]
    fn reversing_a_cartridge_keeps_the_spring_velocity_and_skips_intermediate_cards() {
        let mut travel = Cartridges::default();
        travel.set_count(2);
        assert!(travel.select(0, 0, 0));
        assert!(travel.select(0, 1, 16));
        let before = travel.step(64, 48, false);
        let speed = travel.slots[0].spring.velocity;
        assert!(before[0].pull < Fixed::ONE && speed < Fixed::ZERO);
        assert!(travel.select(0, 0, 64));
        let redirected = travel.step(64, 0, false);
        assert!(before[0] == redirected[0]);
        assert_eq!(travel.slots[0].spring.velocity, speed);
        assert!(travel.step(68, 4, false)[0].pull < before[0].pull);
        let mut settled = before;
        for ms in (72..=880).step_by(16) {
            settled = travel.step(ms, 16, false);
            assert!(settled[1] == Pose::default());
        }
        assert_eq!(settled[0].pull, Fixed::ONE);
        assert_eq!(
            settled[0].exposed_contacts(false),
            Fixed::from_int(CONTACT_HEIGHT)
        );
    }
}

#[compose]
pub(super) fn rivet() -> Entity {
    ui! {
        View (width: 6, height: 6, shrink: 0.0) [
            super::pixel::Trim::Rivet,
        ]
    }
}
