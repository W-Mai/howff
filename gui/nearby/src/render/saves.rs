use super::deferred::Pane;
use super::dialog::{ACTION_HEIGHT, button as decision_button, heading as dialog_heading};
use super::focus_surface::{
    Cue::{Card, Row as RowCue},
    focus_shadow,
};
use super::{
    deck::{ActionAnchor, ActionLayout},
    style::*,
    widgets::text_block,
};
use crate::launcher::confirmation::Symbol;
use crate::launcher::saves::{FactContext, Manager, Page};
use howff_menu::saves::Tab;
use mirui::prelude::*;
use mirui::ui::widgets::TextAlign::{Center, Start};
use mirui::ui::widgets::page_view::CreatePage;

#[compose]
pub(super) fn panel(state: model!(Manager), metrics: Metrics) -> Entity {
    ui! {
        PageView (
            grow: 1.0,
            min_width: 0,
            min_height: 0,
            page: Pane::Saves
        ) on CreatePage(create_panel::callback(state, metrics))
    }
}

#[event]
fn create_panel(
    _event: event!(CreatePage<Pane>),
    state: model!(Manager),
    metrics: Metrics,
) -> Entity {
    ui! {
        panel_contents (state, metrics)
    }
}

#[compose]
pub(super) fn panel_contents(state: model!(Manager), metrics: Metrics) -> Entity {
    let session_section = ReadingSection::Session;

    let status = state.clone();
    let notice = state.clone();
    ui! {
        Column (grow: 1.0, min_width: 0, min_height: 0, row_gap: metrics.gap) {
            tabs (state, metrics)
            if ${ state.copying().is_none() && !state.busy() && !state.status().is_empty() } {
                text_block (${ notice.status() }, ACCENT, BODY_SIZE, Start, 0, 1)
            }
            walk ${ state.copying().map(|_| ()) } with _transfer {
                chip_transfer (state, metrics)
            }
            if ${ state.busy() && state.copying().is_none() } {
                Column (
                    grow: 1.0,
                    min_width: 0,
                    min_height: 0,
                    justify: JustifyContent::Center,
                    row_gap: metrics.gap * 3
                ) {
                    text_block (${ status.status() }, FOREGROUND, TITLE_SIZE, Center, 0, 2)
                    View (height: 8, bg_color: PANEL, container: true) {
                        View (
                            position: Position::Absolute,
                            left: ${ Dimension::Percent(state.span_start() * Fixed::from_int(100)) },
                            top: 0,
                            height: 8,
                            width: ${ Dimension::Percent((state.span_end() - state.span_start()) * Fixed::from_int(100)) },
                            bg_color: ACCENT
                        )
                        View (
                            position: Position::Absolute,
                            left: ${ Dimension::Percent(state.span_end() * Fixed::from_int(100)) },
                            top: 0,
                            width: 2,
                            height: 8
                        ) [
                            ActionAnchor(0, ActionLayout::SavesProgress),
                        ]
                    }
                }
            }
            if ${ !state.busy() && state.copying().is_none() } {
                Column (grow: 1.0, min_width: 0, min_height: 0, container: true) {
                    Row (
                        grow: 1.0,
                        min_height: 0,
                        min_width: 0,
                        column_gap: metrics.gap * 2,
                        clip_children: true
                    ) {
                        walk ${ state.session_info().then_some(()) } with _ticket {
                            session_ticket (state, metrics, session_section)
                        }
                        walk ${ (!state.session_info()).then_some(()) } with _photos {
                            film_strip (state, metrics)
                        }
                    }
                }
            }
        }
    }
}

#[compose]
fn session_ticket(state: model!(Manager), metrics: Metrics, section: ReadingSection) -> Entity {
    let inset = metrics.gap * 2;
    let rail = if metrics.compact { 22 } else { 28 };
    let chrome = inset * 2 + rail + metrics.gap + 4;
    ui! {
        Column (
            grow: 1.0,
            min_width: 0,
            min_height: 0,
            align: AlignItems::Center,
            justify: JustifyContent::Center,
            padding: Padding {
                top: inset.into(),
                bottom: inset.into(),
                ..Default::default()
            }
        ) {
            Column (
                width: Dimension::percent(if metrics.compact { 92 } else { 82 }),
                min_height: 0,
                height: ${ facts_height(&state, FactContext::Reading, metrics) + Fixed::from_int(chrome) },
                shrink: 1.0,
                container: true
            ) [
                ActionAnchor(0, ActionLayout::SavesList),
            ] {
                Column (
                    grow: 1.0,
                    min_height: 0,
                    padding: Padding::all(inset),
                    row_gap: metrics.gap,
                    bg_color: DIALOG_SURFACE
                ) {
                    Row (
                        height: rail,
                        shrink: 0.0,
                        column_gap: metrics.gap * 2,
                        align: AlignItems::Center
                    ) {
                        View (grow: 1.0, height: 2, bg_color: DIVIDER)
                        Image (
                            width: rail,
                            height: rail,
                            viewbox: 16,
                            color: ACCENT,
                            src: tab_icon(Tab::Session)
                        )
                        View (grow: 1.0, height: 2, bg_color: DIVIDER)
                    }
                    reading (state, metrics, section)
                }
                View (height: 4, shrink: 0.0, bg_color: DIALOG_SHADOW)
                fastening (0)
            }
        }
    }
}

#[compose]
fn film_strip(state: model!(Manager), metrics: Metrics) -> Entity {
    ui! {
        Column (grow: 1.0, min_height: 0, min_width: 0, row_gap: metrics.gap) {
            View (grow: 1.0, min_width: 0, min_height: 0, container: true, clip_children: true) {
                walk ${ state.strip() } with index by index {
                    save_print (state, index, metrics)
                }
                if ${ state.list_selection() > 0 } {
                    turn_arrow (false)
                }
                if ${ state.list_selection() + 1 < state.list_count() } {
                    turn_arrow (true)
                }
            } on SizeChanged { state.resize_strip(event.new.width); }
            counter (${ state.list_selection() }, ${ state.list_count() })
        }
    }
}

#[compose]
fn save_print(state: model!(Manager), index: usize, metrics: Metrics) -> Entity {
    // Each mounted print owns a distinct image crop while the five-card window moves.
    let film = match index % 5 {
        0 => state.film(),
        1 => state.second(),
        2 => state.third(),
        3 => state.fourth(),
        _ => state.fifth(),
    };
    let title = state.clone();
    let photo = state.clone();
    ui! {
        Column (
            position: Position::Absolute,
            top: Dimension::percent(6),
            left: Dimension::percent(23),
            width: Dimension::percent(54),
            height: Dimension::percent(89),
            min_width: 0,
            min_height: 0,
            transform: ${ state.print_pose(index) }
        ) [
            ActionAnchor(index, ActionLayout::SavesList),
        ] {
            print_face (
                film,
                index as i32,
                ${ photo.photo(index) },
                ${ title.record_row(index) },
                ${ state.list_selection() == index },
                ${
                    if state.tab() == Tab::Sram {
                        PrintKind::Chip
                    } else if state.record_row(index).1.is_empty() && state.photo(index).0.is_empty() {
                        PrintKind::Empty
                    } else {
                        PrintKind::Disk
                    }
                },
                metrics
            )
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum PrintKind {
    Chip,
    Disk,
    Empty,
}

fn negative(kind: PrintKind) -> mirui::ui::widgets::image::ImageSource {
    match kind{
        PrintKind::Empty=>path!(M 6 1 H 10 V 6 H 15 V 10 H 10 V 15 H 6 V 10 H 1 V 6 H 6 Z).into(),
        PrintKind::Disk=>path!(M 1 1 H 12 L 15 4 V 15 H 1 Z M 4 2 V 6 H 11 V 2 Z M 4 9 V 14 H 12 V 9 Z).into(),
        PrintKind::Chip=>path!(M 3 3 H 13 V 13 H 3 Z M 5 5 V 11 H 11 V 5 Z M 4 0 H 6 V 3 H 4 Z M 9 0 H 11 V 3 H 9 Z M 4 13 H 6 V 16 H 4 Z M 9 13 H 11 V 16 H 9 Z M 0 4 H 3 V 6 H 0 Z M 0 9 H 3 V 11 H 0 Z M 13 4 H 16 V 6 H 13 Z M 13 9 H 16 V 11 H 13 Z).into(),
    }
}

#[compose]
pub(super) fn caption_shade() -> Entity {
    ui! {
        Image (
            src: super::vista::PHOTO_SHADE.to_owned(),
            position: Position::Absolute,
            left: 0,
            top: Dimension::percent(51),
            width: Dimension::percent(100),
            height: Dimension::percent(49)
        )
    }
}

#[compose]
pub(super) fn print_face(
    film: model!(crate::launcher::saves::Film),
    seed: i32,
    photo: prop!((String, (u32, u32))),
    caption: prop!((String, String)),
    selected: prop!(bool),
    kind: prop!(PrintKind),
    metrics: Metrics,
) -> Entity {
    let label = if metrics.compact { 18 } else { TITLE_SIZE };
    ui! {
        Column (grow: 1.0, min_width: 0, min_height: 0) [
            mirui::ui::OffscreenRender::default(),
        ] {
            Column (
                grow: 1.0,
                min_width: 0,
                min_height: 0,
                container: true,
                border_width: 3,
                border_color: ${ if selected.get() { ACCENT } else { DIVIDER } },
                bg_color: CARTRIDGE_PAPER,
                padding: Padding::all(8)
            ) {
                View (
                    grow: 1.0,
                    min_width: 0,
                    min_height: 0,
                    container: true,
                    clip_children: true,
                    bg_color: Color::rgb(47, 42, 57),
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
                ) {
                    Column (
                        position: Position::Absolute,
                        left: Dimension::percent(7),
                        top: Dimension::percent(10),
                        width: Dimension::percent(86),
                        height: Dimension::percent(69),
                        align: AlignItems::Center,
                        justify: JustifyContent::Center,
                        border_width: 1,
                        border_color: Color::rgba(245, 225, 185, 67)
                    ) {
                        Image (
                            src: ${ negative(kind.get()) },
                            viewbox: 16,
                            width: 36,
                            height: 36,
                            color: CARTRIDGE_PAPER
                        )
                    }
                    walk ${ Some(photo.get().0).filter(|t| !t.is_empty()).map(super::artwork::print_token) } with key by key.clone() {
                        Image (
                            src: key.clone(),
                            position: Position::Absolute,
                            left: ${ film.crop(photo.get().1).x },
                            top: ${ film.crop(photo.get().1).y },
                            width: ${ film.crop(photo.get().1).w },
                            height: ${ film.crop(photo.get().1).h }
                        )
                    }
                    caption_shade ()
                    if ${ !selected.get() } {
                        View (
                            position: Position::Absolute,
                            top: 0,
                            left: 0,
                            width: Dimension::percent(100),
                            height: Dimension::percent(100),
                            bg_color: Color::rgba(14, 15, 30, 80)
                        )
                    } else {
                        Row (
                            position: Position::Absolute,
                            top: 6,
                            left: @(width as w) { w - Fixed::from_int(30) },
                            width: 26,
                            height: 9,
                            column_gap: 3
                        ) {
                            walk 0..3 with _pin {
                                View (width: 6, height: 8, bg_color: Color::rgb(255, 223, 141))
                            }
                        }
                    }
                    Row (
                        position: Position::Absolute,
                        top: @(height as h) { h - Fixed::from_int(38) },
                        left: 0,
                        width: Dimension::percent(100),
                        height: 32,
                        align: AlignItems::Center,
                        column_gap: 4,
                        padding: Padding {
                            left: 8.into(),
                            right: 8.into(),
                            ..Default::default()
                        }
                    ) {
                        Text (
                            text: ${ caption.get().0 },
                            grow: 1.0,
                            min_width: 0,
                            font: TITLE_FONT,
                            font_size: label,
                            text_color: CARTRIDGE_PAPER,
                            paragraph: super::widgets::paragraph(Start, 1)
                        )
                        if ${ kind.get() != PrintKind::Empty && !caption.get().1.is_empty() } {
                            clock ()
                        }
                        Text (
                            text: ${ caption.get().1 },
                            width: Dimension::Content,
                            shrink: 0.0,
                            font: FONT,
                            font_size: if metrics.compact { 14 } else { 16 },
                            text_color: CARTRIDGE_PAPER,
                            paragraph: super::widgets::paragraph(Center, 1)
                        )
                    }
                } on SizeChanged { film.resize(event.new); }
                fastening (seed)
            }
            Row (
                height: 6,
                shrink: 0.0,
                bg_color: Color::rgba(17, 13, 24, 180),
                column_gap: 3,
                justify: JustifyContent::Center
            ) {
                if ${ selected.get() } {
                    walk 0..12 with _pad {
                        View (width: 10, height: 3, bg_color: Color::rgb(221, 167, 88))
                    }
                }
            }
        }
    }
}

#[compose]
pub(super) fn clock() -> Entity {
    ui! {
        Image (
            width: 12,
            height: 12,
            viewbox: 12,
            color: Color::rgb(255, 180, 88),
            src: path!(
                M 2 0 H 10 V 2 H 12 V 10 H 10 V 12 H 2 V 10 H 0 V 2 H 2 Z M 2 2 V 10 H 10 V 2 Z M
                5 3 H 6 V 6 H 9 V 7 H 5 Z
            )
        )
    }
}

#[compose]
pub(super) fn turn_arrow(right: bool) -> Entity {
    let source: mirui::ui::widgets::image::ImageSource = if right {
        path!(M 4 1 L 12 8 L 4 15 Z).into()
    } else {
        path!(M 12 1 L 4 8 L 12 15 Z).into()
    };
    ui! {
        View (
            position: Position::Absolute,
            top: @(height as h) { h / 2 - Fixed::from_int(12) },
            left: Dimension::percent(if right { 84 } else { 16 }),
            transform: mirui::types::Transform::translate(Fixed::from_int(-12), Fixed::ZERO),
            width: 24,
            height: 24,
            border_width: 1,
            border_color: Color::rgba(255, 240, 211, 173),
            align: AlignItems::Center,
            justify: JustifyContent::Center,
            bg_color: Color::rgba(24, 21, 41, 224)
        ) {
            Image (width: 16, height: 16, viewbox: 16, color: CARTRIDGE_PAPER, src: source)
        }
    }
}

#[compose]
pub(super) fn counter(current: prop!(usize), total: prop!(usize)) -> Entity {
    ui! {
        Row (height: 20, shrink: 0.0, align: AlignItems::Center, justify: JustifyContent::Center) {
            Row (
                height: 20,
                align: AlignItems::Center,
                column_gap: 6,
                padding: Padding {
                    left: 7.into(),
                    right: 7.into(),
                    ..Default::default()
                },
                bg_color: Color::rgba(17, 16, 33, 185)
            ) {
                Text (
                    text: ${ format!("{:02}", current.get() + 1) },
                    font: FONT,
                    font_size: 16,
                    text_color: Color::rgb(255, 156, 82)
                )
                Row (column_gap: 3, align: AlignItems::Center) {
                    walk ${ 0..total.get().min(7) } with index by index {
                        if ${
                            index
                                == current
                                    .get()
                                    .saturating_sub(
                                        current.get().saturating_sub(3).min(total.get().saturating_sub(7)),
                                    )
                        } {
                            View (width: 16, height: 4, bg_color: Color::rgb(255, 156, 82))
                        } else {
                            View (width: 5, height: 4, bg_color: CARTRIDGE_PAPER)
                        }
                    }
                }
                Text (
                    text: ${ format!("{:02}", total.get()) },
                    font: FONT,
                    font_size: 16,
                    text_color: CARTRIDGE_PAPER
                )
            }
        }
    }
}

#[compose]
pub(super) fn dialog(state: model!(Manager), metrics: Metrics) -> Entity {
    let motion = super::material::PanelMotion::save_dialog(state.clone());
    let options = ActionLayout::SavesOptions;
    let location = ActionLayout::SavesModal;
    let location_section = ReadingSection::Location;
    let icon = Symbol::Save;
    let (width, inset) = if metrics.compact {
        (386, 11)
    } else {
        (440, 14)
    };
    ui! {
        Column (
            position: Position::Absolute,
            left: 0,
            top: 0,
            width: Dimension::percent(100),
            height: Dimension::percent(100),
            align: AlignItems::Center,
            justify: JustifyContent::Center,
            container: true,
            bg_color: ${ Color::rgba(8, 9, 12, (state.dialog_progress() * 154).to_int() as u8) }
        ) {
            Column (
                width: Dimension::percent(92),
                max_width: width,
                height: Dimension::percent(84),
                max_height: 296,
                padding: Padding::all(inset),
                row_gap: 8,
                border_width: 1,
                border_color: DIVIDER,
                bg_color: DIALOG_SURFACE
            ) [
                motion,
                mirui::ui::OffscreenRender::default().with_opacity(0),
            ] {
                dialog_heading (
                    ${
                        if state.dialog_page() == Page::Options { "存档操作" } else { "存档位置" }
                            .to_owned()
                    },
                    icon
                )
                if ${ state.dialog_page() == Page::Options } {
                    Column (grow: 1.0, min_height: 0, row_gap: metrics.gap) {
                        walk ${ state.dialog_window() } with index by index {
                            dialog_button (state, index, options)
                        }
                    } on SizeChanged {
                        state
                            .modal_viewport(
                                event.new.height + Fixed::from_int(metrics.gap),
                                ACTION_HEIGHT + metrics.gap,
                            );
                    }
                } else {
                    Column (grow: 1.0, min_height: 0, min_width: 0) {
                        reading (state, metrics, location_section)
                    }
                    Row (height: ACTION_HEIGHT, shrink: 0.0) {
                        dialog_button (state, 0, location)
                    }
                }
            }
        }
    }
}

#[compose]
fn dialog_button(state: model!(Manager), index: usize, layout: ActionLayout) -> Entity {
    ui! {
        decision_button (
            ${ state.dialog_row(index) },
            ${ if state.dialog_selection() == index { ACCENT } else { DIVIDER } },
            index,
            layout,
            ACTION_HEIGHT,
            false
        )
    }
}

const CHIP: i32 = 24;
const SOURCE_X: i32 = 73;
const SOCKET_X: i32 = 36;

#[component]
pub(super) enum ChipPart {
    Source,
    Copy,
}

#[compose]
fn chip_transfer(state: model!(Manager), metrics: Metrics) -> Entity {
    let list_layout = ActionLayout::SavesList;
    let rise = metrics.save_row_height() / 2;
    let destination = state.clone();
    let position = state.clone();
    let route = state.clone();
    ui! {
        Row (
            grow: 1.0,
            min_height: 0,
            min_width: 0,
            container: true,
            column_gap: metrics.gap * 2,
            clip_children: true
        ) {
            Column (
                width: Dimension::percent(46),
                min_width: 0,
                min_height: 0,
                row_gap: metrics.gap,
                clip_children: true
            ) {
                if ${ state.delivered() } {
                    Column (grow: 1.0, min_width: 0, min_height: 0, row_gap: metrics.gap) {
                        walk ${ state.list_window() } with index by index {
                            row (state, index, metrics, list_layout, false)
                        }
                    }
                } else {
                    Row (
                        height: metrics.save_row_height(),
                        bg_color: PANEL,
                        align: AlignItems::Center,
                        padding: Padding::all(metrics.gap)
                    ) {
                        text_block (
                            ${ destination.copy_target() },
                            SECONDARY,
                            BODY_SIZE,
                            Start,
                            0,
                            1
                        )
                    }
                }
            } on SizeChanged {
                state
                    .viewport(
                        event.new.height + Fixed::from_int(metrics.gap),
                        metrics.save_row_extent(),
                    );
            }
            Column (
                grow: 1.0,
                min_width: 0,
                padding: Padding {
                    top: (rise + CHIP + metrics.gap).into(),
                    ..Default::default()
                }
            ) {
                text_block (${ state.copy_title() }, FOREGROUND, BODY_SIZE, Center, 0, 2)
            }
            View (
                position: Position::Absolute,
                left: Dimension::percent(SOURCE_X),
                top: rise + CHIP,
                width: CHIP,
                height: 2,
                bg_color: DIVIDER
            )
            if ${ !state.delivered() } {
                Image (
                    position: Position::Absolute,
                    left: Dimension::percent(SOCKET_X),
                    top: (metrics.save_row_height() - CHIP) / 2,
                    width: CHIP,
                    height: CHIP,
                    viewbox: 24,
                    color: SECONDARY,
                    src: path!(
                        M 1 2 H 8 V 4 H 3 V 8 H 1 Z M 16 2 H 23 V 8 H 21 V 4 H 16 Z M 1 16 H 3 V 20 H 21
                        V 16 H 23 V 22 H 1 Z
                    )
                )
            }
            View (
                position: Position::Absolute,
                top: rise,
                left: Dimension::percent(SOURCE_X),
                width: CHIP,
                height: CHIP
            ) [
                ChipPart::Source,
            ] {
                save_chip (false)
            }
            View (
                position: Position::Absolute,
                left: ${
                    Dimension::Percent(
                        Fixed::from_int(SOURCE_X)
                            + Fixed::from_int(SOCKET_X - SOURCE_X) * position.copy_progress(),
                    )
                },
                top: ${
                    {
                        let p = route.copy_progress();
                        let line = if route.delivered() {
                            route.list_selection().saturating_sub(route.list_window().start)
                        } else {
                            0
                        };
                        let seat = line as i32 * metrics.save_row_extent()
                            + (metrics.save_row_height() - CHIP) / 2;
                        Fixed::from_int(rise) + Fixed::from_int(seat - rise) * p
                            - Fixed::from_int(22) * Fixed::sin_deg(p * Fixed::from_int(180))
                    }
                },
                width: CHIP,
                height: CHIP
            ) [
                ChipPart::Copy,
                ActionAnchor(0, ActionLayout::SaveCopy),
            ] {
                save_chip (true)
            }
        }
    }
}

#[compose]
fn save_chip(copy: bool) -> Entity {
    ui! {
        View (grow: 1.0, container: true) {
            Image (
                position: Position::Absolute,
                width: CHIP,
                height: CHIP,
                viewbox: 24,
                color: WARNING,
                src: path!(
                    M 4 0 H 6 V 24 H 4 Z M 9 0 H 11 V 24 H 9 Z M 14 0 H 16 V 24 H 14 Z M 19 0 H 21 V
                    24 H 19 Z
                )
            )
            Image (
                position: Position::Absolute,
                width: CHIP,
                height: CHIP,
                viewbox: 24,
                color: SHELL_EDGE,
                src: path!(M 1 4 H 20 L 23 7 V 20 H 1 Z)
            )
            Image (
                position: Position::Absolute,
                width: CHIP,
                height: CHIP,
                viewbox: 24,
                color: if copy { ACCENT } else { SHELL_FACE },
                src: path!(M 3 6 H 18 L 21 9 V 17 H 3 Z)
            )
            Image (
                position: Position::Absolute,
                width: CHIP,
                height: CHIP,
                viewbox: 24,
                color: SHELL_TEXT,
                src: path!(M 5 8 H 13 V 10 H 5 Z M 5 12 H 9 V 14 H 5 Z)
            )
        }
    }
}
const SAVE_TABS: [Tab; 3] = [Tab::States, Tab::Sram, Tab::Session];
const TAB_INDICATOR_HEIGHT: i32 = 3;

#[compose]
fn shoulder(letter: &'static str) -> Entity {
    ui! {
        Column (width: 22, height: 23, shrink: 0.0) {
            Text (
                text: letter,
                font: FONT,
                font_size: 16,
                text_color: FOREGROUND,
                bg_color: DIALOG_SURFACE,
                height: 21,
                width: 22,
                border_color: DIVIDER,
                border_width: 1,
                paragraph: super::widgets::paragraph(Center, 1)
            )
            View (height: 2, bg_color: DIALOG_SHADOW)
        }
    }
}

#[compose]
fn tabs(state: model!(Manager), metrics: Metrics) -> Entity {
    let motion = state.clone();
    let size = if metrics.compact { 18 } else { 20 };
    ui! {
        Row (
            height: if metrics.compact { 37 } else { 44 },
            shrink: 0.0,
            min_width: 0,
            bg_color: PANEL,
            align: AlignItems::Center,
            padding: Padding {
                left: 6.into(),
                right: 6.into(),
                ..Default::default()
            },
            column_gap: 4
        ) {
            shoulder ("L")
            Column (grow: 1.0, min_width: 0) {
                Row (grow: 1.0, min_width: 0) {
                    walk SAVE_TABS.into_iter() with tab {
                        tab_label (state, tab, size)
                    }
                }
                View (
                    height: TAB_INDICATOR_HEIGHT,
                    container: true,
                    shrink: 0.0,
                    bg_color: DIVIDER
                ) {
                    View (
                        position: Position::Absolute,
                        left: ${ Dimension::Percent(motion.tab_marker() * Fixed::from_ratio(100, 3)) },
                        width: Dimension::Percent(Fixed::from_ratio(100, 3)),
                        height: TAB_INDICATOR_HEIGHT,
                        bg_color: ACCENT
                    )
                }
            }
            shoulder ("R")
        }
    }
}

fn tab_icon(tab: Tab) -> mirui::ui::widgets::image::ImageSource {
    match tab{
        Tab::States | Tab::Backups=>negative(PrintKind::Disk),
        Tab::Sram=>negative(PrintKind::Chip),
        Tab::Session=>path!(M 1 2 H 7 V 8 H 5 V 11 H 11 V 8 H 9 V 2 H 15 V 8 H 13 V 13 H 9 V 15 H 7 V 13 H 3 V 8 H 1 Z M 3 4 V 6 H 5 V 4 Z M 11 4 V 6 H 13 V 4 Z).into(),
    }
}
#[compose]
fn tab_label(state: model!(Manager), tab: Tab, size: u16) -> Entity {
    let label = state.clone();
    ui! {
        Row (
            grow: 1.0,
            min_width: 0,
            justify: JustifyContent::Center,
            align: AlignItems::Center,
            column_gap: 4,
            bg_color: ${
                if state.tab() == tab || tab == Tab::States && state.tab() == Tab::Backups {
                    ACCENT_DIM
                } else {
                    PANEL
                }
            }
        ) {
            if ${ state.tab() == tab || tab == Tab::States && state.tab() == Tab::Backups } {
                Image (width: 18, height: 18, viewbox: 16, src: tab_icon(tab), color: ACCENT)
            } else {
                Image (width: 18, height: 18, viewbox: 16, src: tab_icon(tab), color: FOREGROUND)
            }
            Text (
                text: ${
                    if tab == Tab::States && label.tab() == Tab::Backups {
                        Tab::Backups.label()
                    } else {
                        tab.label()
                    }
                },
                font: TITLE_FONT,
                font_size: size,
                text_color: FOREGROUND,
                paragraph: super::widgets::paragraph(Center, 1)
            )
        }
    }
}
#[compose]
fn row(
    state: model!(Manager),
    index: usize,
    metrics: Metrics,
    layout: ActionLayout,
    horizontal: bool,
) -> Entity {
    let modal = matches!(
        layout,
        ActionLayout::SavesOptions | ActionLayout::SavesModal
    );
    let name = state.clone();
    ui! {
        Column (
            grow: if horizontal { 1.0 } else { 0.0 },
            min_width: 0,
            height: metrics.save_row_height(),
            shrink: 0.0
        ) {
            Row (
                grow: 1.0,
                min_height: 0,
                min_width: 0,
                padding: Padding::all(metrics.gap),
                column_gap: metrics.gap,
                align: AlignItems::Center,
                border_width: 2,
                border_color: ${
                    if (if modal { state.selected() } else { state.list_selection() }) == index {
                        ACCENT
                    } else {
                        DIVIDER
                    }
                },
                bg_color: ${
                    if (if modal { state.selected() } else { state.list_selection() }) == index {
                        ACCENT_DIM
                    } else {
                        PANEL
                    }
                },
                transform: ${
                    mirui::types::Transform::translate(
                        Fixed::ZERO,
                        Fixed::from_int(
                            if (if modal { state.selected() } else { state.list_selection() }) == index {
                                super::motion::hop(state.age(), 2.0)
                            } else {
                                0
                            },
                        ),
                    )
                }
            ) [
                ActionAnchor(index, layout),
            ] {
                View (width: 3, height: 24, shrink: 0.0, bg_color: ACCENT)
                Column (grow: 1.0, min_width: 0, min_height: 0, justify: JustifyContent::Center) {
                    text_block (
                        ${ if modal { name.row(index).0 } else { name.record_row(index).0 } },
                        FOREGROUND,
                        TITLE_SIZE,
                        Start,
                        0,
                        1
                    )
                }
            }
            focus_shadow (
                ${ (if modal { state.selected() } else { state.list_selection() }) == index },
                if horizontal { Card } else { RowCue },
                metrics
            )
        }
    }
}
fn fact_row_height(
    state: &crate::launcher::saves::ManagerHandle,
    context: FactContext,
    index: usize,
) -> Fixed {
    state
        .fact_height(context, index)
        .max(Fixed::from_int(i32::from(TITLE_SIZE)))
        + Fixed::from_int(ROW_LEADING * 2)
}

#[cfg(test)]
#[compose]
pub(super) fn panel_facts(state: model!(Manager), metrics: Metrics) -> Entity {
    let context = FactContext::Panel;
    ui! {
        Column (
            min_width: 0,
            height: ${ facts_height(&state, context, metrics) },
            shrink: 0.0,
            row_gap: metrics.gap
        ) {
            walk ${ (0_usize..state.facts().len()).step_by(2) } with index by index {
                Row (
                    min_width: 0,
                    height: ${
                        fact_row_height(&state, context, index)
                            .max(fact_row_height(&state, context, index + 1))
                    },
                    shrink: 0.0,
                    column_gap: metrics.gap * 2
                ) {
                    fact (state, index, context)
                    if ${ index + 1 < state.facts().len() } {
                        fact (state, index + 1, context)
                    } else {
                        View (grow: 1.0, min_width: 0)
                    }
                }
            }
        }
    }
}

#[compose]
fn reading_facts(state: model!(Manager), metrics: Metrics) -> Entity {
    let context = FactContext::Reading;
    ui! {
        Column (
            min_width: 0,
            height: ${ facts_height(&state, context, metrics) },
            shrink: 0.0,
            row_gap: metrics.gap
        ) {
            walk ${ 0_usize..state.facts().len() } with index by index {
                fact (state, index, context)
            }
        }
    }
}
fn facts_height(
    state: &crate::launcher::saves::ManagerHandle,
    context: FactContext,
    metrics: Metrics,
) -> Fixed {
    let mut facts = (0..state.facts().len()).map(|index| fact_row_height(state, context, index));
    let mut total = Fixed::ZERO;
    while let Some(row) = facts.next() {
        if total > Fixed::ZERO {
            total += Fixed::from_int(metrics.gap);
        }
        let other = if context == FactContext::Panel {
            facts.next()
        } else {
            None
        };
        total += row.max(other.unwrap_or_default());
    }
    total
}

#[compose]
fn fact(state: model!(Manager), index: usize, context: FactContext) -> Entity {
    let label = state.clone();
    let value = state.clone();
    let reading = context == FactContext::Reading;
    let label_size = if reading { TITLE_SIZE } else { BODY_SIZE };
    let minimum = i32::from(TITLE_SIZE) + ROW_LEADING * 2;
    ui! {
        Row (
            grow: if reading { 0.0 } else { 1.0 },
            min_width: 0,
            height: ${ fact_row_height(&state, context, index) },
            min_height: minimum,
            shrink: 0.0,
            column_gap: if reading { i32::from(label_size) } else { 4 },
            align: AlignItems::FlexStart,
            padding: Padding {
                bottom: (ROW_LEADING * 2).into(),
                ..Default::default()
            }
        ) {
            Text (
                text: ${ label.facts().get(index).map(|f| f.label.clone()).unwrap_or_default() },
                width: i32::from(label_size) * 4,
                height: Dimension::Content,
                min_height: i32::from(label_size),
                shrink: 0.0,
                font: font(label_size),
                font_size: label_size,
                text_color: SECONDARY,
                paragraph: super::widgets::paragraph(Start, 1)
            ) [
                FONT_PAINT,
            ]
            Text (
                text: ${ value.facts().get(index).map(|f| f.value.clone()).unwrap_or_default() },
                grow: 1.0,
                min_width: 0,
                height: Dimension::Content,
                min_height: i32::from(TITLE_SIZE),
                font: font(TITLE_SIZE),
                font_size: TITLE_SIZE,
                text_color: FOREGROUND,
                paragraph: super::widgets::paragraph(Start, 0),
                clip_children: true
            ) [
                FONT_PAINT,
            ] on SizeChanged { state.measure_fact(context, index, event.new.height); }
        }
    }
}
#[compose]
pub(super) fn fastening(seed: i32) -> Entity {
    let turn = if seed & 1 == 0 { -18 } else { 18 };
    let offset = 5;
    ui! {
        Row (
            position: Position::Absolute,
            left: Dimension::percent(offset),
            top: -2,
            width: 52,
            height: 18,
            align: AlignItems::Center,
            justify: JustifyContent::Center,
            transform: mirui::types::Transform::rotate_deg(Fixed::from_int(turn))
        ) {
            if seed.rem_euclid(3) == 0 {
                View (
                    width: 52,
                    height: 16,
                    bg_color: Color::rgba(234, 195, 132, 227),
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
                ) {
                    walk 0..10 with _stripe {
                        View (width: 1, height: 10, bg_color: Color::rgba(159, 100, 55, 90))
                        View (width: 4, height: 10)
                    }
                }
            } else {
                View (width: 12, height: 12, bg_color: SHELL_EDGE, container: true) {
                    View (
                        position: Position::Absolute,
                        left: 1,
                        top: 0,
                        width: 10,
                        height: 9,
                        bg_color: ACCENT
                    )
                    View (
                        position: Position::Absolute,
                        left: 3,
                        top: 2,
                        width: 4,
                        height: 3,
                        bg_color: CARTRIDGE_PAPER
                    )
                }
            }
        }
    }
}

#[compose]
pub(super) fn legend(night: bool, key: &'static str, title: prop!(String)) -> Entity {
    use mirui::ui::theme::ThemedColor;
    let ink = if night {
        ThemedColor::from(CARTRIDGE_PAPER)
    } else {
        ThemedColor::from(FOREGROUND)
    };
    let face = if night {
        ThemedColor::from(CARTRIDGE_INK)
    } else {
        ThemedColor::from(BACKGROUND)
    };
    let fill = if key == "A" {
        ThemedColor::from(ACCENT)
    } else {
        ink
    };
    ui! {
        Row (align: AlignItems::Center, column_gap: 4, shrink: 0.0) {
            if key == "左右" || key == "上下" {
                Row (
                    width: 34,
                    height: 18,
                    bg_color: fill,
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
                ) {
                    if key == "左右" {
                        Image (
                            width: 16,
                            height: 16,
                            viewbox: 16,
                            color: face,
                            src: path!(M 12 1 L 4 8 L 12 15 Z)
                        )
                        Image (
                            width: 16,
                            height: 16,
                            viewbox: 16,
                            color: face,
                            src: path!(M 4 1 L 12 8 L 4 15 Z)
                        )
                    } else {
                        Image (
                            width: 16,
                            height: 16,
                            viewbox: 16,
                            color: face,
                            src: path!(M 1 12 L 8 4 L 15 12 Z)
                        )
                        Image (
                            width: 16,
                            height: 16,
                            viewbox: 16,
                            color: face,
                            src: path!(M 1 4 L 8 12 L 15 4 Z)
                        )
                    }
                }
            } else {
                Text (
                    text: key,
                    font: FONT,
                    font_size: 16,
                    text_color: face,
                    bg_color: fill,
                    min_width: 18,
                    height: 19,
                    padding: Padding {
                        left: 3.into(),
                        right: 3.into(),
                        ..Default::default()
                    },
                    paragraph: super::widgets::paragraph(Center, 1)
                )
            }
            Text (
                text: ${ title.get() },
                font: FONT,
                font_size: 16,
                text_color: ink,
                paragraph: super::widgets::paragraph(Start, 1)
            )
        }
    }
}

#[compose]
pub(super) fn hints(state: model!(Manager), metrics: Metrics) -> Entity {
    ui! {
        Row (grow: 1.0, min_width: 0, align: AlignItems::Center, column_gap: metrics.gap) {
            if ${ !state.busy() && !state.session_info() } {
                legend (false, "A", "确认".to_owned())
            }
            legend (false, "B", "返回".to_owned())
            View (grow: 1.0, min_width: 0)
            if ${ !state.busy() && state.page() == Page::Browse && !state.session_info() } {
                legend (false, "X", "操作".to_owned())
            }
            if ${ !state.modal() && !state.busy() && state.list_count() > 1 && !state.session_info() } {
                legend (false, "左右", "选档".to_owned())
            }
            if ${ !state.modal() && !state.busy() } {
                legend (false, "L/R", "分区".to_owned())
            }
            if ${ matches!(state.page(), Page::Confirm(_)) && state.reading_limit() > Fixed::ZERO } {
                legend (false, "L/R", "详情".to_owned())
            }
        }
    }
}

#[derive(Clone, Copy)]
enum ReadingSection {
    Session,
    Location,
}

#[component]
pub(super) struct SaveReading {
    state: model!(Manager),
    section: ReadingSection,
}
#[system(order=Animation)]
fn scroll_reading(
    nodes: query!(
        Entity,
        SaveReading,
        mirui::input::event::scroll::ScrollOffset,
        mirui::input::event::scroll::ScrollBounds
    ),
    commands: commands!(),
) {
    for (entity, node, offset, bounds) in nodes {
        let shown = match node.section {
            ReadingSection::Session => node.state.session_info() && !node.state.modal(),
            ReadingSection::Location => node.state.dialog_page() == Page::Location,
        };
        if !node.state.active() || !shown {
            continue;
        }
        node.state.reading_bounds(bounds.max_y);
        let y = node.state.reading_offset();
        if offset.y != y {
            commands.set::<super::scroll::Position>(entity, y);
        }
    }
}
#[view(component=SaveReading,systems=[scroll_reading::system()])]
pub(super) fn save_reading() {}
#[compose]
fn reading(state: model!(Manager), metrics: Metrics, section: ReadingSection) -> Entity {
    ui! {
        Column (grow: 1.0, min_width: 0, min_height: 0, clip_children: true) [
            mirui::input::event::scroll::ScrollOffset::default(),
            mirui::input::event::scroll::ScrollConfig {
                elastic: false,
                ..Default::default()
            },
            SaveReading {
                state: state.clone(),
                section,
            },
        ] {
            reading_facts (state, metrics)
        }
    }
}
