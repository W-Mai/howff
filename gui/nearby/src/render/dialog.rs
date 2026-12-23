use super::{
    deck::{ActionAnchor, ActionLayout},
    style::*,
};
use crate::launcher::confirmation::{Confirmation, Copy, Kind, Symbol};
use mirui::prelude::*;
use mirui::ui::widgets::{
    TextAlign,
    TextAlign::{Center, End, Start},
};

pub(super) const HEADING_HEIGHT: i32 = 38;
pub(super) const ACTION_HEIGHT: i32 = 42;
pub(super) const FOOT_SHADOW: i32 = 5;
const BODY_GAP: i32 = 8;
const SUBJECT_HEIGHT: i32 = 60;
const SUBJECT_LINE: i32 = 26;
const DETAIL_LINE: i32 = 18;
const MESSAGE_LINE: i32 = 22;
const SUBJECT_SIZE: u16 = 20;
const ACTION_SIZE: u16 = 18;
const MESSAGE_SIZE: u16 = 16;
const DETAIL_SIZE: u16 = 14;

#[component]
pub(super) struct ConfirmationAction(pub bool);

#[compose]
fn glyph(kind: prop!(Symbol), size: i32, color: ColorToken) -> Entity {
    ui! {
        Image (
            src: ${ icon(kind.get()) },
            viewbox: 24,
            width: size,
            height: size,
            shrink: 0.0,
            color: color
        )
    }
}

pub(super) fn icon(kind: Symbol) -> mirui::ui::widgets::image::ImageSource {
    let path = match kind {
        Symbol::Save => {
            path!(M 3 3 H 18 V 5 H 20 V 7 H 21 V 21 H 3 Z M 6 5 V 11 H 16 V 5 H 14 V 9 H 11 V 5 Z M 6 14 V 19 H 18 V 14 Z)
        }
        Symbol::Guard => {
            path!(M 4 4 H 9 V 2 H 15 V 4 H 20 V 15 H 18 V 18 H 15 V 20 H 12 V 22 H 11 V 20 H 8 V 18 H 6 V 15 H 4 Z M 10 12 L 8 10 L 6 12 L 10 16 L 17 9 L 15 7 Z)
        }
        Symbol::Settings => {
            path!(M 3 5 H 21 V 7 H 3 Z M 6 3 H 10 V 9 H 6 Z M 3 11 H 21 V 13 H 3 Z M 14 9 H 18 V 15 H 14 Z M 3 17 H 21 V 19 H 3 Z M 8 15 H 12 V 21 H 8 Z)
        }
        Symbol::Friend => {
            path!(M 4 4 H 10 V 10 H 4 Z M 14 4 H 20 V 10 H 14 Z M 2 12 H 12 V 20 H 2 Z M 14 12 H 22 V 20 H 14 Z)
        }
        Symbol::Home => path!(M 2 10 L 12 2 L 22 10 H 20 V 21 H 4 V 10 Z M 10 14 H 14 V 19 H 10 Z),
        Symbol::Update => {
            path!(M 10 3 H 14 V 10 H 19 L 12 17 L 5 10 H 10 Z M 3 17 H 6 V 19 H 18 V 17 H 21 V 22 H 3 Z)
        }
        Symbol::Network => {
            path!(M 2 5 H 22 V 8 H 2 Z M 6 10 H 18 V 13 H 6 Z M 10 15 H 14 V 19 H 10 Z)
        }
        Symbol::Power => {
            path!(M 10 2 H 14 V 12 H 10 Z M 6 5 H 8 V 9 H 5 V 16 H 8 V 19 H 16 V 16 H 19 V 9 H 16 V 5 H 18 V 7 H 21 V 18 H 18 V 21 H 6 V 18 H 3 V 7 H 6 Z)
        }
    };
    path.into()
}

#[compose]
pub(super) fn heading(title: prop!(String), symbol: prop!(Symbol)) -> Entity {
    ui! {
        Column (min_width: 0, height: HEADING_HEIGHT + 1, shrink: 0.0) {
            Row (
                min_width: 0,
                height: HEADING_HEIGHT,
                shrink: 0.0,
                align: AlignItems::Center,
                column_gap: 9,
                padding: Padding {
                    bottom: 6.into(),
                    ..Default::default()
                }
            ) {
                glyph (symbol, 21, ACCENT)
                line (title, FOREGROUND, TITLE_SIZE, 32, Start)
            }
            View (height: 1, bg_color: DIVIDER, shrink: 0.0)
        }
    }
}

#[compose]
pub(super) fn line(
    value: prop!(String),
    color: ColorToken,
    size: u16,
    height: i32,
    align: TextAlign,
) -> Entity {
    ui! {
        Column (grow: 1.0, min_width: 0, height: height) {
            Text (
                text: ${ value },
                width: Dimension::percent(100),
                min_width: 0,
                height: height,
                min_height: height,
                font: TITLE_FONT,
                font_size: size,
                text_color: color,
                paragraph: super::widgets::paragraph(align, 1)
            ) [
                FONT_PAINT,
            ]
        }
    }
}

#[compose]
fn paragraph(value: prop!(String), color: ColorToken, size: u16, lines: prop!(u16)) -> Entity {
    ui! {
        Column (
            grow: 1.0,
            min_width: 0,
            height: Dimension::percent(100),
            justify: JustifyContent::Center
        ) {
            Text (
                text: ${ value },
                min_width: 0,
                width: Dimension::percent(100),
                min_height: MESSAGE_LINE,
                height: Dimension::Content,
                font: TITLE_FONT,
                font_size: size,
                text_color: color,
                paragraph: ${ super::widgets::paragraph(Start, lines.get()) }
            ) [
                FONT_PAINT,
            ]
        }
    }
}

fn message_lines(value: &str, compact: bool) -> u16 {
    let columns = if compact { 38 } else { 46 };
    let length: usize = value
        .chars()
        .map(|c| if c.is_ascii() { 1 } else { 2 })
        .sum();
    length
        .div_ceil(columns)
        .clamp(1, if compact { 2 } else { 3 }) as u16
}

#[derive(Clone, Copy)]
struct CardLayout {
    compact: bool,
    inset: i32,
    gap: i32,
    width: i32,
}

impl CardLayout {
    fn new(metrics: Metrics) -> Self {
        if metrics.compact {
            Self {
                compact: true,
                inset: 11,
                gap: 11,
                width: 386,
            }
        } else {
            Self {
                compact: false,
                inset: 14,
                gap: 14,
                width: 440,
            }
        }
    }

    fn body_height(self, copy: &Copy) -> i32 {
        let subject = (!copy.item.is_empty()).then_some(SUBJECT_HEIGHT);
        let impact = (!copy.impact.is_empty())
            .then(|| MESSAGE_LINE * i32::from(message_lines(&copy.impact, self.compact)));
        let note = (!copy.note.is_empty())
            .then(|| MESSAGE_LINE * i32::from(message_lines(&copy.note, self.compact)));
        let body = [subject, impact, note];
        let content: i32 = body.into_iter().flatten().sum();
        let gaps = body.into_iter().flatten().count().saturating_sub(1) as i32 * BODY_GAP;
        content + gaps
    }

    fn height(self, copy: &Copy) -> i32 {
        2 + self.inset * 2
            + self.gap * 2
            + HEADING_HEIGHT
            + 1
            + self.body_height(copy)
            + ACTION_HEIGHT
            + FOOT_SHADOW
    }
}

#[compose]
pub(super) fn overlay(state: model!(Confirmation), metrics: Metrics) -> Entity {
    ui! {
        View (
            position: Position::Absolute,
            left: 0,
            top: 0,
            width: Dimension::percent(100),
            height: Dimension::percent(100),
            container: true
        ) [
            mirui::ui::IgnoreHitTest,
        ] {
            walk ${ state.kind() } with kind by kind {
                card (state, kind, metrics)
            }
        }
    }
}

#[compose]
fn card(state: model!(Confirmation), kind: Kind, metrics: Metrics) -> Entity {
    let layout = match kind {
        Kind::Save => ActionLayout::SavesModal,
        Kind::Configuration => ActionLayout::Configuration,
        Kind::Management => ActionLayout::Management,
        Kind::System | Kind::Network => ActionLayout::Grid,
    };
    let size = CardLayout::new(metrics);
    let motion = super::material::PanelMotion::confirmation(state.clone());
    ui! {
        Column (
            position: Position::Absolute,
            left: 0,
            top: 0,
            width: Dimension::percent(100),
            height: Dimension::percent(100),
            align: AlignItems::Center,
            justify: JustifyContent::Center,
            bg_color: ${ Color::rgba(8, 9, 12, (state.progress() * 154).to_int() as u8) }
        ) {
            Column (
                id: "confirmation-card",
                width: Dimension::percent(92),
                max_width: size.width,
                height: ${ size.height(&state.copy()) },
                shrink: 0.0
            ) [
                motion,
                mirui::ui::OffscreenRender::default().with_opacity(0),
            ] {
                Column (
                    grow: 1.0,
                    min_width: 0,
                    min_height: 0,
                    padding: Padding::all(size.inset),
                    row_gap: size.gap,
                    border_width: 1,
                    border_color: DIVIDER,
                    bg_color: DIALOG_SURFACE
                ) {
                    heading (${ state.copy().title }, ${ state.copy().symbol })
                    body (state, size)
                    Row (column_gap: 8, min_width: 0, height: ACTION_HEIGHT, shrink: 0.0) {
                        walk ${ 0..state.action_count() } with index by index {
                            button (
                                ${ state.action(index) },
                                ${ if state.selected() == index { ACCENT } else { DIVIDER } },
                                index,
                                layout,
                                ACTION_HEIGHT,
                                true
                            )
                        }
                    }
                }
                View (height: FOOT_SHADOW, bg_color: DIALOG_SHADOW, shrink: 0.0)
            }
        }
    }
}

#[compose]
fn body(state: model!(Confirmation), size: CardLayout) -> Entity {
    let guard = Symbol::Guard;
    ui! {
        Column (
            id: "confirmation-body",
            height: ${ size.body_height(&state.copy()) },
            shrink: 0.0,
            min_width: 0,
            min_height: 0,
            row_gap: BODY_GAP,
            clip_children: true
        ) {
            if ${ !state.copy().item.is_empty() } {
                subject (state)
            }
            if ${ !state.copy().impact.is_empty() } {
                Row (
                    min_width: 0,
                    height: ${ MESSAGE_LINE * i32::from(message_lines(&state.copy().impact, size.compact)) },
                    shrink: 0.0,
                    column_gap: 8,
                    align: AlignItems::FlexStart
                ) {
                    Column (
                        width: 15,
                        height: MESSAGE_LINE,
                        shrink: 0.0,
                        justify: JustifyContent::Center
                    ) {
                        if ${ state.copy().danger } {
                            glyph (guard, 15, ACCENT)
                        } else {
                            glyph (guard, 15, SECONDARY)
                        }
                    }
                    paragraph (
                        ${ state.copy().impact },
                        FOREGROUND,
                        MESSAGE_SIZE,
                        ${ message_lines(&state.copy().impact, size.compact) }
                    )
                }
            }
            if ${ !state.copy().note.is_empty() } {
                Row (
                    min_width: 0,
                    height: ${ MESSAGE_LINE * i32::from(message_lines(&state.copy().note, size.compact)) },
                    shrink: 0.0
                ) {
                    paragraph (
                        ${ state.copy().note },
                        SECONDARY,
                        DETAIL_SIZE,
                        ${ message_lines(&state.copy().note, size.compact) }
                    )
                }
            }
        }
    }
}

#[compose]
fn subject(state: model!(Confirmation)) -> Entity {
    ui! {
        Row (min_width: 0, height: SUBJECT_HEIGHT, shrink: 0.0, bg_color: PANEL) {
            View (width: 3, height: Dimension::percent(100), bg_color: ACCENT, shrink: 0.0)
            Row (
                grow: 1.0,
                min_width: 0,
                height: Dimension::percent(100),
                column_gap: 10,
                align: AlignItems::Center,
                padding: Padding::all(9)
            ) {
                Row (
                    width: 34,
                    height: 34,
                    shrink: 0.0,
                    border_width: 1,
                    border_color: DIVIDER,
                    justify: JustifyContent::Center,
                    align: AlignItems::Center
                ) {
                    glyph (${ state.copy().symbol }, 20, FOREGROUND)
                }
                Column (
                    grow: 1.0,
                    min_width: 0,
                    height: ${
                        if state.copy().detail.is_empty() {
                            SUBJECT_LINE
                        } else {
                            SUBJECT_LINE + DETAIL_LINE
                        }
                    }
                ) {
                    Row (min_width: 0, height: SUBJECT_LINE, align: AlignItems::Center) {
                        line (
                            ${ state.copy().item },
                            FOREGROUND,
                            SUBJECT_SIZE,
                            SUBJECT_LINE,
                            Start
                        )
                    }
                    if ${ !state.copy().detail.is_empty() } {
                        Row (min_width: 0, height: DETAIL_LINE, align: AlignItems::Center) {
                            line (
                                ${ state.copy().detail },
                                SECONDARY,
                                DETAIL_SIZE,
                                DETAIL_LINE,
                                Start
                            )
                        }
                    }
                }
                if ${ !state.copy().time.is_empty() } {
                    Text (
                        text: ${ state.copy().time },
                        width: Dimension::Content,
                        height: SUBJECT_LINE,
                        shrink: 0.0,
                        font: TITLE_FONT,
                        font_size: DETAIL_SIZE,
                        text_color: SECONDARY,
                        paragraph: super::widgets::paragraph(End, 1),
                        transform: ${ mirui::types::Transform::translate(Fixed::ZERO, Fixed::from_int(-DETAIL_LINE / 2)) }
                    ) [
                        FONT_PAINT,
                    ]
                }
            }
        }
    }
}

#[compose]
pub(super) fn button(
    label: prop!(String),
    outline: prop!(ColorToken),
    index: usize,
    layout: ActionLayout,
    height: i32,
    confirmation: bool,
) -> Entity {
    ui! {
        Column (
            grow: 1.0,
            min_width: 0,
            min_height: height,
            height: height,
            shrink: 0.0,
            bg_color: PANEL,
            border_width: 2,
            border_color: ${ outline },
            justify: JustifyContent::Center,
            padding: Padding::all(3),
            container: true
        ) [
            ActionAnchor(index, layout),
            ConfirmationAction(confirmation),
        ] {
            Text (
                text: ${ label },
                min_width: 0,
                width: Dimension::percent(100),
                height: height - 8,
                min_height: i32::from(ACTION_SIZE),
                font: TITLE_FONT,
                font_size: ACTION_SIZE,
                text_color: FOREGROUND,
                paragraph: super::widgets::paragraph(Center, 1)
            ) [
                FONT_PAINT,
            ]
            if confirmation {
                View (
                    position: Position::Absolute,
                    left: 0,
                    top: Dimension::percent(100),
                    width: Dimension::percent(100),
                    height: 3,
                    visible: ${ outline.get() == ACCENT },
                    bg_color: DIALOG_SHADOW
                )
                focus_actor (${ outline.get() == ACCENT })
            }
        }
    }
}

#[compose]
fn focus_actor(shown: prop!(bool)) -> Entity {
    let device = res!(super::device_status::Runtime).with(|runtime| runtime.0.clone());
    let state = res!(super::state::DisplayRuntime).with(|runtime| runtime.state.clone());
    let actions = state.launcher();
    ui! {
        Row (
            position: Position::Absolute,
            left: 0,
            top: 0,
            width: Dimension::percent(100),
            height: 0,
            visible: ${ shown },
            align: AlignItems::Center,
            justify: JustifyContent::FlexEnd
        ) [
            mirui::ui::IgnoreHitTest,
        ] {
            View (
                width: 32,
                height: 48,
                transform: ${ mirui::types::Transform::scale(Fixed::HALF, Fixed::HALF) }
            ) [
                super::pixel::ActorSprite {
                    status: device.clone(),
                    state: state.clone(),
                    actions: actions.clone(),
                },
            ]
        }
    }
}
