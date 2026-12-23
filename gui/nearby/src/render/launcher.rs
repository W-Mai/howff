use super::actor::actor;
use super::artwork::{cover, photograph, sleeve_face, strip_cover};
use super::cartridge::{Label as CartridgeLabel, front as cartridge_front};
use super::cartridge::{rack_front, rivet};
use super::configuration::{hints as configuration_hints, panel as configuration_panel};
use super::deck::{ActionAnchor, ActionLayout, ActorScope, Layer};
use super::deferred::Pane;
use super::device_status::indicators;
use super::dialog::overlay as confirmation_overlay;
use super::focus_surface::{
    Cue::{Card, Dial, Row as RowCue},
    focus_shadow,
};
use super::management::{hints as management_hints, panel as management_panel};
use super::saves::{dialog as saves_dialog, hints as saves_hints, panel as saves_panel};
use super::vista::{horizon, landscape};
use super::wifi::{heading as wifi_heading, hints as wifi_hints, panel as wifi_panel};
use super::{
    chrome::{footer, header},
    composition::{focus_frame, room_pages},
    deck::{Deck, FULL, STRIP_START, shelf_share, transform},
    library::library,
    pixel::{Scenery::Margins, backdrop},
    state::{DisplayState, PageKey},
};
use super::{
    style::*,
    widgets::{control_key, control_label, text_block},
};
use crate::launcher::{Launcher, transport::Pose};
use crate::model::{LibraryKind, Page};
use mirui::prelude::*;
use mirui::ui::widgets::TextAlign::{Center, Start};
use mirui::ui::widgets::page_view::CreatePage;

#[event]
fn create_library(
    event: event!(CreatePage<PageKey>),
    state: model!(DisplayState),
    metrics: Metrics,
) -> Entity {
    let route = *event.route();
    #[cfg(any(target_os = "linux", test))]
    super::response::route_lifecycle("create_begin", route, state.clone());
    #[cfg(any(target_os = "linux", test))]
    super::response::stage("library_mount_begin");
    let entity = ui! {
        library_page (route, state, metrics)
    };
    #[cfg(any(target_os = "linux", test))]
    super::response::stage("library_mount_end");
    #[cfg(any(target_os = "linux", test))]
    super::response::route_lifecycle("create_end", route, state.clone());
    entity
}

#[compose]
fn library_page(route: PageKey, state: model!(DisplayState), metrics: Metrics) -> Entity {
    ui! {
        Column (grow: 1.0, min_width: 0, min_height: 0) {
            library_contents (route, state, metrics)
        }
    }
}

#[compose]
fn library_contents(route: PageKey, state: model!(DisplayState), metrics: Metrics) -> Entity {
    let body = if route.library == LibraryKind::Favorites {
        ui! {
            Column (grow: 1.0, min_width: 0, min_height: 0) [
                super::cache::SettledLayerCache {
                    state: state.clone(),
                    backdrop: true,
                },
            ] {
                library (route.library, state, metrics)
            }
        }
    } else {
        ui! {
            library (route.library, state, metrics)
        }
    };
    ui! {
        focus_frame (body, route, state, metrics)
    }
}

#[compose]
pub(super) fn deck(
    state: model!(DisplayState),
    shelf: model!(DisplayState),
    catalog: model!(DisplayState),
    room: model!(DisplayState),
    deck: model!(Deck),
    metrics: Metrics,
) -> Entity {
    let panel_metrics = Metrics {
        compact: true,
        gap: metrics.gap / 2,
        ..metrics
    };
    let route = PageKey {
        page: Page::Games,
        library: LibraryKind::Favorites,
        network_only: false,
    };
    let modal = res!(super::modal::Runtime).with(|runtime| runtime.model.clone());
    let snapshot = modal.clone();
    let held = modal.clone();
    ui! {
        Column (grow: 1.0, min_height: 0, bg_color: BACKGROUND) {
            Column (
                id: "launcher_background",
                container: true,
                grow: 1.0,
                min_height: 0,
                visible: ${ !modal.hidden() },
                bg_color: BACKGROUND
            ) [
                super::modal::BackgroundRoot,
            ] {
                landscape (state.settings(), shelf.shelf())
                horizon (state.settings(), deck.clone())
                header (route, shelf, metrics)
                View (height: 1, shrink: 0.0)
                Column (
                    grow: 1.0,
                    min_height: 0,
                    padding: Padding {
                        bottom: 4.into(),
                        left: 4.into(),
                        right: 4.into(),
                        ..Default::default()
                    },
                    row_gap: metrics.gap
                ) {
                    Column (
                        id: "launcher_deck",
                        grow: 1.0,
                        min_height: 0,
                        container: true,
                        clip_children: true
                    ) {
                        shelf_viewport (shelf, deck, metrics)
                        catalog_viewport (catalog, deck, metrics)
                    } on SizeChanged { deck.set_height(event.new.height); }
                    footer (route, state, metrics)
                }
            }
            View (
                id: "launcher_background_snapshot_layer",
                visible: ${ held.token().is_some() },
                position: Position::Absolute,
                left: 0,
                top: 0,
                width: Dimension::percent(100),
                height: Dimension::percent(100)
            ) [
                mirui::ui::IgnoreHitTest,
            ] {
                Image (
                    position: Position::Absolute,
                    left: 0,
                    top: 0,
                    width: Dimension::percent(100),
                    height: Dimension::percent(100),
                    src: ${ snapshot.source() }
                ) [
                    mirui::ui::IgnoreHitTest,
                ]
            }
            game_feedback (state.clone(), deck.clone(), metrics)
            primary_overlay (state.clone(), metrics)
            Column (
                visible: ${ deck.panel_visible() },
                position: Position::Absolute,
                left: 0,
                top: 0,
                width: Dimension::percent(100),
                height: Dimension::percent(100),
                bg_color: ${ Color::rgba(7, 16, 12, (deck.panel() * Fixed::from_int(185)).to_int() as u8) },
                justify: JustifyContent::Center,
                align: AlignItems::Stretch
            ) {
                Column (
                    grow: 1.0,
                    min_height: 0,
                    padding: metrics.modal_padding()
                ) {
                    Column (
                        grow: 1.0,
                        min_height: 0
                    ) [
                        super::material::PanelMotion::room(deck.clone()),
                        mirui::ui::OffscreenRender::default().with_opacity(0),
                    ] {
                        Column (
                            grow: 1.0,
                            min_height: 0,
                            border_width: 2,
                            border_color: SHELL_EDGE,
                            bg_color: BACKGROUND
                        ) [
                            ActorScope::Layer(Layer::Room),
                        ] {
                            room_pages (room, deck, panel_metrics)
                        }
                        View (height: metrics.shadow_height(), shrink: 0.0, bg_color: SHELL_EDGE)
                    }
                }
            }
            actor (state.clone(), deck, shelf, catalog, room)
        }
    }
}

#[derive(Clone, Copy)]
struct Dock {
    viewport: (u16, u16),
}

impl Dock {
    fn shade(pose: Pose) -> u8 {
        ((pose.lift * 182) + pose.depth.max(Fixed::ZERO) * 73).to_int() as u8
    }

    fn lip(self) -> Fixed {
        Fixed::from_int(i32::from(self.viewport.1)) * 69 / 100
    }

    fn stage(self, pose: Pose) -> Fixed {
        let start = Fixed::from_int(i32::from(self.viewport.1) + 14);
        start + (self.lip() - start) * pose.dock + pose.recoil
    }

    fn approach(self, origin: Rect, motion: Pose) -> mirui::types::Transform {
        use mirui::types::Transform;
        let Pose {
            press,
            lift,
            travel,
            ..
        } = motion;
        let w = Fixed::from_int(i32::from(self.viewport.0));
        let h = Fixed::from_int(i32::from(self.viewport.1));
        // Press into the seat, lift clear of the row, align the contacts, then seat them.
        let headroom = (h / 6).min(origin.y.max(Fixed::ZERO) * 2 / 3);
        let arc = Fixed::sin_deg(travel * 180);
        let scale = (w * 42 / 100 / origin.w).min(h * 44 / 100 / origin.h);
        let size = Fixed::ONE + (scale - Fixed::ONE) * lift - press * (Fixed::ONE - lift) / 22;
        let dx = (w - origin.w) / 2 - origin.x;
        let dy = self.lip() - origin.h * scale / 2 - h / 30 - origin.y - origin.h / 2;
        let bank = if dx < Fixed::ZERO {
            Fixed::ONE
        } else {
            -Fixed::ONE
        };
        let mut pose = Transform::rotate_deg(bank * arc * 8).compose(&Transform::scale(size, size));
        pose.tx = dx * travel;
        pose.ty = dy * travel + press * (Fixed::ONE - lift) * 4
            - (lift - travel).max(Fixed::ZERO) * headroom
            - arc * h / 32
            + motion.contact * (h / 30 + Fixed::from_int(6))
            + motion.depth * (origin.h * scale + Fixed::from_int(8))
            + motion.recoil;
        pose
    }
}

#[compose]
pub(super) fn transport(state: model!(Launcher), viewport: (u16, u16), metrics: Metrics) -> Entity {
    let face = res!(super::state::DisplayRuntime).with(|runtime| runtime.card_face.clone());
    let launcher = state.clone();
    let pending = face.clone();
    // Retire the lifted surface only when the live source is visible again.
    ui! {
        View (
            position: Position::Absolute,
            left: 0,
            top: 0,
            width: Dimension::percent(100),
            height: Dimension::percent(100)
        ) [
            mirui::ui::IgnoreHitTest,
        ] {
            walk ${ (launcher.transporting() || pending.flight().is_some()).then_some(()) } with _playing {
                drive (state.clone(), face.clone(), Dock { viewport }, metrics)
            }
        }
    }
}

#[compose]
fn drive(
    state: model!(Launcher),
    face: model!(super::material::CardFace),
    dock: Dock,
    metrics: Metrics,
) -> Entity {
    let w = Fixed::from_int(i32::from(dock.viewport.0));
    let handoff = face.clone();
    let mouth = w * 56 / 100;
    let left = (w - mouth) / 2;
    let edge = state.clone();
    let light = state.clone();
    let guide = state.clone();
    let beacon = state.clone();
    let slot = state.clone();
    let moving = state.clone();
    ui! {
        Column (
            position: Position::Absolute,
            left: 0,
            top: 0,
            width: Dimension::percent(100),
            height: Dimension::percent(100),
            bg_color: ${ Color::rgba(8, 9, 16, Dock::shade(state.tray().unwrap_or_default())) }
        ) [
            mirui::ui::IgnoreHitTest,
        ] {
            View (
                position: Position::Absolute,
                left: left,
                top: ${ dock.stage(slot.tray().unwrap_or_default()) - Fixed::from_int(10) },
                width: mouth,
                height: 16,
                bg_color: CARTRIDGE_RECESS,
                border_width: 3,
                border_color: SHELL_EDGE
            )
            Column (
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::percent(100),
                height: ${ dock.stage(edge.tray().unwrap_or_default()) },
                clip_children: true
            ) {
                walk ${ handoff.flight() } with flight {
                    moving_face (face.clone(), moving.clone(), dock, flight.origin, metrics)
                }
            }
            Column (
                position: Position::Absolute,
                left: left - Fixed::from_int(5),
                top: ${ dock.stage(light.tray().unwrap_or_default()) },
                width: mouth + Fixed::from_int(10),
                height: 32,
                bg_color: SHELL_EDGE,
                padding: Padding::all(2)
            ) {
                View (
                    height: 2,
                    bg_color: ${ if guide.tray().unwrap_or_default().travel == Fixed::ONE { ACCENT } else { DIVIDER } }
                )
                Row (
                    grow: 1.0,
                    bg_color: PANEL,
                    align: AlignItems::Center,
                    padding: Padding::horizontal(9),
                    column_gap: 4
                ) {
                    View (
                        width: 18,
                        height: 6,
                        bg_color: ${ if beacon.tray().unwrap_or_default().powered { WARNING } else { DIVIDER } }
                    )
                    View (grow: 1.0)
                    walk 0..5 with _vent {
                        View (width: 4, height: 10, bg_color: SHELL_EDGE)
                    }
                }
                View (height: 3, bg_color: CARTRIDGE_SHADOW)
            }
            ignition (state, dock, mouth)
        }
    }
}

#[compose]
fn ignition(state: model!(Launcher), dock: Dock, mouth: Fixed) -> Entity {
    let center = Fixed::from_int(i32::from(dock.viewport.0)) / 2;
    let glow = state.clone();
    let width = state.clone();
    let height = state.clone();
    let particles = state.clone();
    ui! {
        Row (
            position: Position::Absolute,
            left: center - mouth / 2,
            top: ${ dock.stage(height.tray().unwrap_or_default()) - Fixed::from_int(2) },
            width: mouth,
            height: 6,
            justify: JustifyContent::Center,
            visible: ${
                let p = state.tray().unwrap_or_default().pulse;
                p > Fixed::ZERO && p < Fixed::ONE
            }
        ) {
            View (
                width: ${ mouth * mirui::anim::ease::OUT_QUAD.sample(width.tray().unwrap_or_default().pulse) },
                height: 5,
                bg_color: ${
                    Color::rgba(
                        255,
                        229,
                        148,
                        ((Fixed::ONE - glow.tray().unwrap_or_default().pulse) * 255).to_int() as u8,
                    )
                }
            )
            walk [-3, -2, -1, 1, 2, 3] with index {
                spark (particles.clone(), mouth, index)
            }
        }
    }
}

#[compose]
fn spark(state: model!(Launcher), mouth: Fixed, index: i32) -> Entity {
    let step = index.abs();
    let size = 7 - step;
    let x = mouth / 2 + mouth * index / 10 - Fixed::from_ratio(size, 2);
    let y = [24, 39, 18][(step - 1) as usize];
    let fade = state.clone();
    ui! {
        View (
            position: Position::Absolute,
            left: x,
            top: 0,
            width: size,
            height: size,
            transform: ${
                let p = state.tray().unwrap_or_default().pulse;
                mirui::types::Transform::translate(
                    p * index * 9,
                    -mirui::anim::ease::OUT_QUAD.sample(p) * y + p * p * 12,
                )
            },
            bg_color: ${
                let p = fade.tray().unwrap_or_default().pulse;
                Color::rgba(
                    255,
                    if step == 2 { 228 } else { 143 },
                    69,
                    ((Fixed::ONE - p * p) * 255).to_int() as u8,
                )
            }
        )
    }
}

#[compose]
fn moving_face(
    face: model!(super::material::CardFace),
    moving: model!(Launcher),
    dock: Dock,
    origin: Rect,
    metrics: Metrics,
) -> Entity {
    let casing = moving.clone();
    ui! {
        Column (
            position: Position::Absolute,
            left: origin.x,
            top: origin.y,
            width: origin.w,
            height: origin.h,
            transform: ${ dock.approach(origin, moving.tray().unwrap_or_default()) }
        ) [
            mirui::ui::OffscreenRender::default(),
        ] {
            if face.shelf() {
                card_surface (face, metrics)
            } else {
                library_cartridge (face, casing, origin, metrics)
            }
        }
    }
}

// The preview is the only owner of the artwork. The shell opens behind it,
// and its window stays empty until the original image settles into the recess.
#[compose]
fn library_cartridge(
    face: model!(super::material::CardFace),
    state: model!(Launcher),
    origin: Rect,
    metrics: Metrics,
) -> Entity {
    use super::shelf::{CARD_INSET, LABEL_HEIGHT, SHADOW};
    use mirui::types::Transform;
    let gap = Fixed::from_int(metrics.gap);
    let inset = Fixed::from_int(CARD_INSET);
    let window = super::library::artwork_window(Rect::new(
        inset,
        inset,
        origin.w - inset * 2,
        origin.h - inset * 2 - Fixed::from_int(LABEL_HEIGHT + SHADOW),
    ));
    let platform = face.platform();
    let pose = super::cartridge::Pose::assembled();
    let label = CartridgeLabel::captured(face.title(), pose.paper());
    let shell = state.clone();
    let left = state.clone();
    let top = state.clone();
    let width = state.clone();
    let height = state.clone();
    let sleeve = face.sleeve_pose();
    let visible = state.clone();
    ui! {
        Column (grow: 1.0, min_width: 0, min_height: 0) {
            Column (
                grow: 1.0,
                min_height: 0,
                min_width: 0,
                visible: ${ visible.tray().unwrap_or_default().casing > Fixed::ZERO },
                transform: ${
                    let remaining = Fixed::ONE - shell.tray().unwrap_or_default().casing;
                    Transform::scale(Fixed::ONE - remaining / 5, Fixed::ONE - remaining / 4)
                }
            ) {
                cartridge_front (
                    None,
                    Transform::IDENTITY,
                    pose,
                    face.cover(),
                    platform,
                    super::cartridge::CartridgeFace::Jacket,
                    false,
                    metrics,
                    label
                )
                View (height: SHADOW, shrink: 0.0)
            }
            Column (
                position: Position::Absolute,
                left: ${ (window.x - gap) * left.tray().unwrap_or_default().fit },
                top: ${ (window.y - gap) * top.tray().unwrap_or_default().fit },
                width: ${ origin.w + (window.w + gap * 2 - origin.w) * width.tray().unwrap_or_default().fit },
                height: ${ origin.h + (window.h + gap * 2 - origin.h) * height.tray().unwrap_or_default().fit }
            ) {
                sleeve_face (
                    face.cover(),
                    sleeve,
                    platform,
                    metrics,
                    false,
                    ${ state.tray().unwrap_or_default().fit }
                )
            }
        }
    }
}

#[compose]
fn game_feedback(state: model!(DisplayState), deck: model!(Deck), metrics: Metrics) -> Entity {
    let gesture = state.launcher();
    let caption = gesture.clone();
    let charge = gesture.clone();
    let lead = gesture.clone();
    let handoff = deck.clone();
    let handoff_caption = deck.clone();
    let handoff_fill = deck.clone();
    let handoff_lead = deck.clone();
    let dimmer = deck.clone();
    ui! {
        Column (
            visible: ${
                !handoff.closing_game_menu()
                    && (gesture.progress() > 0 || gesture.opening_room()
                        || (state.launcher().enabled() && state.launcher().tray().is_none()
                            && state.busy() && !state.status().is_empty())
                        || handoff.room_loading_span().is_some()
                        || transferring_charge(&handoff)
                            && super::material::charge_opacity(&handoff) > Fixed::ZERO)
            },
            id: "launcher_game_feedback",
            position: Position::Absolute,
            left: 0,
            top: 0,
            width: Dimension::percent(100),
            height: Dimension::percent(100),
            align: AlignItems::Center,
            justify: JustifyContent::Center,
            bg_color: ${
                Color::rgba(
                    8,
                    14,
                    16,
                    (super::material::charge_opacity(&dimmer) * 110).to_int() as u8,
                )
            }
        ) [
            mirui::ui::IgnoreHitTest,
        ] {
            Column (
                width: Dimension::percent(76),
                max_width: 364,
                height: 84,
                shrink: 0.0,
                justify: JustifyContent::Center,
                padding: Padding::all(metrics.inset + 3),
                row_gap: metrics.gap,
                bg_color: SHELL,
                border_color: WARNING,
                border_width: 2
            ) [
                super::material::RoomChargeOrigin,
            ] {
                Text (
                    text: ${
                        if handoff_caption.room_loading_span().is_some() || caption.opening_room()
                            || transferring_charge(&handoff_caption)
                        {
                            "正在准备联机".into()
                        } else if state.busy() {
                            state.status()
                        } else {
                            "按住 X 进入联机".into()
                        }
                    },
                    width: Dimension::percent(100),
                    height: Dimension::Content,
                    min_height: i32::from(TITLE_SIZE) + LABEL_LEADING,
                    font: font(TITLE_SIZE),
                    font_size: TITLE_SIZE,
                    text_color: SHELL_TEXT,
                    paragraph: super::widgets::paragraph(Center, 2)
                ) [
                    FONT_PAINT,
                ]
                Row (height: 8, container: true, bg_color: SHELL_EDGE) {
                    View (
                        position: Position::Absolute,
                        top: 0,
                        left: ${
                            Dimension::Percent(
                                if let Some((start, _)) = handoff_lead.room_loading_span() {
                                    start * 100
                                } else if lead.progress() > 0 || transferring_charge(&handoff_lead) {
                                    Fixed::ZERO
                                } else {
                                    lead.loading_start() * Fixed::from_int(100)
                                },
                            )
                        },
                        height: Dimension::percent(100),
                        width: ${
                            Dimension::Percent(
                                if let Some((start, end)) = handoff_fill.room_loading_span() {
                                    (end - start) * 100
                                } else if transferring_charge(&handoff_fill) {
                                    Fixed::from_int(100)
                                } else if charge.progress() > 0 {
                                    Fixed::from_ratio(i32::from(charge.progress()), 10)
                                } else {
                                    (charge.loading_end() - charge.loading_start()) * Fixed::from_int(100)
                                },
                            )
                        },
                        bg_color: WARNING
                    )
                }
            }
        }
    }
}

fn transferring_charge(deck: &super::deck::DeckHandle) -> bool {
    deck.layer() == Layer::Room && deck.game_room()
}

#[compose]
pub(super) fn overlay(display: model!(DisplayState), metrics: Metrics) -> Entity {
    let state = display.launcher();
    ui! {
        graphical_overlay (display, state, metrics, false)
    }
}

#[compose]
fn primary_overlay(display: model!(DisplayState), metrics: Metrics) -> Entity {
    let state = display.launcher();
    ui! {
        graphical_overlay (display, state, metrics, true)
    }
}

#[compose]
fn graphical_overlay(
    display: model!(DisplayState),
    state: model!(Launcher),
    metrics: Metrics,
    primary: bool,
) -> Entity {
    let presence = state.popup();
    ui! {
        View (
            position: Position::Absolute,
            left: 0,
            top: 0,
            width: Dimension::percent(100),
            height: Dimension::percent(100)
        ) [
            mirui::ui::IgnoreHitTest,
            super::actions_damage::ActionsHost {
                primary,
            },
        ] {
            if ${ presence.mounted() } {
                PageView (
                    position: Position::Absolute,
                    left: 0,
                    top: 0,
                    width: Dimension::percent(100),
                    height: Dimension::percent(100),
                    min_width: 0,
                    min_height: 0,
                    page: Pane::Overlay
                ) on CreatePage(create_overlay::callback(display.clone(), state.clone(), metrics))
            }
        }
    }
}

#[event]
fn create_overlay(
    _event: event!(CreatePage<Pane>),
    display: model!(DisplayState),
    state: model!(Launcher),
    metrics: Metrics,
) -> Entity {
    ui! {
        overlay_contents (display, state, metrics)
    }
}

#[compose]
fn overlay_contents(
    display: model!(DisplayState),
    state: model!(Launcher),
    metrics: Metrics,
) -> Entity {
    let hint = state.clone();
    let presence = state.popup();
    let face = res!(super::state::DisplayRuntime).with(|runtime| runtime.card_face.clone());
    let edition = face.clone();
    let dimmer = presence.clone();
    let attached = presence.clone();
    let slot = face.clone();
    let badge = face.clone();
    let shelf = res!(super::state::DisplayRuntime).with(|r| r.shelf.shelf());
    ui! {
        Column (
            position: Position::Absolute,
            left: 0,
            top: 0,
            width: Dimension::percent(100),
            height: Dimension::percent(100),
            justify: JustifyContent::Center
        ) {
            if ${ attached.cartridge() && slot.origin().is_some() && attached.detached_at().is_none() } {
                cartridge_slot (face.clone())
            }
            View (
                position: Position::Absolute,
                left: 0,
                top: 0,
                width: Dimension::percent(100),
                height: Dimension::percent(100),
                bg_color: ${ Color::rgba(10, 12, 16, (dimmer.progress() * Fixed::from_int(170)).to_int() as u8) }
            ) [
                mirui::ui::IgnoreHitTest,
            ]
            Column (
                grow: 1.0,
                min_height: 0,
                align: AlignItems::Center,
                justify: JustifyContent::Center
            ) {
                Column (
                    width: ${ Dimension::percent(if state.saves().active() { 100 } else { 93 }) },
                    height: ${ Dimension::percent(if state.saves().active() { 100 } else { 91 }) },
                    min_height: 0,
                    container: true
                ) [
                    super::material::PanelMotion::popup(presence.clone(), face.clone(), state.saves()),
                    mirui::ui::OffscreenRender::default().with_opacity(0),
                ] {
                    Column (
                        grow: 1.0,
                        min_height: 0,
                        padding: Padding::all(metrics.gap * 2),
                        row_gap: metrics.gap,
                        bg_color: BACKGROUND,
                        container: true,
                        border_width: 2,
                        border_color: SHELL_EDGE
                    ) [
                        ActorScope::Layer(Layer::Actions),
                        super::actions_damage::ActionsPanel,
                    ] {
                        walk ${ state.saves().active().then_some(()) } with _album {
                            landscape (display.settings(), shelf.clone())
                        }
                        if ${ state.overlay_kind() == "game" && !state.saves().active() } {
                            Row (
                                position: Position::Absolute,
                                top: 5,
                                left: 5,
                                width: @(width as w) { w - Fixed::from_int(10) },
                                height: 7,
                                justify: JustifyContent::SpaceBetween
                            ) {
                                rivet ()
                                rivet ()
                            }
                            Row (
                                position: Position::Absolute,
                                top: @(height as h) { h - Fixed::from_int(12) },
                                left: 5,
                                width: @(width as w) { w - Fixed::from_int(10) },
                                height: 7,
                                justify: JustifyContent::SpaceBetween
                            ) {
                                rivet ()
                                rivet ()
                            }
                        }
                        if ${ state.overlay_kind() != "game" && !state.saves().active() } {
                            backdrop (Margins)
                        }
                        Row (
                            min_width: 0,
                            column_gap: metrics.gap,
                            align: AlignItems::Center,
                            height: Dimension::Content,
                            min_height: i32::from(TITLE_SIZE) + LABEL_LEADING,
                            shrink: 0.0,
                            padding: Padding {
                                left: metrics.gap.into(),
                                right: metrics.gap.into(),
                                ..Default::default()
                            },
                            bg_color: ${
                                if state.saves().active() {
                                    mirui::ui::theme::ThemedColor::from(Color::rgba(0, 0, 0, 0))
                                } else {
                                    mirui::ui::theme::ThemedColor::from(
                                        if state.overlay_kind() == "game" { BACKGROUND } else { SHELL },
                                    )
                                }
                            }
                        ) {
                            if ${ state.overlay_kind() == "game" || state.saves().active() } {
                                Image (
                                    width: 24,
                                    height: 24,
                                    shrink: 0.0,
                                    viewbox: 16,
                                    color: ACCENT,
                                    src: path!(M 1 1 H 12 L 15 4 V 15 H 1 Z M 4 2 V 6 H 11 V 2 Z M 4 9 V 14 H 12 V 9 Z)
                                )
                            }
                            Column (
                                grow: 1.0,
                                max_width: ${
                                    if state.saves().active() {
                                        Dimension::Px(
                                            Fixed::from_int(if state.saves().heading() == "存档" { 54 } else { 106 }),
                                        )
                                    } else {
                                        Dimension::percent(100)
                                    }
                                },
                                min_width: 0,
                                height: Dimension::Content,
                                min_height: i32::from(TITLE_SIZE) + LABEL_LEADING
                            ) {
                                if ${ state.wifi_active() } {
                                    wifi_heading (state, metrics)
                                } else {
                                    overlay_label (state, None)
                                }
                            }
                            if ${ state.overlay_kind() == "game" && !state.saves().active() } {
                                Text (
                                    text: ${ badge.platform().stamp().to_owned() },
                                    font: FONT,
                                    font_size: BODY_SIZE,
                                    text_color: SECONDARY,
                                    width: 36,
                                    shrink: 0.0,
                                    height: 20,
                                    paragraph: super::widgets::paragraph(Center, 1)
                                )
                            }
                            if ${ state.saves().active() } {
                                View (width: 1, height: 17, bg_color: DIVIDER)
                                Column (grow: 1.0, min_width: 0) {
                                    Text (
                                        text: ${ state.saves().identity() },
                                        font: TITLE_FONT,
                                        font_size: 18,
                                        text_color: FOREGROUND,
                                        paragraph: super::widgets::paragraph(mirui::ui::widgets::TextAlign::Start, 1)
                                    )
                                }
                                View (width: 1, height: 17, bg_color: DIVIDER)
                                indicators (FOREGROUND)
                            }
                        }
                        View (height: 1, bg_color: DIVIDER, shrink: 0.0)
                        Row (grow: 1.0, min_height: 0, column_gap: metrics.gap * 2) {
                            if ${
                                state.management().active() || state.saves().active()
                                    || state.configuration().active()
                            } {
                                configuration_or_saves_panel (state, metrics)
                            } else {
                                Column (grow: 1.0, min_height: 0, min_width: 0) {
                                    if ${ state.wifi_active() } {
                                        wifi_panel (state, metrics)
                                    } else {
                                        Column (grow: 1.0, min_height: 0, min_width: 0) {
                                            if ${ state.overlay_kind() == "controls" } {
                                                level_panel (state, display.settings(), metrics)
                                            } else {
                                                Column (grow: 1.0, min_width: 0, min_height: 0) {
                                                    if ${ state.overlay_kind() == "details" } {
                                                        details_panel (state, metrics)
                                                    } else {
                                                        Column (
                                                            grow: 1.0,
                                                            min_width: 0,
                                                            min_height: 0,
                                                            row_gap: metrics.gap
                                                        ) {
                                                            walk ${ (state.overlay_kind() == "game").then_some(()) } with _game {
                                                                game_back (
                                                                    state,
                                                                    display.settings(),
                                                                    metrics
                                                                )
                                                            }
                                                            walk ${
                                                                0_usize..if state.overlay_kind() == "game" {
                                                                    0
                                                                } else {
                                                                    state.item_count().div_ceil(2)
                                                                }
                                                            } with line {
                                                                Row (
                                                                    grow: 1.0,
                                                                    min_height: 0,
                                                                    column_gap: metrics.gap
                                                                ) {
                                                                    walk 0_usize..2 with column {
                                                                        if ${ line * 2 + column < state.item_count() } {
                                                                            action_tile (
                                                                                state,
                                                                                display.settings(),
                                                                                line * 2 + column,
                                                                                metrics
                                                                            )
                                                                        }
                                                                    }
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        Row (
                            visible: ${
                                state.saves().active() || state.overlay_kind() != "game"
                                    || state.item(state.selected()).is_some_and(|item| !item.enabled())
                            },
                            height: metrics.footer_height(),
                            shrink: 0.0,
                            column_gap: metrics.gap * 2,
                            align: AlignItems::Center
                        ) {
                            if ${ state.wifi_active() } {
                                wifi_hints (state, metrics)
                            } else {
                                Row (grow: 1.0, min_width: 0) {
                                    if ${
                                        state.management().active() || state.saves().active()
                                            || state.configuration().active()
                                    } {
                                        configuration_or_saves_hints (state, metrics)
                                    } else {
                                        Row (
                                            grow: 1.0,
                                            min_width: 0,
                                            column_gap: metrics.gap * 2,
                                            align: AlignItems::Center
                                        ) {
                                            if ${ state.overlay_kind() == "controls" && state.selected() < 2 } {
                                                control_key ("左右", metrics, true)
                                                control_label ("调节", metrics)
                                            } else {
                                                control_key ("A", metrics, true)
                                                control_label (
                                                    ${ hint.confirm_label() },
                                                    metrics
                                                )
                                            }
                                            if ${ state.detail_expanded() } {
                                                control_key ("上下", metrics, false)
                                                control_label ("滚动", metrics)
                                            }
                                            control_key ("B", metrics, false)
                                            control_label ("返回", metrics)
                                            Column (grow: 1.0, min_width: 0) {
                                                action_reason (state, metrics)
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        if ${
                            state.saves().active()
                                && matches!(
                                    state.saves().dialog_page(), crate ::launcher::saves::Page::Options | crate
                                    ::launcher::saves::Page::Location
                                )
                        } {
                            saves_dialog (state.saves(), metrics)
                        }
                        confirmation_overlay (state.confirmation(), metrics)
                    }
                    View (height: metrics.shadow_height(), shrink: 0.0, bg_color: SHELL_EDGE)
                    if ${ state.overlay_kind() == "game" && !state.saves().active() } {
                        Row (
                            height: if metrics.tiny { 6 } else { 12 },
                            justify: JustifyContent::Center,
                            shrink: 0.0
                        ) {
                            Row (
                                width: Dimension::percent(66),
                                column_gap: 2,
                                bg_color: CARTRIDGE_RECESS
                            ) {
                                walk 0..12 with _pin {
                                    Column (
                                        grow: 1.0,
                                        bg_color: CARTRIDGE_BRASS,
                                        justify: JustifyContent::Center
                                    ) {
                                        View (height: 2, bg_color: CARTRIDGE_REFLECTION)
                                    }
                                }
                            }
                        }
                    }
                }
            }
            if ${ presence.cartridge() && face.origin().is_some() && presence.shows_front() } {
                PageView (
                    position: Position::Absolute,
                    top: 0,
                    left: 0,
                    width: Dimension::percent(100),
                    height: Dimension::percent(100),
                    page: ${ Pane::Cartridge(edition.epoch()) }
                ) [
                    mirui::ui::IgnoreHitTest,
                ] on CreatePage(create_cartridge_front::callback(face.clone(), presence.clone(), metrics))
            }
        }
    }
}

#[compose]
fn cartridge_slot(face: model!(super::material::CardFace)) -> Entity {
    let top = face.clone();
    let width = face.clone();
    let height = face.clone();
    ui! {
        View (
            position: Position::Absolute,
            left: ${ face.origin().unwrap_or(Rect::ZERO).x },
            top: ${ top.origin().unwrap_or(Rect::ZERO).y },
            width: ${ width.origin().unwrap_or(Rect::ZERO).w },
            height: ${ height.origin().unwrap_or(Rect::ZERO).h },
            bg_color: SHELL_EDGE
        ) [
            mirui::ui::IgnoreHitTest,
        ]
    }
}

#[event]
fn create_cartridge_front(
    _event: event!(CreatePage<Pane>),
    face: model!(super::material::CardFace),
    presence: model!(crate::launcher::popup::Presence),
    metrics: Metrics,
) -> Entity {
    let rect = face.origin().unwrap_or(Rect::ZERO);
    ui! {
        Column (
            position: Position::Absolute,
            left: rect.x,
            top: rect.y,
            width: rect.w,
            height: rect.h,
            min_width: 0,
            min_height: 0
        ) [
            super::material::CartridgeFront,
            super::material::PanelMotion::front(presence.clone(), face.clone()),
            mirui::ui::OffscreenRender::default(),
        ] {
            card_surface (face, metrics)
        }
    }
}

#[compose]
fn card_surface(face: model!(super::material::CardFace), metrics: Metrics) -> Entity {
    let bounds = face.cover();
    let platform = face.platform();
    let title = face.title();
    let pose = face.cartridge_pose();
    let label = CartridgeLabel::captured(title, pose.paper());
    if face.rack_shell() {
        return ui! {
            rack_front (
                bounds,
                platform,
                super::cartridge::CartridgeFace::Flip,
                false,
                metrics,
                label
            )
        };
    }
    let stationary = mirui::types::Transform::IDENTITY;
    ui! {
        Column (grow: 1.0, min_width: 0, min_height: 0) {
            if face.shelf() {
                cartridge_front (
                    None,
                    stationary,
                    pose,
                    bounds,
                    platform,
                    super::cartridge::CartridgeFace::Flip,
                    false,
                    metrics,
                    label
                )
                View (height: super::shelf::SHADOW, shrink: 0.0)
            } else {
                sleeve_face (bounds, face.sleeve_pose(), platform, metrics, false, Fixed::ZERO)
            }
        }
    }
}

#[component]
pub(super) struct DetailsScroll {
    state: model!(Launcher),
}

#[system(order = Animation)]
fn scroll_details(
    nodes: query!(
        Entity,
        DetailsScroll,
        mirui::input::event::scroll::ScrollOffset
    ),
    commands: commands!(),
) {
    for (entity, component, offset) in nodes {
        if !component.state.detail_active() {
            continue;
        }
        let y = component.state.detail_offset();
        if offset.y != y {
            commands.set::<super::scroll::Position>(entity, y);
        }
    }
}

#[view(component = DetailsScroll, systems = [scroll_details::system()])]
pub(super) fn details_scroll() {}

#[compose]
fn details_panel(state: model!(Launcher), metrics: Metrics) -> Entity {
    ui! {
        PageView (
            grow: 1.0,
            min_width: 0,
            min_height: 0,
            page: Pane::Details
        ) on CreatePage(create_details_panel::callback(state, metrics))
    }
}

#[event]
fn create_details_panel(
    _event: event!(CreatePage<Pane>),
    state: model!(Launcher),
    metrics: Metrics,
) -> Entity {
    ui! {
        details_panel_contents (state, metrics)
    }
}

#[compose]
fn details_panel_contents(state: model!(Launcher), metrics: Metrics) -> Entity {
    use mirui::input::event::scroll::{ScrollConfig, ScrollOffset};
    ui! {
        Column (grow: 1.0, min_height: 0, min_width: 0, row_gap: metrics.gap) {
            Row (
                height: i32::from(BODY_SIZE) + LABEL_LEADING,
                shrink: 0.0,
                min_width: 0,
                column_gap: metrics.gap
            ) {
                Text (
                    text: ${ state.detail_heading() },
                    grow: 1.0,
                    min_width: 0,
                    font: font(BODY_SIZE),
                    font_size: BODY_SIZE,
                    text_color: SECONDARY,
                    paragraph: super::widgets::paragraph(Start, 1)
                ) [
                    FONT_PAINT,
                ]
                Text (
                    text: ${ state.detail_platform() },
                    width: Dimension::Content,
                    shrink: 0.0,
                    font: font(BODY_SIZE),
                    font_size: BODY_SIZE,
                    text_color: SECONDARY
                ) [
                    FONT_PAINT,
                ]
            }
            Column (
                grow: 1.0,
                min_height: 0,
                min_width: 0,
                clip_children: true
            ) [
                ScrollOffset::default(),
                ScrollConfig {
                    elastic: false,
                    ..Default::default()
                },
                DetailsScroll {
                    state: state.clone(),
                },
                ActorScope::Reading,
            ] {
                walk ${ 0..state.detail_count() } with index by index {
                    detail_row (state, index, metrics)
                }
            } on SizeChanged { state.detail_viewport(event.new.height); }
        }
    }
}

#[compose]
fn detail_row(state: model!(Launcher), index: usize, metrics: Metrics) -> Entity {
    ui! {
        Column (
            height: ${
                state.detail_size(index, metrics.gap)
                    + Fixed::from_int(metrics.shadow_height() + metrics.gap)
            },
            shrink: 0.0,
            min_width: 0,
            padding: Padding {
                bottom: Dimension::px(metrics.gap),
                ..Default::default()
            },
            transform: ${
                mirui::types::Transform::translate(
                    Fixed::ZERO,
                    Fixed::from_int(
                        if state.menu_selection() == Some(index) {
                            super::motion::hop(state.selection_age(), 2.0)
                        } else {
                            0
                        },
                    ),
                )
            }
        ) {
            Row (
                height: ${ state.detail_size(index, metrics.gap) },
                shrink: 0.0,
                min_width: 0,
                padding: Padding::all(metrics.gap),
                column_gap: metrics.gap,
                bg_color: ${ if state.menu_selection() == Some(index) { ACCENT_DIM } else { PANEL } },
                border_width: 2,
                border_color: ${ if state.menu_selection() == Some(index) { ACCENT } else { DIVIDER } }
            ) [
                ActionAnchor(index, ActionLayout::Details),
            ] {
                View (width: 3, height: 40, shrink: 0.0, bg_color: ACCENT)
                Column (grow: 1.0, min_width: 0, height: Dimension::percent(100), row_gap: 4) {
                    detail_text (state, index, 0, TITLE_SIZE)
                    detail_text (state, index, 1, BODY_SIZE)
                    if ${ state.menu_selection() == Some(index) && state.detail_expanded() } {
                        View (height: 1, bg_color: DIVIDER)
                        Column (
                            height: ${ state.detail_facts_size(index, metrics.gap) },
                            shrink: 0.0,
                            min_width: 0,
                            row_gap: metrics.gap
                        ) {
                            walk ${ 0..state.detail_fact_count(index) } with field by field {
                                detail_fact (state, index, field, metrics)
                            }
                        }
                    }
                }
                Column (width: 24, height: 24, shrink: 0.0) {
                    action_icon (state, index)
                }
            }
            focus_shadow (${ state.menu_selection() == Some(index) }, RowCue, metrics)
        } on SizeChanged { state.detail_measure(index, event.new.height); }
    }
}

#[compose]
fn detail_text(state: model!(Launcher), index: usize, part: usize, size: u16) -> Entity {
    ui! {
        Text (
            text: ${
                match part {
                    0 => state.item(index).map(|item| item.name).unwrap_or_default(),
                    1 => state.item(index).map(|item| item.value).unwrap_or_default(),
                    _ => String::new(),
                }
            },
            height: Dimension::Content,
            width: Dimension::percent(100),
            min_height: i32::from(size) + ROW_LEADING,
            min_width: 0,
            shrink: 0.0,
            font: font(size),
            font_size: size,
            text_color: if part == 1 { SECONDARY } else { FOREGROUND },
            paragraph: mirui::ui::widgets::ParagraphStyle {
                wrap: mirui::ui::widgets::TextWrap::Grapheme,
                max_lines: None,
                ..Default::default()
            }
        ) [
            FONT_PAINT,
        ] on SizeChanged { state.detail_text_size(index, part, event.new.height); }
    }
}

#[compose]
fn detail_fact(state: model!(Launcher), index: usize, field: usize, metrics: Metrics) -> Entity {
    ui! {
        Column (
            height: ${ state.detail_fact_height(index, field) + Fixed::ONE },
            shrink: 0.0,
            min_width: 0
        ) {
            Row (
                height: ${ state.detail_fact_height(index, field) },
                shrink: 0.0,
                min_width: 0,
                column_gap: metrics.gap
            ) {
                Column (width: Dimension::percent(20), min_width: 56, shrink: 0.0) {
                    detail_fact_text (state, index, field, false)
                }
                Column (grow: 1.0, min_width: 0) {
                    detail_fact_text (state, index, field, true)
                }
            }
            View (height: 1, shrink: 0.0, bg_color: DIVIDER)
        }
    }
}

#[compose]
fn detail_fact_text(state: model!(Launcher), index: usize, field: usize, value: bool) -> Entity {
    ui! {
        Text (
            text: ${
                {
                    let fact = state.detail_fact(index, field);
                    if value { fact.value } else { fact.label }
                }
            },
            width: Dimension::percent(100),
            height: Dimension::Content,
            min_height: i32::from(BODY_SIZE) + ROW_LEADING,
            min_width: 0,
            shrink: 0.0,
            font: font(BODY_SIZE),
            font_size: BODY_SIZE,
            text_color: if value { FOREGROUND } else { SECONDARY },
            paragraph: mirui::ui::widgets::ParagraphStyle {
                wrap: mirui::ui::widgets::TextWrap::Grapheme,
                max_lines: None,
                ..Default::default()
            }
        ) [
            FONT_PAINT,
        ] on SizeChanged { state.detail_fact_measure(index, field, value, event.new.height); }
    }
}

#[compose]
fn level_panel(
    state: model!(Launcher),
    settings: model!(crate::settings::Settings),
    metrics: Metrics,
) -> Entity {
    ui! {
        PageView (
            grow: 1.0,
            min_width: 0,
            min_height: 0,
            page: Pane::Levels
        ) on CreatePage(create_level_panel::callback(state, settings, metrics))
    }
}

#[event]
fn create_level_panel(
    _event: event!(CreatePage<Pane>),
    state: model!(Launcher),
    settings: model!(crate::settings::Settings),
    metrics: Metrics,
) -> Entity {
    ui! {
        level_panel_contents (state, settings, metrics)
    }
}

#[compose]
fn level_panel_contents(
    state: model!(Launcher),
    settings: model!(crate::settings::Settings),
    metrics: Metrics,
) -> Entity {
    ui! {
        Column (grow: 1.0, min_width: 0, min_height: 0, row_gap: metrics.gap) {
            level_row (state, 0, metrics)
            level_row (state, 1, metrics)
            Row (
                height: metrics.action_height() + 4,
                shrink: 0.0,
                column_gap: metrics.gap,
                min_height: 0
            ) {
                action_tile (state, settings, 2, metrics)
                action_tile (state, settings, 3, metrics)
            }
        }
    }
}

#[compose]
fn level_row(state: model!(Launcher), index: usize, metrics: Metrics) -> Entity {
    ui! {
        Column (grow: 1.0, min_height: if metrics.compact { 60 } else { 76 }, min_width: 0) {
            Row (
                grow: 1.0,
                min_height: 0,
                min_width: 0,
                column_gap: metrics.gap,
                padding: Padding::all(metrics.gap),
                align: AlignItems::Center,
                bg_color: ${ if state.selected() == index { ACCENT_DIM } else { PANEL } },
                border_width: 2,
                border_color: ${ if state.selected() == index { ACCENT } else { DIVIDER } },
                transform: ${
                    mirui::types::Transform::translate(
                        Fixed::ZERO,
                        Fixed::from_int(
                            if state.selected() == index {
                                super::motion::hop(state.selection_age(), 3.0)
                            } else {
                                0
                            },
                        ),
                    )
                }
            ) [
                ActionAnchor(index, ActionLayout::Levels),
            ] {
                View (
                    width: 3,
                    height: Dimension::percent(100),
                    shrink: 0.0,
                    bg_color: ${ if state.selected() == index { ACCENT } else { DIVIDER } }
                )
                Column (width: 32, height: 32, shrink: 0.0) {
                    action_icon (state, index)
                }
                Column (grow: 1.0, min_width: 0, min_height: 0, row_gap: 4) {
                    Row (
                        height: 24,
                        min_width: 0,
                        shrink: 0.0,
                        align: AlignItems::Center,
                        column_gap: metrics.gap
                    ) {
                        Text (
                            text: ${ state.item(index).map(|item| item.name).unwrap_or_default() },
                            grow: 1.0,
                            min_width: 0,
                            font: font(TITLE_SIZE),
                            font_size: TITLE_SIZE,
                            text_color: ${ action_foreground(&state, index) },
                            paragraph: super::widgets::paragraph(Start, 1)
                        ) [
                            FONT_PAINT,
                        ]
                        View (
                            width: 4,
                            height: 4,
                            bg_color: ${ if state.level(index).is_some_and(|level| level.pending) { WARNING } else { PANEL } }
                        )
                        Text (
                            text: ${
                                state
                                    .level(index)
                                    .and_then(|level| level.value)
                                    .map_or_else(|| "--".into(), |value| format!("{value}%"))
                            },
                            width: 60,
                            shrink: 0.0,
                            font: font(TITLE_SIZE),
                            font_size: TITLE_SIZE,
                            text_color: ${ action_foreground(&state, index) },
                            paragraph: super::widgets::paragraph(mirui::ui::widgets::TextAlign::End, 1)
                        ) [
                            FONT_PAINT,
                        ]
                    }
                    View (
                        height: 14,
                        width: Dimension::percent(100),
                        min_width: 0,
                        shrink: 0.0,
                        container: true,
                        bg_color: BACKGROUND,
                        border_width: 1,
                        border_color: SECONDARY
                    ) {
                        View (
                            position: Position::Absolute,
                            left: 0,
                            top: 0,
                            height: Dimension::percent(100),
                            width: ${ Dimension::Percent(state.level_positions()[index]) },
                            bg_color: ACCENT
                        )
                        walk 1..20 with segment {
                            View (
                                position: Position::Absolute,
                                left: Dimension::percent(segment * 5),
                                top: 0,
                                height: Dimension::percent(100),
                                width: 2,
                                bg_color: BACKGROUND
                            )
                        }
                        if ${ state.level(index).is_some_and(|level| level.value.is_some()) } {
                            View (
                                position: Position::Absolute,
                                left: ${ Dimension::Percent(state.level_positions()[index]) },
                                top: -4,
                                width: 10,
                                height: 22,
                                bg_color: ${ if state.selected() == index { WARNING } else { PANEL } },
                                border_width: 2,
                                border_color: FOREGROUND
                            ) [
                                mirui::ui::widgets::WidgetTransform(
                                    mirui::types::Transform::translate((-5).into(), Fixed::ZERO),
                                ),
                            ]
                        }
                    }
                }
            }
            focus_shadow (${ state.selected() == index }, Dial, metrics)
        }
    }
}

#[component]
struct Circuit;

#[view(component=Circuit,invalidation=Visual)]
pub(super) fn circuit(paint: paint!(), theme: res!(mirui::ui::theme::Theme)) {
    use mirui::render::{command::DrawCommand, raster::FillRule, scene::Paint};
    use mirui::types::Transform;
    static TRACES: Path = path!(M 0 1 H 107 L 119 13 H 229 L 241 1 H 500 V 3 H 242 L 230 15 H 118 L 106 3 H 0 Z
        M 0 10 H 78 L 84 16 H 81 L 77 12 H 0 Z M 250 13 H 288 L 300 1 H 303 L 289 15 H 250 Z
        M 338 13 H 402 L 409 6 H 500 V 8 H 410 L 403 15 H 338 Z
        M 0 0 H 5 V 5 H 0 Z M 0 9 H 5 V 14 H 0 Z M 248 11 H 253 V 16 H 248 Z M 495 0 H 500 V 5 H 495 Z M 495 6 H 500 V 11 H 495 Z);
    let rect = paint.rect();
    let transform = paint
        .transform()
        .compose(&Transform::translate(rect.x, rect.y))
        .compose(&Transform::scale(rect.w / 500, rect.h / 16));
    paint.draw(&DrawCommand::FillPath {
        path: &TRACES,
        transform,
        paint: &Paint::Color(theme.resolve(SECONDARY).into()),
        opa: 144,
        fill_rule: FillRule::NonZero,
    });
}

#[compose]
fn game_back(
    state: model!(Launcher),
    settings: model!(crate::settings::Settings),
    metrics: Metrics,
) -> Entity {
    let face = res!(super::state::DisplayRuntime).with(|runtime| runtime.card_face.clone());
    let image = face.clone();
    let stamp = state.clone();
    let source = state.clone();
    let gap = metrics.gap;
    ui! {
        Column (grow: 1.0, min_width: 0, min_height: 0, row_gap: gap) {
            Row (grow: 1.0, min_width: 0, min_height: 0, column_gap: gap * 2) {
                Column (
                    width: Dimension::percent(52),
                    min_height: 0,
                    row_gap: gap,
                    justify: JustifyContent::Center
                ) {
                    Column (
                        height: Dimension::percent(74),
                        min_height: 0,
                        shrink: 1.0,
                        padding: Padding::all(5),
                        bg_color: PANEL
                    ) {
                        Column (
                            grow: 1.0,
                            min_height: 0,
                            container: true,
                            clip_children: true,
                            bg_color: CARTRIDGE_RECESS
                        ) {
                            cover (face.reverse(), ${ image.platform() })
                            walk ${ Some(source.photograph()).filter(|token| !token.is_empty()) } with token by token.clone() {
                                photograph (state.clone(), token, None)
                            }
                        }
                    }
                    Text (
                        visible: ${ !state.photograph_caption().is_empty() },
                        text: ${ stamp.photograph_caption() },
                        font: FONT,
                        font_size: BODY_SIZE,
                        text_color: SECONDARY,
                        paragraph: super::widgets::paragraph(Start, 1),
                        height: 18,
                        shrink: 0.0
                    )
                }
                Column (grow: 1.0, min_width: 0, min_height: 0, row_gap: gap) {
                    walk ${ 0_usize..state.item_count().min(3) } with index {
                        action_tile (state, settings, index, metrics)
                    }
                }
            }
            View (height: if metrics.tiny { 6 } else { 16 }, shrink: 0.0) [
                Circuit,
            ]
            Row (height: if metrics.tiny { 40 } else { 60 }, shrink: 0.0, column_gap: gap) {
                walk ${ 3_usize..state.item_count() } with index {
                    action_tile (state, settings, index, metrics)
                }
            }
        }
    }
}

#[compose]
fn action_tile(
    state: model!(Launcher),
    settings: model!(crate::settings::Settings),
    index: usize,
    metrics: Metrics,
) -> Entity {
    ui! {
        Column (
            grow: 1.0,
            min_width: 0,
            min_height: 0,
            transform: ${
                mirui::types::Transform::translate(
                    Fixed::ZERO,
                    Fixed::from_int(
                        if state.selected() == index {
                            super::motion::hop(state.selection_age(), 4.0)
                        } else {
                            0
                        },
                    ),
                )
            }
        ) {
            Column (
                grow: 1.0,
                min_width: 0,
                min_height: 0,
                padding: Padding::all(metrics.gap),
                row_gap: metrics.gap / 2,
                align: AlignItems::Center,
                justify: JustifyContent::Center,
                bg_color: ${
                    if state.selected() == index && state.item(index).is_some_and(|item| item.enabled())
                    {
                        SHELL
                    } else if index >= 3 && state.overlay_kind() == "game" {
                        BACKGROUND
                    } else {
                        PANEL
                    }
                },
                border_width: 2,
                border_color: ${
                    if state.selected() == index {
                        WARNING
                    } else if state.overlay_kind() == "game" {
                        if index >= 3 { BACKGROUND } else { PANEL }
                    } else {
                        DIVIDER
                    }
                }
            ) [
                ActionAnchor(index, ActionLayout::Grid),
            ] {
                Row (
                    grow: 1.0,
                    min_height: 0,
                    width: Dimension::percent(100),
                    column_gap: metrics.gap,
                    align: AlignItems::Center
                ) {
                    Column (width: 32, height: 32, shrink: 0.0) {
                        action_icon (state, index)
                    }
                    action_caption (state, settings, index, metrics)
                }
            }
            if ${ index < 3 || state.overlay_kind() != "game" || state.selected() == index } {
                focus_shadow (
                    ${ state.selected() == index && state.item(index).is_some_and(|item| item.enabled()) },
                    Card,
                    metrics
                )
            }
        }
    }
}

#[compose]
fn action_caption(
    state: model!(Launcher),
    settings: model!(crate::settings::Settings),
    index: usize,
    metrics: Metrics,
) -> Entity {
    if metrics.compact {
        ui! {
            Row (
                grow: 1.0,
                min_width: 0,
                height: Dimension::percent(100),
                column_gap: metrics.gap,
                align: AlignItems::Center
            ) {
                Text (
                    text: ${ state.item(index).map(|item| item.name).unwrap_or_default() },
                    grow: 1.0,
                    min_width: 0,
                    height: Dimension::Content,
                    min_height: i32::from(TITLE_SIZE) + ROW_LEADING,
                    font: font(TITLE_SIZE),
                    font_size: TITLE_SIZE,
                    text_color: ${ action_foreground(&state, index) },
                    paragraph: super::widgets::paragraph(Center, 1),
                    clip_children: true
                ) [
                    FONT_PAINT,
                ]
                action_value (settings, state, index, metrics, true)
            }
        }
    } else {
        ui! {
            Column (
                grow: 1.0,
                min_width: 0,
                row_gap: metrics.gap / 2,
                justify: JustifyContent::Center
            ) {
                overlay_label (state, Some(index))
                action_value (settings, state, index, metrics, false)
            }
        }
    }
}

fn action_value_text(
    settings: &crate::settings::SettingsHandle,
    state: &crate::launcher::LauncherHandle,
    index: usize,
) -> String {
    state
        .item(index)
        .map(|item| {
            let local = settings.menu_value(item.action);
            if local.is_empty() {
                item.value
            } else {
                local.into()
            }
        })
        .unwrap_or_default()
}

#[compose]
fn action_value(
    settings: model!(crate::settings::Settings),
    state: model!(Launcher),
    index: usize,
    metrics: Metrics,
    inline: bool,
) -> Entity {
    ui! {
        Text (
            text: ${ action_value_text(&settings, &state, index) },
            visible: ${ !action_value_text(&settings, &state, index).is_empty() },
            width: if inline { Dimension::Content } else { Dimension::percent(100) },
            height: Dimension::Content,
            min_width: 0,
            min_height: i32::from(metrics.small) + ROW_LEADING,
            shrink: 0.0,
            font: font(metrics.small),
            font_size: metrics.small,
            text_color: ${ action_foreground(&state, index) },
            paragraph: super::widgets::paragraph(Center, 1),
            clip_children: true
        ) [
            FONT_PAINT,
        ]
    }
}

#[compose]
fn action_reason(state: model!(Launcher), metrics: Metrics) -> Entity {
    ui! {
        text_block (
            ${
                {
                    let reason = state
                        .menu_selection()
                        .and_then(|selected| state.item(selected))
                        .map(|item| item.reason().to_owned())
                        .unwrap_or_default();
                    if reason.is_empty() { state.notice() } else { reason }
                }
            },
            SECONDARY,
            metrics.small,
            Start,
            LABEL_LEADING,
            1
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum ActionGlyph {
    Play,
    Library,
    Signal,
    Favorite,
    Palette,
    Sound,
    Brightness,
    Settings,
    Power,
    Restart,
    Exit,
    Back,
    Toolbox,
    Info,
    Wifi,
    Network,
    Muted,
    Core,
    Device,
    Package,
    Firmware,
    Storage,
}

fn action_glyph(action: crate::model::MenuAction) -> ActionGlyph {
    use crate::model::MenuAction::*;
    match action {
        Play => ActionGlyph::Play,
        Multiplayer | ManageNetwork | RestorePlay => ActionGlyph::Signal,
        OpenWifi => ActionGlyph::Wifi,
        NetworkInfo => ActionGlyph::Network,
        ToggleFavorite => ActionGlyph::Favorite,
        ToggleSound | Volume => ActionGlyph::Sound,
        Brightness => ActionGlyph::Brightness,
        ShowControls | ShowGameSettings => ActionGlyph::Settings,
        ShowTools => ActionGlyph::Toolbox,
        ShowDevice => ActionGlyph::Device,
        ShowApplication => ActionGlyph::Package,
        SystemInfo | ShowGameDetails | ExpandDetail => ActionGlyph::Info,
        ShowCoreDetails => ActionGlyph::Core,
        ShowFirmwareDetails => ActionGlyph::Firmware,
        ShowSaveDetails | ShowSaveManager | ShowStorage => ActionGlyph::Storage,
        FileManager | CycleShelf => ActionGlyph::Library,
        ShowPower | Poweroff | AutoLock | AutoSuspend => ActionGlyph::Power,
        Reboot => ActionGlyph::Restart,
        ShowExit | Exit | KeepNetworkExit => ActionGlyph::Exit,
        CycleTheme => ActionGlyph::Palette,
        Back => ActionGlyph::Back,
    }
}

fn item_glyph(item: Option<crate::model::LauncherItem>) -> ActionGlyph {
    match item {
        Some(item)
            if item.action == crate::model::MenuAction::Volume
                && item
                    .level
                    .is_some_and(|level| level.muted || level.value == Some(0)) =>
        {
            ActionGlyph::Muted
        }
        Some(item) => action_glyph(item.action),
        None => ActionGlyph::Back,
    }
}

fn action_foreground(state: &crate::launcher::LauncherHandle, index: usize) -> ColorToken {
    if !state.item(index).is_some_and(|item| item.enabled()) {
        SECONDARY
    } else if state.overlay_kind() == "details" || state.overlay_kind() == "controls" && index < 2 {
        FOREGROUND
    } else if state.selected() == index {
        SHELL_TEXT
    } else {
        FOREGROUND
    }
}

#[compose]
fn action_icon(state: model!(Launcher), index: usize) -> Entity {
    ui! {
        Column (
            grow: 1.0,
            min_height: 16,
            max_height: 32,
            width: Dimension::percent(100),
            align: AlignItems::Center
        ) {
            if ${
                state
                    .item(index)
                    .is_some_and(|item| item.action == crate::model::MenuAction::CycleTheme)
            } {
                Row (
                    grow: 1.0,
                    width: Dimension::percent(70),
                    column_gap: 3,
                    padding: Padding::all(2),
                    bg_color: PANEL,
                    border_width: 1,
                    border_color: ${ action_foreground(&state, index) }
                ) {
                    walk [ACCENT, WARNING, CLAY, SKY].into_iter() with color {
                        View (grow: 1.0, height: Dimension::percent(100), bg_color: color)
                    }
                }
            } else {
                Column (width: 32, grow: 1.0, min_height: 0) {
                    walk ${ std::iter::once((item_glyph(state.item(index)), action_foreground(&state, index))) } with icon by icon {
                        Image (
                            src: match icon.0 {
                                ActionGlyph::Device => {
                                    path!(
                                        M 2 1 H 7 V 7 H 2 Z M 0 9 H 9 V 16 H 0 Z M 10 4 H 15 V 10 H 10 Z M 11 12
                                        H 16 V 16 H 11 Z
                                    )
                                }
                                ActionGlyph::Package => {
                                    path!(
                                        M 1 4 L 8 0 L 15 4 V 13 L 8 17 L 1 13 Z M 3 5 V 12 L 7 14 V 7 Z M 9 7 V
                                        14 L 13 12 V 5 Z
                                    )
                                }
                                ActionGlyph::Core => {
                                    path!(
                                        M 4 4 H 12 V 12 H 4 Z M 5 1 H 7 V 4 H 5 Z M 9 1 H 11 V 4 H 9 Z M 5 12 H 7
                                        V 15 H 5 Z M 9 12 H 11 V 15 H 9 Z M 1 5 H 4 V 7 H 1 Z M 1 9 H 4 V 11 H 1
                                        Z M 12 5 H 15 V 7 H 12 Z M 12 9 H 15 V 11 H 12 Z
                                    )
                                }
                                ActionGlyph::Firmware => {
                                    path!(
                                        M 3 2 H 6 V 4 H 10 V 2 H 13 V 14 H 3 Z M 1 4 H 3 V 6 H 1 Z M 1 8 H 3 V 10
                                        H 1 Z M 1 12 H 3 V 14 H 1 Z M 13 4 H 15 V 6 H 13 Z M 13 8 H 15 V 10 H 13
                                        Z M 13 12 H 15 V 14 H 13 Z
                                    )
                                }
                                ActionGlyph::Storage => {
                                    path!(
                                        M 2 1 H 12 L 15 4 V 15 H 1 V 1 Z M 4 2 V 6 H 11 V 2 Z M 4 9 V 14 H 12 V 9
                                        Z
                                    )
                                }
                                ActionGlyph::Play => {
                                    path!(M 3 2 H 6 V 4 H 10 V 7 H 14 V 10 H 10 V 13 H 6 V 15 H 3 Z)
                                }
                                ActionGlyph::Library => {
                                    path!(M 1 3 H 7 V 5 H 15 V 14 H 1 Z M 3 7 V 12 H 13 V 7 Z)
                                }
                                ActionGlyph::Signal => {
                                    path!(
                                        M 7 1 H 9 V 10 H 7 Z M 4 4 H 6 V 12 H 4 Z M 10 4 H 12 V 12 H 10 Z M 1 7 H
                                        3 V 14 H 1 Z M 13 7 H 15 V 14 H 13 Z
                                    )
                                }
                                ActionGlyph::Favorite => {
                                    path!(
                                        M 6 0 H 10 V 4 H 16 V 7 H 12 V 11 H 14 V 16 H 10 V 13 H 6 V 16 H 2 V 11 H
                                        4 V 7 H 0 V 4 H 6 Z
                                    )
                                }
                                ActionGlyph::Palette => {
                                    path!(
                                        M 1 1 H 15 V 15 H 1 Z M 3 3 V 13 H 5 V 3 Z M 7 3 V 13 H 9 V 3 Z M 11 3 V
                                        13 H 13 V 3 Z
                                    )
                                }
                                ActionGlyph::Sound => {
                                    path!(
                                        M 1 6 H 4 V 4 H 6 V 2 H 8 V 14 H 6 V 12 H 4 V 10 H 1 Z M 10 5 H 12 V 11 H
                                        10 Z M 13 2 H 15 V 14 H 13 Z
                                    )
                                }
                                ActionGlyph::Power => {
                                    path!(
                                        M 7 0 H 9 V 8 H 7 Z M 3 3 H 5 V 5 H 3 V 11 H 5 V 13 H 11 V 11 H 13 V 5 H
                                        11 V 3 H 13 V 5 H 15 V 11 H 13 V 13 H 11 V 15 H 5 V 13 H 3 V 11 H 1 V 5 H
                                        3 Z
                                    )
                                }
                                ActionGlyph::Restart => {
                                    path!(
                                        M 4 1 H 11 V 3 H 13 V 5 H 15 V 1 H 16 V 8 H 9 V 6 H 12 V 4 H 10 V 3 H 5 V
                                        4 H 3 V 11 H 5 V 13 H 11 V 11 H 13 V 9 H 15 V 12 H 13 V 14 H 11 V 15 H 4
                                        V 13 H 2 V 11 H 1 V 5 H 2 V 3 H 4 Z
                                    )
                                }
                                ActionGlyph::Exit => {
                                    path!(
                                        M 1 1 H 8 V 3 H 3 V 13 H 8 V 15 H 1 Z M 11 3 H 13 V 5 H 15 V 7 H 16 V 9 H
                                        15 V 11 H 13 V 13 H 11 V 10 H 5 V 6 H 11 Z
                                    )
                                }
                                ActionGlyph::Back => {
                                    path!(
                                        M 6 2 H 8 V 6 H 15 V 10 H 8 V 14 H 6 V 12 H 4 V 10 H 2 V 6 H 4 V 4 H 6 Z
                                    )
                                }
                                ActionGlyph::Brightness => {
                                    path!(
                                        M 6 4 H 10 V 6 H 12 V 10 H 10 V 12 H 6 V 10 H 4 V 6 H 6 Z M 7 0 H 9 V 2 H
                                        7 Z M 7 14 H 9 V 16 H 7 Z M 0 7 H 2 V 9 H 0 Z M 14 7 H 16 V 9 H 14 Z M 2
                                        2 H 4 V 4 H 2 Z M 12 2 H 14 V 4 H 12 Z M 2 12 H 4 V 14 H 2 Z M 12 12 H 14
                                        V 14 H 12 Z
                                    )
                                }
                                ActionGlyph::Settings => {
                                    path!(
                                        M 5 1 H 11 V 3 H 13 V 5 H 15 V 11 H 13 V 13 H 11 V 15 H 5 V 13 H 3 V 11 H
                                        1 V 5 H 3 V 3 H 5 Z M 6 5 V 6 H 5 V 10 H 6 V 11 H 10 V 10 H 11 V 6 H 10 V
                                        5 Z
                                    )
                                }
                                ActionGlyph::Toolbox => {
                                    path!(
                                        M 5 1 H 11 V 5 H 15 V 15 H 1 V 5 H 5 Z M 7 3 V 5 H 9 V 3 Z M 2 8 V 10 H 7
                                        V 12 H 9 V 10 H 14 V 8 H 9 V 7 H 7 V 8 Z
                                    )
                                }
                                ActionGlyph::Info => {
                                    path!(
                                        M 3 0 H 13 V 2 H 15 V 14 H 13 V 16 H 3 V 14 H 1 V 2 H 3 Z M 7 3 V 5 H 9 V
                                        3 Z M 7 7 V 13 H 9 V 7 Z
                                    )
                                }
                                ActionGlyph::Wifi => {
                                    path!(
                                        M 1 2 H 15 V 4 H 1 Z M 3 6 H 13 V 8 H 3 Z M 5 10 H 11 V 12 H 5 Z M 7 14 H
                                        9 V 16 H 7 Z
                                    )
                                }
                                ActionGlyph::Network => {
                                    path!(
                                        M 5 0 H 11 V 5 H 9 V 8 H 14 V 11 H 16 V 16 H 10 V 11 H 12 V 10 H 4 V 11 H
                                        6 V 16 H 0 V 11 H 2 V 8 H 7 V 5 H 5 Z
                                    )
                                }
                                ActionGlyph::Muted => {
                                    path!(
                                        M 1 6 H 4 V 4 H 6 V 2 H 8 V 14 H 6 V 12 H 4 V 10 H 1 Z M 10 4 H 12 V 6 H
                                        10 Z M 12 6 H 14 V 10 H 12 Z M 14 4 H 16 V 6 H 14 Z M 10 10 H 12 V 12 H
                                        10 Z M 14 10 H 16 V 12 H 14 Z
                                    )
                                }
                            },
                            viewbox: 16,
                            width: 32,
                            height: Dimension::percent(100),
                            color: icon.1
                        )
                    }
                }
            }
        }
    }
}

#[compose]
fn overlay_label(state: model!(Launcher), index: Option<usize>) -> Entity {
    let text = state.clone();
    ui! {
        text_block (
            ${
                {
                    index
                        .map_or_else(
                            || {
                                if text.management().active() {
                                    text.management().panel_heading()
                                } else if text.saves().active() {
                                    text.saves().heading()
                                } else if text.configuration().active() {
                                    if text.configuration().section()
                                        == howff_menu::configuration::Section::Confirm
                                    {
                                        "游戏设置".into()
                                    } else {
                                        text.configuration().heading()
                                    }
                                } else {
                                    text.overlay_title()
                                }
                            },
                            |index| {
                                text.item(index).map(|item| item.name.clone()).unwrap_or_default()
                            },
                        )
                }
            },
            ${
                index
                    .map_or_else(
                        || {
                            if state.overlay_kind() == "game" || state.saves().active() {
                                FOREGROUND
                            } else {
                                SHELL_TEXT
                            }
                        },
                        |index| action_foreground(&state, index),
                    )
            },
            TITLE_SIZE,
            if index.is_none() { Start } else { Center },
            LABEL_LEADING,
            if index.is_none() { 1 } else { 2 }
        )
    }
}

const STRIP_LIMIT: usize = 6;

#[compose]
fn favorite_strip(state: model!(DisplayState), deck: model!(Deck), metrics: Metrics) -> Entity {
    let width = if metrics.compact { 46 } else { 64 };
    let height = if metrics.compact { 30 } else { 42 };
    ui! {
        Row (
            position: Position::Absolute,
            top: 0,
            left: 0,
            width: Dimension::percent(100),
            height: Dimension::percent(100),
            align: AlignItems::Center,
            justify: JustifyContent::Center,
            column_gap: metrics.gap
        ) [
            mirui::ui::IgnoreHitTest,
        ] {
            walk ${
                // Bind on the way into the catalog and retain through its return.
                if deck.strip_bound() {
                    let rows = state.entries().entries().filter(|(_, row)| !row.directory());
                    if state.shelf().rack() {
                        let mut strip = rows.collect::<Vec<_>>();
                        strip.sort_unstable_by_key(|(_, row)| row.index());
                        strip.truncate(STRIP_LIMIT);
                        strip
                    } else {
                        rows.take(STRIP_LIMIT).collect::<Vec<_>>()
                    }
                } else {
                    Vec::new()
                }
            } with item by item.0 {
                Column (width: width, height: height, min_width: 0) {
                    View (grow: 1.0, min_height: 0, padding: Padding::all(3), bg_color: PANEL) {
                        strip_cover (item.1, width - 6, height - 8)
                    }
                    View (height: 2, shrink: 0.0, bg_color: DIALOG_SHADOW)
                }
            }
        }
    }
}

// Align both layers to the same pixel before handing the composition to a modal.
fn shelf_edge(height: Fixed, expansion: Fixed) -> Fixed {
    (height * shelf_share(expansion)).round()
}

#[compose]
fn shelf_viewport(state: model!(DisplayState), deck: model!(Deck), metrics: Metrics) -> Entity {
    let route = PageKey {
        page: Page::Games,
        library: LibraryKind::Favorites,
        network_only: false,
    };
    ui! {
        Column (
            position: Position::Absolute,
            top: 0,
            width: Dimension::percent(100),
            height: Dimension::percent(100),
            clip_children: true,
            min_height: 0,
            container: true
        ) [
            ActorScope::Layer(Layer::Shelf),
        ] {
            shelf_snapshot_page (route, state, deck, metrics)
        }
    }
}

#[compose]
fn shelf_snapshot_page(
    route: PageKey,
    state: model!(DisplayState),
    deck: model!(Deck),
    metrics: Metrics,
) -> Entity {
    let frozen = res!(super::suspension::Runtime).with(|runtime| runtime.model.clone());
    let image = frozen.clone();
    let body = ui! {
        Column (
            id: "shelf_snapshot_surface",
            grow: 1.0,
            min_width: 0,
            min_height: 0,
            container: true
        ) {
            // Clip the inactive shelf without collapsing its measured children.
            Column (
                position: Position::Absolute,
                top: 0,
                width: Dimension::percent(100),
                height: ${
                    if deck.expansion() < STRIP_START {
                        Dimension::percent(100)
                    } else {
                        Dimension::from(0)
                    }
                },
                clip_children: true,
                container: true
            ) [
                super::cache::SettledLayerCache {
                    state: state.clone(),
                    backdrop: true,
                },
            ] {
                Column (
                    position: Position::Absolute,
                    top: 0,
                    width: Dimension::percent(100),
                    height: @(id("launcher_deck").height as height) { height },
                    transform: ${ super::deck::shelf_transform(deck.expansion(), deck.height()) },
                    padding: Padding::all(metrics.gap / 2),
                    min_height: 0
                ) {
                    library (route.library, state, metrics)
                }
            }
            // Move the thumbnail surface as one layer. Its capture size stays constant.
            Column (
                position: Position::Absolute,
                top: 0,
                width: Dimension::percent(100),
                height: ${ Dimension::from(shelf_edge(deck.height(), Fixed::ONE).to_int()) },
                visible: ${ deck.expansion() >= STRIP_START },
                transform: ${
                    {
                        let scale = deck.expansion();
                        let center = (shelf_edge(deck.height(), scale)
                            - shelf_edge(deck.height(), Fixed::ONE)) / 2;
                        mirui::types::Transform::translate(Fixed::ZERO, center)
                            .compose(&mirui::types::Transform::scale(scale, scale))
                    }
                }
            ) [
                mirui::ui::IgnoreHitTest,
            ] {
                Column (
                    id: "shelf_snapshot_source",
                    container: true,
                    grow: 1.0,
                    min_width: 0,
                    min_height: 0,
                    visible: ${ !frozen.hidden() }
                ) [
                    mirui::ui::OffscreenRender::default(),
                ] {
                    favorite_strip (state, deck, metrics)
                }
                View (
                    position: Position::Absolute,
                    left: 0,
                    top: 0,
                    width: Dimension::percent(100),
                    height: Dimension::percent(100)
                ) [
                    mirui::ui::IgnoreHitTest,
                ] {
                    walk ${ image.token().into_iter() } with revision by revision {
                        Image (
                            width: Dimension::percent(100),
                            height: Dimension::percent(100),
                            src: super::suspension::texture_token(revision)
                        ) [
                            mirui::ui::IgnoreHitTest,
                        ]
                    }
                }
            }
        }
    };
    ui! {
        focus_frame (body, route, state, metrics)
    }
}

#[compose]
fn catalog_viewport(state: model!(DisplayState), deck: model!(Deck), metrics: Metrics) -> Entity {
    ui! {
        Column (
            visible: ${ deck.expansion() > Fixed::ZERO },
            position: Position::Absolute,
            width: Dimension::percent(100),
            top: 0,
            height: ${ Dimension::from((deck.height() - shelf_edge(deck.height(), Fixed::ONE)).to_int()) },
            transform: ${
                mirui::types::Transform::translate(
                    Fixed::ZERO,
                    shelf_edge(deck.height(), deck.expansion()),
                )
            },
            clip_children: true,
            min_height: 0,
            container: true,
            bg_color: BACKGROUND
        ) {
            Column (
                position: Position::Absolute,
                top: 0,
                width: Dimension::percent(100),
                height: @(id("launcher_deck").height as height) { height * FULL },
                transform: ${ transform(deck.expansion(), deck.height() * FULL) },
                padding: Padding::all(metrics.gap),
                min_height: 0
            ) [
                ActorScope::Layer(Layer::Catalog),
            ] {
                PageView (
                    grow: 1.0,
                    min_height: 0,
                    page: ${ state.page_key() },
                    transition: ${ state.transition() }
                ) on CreatePage(create_library::callback(state.clone(), metrics))
            }
        }
    }
}

#[compose]
fn configuration_or_saves_panel(state: model!(Launcher), metrics: Metrics) -> Entity {
    ui! {
        Column (grow: 1.0, min_width: 0, min_height: 0) {
            if ${ state.management().active() } {
                management_panel (state.management(), metrics)
            } else {
                Column (grow: 1.0, min_width: 0, min_height: 0) {
                    if ${ state.saves().active() } {
                        saves_panel (state.saves(), metrics)
                    } else {
                        configuration_panel (state.configuration(), metrics)
                    }
                }
            }
        }
    }
}
#[compose]
fn configuration_or_saves_hints(state: model!(Launcher), metrics: Metrics) -> Entity {
    ui! {
        Row (grow: 1.0, min_width: 0, min_height: 0) {
            if ${ state.management().active() } {
                management_hints (state.management(), metrics)
            } else {
                Row (grow: 1.0, min_width: 0, min_height: 0) {
                    if ${ state.saves().active() } {
                        saves_hints (state.saves(), metrics)
                    } else {
                        configuration_hints (state.configuration(), metrics)
                    }
                }
            }
        }
    }
}
