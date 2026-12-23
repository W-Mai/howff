use crate::model::View;
use copy::loading;
use mirui::app::RendererFactory;
use mirui::core::model::ModelHandle;
use mirui::prelude::*;
use mirui::surface::Surface;
use mirui::ui::widgets::page_view;
use state::{DisplayHandle, PageKey};
use style::{ACCENT_DIM, BACKGROUND, Metrics};

// Keep the full-window launcher snapshot and the modal's live output resident
// alongside the shelf's cached artwork and the renderer's shared workspace.
pub(crate) const APP_CONFIG: mirui::app::AppConfig =
    mirui::app::AppConfig::desktop().with_offscreen_pool_budget(16 * 1024 * 1024);

mod actions_damage;
mod actor;
mod artwork;
mod binding;
pub(crate) mod branding;
mod cache;
mod cartridge;
mod choices;
mod chrome;
mod composition;
mod configuration;
mod consoles;
mod copy;
mod deck;
mod deferred;
pub(crate) mod device_status;
mod dialog;
mod discovery;
mod focus_surface;
mod font;
#[cfg(target_os = "linux")]
pub(crate) mod ingame;
mod keyboard;
mod launcher;
mod library;
mod list_layout;
mod lists;
mod management;
mod material;
mod modal;
pub(crate) mod motion;
mod pages;
mod pixel;
#[cfg(any(target_os = "linux", test))]
mod power;
mod rack;
mod reading;
#[cfg(any(target_os = "linux", test))]
pub(crate) mod response;
mod rows;
mod saves;
mod scroll;
mod selection;
mod sessions;
mod shelf;
mod snapshot;
mod state;
mod static_snapshot;
mod style;
mod suspension;
mod vista;
mod widgets;
mod wifi;

#[component]
struct StaticCache;

#[component]
#[derive(Clone, Copy, PartialEq, Eq)]
enum Section {
    Shell,
    Header,
    Content,
    Footer,
    Status,
    FocusList,
    FocusHost,
}

pub fn install<B: Surface, F: RendererFactory<B>>(app: &mut App<B, F>) -> Result<(), String> {
    #[cfg(any(target_os = "linux", test))]
    response::install(app);
    app.with_theme(crate::theme::Palette::default().theme());
    app.with_widget(page_view::view::<PageKey>());
    app.with_widget(page_view::view::<deferred::Pane>());
    app.with_widget(selection::target::view());
    app.with_widget(selection::frame::view());
    app.with_widget(selection::outline::view());
    app.with_widget(selection::cartridge_outline::view());
    app.with_widget(launcher::details_scroll::view());
    app.with_widget(material::panel_motion::view());
    app.with_widget(rack::hinge::view());
    app.with_widget(material::measure_source::view());
    app.with_widget(vista::scenic_detail::view());
    app.with_widget(cartridge::seat::view());
    app.with_widget(cartridge::housing::view());
    app.with_widget(launcher::circuit::view());
    app.with_widget(cartridge::hardware::view());
    app.with_widget(cartridge::captured_plate::view());
    app.with_widget(cartridge::captured_contacts::view());
    app.with_widget(consoles::console_icon::view());
    #[cfg(any(target_os = "linux", test))]
    app.with_widget(power::aperture::view());
    app.with_widget(consoles::console_preview::view());
    app.with_widget(lists::listing_shadow::view());
    app.with_widget(focus_surface::edge::view());
    app.with_widget(focus_surface::button_bottom::view());
    app.with_widget(material::card_placement::view());
    app.with_widget(reading::marquee::view());
    app.with_widget(reading::fold_title::view());
    app.add_resource(reading::title_gradients());
    app.with_widget(configuration::config_scroll::view());
    app.with_widget(management::management_scroll::view());
    app.with_widget(saves::save_reading::view());
    app.with_widget(pixel::choice_sprite::view());
    app.with_widget(pixel::walker_sprite::view());
    app.with_widget(pixel::actor_sprite::view());
    app.with_widget(pixel::session_sprite::view());
    app.with_widget(pixel::signal_sprite::view());
    app.with_widget(pixel::search_sprite::view());
    app.with_widget(pixel::trim::view());
    app.with_widget(pixel::scenery::view());
    app.with_widget(pixel::palette_wave::view());
    app.with_widget(cache::gpu_layer::view());
    font::install(app)?;
    discovery::install(app);
    modal::install(app);
    static_snapshot::install(app);
    suspension::install(app);
    state::install(app);
    let device_status = app
        .add_model(device_status::DeviceStatus::default())
        .finish();
    app.add_resource(device_status::Runtime(device_status));
    #[cfg(any(target_os = "linux", test))]
    {
        let power_model = app
            .add_model(crate::launcher::power::Power::default())
            .finish();
        app.add_resource(power::Runtime(power_model));
    }
    let input_launcher = app
        .world
        .resource::<state::DisplayRuntime>()
        .expect("Display models are installed")
        .state
        .launcher();
    crate::launcher::text_input::install(app, input_launcher);
    artwork::install(app)?;
    app.add_plugin(actions_damage::ActionsDamage::default());
    app.add_plugin(cache::CacheBoundaryPaint::default());
    Ok(())
}

pub struct Scene {
    state: DisplayHandle,
    shelf: DisplayHandle,
    catalog: DisplayHandle,
    room: DisplayHandle,
    deck: deck::DeckHandle,
}

impl Scene {
    fn active_display(&self) -> &DisplayHandle {
        if !self.deck.enabled() {
            return &self.state;
        }
        match self.deck.layer() {
            deck::Layer::Shelf => &self.shelf,
            deck::Layer::Catalog => &self.catalog,
            deck::Layer::Room => &self.room,
            deck::Layer::Actions => &self.state,
        }
    }

    #[cfg(any(target_os = "linux", test))]
    pub fn navigation_intent(&self, backward: bool) {
        let display = self.active_display();
        if display.confirming_disconnect() {
            return;
        }
        if backward {
            display.navigate_back();
        } else {
            display.navigate_forward();
        }
    }

    #[cfg(target_os = "linux")]
    pub fn preparing_room(&self) -> bool {
        self.deck.preparing_room()
    }

    pub fn press(&self, now: u64) {
        let display = self.active_display();
        if !display.confirming_disconnect() {
            display.press(now);
        }
    }
}

pub fn update(scene: &mut Scene, view: &View) -> Result<(), String> {
    scene.deck.present(view);
    #[cfg(any(target_os = "linux", test))]
    response::stage("deck_presented");
    if view.launcher.enabled {
        for (snapshot, state, tab) in [
            (&view.launcher_shelf, &scene.shelf, 0),
            (&view.launcher_catalog, &scene.catalog, 1),
        ] {
            if let Some(snapshot) = snapshot {
                let mut snapshot = (**snapshot).clone();
                snapshot.input_generation =
                    if view.launcher.tab == tab && view.launcher.overlay.is_empty() {
                        view.input_generation
                    } else {
                        Default::default()
                    };
                // Browser snapshots contain rows; shortcut availability belongs to the live launcher.
                snapshot.launcher.netplay = view.launcher.netplay
                    && !view.busy
                    && !view.launcher.navigation
                    && snapshot.entries.get(snapshot.selected).is_some_and(|row| {
                        !row.directory && !row.key.is_empty() && row.key == view.launcher.key
                    });
                snapshot.launcher.enabled = true;
                snapshot.launcher.tab = tab;
                snapshot.launcher.navigation =
                    view.launcher.tab != tab || !view.launcher.overlay.is_empty();
                // A command on the other layer need not transact the same rows again.
                if !state.read(|display| display.displays(&snapshot)) {
                    state.present(&snapshot);
                }
            } else if view.launcher.tab == tab {
                state.present(view);
            }
        }
    } else if view.return_to_launcher {
        scene.room.present(view);
        #[cfg(any(target_os = "linux", test))]
        response::stage("room_presented");
    }
    scene.state.present(view);

    Ok(())
}

#[cfg(any(target_os = "linux", test))]
pub fn cycle_theme<B: Surface, F: RendererFactory<B>>(
    app: &mut App<B, F>,
    scene: &mut Scene,
) -> Result<Option<crate::theme::Palette>, String> {
    if !scene.state.can_switch_theme() {
        return Ok(None);
    }
    switch_palette(app, scene).map(Some)
}

#[cfg(any(target_os = "linux", test))]
pub(crate) fn switch_palette<B: Surface, F: RendererFactory<B>>(
    app: &mut App<B, F>,
    scene: &Scene,
) -> Result<crate::theme::Palette, String> {
    let settings = scene.state.settings();
    let (width, height) = app.backend.viewport().logical_size();
    let origin = app
        .world
        .query::<pixel::ActorSprite>()
        .iter()
        .find_map(|(node, _)| {
            if mirui::ui::branch::is_effectively_hidden(&app.world, node) {
                return None;
            }
            let rect = app.world.get::<mirui::ui::ComputedRect>(node)?.0;
            Some(Point::new(rect.x + rect.w / 2, rect.y + rect.h / 2))
        })
        .unwrap_or_else(|| {
            Point::new(
                Fixed::from_int(width as i32 / 2),
                Fixed::from_int(height as i32 / 2),
            )
        });
    settings.cycle_theme();
    let palette = settings.palette();
    scene.shelf.shelf().clear_prepared_turn();
    app.set_theme(palette.theme())
        .map_err(|error| format!("Theme: {error:?}"))?;
    settings.spread(origin);
    Ok(palette)
}

pub fn build<B: Surface, F: RendererFactory<B>>(
    app: &mut App<B, F>,
    view: &View,
) -> Result<Scene, String> {
    let root = match app.root {
        Some(root) => root,
        None => app.spawn_root().bg_color(BACKGROUND).id(),
    };
    let state = app.compose(root, state::display_state());
    let preferences = state.settings();
    preferences.restore(
        crate::theme::Palette::parse(app.theme().id().as_str()).unwrap_or_default(),
        preferences.sound(),
    );
    let (shelf, catalog, room, deck) = app.compose(root, retained_states());
    let mut scene = Scene {
        state: state.clone(),
        shelf,
        catalog,
        room,
        deck,
    };
    update(&mut scene, view)?;
    let at = app
        .world
        .resource::<mirui::ecs::MonoClock>()
        .map_or(0, |clock| clock.now_ns() / 1_000_000);
    state.animate(at, 0);
    state.feedback(
        app.theme().resolve(ACCENT_DIM),
        [if loading(view) {
            app.theme().resolve(ACCENT_DIM)
        } else {
            app.theme().resolve(BACKGROUND)
        }; 3],
    );
    if !app.compose(root, has_pages()) {
        let metrics = Metrics::for_height(app.backend.viewport().logical_size().1);
        app.compose(
            root,
            composition::shell(state.clone(), metrics, view.launcher.enabled),
        );
        if view.launcher.enabled {
            let size = app.backend.viewport().logical_size();
            app.compose(root, launcher::transport(state.launcher(), size, metrics));
        }
        app.compose(root, pixel::palette_layer(state.settings()));
        let room_display = if view.launcher.enabled {
            &scene.room
        } else {
            &scene.state
        };
        app.compose(
            root,
            dialog::overlay(room_display.network_confirmation(), metrics),
        );
        #[cfg(any(target_os = "linux", test))]
        if view.launcher.enabled {
            app.compose(root, power::layer(power(app), metrics));
        }
    }
    Ok(scene)
}

#[cfg(any(target_os = "linux", test))]
pub(crate) fn power<B: Surface, F: RendererFactory<B>>(
    app: &App<B, F>,
) -> crate::launcher::power::PowerHandle {
    app.world
        .resource::<power::Runtime>()
        .expect("Power model is installed")
        .0
        .clone()
}

#[compose]
fn retained_states() -> (
    DisplayHandle,
    DisplayHandle,
    DisplayHandle,
    deck::DeckHandle,
) {
    res!(state::DisplayRuntime).with(|runtime| {
        (
            runtime.shelf.clone(),
            runtime.catalog.clone(),
            runtime.room.clone(),
            runtime.deck.clone(),
        )
    })
}

#[compose]
fn has_pages() -> bool {
    res!(mirui::ui::IdMap).with(|ids| ids.get("nearby_pages").is_some())
}

pub fn draw<B: Surface, F: RendererFactory<B>>(
    app: &mut App<B, F>,
    view: &View,
) -> Result<Scene, String> {
    let scene = build(app, view)?;
    app.render()
        .map_err(|error| format!("Menu frame: {error:?}"))?;
    Ok(scene)
}

#[cfg(test)]
#[path = "render_tests.rs"]
mod tests;

// Deterministic capture uses the same scheduler and clock contract as the device.
pub fn paint_at<B: Surface, F: RendererFactory<B>>(
    app: &mut App<B, F>,
    now: u64,
) -> Result<(), String> {
    let now_ns = now.saturating_mul(1_000_000);
    if let Some(clock) = app.world.resource_mut::<mirui::ecs::MonoClock>() {
        clock.set_ns(now_ns);
    } else {
        let mut clock = mirui::ecs::MonoClock::manual(0);
        clock.set_ns(now_ns);
        app.add_resource(clock);
    }
    tick(app)
}

pub fn tick<B: Surface, F: RendererFactory<B>>(app: &mut App<B, F>) -> Result<(), String> {
    material::retain_room_origin(&app.world);
    material::retain_card_face(&mut app.world);
    modal::before_tick(app);
    suspension::before_tick(app);
    static_snapshot::before_tick(app);
    if app.tick() {
        Err("The display requested shutdown".into())
    } else {
        static_snapshot::after_tick(app);
        suspension::after_tick(app);
        modal::after_tick(app)?;
        material::finish_room_mount(&app.world);
        Ok(())
    }
}

#[cfg(any(target_os = "linux", test))]
pub(crate) fn settings<B: Surface, F: RendererFactory<B>>(
    app: &mut App<B, F>,
) -> crate::settings::SettingsHandle {
    let root = app.root.unwrap_or_else(|| app.spawn_root().id());
    app.compose(root, state::display_state()).settings()
}

#[cfg(target_os = "linux")]
pub fn now<B: Surface, F: RendererFactory<B>>(app: &App<B, F>) -> u64 {
    app.world
        .resource::<mirui::ecs::MonoClock>()
        .expect("Live UI clock is installed")
        .now_ns()
        / 1_000_000
}

#[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
pub(crate) fn launcher<B: Surface, F: RendererFactory<B>>(
    app: &mut App<B, F>,
) -> crate::launcher::LauncherHandle {
    let root = app.root.unwrap_or_else(|| app.spawn_root().id());
    app.compose(root, state::display_state()).launcher()
}

#[cfg(any(target_os = "linux", test))]
pub fn subscribe_shelf_layout<B: Surface, F: RendererFactory<B>>(
    app: &App<B, F>,
    listener: impl Fn(&shelf::LayoutRequest) + 'static,
) -> Result<(), String> {
    let runtime = app
        .world
        .resource::<state::DisplayRuntime>()
        .ok_or("Display runtime is missing")?;
    let listener = std::rc::Rc::new(listener);
    for state in [&runtime.state, &runtime.shelf] {
        let listener = listener.clone();
        state
            .shelf()
            .on_effect(move |request: &shelf::LayoutRequest| listener(request))
            .map_err(|e| format!("Shelf effects: {e:?}"))?;
    }
    Ok(())
}

#[cfg(any(target_os = "linux", test))]
pub fn subscribe_list_layout<B: Surface, F: RendererFactory<B>>(
    app: &App<B, F>,
    listener: impl Fn(&list_layout::LayoutRequest) + 'static,
) -> Result<(), String> {
    let runtime = app
        .world
        .resource::<state::DisplayRuntime>()
        .ok_or("Display runtime is missing")?;
    let listener = std::rc::Rc::new(listener);
    for state in [&runtime.state, &runtime.catalog] {
        let listener = listener.clone();
        state
            .list_layout()
            .on_effect(move |request: &list_layout::LayoutRequest| listener(request))
            .map_err(|e| format!("List effects: {e:?}"))?;
    }
    Ok(())
}

pub(crate) fn save_image_source(
    path: String,
    revision: Option<(u64, Option<std::time::SystemTime>)>,
) -> String {
    artwork::save_source(path, revision)
}
