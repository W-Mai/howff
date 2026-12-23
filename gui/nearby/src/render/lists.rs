use super::artwork::{preview, room_preview};
use super::choices::choice;
use super::consoles::{ConsolePreview, RowConsole};
use super::discovery::{self, caption as discovery_caption};
use super::focus_surface::{Cue, paint_shadow};
use super::library::search_icon;
use super::pixel::Stage::Search;
use super::reading::title_strip;
use super::selection::FocusTarget;
use super::widgets::hold_badge;
use super::{
    Section,
    pixel::{self, art},
    rows::Row,
    state::DisplayState,
    style::*,
    widgets::{caption, shadow, text_block},
};
use super::{
    deferred::Pane,
    vista::{landscape, shoreline},
};
use crate::render::motion::timing::SNAPPY;
use mirui::anim::Spring;
use mirui::prelude::*;
use mirui::types::Transform;
use mirui::ui::widgets::TextAlign::{Center, Start};
use mirui::ui::widgets::page_view::CreatePage;

// Sheet contents keep their layout coordinates while the viewports move and clip.
const DECK_PEEK: Fixed = Fixed::from_ratio(19, 100);
const DECK_FULL: Fixed = Fixed::from_ratio(81, 100);
const DECK_MIN_SCALE: Fixed = Fixed::from_ratio(44, 100);
const ROW_ACTOR_SHARE: i32 = 18;

fn sheet_scale(expansion: Fixed) -> Fixed {
    DECK_MIN_SCALE + (Fixed::ONE - DECK_MIN_SCALE) * expansion
}

fn sheet_transform(expansion: Fixed, height: Fixed) -> mirui::types::Transform {
    let scale = sheet_scale(expansion);
    // The widget transform pivots around its center; keep its painted top at zero.
    mirui::types::Transform::translate(Fixed::ZERO, (scale - Fixed::ONE) * height * DECK_FULL / 2)
        .compose(&mirui::types::Transform::scale(scale, scale))
}

fn sheet_share(expansion: Fixed) -> Fixed {
    DECK_PEEK + (DECK_FULL - DECK_PEEK) * expansion
}

// The folded sheet exposes the actions at native font size. Reveal the
// illustrated controls as the same spring moves the sheet into view.
#[compose]
fn mode_preview(state: model!(DisplayState), metrics: Metrics) -> Entity {
    let size = if metrics.compact {
        BODY_SIZE
    } else {
        TITLE_SIZE
    };
    ui! {
        Row (
            position: Position::Absolute,
            left: 0,
            top: 0,
            width: Dimension::percent(100),
            height: ${ state.deck_height() * DECK_PEEK },
            visible: ${ state.deck() < Fixed::HALF },
            transform: ${
                Transform::translate(
                    Fixed::ZERO,
                    -state.deck_height() * DECK_PEEK * state.deck() * 2,
                )
            },
            padding: Padding::all(metrics.gap),
            column_gap: metrics.choice_gap(),
            bg_color: BACKGROUND
        ) [
            mirui::ui::IgnoreHitTest,
        ] {
            walk super::choices::MODE_CARDS.into_iter() with card {
                Column (grow: 1.0, min_width: 0) {
                    Row (
                        grow: 1.0,
                        min_height: 0,
                        align: AlignItems::Center,
                        justify: JustifyContent::Center,
                        column_gap: metrics.gap,
                        bg_color: PANEL,
                        border_color: DIVIDER,
                        border_width: 1
                    ) {
                        if card.0 == 0 {
                            Image (
                                width: size as i32,
                                height: size as i32,
                                color: FOREGROUND,
                                viewbox: 16,
                                src: path!(
                                    M 1 1 H 7 V 8 H 5 V 9 H 11 V 8 H 9 V 1 H 15 V 8 H 13 V 11 H 9 V 13 H 13 V 15 H 3
                                    V 13 H 7 V 11 H 3 V 8 H 1 Z M 3 3 V 6 H 5 V 3 Z M 11 3 V 6 H 13 V 3 Z
                                )
                            )
                        } else {
                            Image (
                                width: size as i32,
                                height: size as i32,
                                color: FOREGROUND,
                                viewbox: 16,
                                src: path!(M 1 2 H 4 V 14 H 1 Z M 6 2 H 9 V 14 H 6 Z M 10 3 L 13 2 L 16 13 L 13 14 Z)
                            )
                        }
                        Text (
                            card.1,
                            width: Dimension::Content,
                            height: Dimension::Content,
                            font: font(size),
                            font_size: size,
                            text_color: FOREGROUND,
                            paragraph: super::widgets::paragraph(Center, 1)
                        ) [
                            FONT_PAINT,
                        ]
                    }
                    shadow (metrics)
                }
            }
        }
    }
}

#[compose]
pub(super) fn lobby(state: model!(DisplayState), metrics: Metrics) -> Entity {
    ui! {
        Column (id: "discovery_deck", grow: 1.0, min_height: 0, container: true) {
            walk [false, true].into_iter() with actions {
                Column (
                    position: Position::Absolute,
                    width: Dimension::percent(100),
                    top: 0,
                    height: ${
                        Dimension::Percent(
                            sheet_share(if actions { state.deck() } else { Fixed::ONE - state.deck() })
                                * Fixed::from_int(100),
                        )
                    },
                    transform: ${
                        mirui::types::Transform::translate(
                            Fixed::ZERO,
                            if actions {
                                state.deck_height() * sheet_share(Fixed::ONE - state.deck())
                            } else {
                                Fixed::ZERO
                            },
                        )
                    },
                    shrink: 0.0,
                    container: true,
                    min_height: 0,
                    clip_children: true
                ) {
                    Column (
                        position: Position::Absolute,
                        width: Dimension::percent(100),
                        height: @(id("discovery_deck").height as deck_height) { deck_height * DECK_FULL },
                        top: 0,
                        transform: ${
                            sheet_transform(
                                if actions { state.deck() } else { Fixed::ONE - state.deck() },
                                state.deck_height(),
                            )
                        },
                        shrink: 0.0,
                        row_gap: metrics.gap,
                        padding: Padding::all(metrics.gap)
                    ) [
                        super::cache::SettledLayerCache {
                            state: state.clone(),
                            backdrop: false,
                        },
                        super::deck::ActorScope::Pane(
                            if actions { crate::model::Page::Mode } else { crate::model::Page::Lobby },
                        ),
                    ] {
                        if actions {
                            choice (
                                super::state::PageKey {
                                    page: crate::model::Page::Mode,
                                    network_only: false,
                                    library: crate::model::LibraryKind::Directory,
                                },
                                state,
                                metrics
                            )
                        } else {
                            discovery_status (state, metrics)
                            rooms (state, metrics)
                        }
                    }
                    if actions {
                        mode_preview (state, metrics)
                    }
                }
            }
        } on SizeChanged { state.set_deck_height(event.new.height); }
    }
}

#[compose]
fn row_signal(state: model!(DisplayState), row: model!(Row), metrics: Metrics) -> Entity {
    ui! {
        View (width: 30, height: if metrics.compact { 26 } else { 30 }, shrink: 0.0) {
            View (grow: 1.0, width: Dimension::percent(100)) [
                pixel::SignalSprite {
                    state: state.clone(),
                    row: row.clone(),
                },
            ]
        }
    }
}

#[event]
fn create_campsite(_event: event!(CreatePage<Pane>), state: model!(DisplayState)) -> Entity {
    let settings = res!(super::state::DisplayRuntime).with(|runtime| runtime.state.settings());
    ui! {
        View (grow: 1.0, container: true) {
            landscape (settings, state.shelf())
        }
    }
}

#[compose]
pub(super) fn rooms(state: model!(DisplayState), metrics: Metrics) -> Entity {
    let initial_beacon = state.rooms().is_empty();
    let slots = Signal::new(super::state::ROOM_WINDOW);
    let measured_slots = slots.clone();
    let capacity = slots.clone();
    ui! {
        Column (grow: 1.0, min_width: 0, min_height: 0, container: true, clip_children: true) {
            Column (
                position: Position::Absolute,
                top: 0,
                left: 0,
                height: Dimension::percent(100),
                width: Dimension::percent(100),
                min_height: 0,
                bg_color: PANEL,
                visible: ${ initial_beacon }
            ) [
                discovery::Layer::Beacon,
            ] {
                Column (grow: 1.0, min_height: 0, container: true, clip_children: true) {
                    PageView (
                        position: Position::Absolute,
                        top: 0,
                        left: 0,
                        width: Dimension::percent(100),
                        height: Dimension::percent(135),
                        page: Pane::Campsite
                    ) on CreatePage(create_campsite::callback(state.clone()))
                    View (height: Dimension::percent(54), shrink: 0.0)
                    art (state, Search, if metrics.compact { 40 } else { 72 })
                }
                Row (
                    height: if metrics.tiny { 27 } else { 36 },
                    padding: Padding::all(4),
                    shrink: 0.0,
                    bg_color: BACKGROUND,
                    border_width: 2,
                    border_color: ACCENT,
                    align: AlignItems::Center,
                    column_gap: metrics.gap
                ) {
                    Image (
                        width: 18,
                        height: 18,
                        viewbox: 16,
                        color: ACCENT,
                        src: path!(
                            M 4 1 H 12 V 3 H 4 Z M 1 3 H 4 V 5 H 1 Z M 12 3 H 15 V 5 H 12 Z M 5 6 H 11 V 8 H
                            5 Z M 3 8 H 5 V 10 H 3 Z M 11 8 H 13 V 10 H 11 Z M 7 11 H 9 V 14 H 7 Z
                        )
                    )
                    Column (grow: 1.0, min_width: 0, justify: JustifyContent::Center) {
                        caption (
                            "请好友在另一台掌机上创建房间",
                            FOREGROUND,
                            metrics.small,
                            Start,
                            LABEL_LEADING
                        )
                    }
                }
                shadow (metrics)
            }
            Column (
                grow: 1.0,
                min_width: 0,
                min_height: 0
            ) [
                discovery::Layer::Results,
            ] {
                View (height: discovery::HEADER_HEIGHT, shrink: 0.0)
                Row (grow: 1.0, min_height: 0, column_gap: metrics.gap, container: true) {
                    walk ${
                        (!state.room_art() && !state.rooms().is_empty()
                            && state.rooms().len() * 2 <= capacity.get())
                            .then_some(())
                    } with _bank {
                        shoreline ()
                    }
                    Column (grow: 3.0, min_width: 0, min_height: 0, row_gap: metrics.gap) [
                        Section::FocusList,
                    ] {
                        walk ${
                            let rooms = state.rooms();
                            let limit = slots.get();
                            let first = rooms.get(0).map_or(0, |row| row.index());
                            let cursor = state.room_cursor().saturating_sub(first);
                            let offset = cursor
                                .saturating_add(1)
                                .saturating_sub(limit)
                                .min(rooms.len().saturating_sub(limit));
                            rooms.entries().skip(offset).take(limit)
                        } with item by item.0 {
                            list_row (state, item.1, metrics, true, false)
                        }
                    } on SizeChanged {
                        let capacity = ((event.new.height.to_int() + metrics.gap)
                            / (metrics.row_min_height() + metrics.gap))
                            .clamp(1, super::state::ROOM_WINDOW as i32) as usize;
                        if measured_slots.get_untracked() != capacity {
                            measured_slots.set(capacity);
                        }
                    }
                    if ${ state.room_art() } {
                        Column (grow: 2.0, min_width: 0, min_height: 0) {
                            room_preview (state)
                            text_block (
                                ${ state.room_game() },
                                FOREGROUND,
                                metrics.title,
                                Center,
                                LABEL_LEADING,
                                2
                            )
                            shadow (metrics)
                        }
                    }
                }
            }
            discovery_caption (state, metrics)
        }
    }
}

#[compose]
fn machine_backdrop() -> Entity {
    ui! {
        View (
            position: Position::Absolute,
            top: 0,
            left: 0,
            width: Dimension::percent(100),
            height: Dimension::percent(100)
        ) [
            mirui::ui::IgnoreHitTest,
        ] {
            Image (
                width: Dimension::percent(100),
                height: @(width as w) { w },
                shrink: 0.0,
                viewbox: 336,
                color: Color::rgba(135, 135, 135, 36),
                src: path!(
                    M 24 0 H 25 V 336 H 24 Z M 0 24 H 336 V 25 H 0 Z M 48 0 H 49 V 336 H 48 Z M 0 48
                    H 336 V 49 H 0 Z M 72 0 H 73 V 336 H 72 Z M 0 72 H 336 V 73 H 0 Z M 96 0 H 97 V
                    336 H 96 Z M 0 96 H 336 V 97 H 0 Z M 120 0 H 121 V 336 H 120 Z M 0 120 H 336 V
                    121 H 0 Z M 144 0 H 145 V 336 H 144 Z M 0 144 H 336 V 145 H 0 Z M 168 0 H 169 V
                    336 H 168 Z M 0 168 H 336 V 169 H 0 Z M 192 0 H 193 V 336 H 192 Z M 0 192 H 336 V
                    193 H 0 Z M 216 0 H 217 V 336 H 216 Z M 0 216 H 336 V 217 H 0 Z M 240 0 H 241 V
                    336 H 240 Z M 0 240 H 336 V 241 H 0 Z M 264 0 H 265 V 336 H 264 Z M 0 264 H 336 V
                    265 H 0 Z M 288 0 H 289 V 336 H 288 Z M 0 288 H 336 V 289 H 0 Z M 312 0 H 313 V
                    336 H 312 Z M 0 312 H 336 V 313 H 0 Z
                )
            )
            Image (
                position: Position::Absolute,
                left: 7,
                top: 7,
                width: 22,
                height: 22,
                viewbox: 22,
                color: ACCENT,
                src: path!(M 0 0 H 22 V 2 H 2 V 22 H 0 Z)
            )
            Image (
                position: Position::Absolute,
                left: @(width as full) { full - Fixed::from_int(29) },
                top: @(height as full) { full - Fixed::from_int(29) },
                width: 22,
                height: 22,
                viewbox: 22,
                color: ACCENT,
                src: path!(M 22 22 H 0 V 20 H 20 V 0 H 22 Z)
            )
        }
    }
}

#[compose]
pub(super) fn games(state: model!(DisplayState), metrics: Metrics, platforms: bool) -> Entity {
    ui! {
        Column (grow: 1.0, min_width: 0, min_height: 0, row_gap: metrics.gap) {
            Row (
                grow: 1.0,
                min_height: 0,
                column_gap: if platforms { metrics.gap * 2 } else { metrics.gap }
            ) {
                Column (grow: if platforms { 38.0 } else { 59.0 }, min_width: 0, min_height: 0) {
                    listing (state, metrics, platforms)
                }
                Column (
                    grow: if platforms { 62.0 } else { 41.0 },
                    min_width: 0,
                    min_height: 0,
                    row_gap: metrics.gap
                ) {
                    if platforms {
                        Column (
                            id: "platform_previews",
                            container: true,
                            border_color: DIVIDER,
                            border_width: 1,
                            grow: 1.0,
                            min_height: 0,
                            bg_color: PANEL,
                            clip_children: true
                        ) {
                            machine_backdrop ()
                            View (grow: 1.0, min_height: 0, min_width: 0) [
                                ConsolePreview {
                                    state: state.clone(),
                                },
                            ]
                            Row (
                                height: metrics.preview_title_height(),
                                shrink: 0.0,
                                justify: JustifyContent::Center,
                                padding: Padding {
                                    left: metrics.gap.into(),
                                    right: metrics.gap.into(),
                                    ..Default::default()
                                }
                            ) {
                                title_strip (state, true)
                            }
                            View (height: Dimension::percent(10), shrink: 0.0)
                        }
                    } else {
                        preview (state, metrics)
                    }
                }
            }
            if !platforms {
                Row (
                    height: metrics.preview_title_height(),
                    align: AlignItems::Center,
                    shrink: 0.0,
                    column_gap: metrics.gap,
                    bg_color: BACKGROUND
                ) {
                    View (width: 4, height: 18, shrink: 0.0, bg_color: ACCENT)
                    title_strip (state, false)
                    if ${ state.shows_netplay_hint() } {
                        hold_badge (false)
                    }
                }
            }
        }
    }
}

#[compose]
pub(super) fn game_rows(state: model!(DisplayState), metrics: Metrics) -> Entity {
    ui! {
        listing (state, metrics, false)
    }
}

#[compose]
fn listing(state: model!(DisplayState), metrics: Metrics, platforms: bool) -> Entity {
    let minimum = if platforms {
        metrics.platform_row_min_height()
    } else {
        metrics.library_row_min_height()
    };
    let empty = state.clone();
    ui! {
        Column (
            grow: 1.0,
            min_height: 0,
            row_gap: metrics.gap
        ) [
            Section::FocusList,
        ] {
            if ${ state.entries().is_empty() } {
                Column (grow: 1.0, min_height: 0) {
                    Column (
                        grow: 1.0,
                        bg_color: PANEL,
                        justify: JustifyContent::Center,
                        align: AlignItems::Center,
                        row_gap: metrics.gap * 2,
                        padding: Padding::all(metrics.inset)
                    ) {
                        Row (
                            height: 48,
                            width: 96,
                            shrink: 0.0,
                            column_gap: metrics.gap,
                            align: AlignItems::Center,
                            justify: JustifyContent::Center
                        ) {
                            search_icon (32)
                            View (width: 32, height: 48, shrink: 0.0) [
                                super::deck::ActorAnchor(Search),
                            ]
                        }
                        caption (
                            ${ empty.library_placeholder().title().to_owned() },
                            SECONDARY,
                            metrics.body,
                            Center,
                            LABEL_LEADING
                        )
                        Row (height: 4, column_gap: metrics.gap, justify: JustifyContent::Center) {
                            walk 0..3 with index {
                                View (
                                    width: 4,
                                    height: 4,
                                    bg_color: ${
                                        if matches!(
                                            state.library_placeholder(), super::state::LibraryPlaceholder::Searching |
                                            super::state::LibraryPlaceholder::Loading |
                                            super::state::LibraryPlaceholder::Preparing
                                        ) {
                                            state.activity()[index]
                                        } else {
                                            Color::rgba(0, 0, 0, 0)
                                        }
                                    }
                                )
                            }
                        }
                    }
                    shadow (metrics)
                }
            } else {
                Column (grow: 1.0, min_height: 0, row_gap: metrics.gap) {
                    walk ${
                        let rows = state.list_layout().rows();
                        let first = state
                            .library_selection()
                            .saturating_sub(rows - 1)
                            .min(state.entries().len().saturating_sub(rows));
                        state.entries().entries().skip(first).take(rows).collect::<Vec<_>>()
                    } with item by item.0 {
                        list_row (state, item.1, metrics, false, platforms)
                    }
                }
            }
        } on SizeChanged { state.list_layout().resize(event.new.height, minimum, metrics.gap); }
    }
}

#[compose]
fn row_label(row: model!(Row), size: u16, title: bool, lines: u16) -> Entity {
    let content = row.clone();
    let colors = row;
    ui! {
        super::widgets::text_block (
            ${
                if title { content.platform_label().map_or_else(||content.label(true),str::to_owned) }
                else {content.label(false)}
            },
            ${ {
                if !colors.available() {
                    DISABLED
                } else if title {
                    FOREGROUND
                } else {
                    SECONDARY
                }
            } },
            size,
            Start,
            ROW_LEADING,
            lines
        )
    }
}

#[compose]
fn platform_glyph(state: model!(DisplayState), item: model!(Row), metrics: Metrics) -> Entity {
    let size = if metrics.compact { 18 } else { 24 };
    let active = item.clone();
    let idle = item.clone();
    ui! {
        View (width: size, height: size, shrink: 0.0) {
            if ${ state.selected() == Some(item.index()) } {
                Image (
                    width: size,
                    height: size,
                    viewbox: 16,
                    color: ACCENT,
                    src: ${
                        mirui::ui::widgets::image::ImageSource::Vector(
                            super::consoles::glyph(active.platform()),
                        )
                    }
                )
            } else {
                Image (
                    width: size,
                    height: size,
                    viewbox: 16,
                    color: FOREGROUND,
                    src: ${
                        mirui::ui::widgets::image::ImageSource::Vector(
                            super::consoles::glyph(idle.platform()),
                        )
                    }
                )
            }
        }
    }
}

#[compose]
fn platform_icon(row: model!(Row)) -> Entity {
    ui! {
        View (width: 24, height: 24, shrink: 0.0) [
            super::cache::GpuLayerCache,
            RowConsole { row },
        ]
    }
}

#[compose]
fn list_row(
    state: model!(DisplayState),
    item: model!(Row),
    metrics: Metrics,
    has_signal: bool,
    platforms: bool,
) -> Entity {
    let color_index = item.clone();
    let face_state = state.clone();
    let face_index = item.clone();
    let shadow_state = state.clone();
    let shadow_item = item.clone();
    let accent_index = item.clone();
    let available = item.clone();
    let count = item.clone();
    let marker = item.clone();
    let favorite = item.clone();
    ui! {
        Column (
            grow: 1.0,
            min_height: if has_signal {
                metrics.row_min_height()
            } else if platforms {
                metrics.platform_row_min_height()
            } else {
                metrics.library_row_min_height()
            },
            max_height: if has_signal {
                metrics.row_height()
            } else {
                metrics.library_row_height().max(metrics.library_row_min_height())
            },
            min_width: 0
        ) {
            Row (
                grow: 1.0,
                min_height: 0,
                padding: if platforms && !metrics.compact {
                    Padding {
                        left: 10.into(),
                        ..metrics.row_padding()
                    }
                } else {
                    metrics.row_padding()
                },
                column_gap: metrics.gap,
                transform: ${
                    if has_signal {
                        Transform::IDENTITY
                    } else {
                        Transform::translate(
                            Fixed::ZERO,
                            -face_state.surface_focus().at(face_index.index())
                                * (if metrics.compact { 2 } else { 3 }),
                        )
                    }
                },
                bg_color: ${
                    if state.selected() == Some(color_index.index()) {
                        if platforms { DIALOG_SURFACE } else { ACCENT_DIM }
                    } else if platforms {
                        SKY
                    } else {
                        PANEL
                    }
                },
                align: AlignItems::Center
            ) [
                if has_signal {
                    FocusTarget::row(item.clone()).scoped(crate::model::Page::Rooms)
                } else {
                    FocusTarget::row(item.clone())
                },
            ] {
                if platforms {
                    platform_glyph (state, marker.clone(), metrics)
                } else {
                    View (
                        width: metrics.rail_width(),
                        height: Dimension::percent(100),
                        shrink: 0.0,
                        bg_color: ${
                            if available.available() && state.selected() == Some(accent_index.index()) {
                                ACCENT
                            } else {
                                DIVIDER
                            }
                        }
                    )
                    if !has_signal {
                        platform_icon (marker)
                    }
                }
                Column (grow: 1.0, min_width: 0, justify: JustifyContent::Center) {
                    row_label (
                        item.clone(),
                        if has_signal { metrics.row_title } else { TITLE_SIZE },
                        true,
                        1
                    )
                    if ${
                        !platforms
                            && (has_signal || item.directory() || !item.available()
                                || state.page_key().page == crate::model::Page::Candidates
                                || state.page_key().library == crate::model::LibraryKind::Search)
                    } {
                        row_label (item.clone(), metrics.row_detail, false, 1)
                    }
                }
                if platforms {
                    Text (
                        text: ${ count.game_count().map_or_else(|| "统计中".to_owned(), |n| format!("{n} 款")) },
                        width: Dimension::Content,
                        shrink: 0.0,
                        height: Dimension::Content,
                        font: font(metrics.row_detail),
                        font_size: metrics.row_detail,
                        text_color: SECONDARY,
                        paragraph: super::widgets::paragraph(Center, 1)
                    ) [
                        FONT_PAINT,
                    ]
                }
                if ${ !has_signal && favorite.favorite() } {
                    Image (
                        src: path!(
                            M 8 0 H 12 V 4 H 20 V 8 H 16 V 12 H 18 V 20 H 12 V 16 H 8 V 20 H 2 V 12 H 4 V 8 H
                            0 V 4 H 8 Z
                        ),
                        viewbox: 20,
                        width: 12,
                        height: 12,
                        shrink: 0.0,
                        color: WARNING
                    )
                }
                View (
                    width: Dimension::percent(if platforms { 9 } else { ROW_ACTOR_SHARE }),
                    min_width: if platforms { 15 } else { 32 },
                    shrink: 0.0
                )
                if has_signal {
                    row_signal (state, item, metrics)
                }
            }
            if platforms {
                View (height: metrics.shadow_height(), shrink: 0.0, bg_color: SHELL_EDGE)
            } else {
                View (height: metrics.shadow_height(), shrink: 0.0) [
                    ListingShadow {
                        state: shadow_state,
                        row: shadow_item,
                        room: has_signal,
                    },
                ]
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct RiseFrame {
    current: Option<(usize, Fixed)>,
    previous: Option<(usize, Fixed)>,
}

impl RiseFrame {
    pub(super) fn at(self, index: usize) -> Fixed {
        [self.current, self.previous]
            .into_iter()
            .flatten()
            .find_map(|(row, rise)| (row == index).then_some(rise))
            .unwrap_or_default()
            .clamp(Fixed::ZERO, Fixed::ONE)
    }
}

#[derive(Default)]
pub(super) struct RowRise {
    current: Option<(usize, Spring)>,
    previous: Option<(usize, Spring)>,
}

impl RowRise {
    pub(super) fn select(&mut self, index: Option<usize>, raised: bool) {
        let target = if raised { Fixed::ONE } else { Fixed::ZERO };
        if self.current.map(|(row, _)| row) == index {
            if let Some((_, motion)) = &mut self.current {
                motion.retarget(target, None);
            }
            return;
        }
        if index.is_some() && self.previous.map(|(row, _)| row) == index {
            std::mem::swap(&mut self.current, &mut self.previous);
            if let Some((_, motion)) = &mut self.current {
                motion.retarget(target, None);
            }
        } else {
            let initial = if self.current.is_none() && self.previous.is_none() {
                target
            } else {
                Fixed::ZERO
            };
            self.previous = self.current.take();
            self.current = index.map(|row| (row, Spring::preset(initial, target, SNAPPY)));
        }
        if let Some((_, motion)) = &mut self.previous {
            motion.retarget(Fixed::ZERO, None);
        }
    }

    pub(super) fn advance(&mut self, delta: u16) {
        if let Some((_, motion)) = &mut self.current {
            motion.tick(delta);
        }
        if let Some((_, motion)) = &mut self.previous {
            motion.tick(delta);
            if motion.is_settled() {
                self.previous = None;
            }
        }
    }

    pub(super) fn frame(&self) -> RiseFrame {
        RiseFrame {
            current: self.current.map(|(row, motion)| (row, motion.value())),
            previous: self.previous.map(|(row, motion)| (row, motion.value())),
        }
    }
}

#[component]
struct ListingShadow {
    state: model!(DisplayState),
    row: model!(Row),
    room: bool,
}

#[view(component = ListingShadow, invalidation = Visual)]
pub(super) fn listing_shadow(
    listing: component!(),
    state: model!(component.state, watch(surface_focus)),
    row: model!(component.row, watch(index, available)),
    theme: res!(mirui::ui::theme::Theme),
    paint: paint!(),
) {
    let cue = if listing.room { Cue::Row } else { Cue::Depth };
    let rise = if !listing.room || row.available {
        state.surface_focus().at(row.index)
    } else {
        Fixed::ZERO
    };
    paint_shadow(paint, &theme, cue, rise);
}

#[compose]
fn discovery_status(state: model!(DisplayState), metrics: Metrics) -> Entity {
    ui! {
        caption (${ state.status() }, SECONDARY, metrics.small, Start, LABEL_LEADING)
    }
}
