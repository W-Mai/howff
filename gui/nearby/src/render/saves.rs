use super::deferred::Pane;
use super::dialog::{ACTION_HEIGHT, button as decision_button, heading as dialog_heading};
use super::focus_surface::{
    Cue::{Card, Row as RowCue},
    focus_shadow,
};
use super::{
    deck::{ActionAnchor, ActionLayout},
    style::*,
    widgets::{control_key, control_label, text_block},
};
use crate::launcher::confirmation::Symbol;
use crate::launcher::saves::{FactContext, Manager, Page};
use howff_menu::saves::Tab;
use mirui::prelude::*;
use mirui::ui::widgets::page_view::{CreatePage, PageView};
use mirui::ui::widgets::{
    Image, Text,
    TextAlign::{Center, Start},
};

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
    let list_layout = ActionLayout::SavesList;
    let session_section = ReadingSection::Session;
    let identity = state.clone();
    let status = state.clone();
    let notice = state.clone();
    ui! {
        Column (grow: 1.0, min_width: 0, min_height: 0, row_gap: metrics.gap) {
            text_block (${ identity.identity() }, FOREGROUND, TITLE_SIZE, Start, 0, 1)
            tabs (state, metrics)
            if ${
                state.copying().is_none() && !state.busy() && !state.modal()
                    && !state.status().is_empty()
            } {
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
                        if ${ state.tab() == Tab::Session } {
                            Column (grow: 1.0, min_width: 0, min_height: 0, row_gap: metrics.gap) {
                                reading (state, metrics, session_section)
                                View (height: 2, width: 2) [
                                    ActionAnchor(0, ActionLayout::SavesList),
                                ]
                            }
                        } else {
                            Column (
                                width: Dimension::percent(46),
                                min_width: 0,
                                min_height: 0,
                                row_gap: metrics.gap,
                                clip_children: true
                            ) {
                                walk ${ state.list_window() } with index by index {
                                    row (state, index, metrics, list_layout, false)
                                }
                            } on SizeChanged {
                                state
                                    .viewport(
                                        event.new.height + Fixed::from_int(metrics.gap),
                                        metrics.save_row_extent(),
                                    );
                            }
                            Column (grow: 1.0, min_width: 0, min_height: 0, row_gap: metrics.gap) {
                                preview (state)
                                if ${ !state.preview_time().is_empty() } {
                                    text_block (${ state.preview_time() }, FOREGROUND, TITLE_SIZE, Center, 0, 1)
                                }
                            }
                        }
                    }
                }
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
        Column (position: Position::Absolute, left: 0, top: 0, width: Dimension::percent(100), height: Dimension::percent(100),
            align: AlignItems::Center, justify: JustifyContent::Center, container: true,
            bg_color: ${ Color::rgba(8, 9, 12, (state.dialog_progress() * 154).to_int() as u8) }) {
            Column (width: Dimension::percent(92), max_width: width, height: Dimension::percent(84), max_height: 296,
                padding: Padding::all(inset), row_gap: 8, border_width: 1, border_color: DIVIDER,
                bg_color: DIALOG_SURFACE) [motion, mirui::ui::OffscreenRender::default().with_opacity(0)] {
                dialog_heading (${ if state.dialog_page() == Page::Options { "存档操作" } else { "存档位置" }.to_owned() }, icon)
                if ${ state.dialog_page() == Page::Options } {
                    Column (grow: 1.0, min_height: 0, clip_children: true, row_gap: metrics.gap) {
                        walk ${ state.dialog_window() } with index by index {
                            dialog_button (state, index, options)
                        }
                    } on SizeChanged {
                        state.modal_viewport(event.new.height + Fixed::from_int(metrics.gap), ACTION_HEIGHT + metrics.gap);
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
        decision_button (${ state.dialog_row(index) }, ${ if state.dialog_selection() == index { ACCENT } else { DIVIDER } },
            index, layout, ACTION_HEIGHT, false)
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
fn tabs(state: model!(Manager), metrics: Metrics) -> Entity {
    let motion = state.clone();
    let label_height = i32::from(TITLE_SIZE) + metrics.gap * 2;
    ui! {
        Column (
            height: label_height + TAB_INDICATOR_HEIGHT,
            shrink: 0.0,
            min_width: 0,
            bg_color: PANEL,
            clip_children: true
        ) {
            Row (min_width: 0, height: label_height, shrink: 0.0) {
                walk SAVE_TABS.into_iter() with tab {
                    tab_label (state, tab)
                }
            }
            View (height: TAB_INDICATOR_HEIGHT, min_width: 0, container: true, bg_color: DIVIDER) {
                View (
                    position: Position::Absolute,
                    left: ${ Dimension::Percent(motion.tab_marker() * Fixed::from_ratio(100, 3)) },
                    width: Dimension::Percent(Fixed::from_ratio(100, 3)),
                    height: TAB_INDICATOR_HEIGHT,
                    bg_color: ACCENT
                )
            }
        }
    }
}

#[compose]
fn tab_label(state: model!(Manager), tab: Tab) -> Entity {
    let label = state.clone();
    ui! {
        Column (
            grow: 1.0,
            min_width: 0,
            justify: JustifyContent::Center,
            bg_color: ${ if state.tab() == tab || tab == Tab::States && state.tab() == Tab::Backups { ACCENT_DIM } else { PANEL } }
        ) {
            text_block (
                ${ if tab == Tab::States && label.tab() == Tab::Backups { Tab::Backups.label() } else { tab.label() } },
                FOREGROUND, TITLE_SIZE, Center, 0, 1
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
                    height: ${ fact_row_height(&state, context, index)
                        .max(fact_row_height(&state, context, index + 1)) },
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
            column_gap: 4,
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
fn preview(state: model!(Manager)) -> Entity {
    ui! {
        View (
            grow: 1.0,
            min_height: 48,
            min_width: 0,
            container: true,
            clip_children: true,
            border_width: 2,
            border_color: DIVIDER,
            bg_color: PANEL
        ) {
            Row (
                position: Position::Absolute,
                left: Dimension::percent(50),
                top: Dimension::percent(50),
                width: 32,
                height: 32,
                transform: ${ mirui::types::Transform::translate(Fixed::from_int(-16), Fixed::from_int(-16)) }
            ) {
                Image (
                    src: path!(M 2 1 H 12 L 15 4 V 15 H 1 V 1 Z M 4 2 V 6 H 11 V 2 Z M 4 9 V 14 H 12 V 9 Z),
                    viewbox: 16,
                    width: 32,
                    height: 32,
                    color: SECONDARY
                )
            }
            if ${ !state.image().is_empty() } {
                Column (
                    position: Position::Absolute,
                    left: 0,
                    top: 0,
                    width: Dimension::percent(100),
                    height: Dimension::percent(100)
                ) {
                    walk ${ Some(state.image()) } with source by source.clone() {
                        Image (
                            src: source.clone(),
                            position: Position::Absolute,
                            left: ${ (state.preview_size().width - state.image_extent().width) / Fixed::from_int(2) },
                            top: ${ (state.preview_size().height - state.image_extent().height) / Fixed::from_int(2) },
                            width: ${ state.image_extent().width },
                            height: ${ state.image_extent().height },
                            transform: ${ mirui::types::Transform::translate(Fixed::ZERO, (Fixed::ONE - state.preview_progress()) * 10) }
                        )
                    }
                }
            }
        } on SizeChanged { state.resize_preview(event.new); }
    }
}
#[compose]
pub(super) fn hints(state: model!(Manager), metrics: Metrics) -> Entity {
    ui! {
        Row (grow: 1.0, min_width: 0, align: AlignItems::Center, column_gap: metrics.gap) {
            if ${ !state.busy() && state.tab() != Tab::Session } {
                control_key ("A", metrics, true)
                control_label ("确认", metrics)
            }
            control_key ("B", metrics, false)
            control_label ("返回", metrics)
            View (grow: 1.0, min_width: 0)
            if ${ !state.busy() && state.page() == Page::Browse && state.tab() != Tab::Session } {
                control_key ("X", metrics, false)
                control_label ("操作", metrics)
            }
            if ${ !state.modal() && !state.busy() } {
                control_key ("左右", metrics, false)
                control_label ("分区", metrics)
            }
            if ${ matches!(state.page(), Page::Confirm(_)) && state.reading_limit() > Fixed::ZERO } {
                control_key ("L/R", metrics, false)
                control_label ("详情", metrics)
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
            ReadingSection::Session => node.state.tab() == Tab::Session && !node.state.modal(),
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
