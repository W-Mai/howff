use super::cartridge::{CartridgeFace, Label, rack_front};
use super::{
    rows::Row,
    shelf::{Grid, Plan, Shelf, ShelfHandle},
    state::DisplayState,
    style::*,
    widgets::{hold_badge, paragraph},
};
use crate::model::{LibraryKind, View};
use howff_menu::shelf::{Presentation, RACK_SIDES};
use mirui::{anim::SpringConfig, prelude::*, types::Transform, ui::widgets::TextAlign::Center};

// Keep the physical travel bounded, including during input repeat.
pub(super) const TRAVEL: Fixed = Fixed::from_int(RACK_SIDES as i32);
const MARKS: usize = 11;
pub(super) const GRIP: Color = Color::rgb(76, 79, 94);
const TRACK: Color = Color::rgb(106, 119, 145);
const POINTER: Color = Color::rgb(255, 127, 64);

pub(super) const FLIP: SpringConfig = SpringConfig {
    duration_ms: 445,
    bounce: Fixed::from_ratio(1, 9),
};

pub(super) fn enabled(view: &View) -> bool {
    view.launcher.enabled
        && view.library.kind == LibraryKind::Favorites
        && view.library.shelf == Presentation::Rack
}

pub(super) fn movement(old: &View, new: &View) -> Option<i32> {
    let count = new.library.total as i32;
    if !enabled(old)
        || !enabled(new)
        || count < 2
        || old.library.total != new.library.total
        || old.library.sort != new.library.sort
        || !new.launcher.overlay.is_empty()
        || new.launcher.navigation
        || new.launcher.tab != 0
        || new.launcher.inserting
        || new.busy
    {
        return None;
    }
    let delta = new.library.position as i32 - old.library.position as i32;
    Some(if delta.abs() * 2 > count {
        delta - count * delta.signum()
    } else {
        delta
    })
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Index {
    pub cursor: usize,
    pub position: usize,
    pub total: usize,
}

impl Index {
    pub(super) fn from_view(view: &View) -> Self {
        Self {
            cursor: view.selected,
            position: view.library.position,
            total: view.library.total.max(view.entries.len()),
        }
    }

    pub(super) fn number(self, slot: usize) -> usize {
        let count = self.total.max(1);
        (self.position.saturating_sub(1) + count + slot - self.cursor.min(count)) % count + 1
    }

    fn rank_distance(self, slot: usize) -> usize {
        let d = self.cursor.abs_diff(slot);
        d.min(self.total.saturating_sub(d))
    }

    fn pointer(self) -> usize {
        let first = self
            .position
            .saturating_sub(MARKS.div_ceil(2))
            .min(self.total.saturating_sub(MARKS));
        self.position.saturating_sub(first + 1)
    }
}

pub(super) fn plan((width, height): (i32, i32)) -> Plan {
    let w = (width / 2).min(height * 6 / 5).max(1);
    Plan {
        grid: Grid {
            columns: 1,
            rows: 1,
        },
        card_width: w,
        card_height: (height - 60).min(w * 9 / 10).max(1),
    }
}

pub(super) const INK: Color = Color::rgb(28, 30, 42);
const TABS: [Color; 7] = [
    Color::rgb(140, 166, 195),
    Color::rgb(217, 173, 129),
    Color::rgb(182, 158, 217),
    Color::rgb(245, 172, 171),
    Color::rgb(237, 206, 134),
    Color::rgb(135, 207, 211),
    Color::rgb(179, 199, 123),
];

fn distance(grid: &ShelfHandle, slot: usize) -> Fixed {
    let index = grid.rack_index();
    let d = Fixed::from_int(slot as i32 - index.cursor as i32) + grid.turn();
    let count = Fixed::from_int(index.total as i32);
    if count > Fixed::ONE && d.abs() * 2 > count {
        if d > Fixed::ZERO {
            d - count
        } else {
            d + count
        }
    } else {
        d
    }
}

// One projection owns both surfaces. Width includes the narrow return
// so the neighbouring cartridge can follow the moving outside edge.
#[derive(Clone, Copy)]
struct Dimensions {
    width: i32,
    height: i32,
    spine: i32,
}

impl Dimensions {
    fn new(plan: Plan) -> Self {
        let inset = (plan.card_width / 22).max(2);
        let width = (plan.card_width - inset).max(1);
        Self {
            width,
            height: (plan.card_height - inset).max(1),
            spine: (width * 18 / 100).max(1),
        }
    }

    // Scale at the turn stop and additional depth per neighbouring spine.
    const REST: f32 = 0.88;
    const STEP: f32 = 0.044;

    fn rank(a: f32) -> f32 {
        (a - 1.).clamp(0., TRAVEL.to_f32())
    }

    // One raster size per viewport. Perspective only changes the composite.
    fn spine_size(self) -> (i32, i32) {
        (
            (self.spine as f32 * Self::REST).round().max(1.) as i32,
            (self.height as f32 * Self::REST).round().max(1.) as i32,
        )
    }

    fn project(self, distance: f32, side: Option<(i32, i32)>) -> Transform {
        let rest = Self::REST;
        let width = self.width as f32;
        let depth = self.spine as f32;
        let height = self.height as f32;
        let a = distance.abs();
        // At each integer turn the next spine becomes the face. Both
        // branches must meet there even after a multi-slot retarget.
        let f = a.fract();
        let (s, c) = (f * std::f32::consts::FRAC_PI_2).sin_cos();
        let shrink = (1. - rest) * f;
        let face = width * c * (1. - shrink);
        let spine = depth * s * (1. - shrink);
        let other = (width * s + depth * c) * (rest + shrink);
        let gap = width * 0.03;
        let pivot = f * ((face + spine + other) * 0.5 + gap);
        let (x, sx, sy, lift) = if a < 1. {
            let (x, sx) = if side.is_none() {
                (pivot - spine * 0.5, face / width)
            } else {
                (pivot + face * 0.5, spine / depth)
            };
            (x, sx, 1. - shrink, 0.16 * s * c)
        } else {
            let spacing = depth * 0.085;
            let edge = pivot + (face + spine) * 0.5;
            let rank = Self::rank(a);
            let x = edge
                + gap
                + (spacing - gap) * f
                + depth * rest * 0.5
                + (a.floor() - 1.) * (depth * rest + spacing);
            (x, rest, rest - Self::STEP * rank, 0.)
        };
        let y = height * ((1. - sy) * 0.5 - lift);
        let (sx, sy) = if let Some((w, h)) = side {
            (
                if a >= 1. { 1. } else { sx * depth / w as f32 },
                (sy * height).round() / h as f32,
            )
        } else {
            (sx, sy)
        };
        Transform::translate(
            Fixed::from_f32((x * distance.signum()).round()),
            Fixed::from_f32(y.round()),
        )
        .compose(&Transform::scale(Fixed::from_f32(sx), Fixed::from_f32(sy)))
    }
}

pub(super) fn rise(turn: Fixed) -> Fixed {
    (turn - turn.round()).abs() * 2
}

// The drive and rack share one timeline in both directions. The outer
// spines leave first, so the pair supporting the face releases last.
fn withdraw(
    grid: &ShelfHandle,
    slot: usize,
    tray: Option<crate::launcher::transport::Pose>,
) -> Transform {
    let pose = project(grid, slot, false);
    let Some(motion) = tray else { return pose };
    let index = grid.rack_index();
    let rank = index.rank_distance(slot).clamp(1, RACK_SIDES);
    let delay = Fixed::from_ratio((RACK_SIDES - rank) as i32, 10);
    let retreat = (motion.press + motion.travel * 9) / 10;
    let progress = ((retreat - delay) / (Fixed::ONE - delay)).clamp(Fixed::ZERO, Fixed::ONE);
    let extent = Fixed::from_int(grid.plan().card_width);
    let side = if distance(grid, slot) < Fixed::ZERO {
        -1
    } else {
        1
    };
    let shrink = Fixed::ONE - progress / 5;
    let mut moving = pose
        .compose(&Transform::rotate_deg(progress * side * 7))
        .compose(&Transform::scale(shrink, shrink));
    moving.tx += extent * progress * side;
    moving.ty += extent * progress / 4;
    moving
}

fn project(grid: &ShelfHandle, slot: usize, front: bool) -> Transform {
    let shape = Dimensions::new(grid.plan());
    shape.project(
        distance(grid, slot).to_f32(),
        (!front).then(|| shape.spine_size()),
    )
}

fn shown(grid: &ShelfHandle, slot: usize, front: bool) -> bool {
    let a = distance(grid, slot).abs();
    if front {
        a < Fixed::ONE
    } else {
        a > Fixed::ZERO && a < TRAVEL + Fixed::ONE
    }
}

// Only the projection changes during a turn. Keep each painted surface local.
#[component]
struct Hinge {
    row: super::rows::RowHandle,
    grid: ShelfHandle,
    front: bool,
}
impl Hinge {
    fn new(row: super::rows::RowHandle, grid: ShelfHandle, front: bool) -> Self {
        Self { row, grid, front }
    }
}

#[system(order = Normal)]
fn flip(
    nodes: query!(Entity,Hinge,optional mirui::ui::Hidden,optional mirui::ui::widgets::WidgetTransform),
    runtime: res!(super::state::DisplayRuntime),
    commands: commands!(),
) {
    let tray = runtime.state.launcher().tray();
    for (entity, hinge, hidden, current) in nodes {
        let slot = hinge.row.index();
        let active = shown(&hinge.grid, slot, hinge.front);
        // Each surface is paint-only. Changing its visibility must not retire
        // the cartridge, its artwork binding or its projected origin.
        if !active {
            if hidden.is_none() {
                commands.insert(entity, mirui::ui::Hidden);
            }
            continue;
        }
        if hidden.is_some() {
            commands.remove::<mirui::ui::Hidden>(entity);
        }
        let pose = if hinge.front {
            project(&hinge.grid, slot, true)
        } else {
            withdraw(&hinge.grid, slot, tray)
        };
        if current.is_none_or(|value| value.0 != pose) {
            commands.set::<mirui::ui::property::prop::Transform>(entity, pose);
        }
    }
}
#[view(component=Hinge,systems=[flip::system()])]
pub(super) fn hinge() {}

#[compose]
pub(super) fn shelf(state: model!(DisplayState), grid: model!(Shelf), metrics: Metrics) -> Entity {
    let launcher = res!(super::state::DisplayRuntime).with(|r| r.state.launcher());
    let shadow = launcher.clone();
    let mark_width = if metrics.compact { 7 } else { 12 };
    let mark_gap = 4;
    ui! {
        Column (grow: 1.0, min_height: 0, row_gap: if metrics.compact { 4 } else { 14 }) {
            View (grow: 1.0, min_height: 0, container: true) {
                Column (
                    position: Position::Absolute,
                    width: Dimension::percent(100),
                    height: Dimension::percent(100),
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
                ) {
                    View (
                        width: ${ grid.plan().card_width },
                        height: ${ grid.plan().card_height },
                        container: true,
                        transform: ${ Transform::scale(Fixed::ONE - shadow.tray().unwrap_or_default().lift, Fixed::ONE) }
                    ) {
                        View (
                            position: Position::Absolute,
                            left: Dimension::percent(6),
                            top: Dimension::percent(97),
                            width: Dimension::percent(88),
                            height: 9,
                            bg_color: Color::rgba(7, 9, 16, 102)
                        )
                        View (
                            position: Position::Absolute,
                            left: Dimension::percent(14),
                            top: Dimension::percent(98),
                            width: Dimension::percent(72),
                            height: 4,
                            bg_color: Color::rgba(7, 9, 16, 132)
                        )
                    }
                }
                walk ${ state.selected() } with slot by slot {
                    Column (
                        position: Position::Absolute,
                        width: Dimension::percent(100),
                        height: Dimension::percent(100),
                        align: AlignItems::Center,
                        justify: JustifyContent::Center
                    ) {
                        View (
                            width: ${ grid.plan().card_width },
                            height: ${ grid.plan().card_height },
                            transform: ${ Transform::translate(Fixed::ZERO, -rise(grid.turn()) * 9) }
                        ) [
                            super::selection::FocusTarget::fixed(slot),
                            mirui::ui::IgnoreHitTest,
                        ]
                    }
                }
                walk ${
                    // Hinges control position. Keep paint order independent of the sliding window.
                    let mut spines = state
                        .entries()
                        .entries()
                        .take(state.populated_rows())
                        .collect::<Vec<_>>();
                    spines.sort_unstable_by_key(|entry| entry.0);
                    spines
                } with item by item.0 {
                    Column (
                        position: Position::Absolute,
                        width: Dimension::percent(100),
                        height: Dimension::percent(100),
                        align: AlignItems::Center,
                        justify: JustifyContent::Center
                    ) {
                        spine (item.1, grid, metrics)
                    }
                }
                walk ${
                    // The first layout measures the rack. Publishing a CardOrigin
                    // before then would pin the one-pixel raster fallback for the entire eject.
                    let plan = grid.plan();
                    let count = if plan.card_width > 0 && plan.card_height > 0 {
                        state.populated_rows()
                    } else {
                        0
                    };
                    // Include the two spare edges. Hinge hides them until needed.
                    let mut faces = state.entries().entries().take(count).collect::<Vec<_>>();
                    faces.sort_unstable_by_key(|entry| entry.0);
                    faces
                } with item by item.0 {
                    Column (
                        position: Position::Absolute,
                        width: Dimension::percent(100),
                        height: Dimension::percent(100),
                        align: AlignItems::Center,
                        justify: JustifyContent::Center
                    ) {
                        cover (state, item.1, item.0, grid, metrics)
                    }
                }
            }
            Row (
                height: if metrics.compact { 24 } else { 31 },
                transform: ${ Transform::translate(Fixed::ZERO, launcher.tray().unwrap_or_default().lift * 64) },
                shrink: 0.0,
                justify: JustifyContent::Center,
                align: AlignItems::Center,
                container: true
            ) {
                Row (
                    width: Dimension::Content,
                    height: 24,
                    bg_color: Color::rgba(16, 19, 32, 206),
                    padding: Padding {
                        left: 6.into(),
                        right: 6.into(),
                        ..Default::default()
                    },
                    shrink: 0.0,
                    justify: JustifyContent::Center,
                    align: AlignItems::Center,
                    column_gap: if metrics.compact { 7 } else { 16 }
                ) {
                    Image (
                        width: 12,
                        height: 14,
                        viewbox: 12,
                        color: CARTRIDGE_PAPER,
                        src: path!(M 1 6 L 8 0 V 12 Z)
                    )
                    Row (
                        height: 8,
                        column_gap: mark_gap,
                        align: AlignItems::Center,
                        container: true
                    ) {
                        walk ${ 0..grid.rack_index().total.min(MARKS) } with i by i {
                            View (width: mark_width, height: 4, bg_color: TRACK)
                        }
                        View (
                            position: Position::Absolute,
                            left: 0,
                            top: 0,
                            width: mark_width,
                            height: 7,
                            bg_color: POINTER,
                            transform: ${
                                Transform::translate(
                                    Fixed::from_int(grid.rack_index().pointer() as i32 * (mark_width + mark_gap)),
                                    Fixed::ZERO,
                                )
                            }
                        ) [
                            super::deck::ActionAnchor(0, super::deck::ActionLayout::Rack),
                        ]
                    }
                    Row (align: AlignItems::Center, column_gap: 4) {
                        Text (
                            text: ${ format!("{:02}", grid.rack_index().position) },
                            font: TITLE_FONT,
                            font_size: TITLE_SIZE,
                            text_color: POINTER,
                            paragraph: paragraph(Center, 1)
                        )
                        Text (
                            text: ${ format!("/ {:02}", grid.rack_index().total) },
                            font: FONT,
                            font_size: BODY_SIZE,
                            text_color: CARTRIDGE_PAPER,
                            paragraph: paragraph(Center, 1)
                        )
                    }
                    Image (
                        width: 12,
                        height: 14,
                        viewbox: 12,
                        color: CARTRIDGE_PAPER,
                        src: path!(M 11 6 L 4 0 V 12 Z)
                    )
                }
                if ${ state.shows_netplay_hint() } {
                    View (position: Position::Absolute, left: 0, top: 2) {
                        hold_badge (false)
                    }
                }
            }
        }
    }
}

#[compose]
fn cover(
    state: model!(DisplayState),
    row: model!(Row),
    member: mirui::core::model::ModelItemId,
    grid: model!(Shelf),
    metrics: Metrics,
) -> Entity {
    let label = Label::new(row.clone(), state.clone(), false);
    let face = CartridgeFace::Live(state, row.clone(), member);
    ui! {
        Row (
            width: ${ Dimensions::new(grid.plan()).width },
            height: ${ Dimensions::new(grid.plan()).height },
            shrink: 0.0
        ) [
            Hinge::new(row.clone(), grid.clone(), true),
            super::material::CardOrigin::Rack(row.clone()),
        ] {
            // Resolve the launch pose on the hinge, outside the cached face.
            View (position: Position::Absolute, width: 0, height: 0) [
                super::material::MeasureCard(true),
                mirui::ui::IgnoreHitTest,
            ]
            Row (grow: 1.0, min_width: 0, min_height: 0) [
                mirui::ui::OffscreenRender::default(),
            ] {
                rack_front (
                    row.cover_bounds(),
                    ${ row.platform() },
                    face,
                    ${ row.directory() },
                    metrics,
                    label
                )
            }
        }
    }
}

fn vertical(title: String) -> String {
    title
        .chars()
        .filter(|c| !c.is_whitespace())
        .take(6)
        .map(|c| c.to_string())
        .collect::<Vec<_>>()
        .join("\n")
}

#[compose]
fn spine(row: model!(Row), grid: model!(Shelf), metrics: Metrics) -> Entity {
    let size = if metrics.compact {
        BODY_SIZE
    } else {
        TITLE_SIZE
    };
    let icon = if metrics.compact { 12 } else { 17 };
    ui! {
        Column (
            width: ${ Dimensions::new(grid.plan()).spine_size().0 },
            height: ${ Dimensions::new(grid.plan()).spine_size().1 }
        ) [
            Hinge::new(row.clone(), grid.clone(), false),
        ] {
            Column (
                grow: 1.0,
                min_height: 0,
                min_width: 0,
                padding: Padding {
                    left: 3.into(),
                    right: 3.into(),
                    top: 19.into(),
                    bottom: 19.into(),
                },
                border_color: GRIP,
                border_width: 2,
                bg_color: INK,
                align: AlignItems::Center
            ) [
                mirui::ui::OffscreenRender::default(),
                super::pixel::Trim::Spine,
            ] {
                Column (
                    grow: 1.0,
                    width: Dimension::percent(100),
                    min_height: 0,
                    align: AlignItems::Center,
                    padding: Padding::all(1),
                    bg_color: ${ TABS[row.rack_number() % TABS.len()] }
                ) {
                    Image (
                        width: icon,
                        height: icon,
                        viewbox: 16,
                        color: INK,
                        src: ${
                            mirui::ui::widgets::image::ImageSource::Vector(
                                super::consoles::glyph(row.platform()),
                            )
                        }
                    )
                    Text (
                        text: ${ vertical(row.label(true)) },
                        grow: 1.0,
                        width: Dimension::percent(100),
                        min_height: 0,
                        font: font(size),
                        font_size: size,
                        text_color: INK,
                        paragraph: paragraph(Center, 6),
                        clip_children: true
                    ) [
                        FONT_PAINT,
                    ]
                    View (height: 1, width: Dimension::percent(70), bg_color: INK)
                    Text (
                        text: ${
                            let n = row.rack_number();
                            if n > 99 && metrics.compact { String::new() } else { format!("{n:02}") }
                        },
                        width: Dimension::percent(100),
                        height: 16,
                        shrink: 0.0,
                        font: FONT,
                        font_size: BODY_SIZE,
                        text_color: INK,
                        paragraph: paragraph(Center, 1)
                    )
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlapping_spines_keep_their_number_across_wraparound() {
        for total in 2..=32 {
            for position in 1..=total {
                let window = Index {
                    cursor: total / 2,
                    position,
                    total,
                };
                let next = Index {
                    position: position % total + 1,
                    ..window
                };
                for slot in 1..total {
                    assert_eq!(window.number(slot), next.number(slot - 1));
                }
            }
        }
    }

    #[test]
    fn both_surfaces_share_a_hinge_throughout_the_turn() {
        for viewport in [(464, 232), (624, 370), (784, 370)] {
            let shape = Dimensions::new(plan(viewport));
            let side = shape.spine_size();
            let bounds = |d, spine| {
                let (w, h) = if spine {
                    side
                } else {
                    (shape.width, shape.height)
                };
                let w = Fixed::from_int(w);
                let h = Fixed::from_int(h);
                let transform = shape.project(d, spine.then_some(side));
                Rect::bounding_quad(&transform.apply_rect(Rect::new(-w / 2, -h / 2, w, h)))
            };
            let tolerance = Fixed::from_int(2);
            for frame in 1..64 {
                let d = frame as f32 / 64.;
                let front = bounds(d, false);
                let back = bounds(d, true);
                assert!((front.x + front.w - back.x).abs() <= tolerance);
                assert!((front.y - back.y).abs() <= tolerance);
                assert!((front.h - back.h).abs() <= tolerance);
                let neighbour = bounds(d - 1., false);
                assert!(neighbour.x + neighbour.w < front.x);
            }
            assert!(bounds(0.5, false).y < bounds(0., false).y);
            assert_eq!(bounds(1., true).w, Fixed::from_int(side.0));
        }
    }
}
