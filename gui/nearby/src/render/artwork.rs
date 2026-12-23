mod resources;
pub(super) use resources::{cache_texture, print_token};
#[cfg(test)]
mod tests;
mod transition;

use std::collections::VecDeque;
use std::time::{Duration, Instant};
use std::{cell::Cell, rc::Rc};

use mirui::app::{RendererFactory, plugins::ImageResourcesPlugin};
use mirui::core::cache::{Handle, MaxSize};
use mirui::core::model::ModelHandle;
use mirui::core::reactive::Effect;
use mirui::core::resource::{ResourceHandle, ResourceManager};
use mirui::prelude::*;
use mirui::render::texture::{ColorFormat, Texture, TextureMeta};
use mirui::surface::Surface;

use super::consoles::console;
use super::{state::DisplayState, style::*};

const PREVIEW_WIDTH: u32 = 256;
const PREVIEW_HEIGHT: u32 = 192;
const DEBOUNCE: Duration = Duration::from_millis(120);
const CACHE_ENTRIES: usize = 16;
const MAX_LOADING: usize = 2;
const TEXTURE_BUDGET: usize = CACHE_ENTRIES * PREVIEW_WIDTH as usize * PREVIEW_HEIGHT as usize * 4;
type ArtworkKey = (String, Option<(u64, Option<std::time::SystemTime>)>);

#[model]
pub(super) struct CoverBounds {
    #[observe]
    pub size: LayoutSize,
    #[observe]
    binding_revision: u64,
    source: String,
    resource: Option<ResourceHandle<Texture<'static>>>,
    signal: Option<Rc<mirui::core::reactive::Signal<()>>>,
}

impl Default for CoverBounds {
    fn default() -> Self {
        Self {
            size: LayoutSize {
                width: Fixed::ZERO,
                height: Fixed::ZERO,
            },
            binding_revision: 0,
            source: String::new(),
            resource: None,
            signal: None,
        }
    }
}

#[model]
impl CoverBounds {
    pub fn resize(&mut self, size: LayoutSize) {
        self.size = size;
    }

    fn bind(
        &mut self,
        source: String,
        resource: Option<ResourceHandle<Texture<'static>>>,
        signal: Option<Rc<mirui::core::reactive::Signal<()>>>,
    ) {
        if self.source == source {
            return;
        }
        self.source = source;
        self.resource = resource;
        self.signal = signal;
        self.binding_revision = self.binding_revision.wrapping_add(1);
    }

    fn source_value(&self) -> String {
        self.source.clone()
    }

    pub(super) fn frozen(&self) -> Self {
        Self {
            resource: self.resource.clone(),
            source: self.source.clone(),
            signal: self.signal.clone(),
            ..Self::default()
        }
    }

    pub(super) fn replace_binding(&mut self, other: &Self) {
        self.bind(
            other.source.clone(),
            other.resource.clone(),
            other.signal.clone(),
        );
    }

    fn binding(&self) -> CoverBinding {
        CoverBinding {
            source: self.source.clone(),
            resource: self.resource.clone(),
            signal: self.signal.clone(),
        }
    }

    pub(super) fn resolved(&self) -> Option<Handle<Texture<'static>>> {
        self.signal.as_ref()?.get();
        let texture = self.resource.as_ref()?.get();
        (texture.cache_revision != 0).then_some(texture)
    }
}

impl CoverBoundsHandle {
    pub(super) fn bound(&self) -> bool {
        self.read(|bounds| bounds.resource.is_some())
    }

    pub(super) fn share_artwork(&self, other: &Self) {
        let binding = other.binding();
        self.bind(binding.source, binding.resource, binding.signal);
    }

    pub(super) fn clear_artwork(&self) {
        self.bind(String::new(), None, None);
    }
    fn image(&self) -> Option<Handle<Texture<'static>>> {
        self.binding_revision();
        self.resolved()
    }

    pub(super) fn token(&self) -> Option<u64> {
        self.image().map(|texture| texture.cache_revision)
    }

    fn aspect(&self) -> Fixed {
        self.image().map_or(Fixed::ONE, |texture| {
            Fixed::from_int(i32::from(texture.width()))
                / Fixed::from_int(i32::from(texture.height()))
        })
    }

    fn source(&self) -> String {
        if self.token().is_some() {
            self.source_value()
        } else {
            String::new()
        }
    }
}

struct CoverBinding {
    source: String,
    resource: Option<ResourceHandle<Texture<'static>>>,
    signal: Option<Rc<mirui::core::reactive::Signal<()>>>,
}

pub(super) fn save_source(
    path: String,
    revision: Option<(u64, Option<std::time::SystemTime>)>,
) -> String {
    if path.is_empty() {
        String::new()
    } else {
        resources::token_for(
            howff_platform::content::ArtworkKind::SavePreview,
            &(path, revision),
        )
    }
}

fn source_key(path: String) -> ArtworkKey {
    let stamp = std::fs::metadata(&path)
        .ok()
        .map(|meta| (meta.len(), meta.modified().ok()));
    (path, stamp)
}

#[derive(Clone)]
enum Target {
    Display(super::state::DisplayHandle),
    Room(super::state::DisplayHandle),
    Row(super::rows::RowHandle),
}

#[derive(Clone)]
struct ArtworkTarget {
    target: Target,
    path: String,
}

impl ArtworkTarget {
    fn bind(&self, source: Option<&Lease>, textures: &ResourceManager<Texture<'static>>) {
        let bounds = match &self.target {
            Target::Display(display)
                if display.callback_ready() && display.artwork() == self.path =>
            {
                display.cover_bounds()
            }
            Target::Room(display)
                if display.callback_ready() && display.room_artwork() == self.path =>
            {
                display.room_cover_bounds()
            }
            Target::Row(row) if row.callback_ready() && row.artwork() == self.path => {
                row.cover_bounds()
            }
            _ => return,
        };
        match source {
            Some(source) => bounds.bind(
                source.source.clone(),
                Some(source.resource.clone()),
                Some(textures.subscribe(&source.source)),
            ),
            None => bounds.bind(String::new(), None, None),
        };
    }
}

// Active demand and presentation only; decoded pixels reside in ResourceManager.
struct Lease {
    key: ArtworkKey,
    source: String,
    resource: ResourceHandle<Texture<'static>>,
    ready: Rc<Cell<bool>>,
    version_checked: bool,
    _subscription: Effect,
}

struct DisplayArtwork {
    display: super::state::DisplayHandle,
    path: String,
    room_path: String,
    rows: Vec<(super::rows::RowHandle, String)>,
}

struct ArtworkPlan {
    requests: Vec<Lease>,
    path: String,
    key: ArtworkKey,
    changed: Instant,
    pending: bool,
    neighbors: Vec<String>,
    prefetch: VecDeque<ArtworkKey>,
    visible: Vec<ArtworkKey>,
    plan: Option<(usize, [u64; 4])>,
    displays: Vec<DisplayArtwork>,
    bindings_dirty: bool,
}

impl ArtworkPlan {
    fn source(&self, path: &str) -> Option<&Lease> {
        let key = if path == self.path {
            Some(&self.key)
        } else {
            self.visible.iter().find(|key| key.0 == path)
        };
        self.requests
            .iter()
            .find(|entry| key.map_or(entry.key.0 == path, |key| entry.key == *key))
    }

    fn loading(&self) -> usize {
        self.requests
            .iter()
            .filter(|entry| !entry.ready.get())
            .count()
    }

    fn request(&mut self, key: ArtworkKey, textures: &ResourceManager<Texture<'static>>) -> bool {
        if self.requests.iter().any(|entry| entry.key == key) {
            return true;
        }
        if self.loading() >= MAX_LOADING {
            return false;
        }
        let source = resources::token(&key);
        let resource = textures.load(source.clone());
        let signal = textures.subscribe(&source);
        let ready = Rc::new(Cell::new(false));
        let completed = ready.clone();
        let demand = resource.clone();
        let initialized = Cell::new(false);
        let subscription = Effect::new(move || {
            signal.get();
            let image = demand.get();
            let notified = initialized.replace(true);
            if image.cache_revision != 0 || notified {
                completed.set(true);
            }
        });
        self.requests.push(Lease {
            key,
            source,
            resource,
            ready,
            version_checked: false,
            _subscription: subscription,
        });
        self.bindings_dirty = true;
        true
    }

    fn refresh_sources(&mut self) {
        let mut changed = Vec::new();
        for entry in &mut self.requests {
            if !entry.version_checked && entry.ready.get() {
                entry.version_checked = true;
                let current = source_key(entry.key.0.clone());
                if current != entry.key {
                    changed.push((entry.key.clone(), current));
                }
            }
        }
        for (old, current) in changed {
            for key in self.visible.iter_mut().chain(self.prefetch.iter_mut()) {
                if *key == old {
                    *key = current.clone();
                }
            }
            if self.key == old {
                self.key = current;
                self.pending = true;
            }
            self.requests.retain(|entry| entry.key != old);
            self.bindings_dirty = true;
        }
    }

    fn retire(&mut self) {
        self.requests.retain(|entry| {
            entry.key == self.key
                || self.visible.contains(&entry.key)
                || self.neighbors.contains(&entry.key.0)
                || self
                    .displays
                    .iter()
                    .any(|display| display.path == entry.key.0)
        });
    }

    fn bind_targets(&mut self, textures: &ResourceManager<Texture<'static>>) {
        for display in &self.displays {
            let visible = ArtworkTarget {
                target: Target::Display(display.display.clone()),
                path: display.path.clone(),
            };
            let room = ArtworkTarget {
                target: Target::Room(display.display.clone()),
                path: display.room_path.clone(),
            };
            let rows = display.rows.iter().map(|(row, path)| ArtworkTarget {
                target: Target::Row(row.clone()),
                path: path.clone(),
            });
            for target in [visible, room].into_iter().chain(rows) {
                target.bind(self.source(&target.path), textures);
            }
        }
        self.bindings_dirty = false;
    }
}

pub(super) fn install_images<B: Surface, F: RendererFactory<B>>(app: &mut App<B, F>) {
    app.add_plugin(
        ImageResourcesPlugin::empty()
            .with_values_budget(MaxSize::Bytes(TEXTURE_BUDGET))
            .with_loader(|images| {
                super::branding::register(images);
                super::vista::register(images);
                images.set_fallback(
                    Texture::owned(1, 1, ColorFormat::RGBA8888).expect("artwork fallback"),
                );
                images.set_fallback_meta(TextureMeta {
                    width: 1,
                    height: 1,
                    format: ColorFormat::RGBA8888,
                });
                images.add_probed_loader(resources::ArtworkDecoder::new());
            }),
    );
}
pub(super) fn install<B: Surface, F: RendererFactory<B>>(
    app: &mut App<B, F>,
) -> Result<(), String> {
    app.with_widget(transition::departure::view());
    app.with_widget(develop::view());
    install_images(app);
    app.add_resource(ArtworkPlan {
        requests: Vec::new(),
        path: String::new(),
        key: (String::new(), None),
        changed: Instant::now(),
        pending: false,
        neighbors: Vec::new(),
        prefetch: VecDeque::new(),
        visible: Vec::new(),
        plan: None,
        displays: Vec::new(),
        bindings_dirty: false,
    });
    let root = app.root.unwrap_or_else(|| app.spawn_root().id());
    let display = app.compose(root, super::state::display_state());
    app.add_system(update::system(display));
    Ok(())
}

#[system(order = Animation)]
fn update(
    state: model!(DisplayState),
    retained: res!(super::state::DisplayRuntime),
    loader: res!(mut ArtworkPlan),
    textures: res!(ResourceManager<Texture<'static>>),
) {
    let displays = [state, &retained.shelf, &retained.catalog, &retained.room];
    let count = if retained.deck.enabled() { 4 } else { 1 };
    let mut revisions = [0; 4];
    for (revision, display) in revisions.iter_mut().zip(&displays[..count]) {
        *revision = display.artwork_revision();
    }
    if loader.plan != Some((count, revisions)) {
        let mut visible = Vec::new();
        loader.displays = displays[..count]
            .iter()
            .map(|display| {
                let favorites = display.library_kind() == crate::model::LibraryKind::Favorites;
                let rack = display.shelf().rack().then(|| display.shelf().rack_index());
                let rows = display
                    .entries()
                    .entries()
                    .map(|(_, row)| {
                        let path = row.artwork();
                        let near = rack.is_none_or(|index| row.index().abs_diff(index.cursor) <= 1);
                        if favorites && near && !path.is_empty() && !visible.contains(&path) {
                            if rack.is_some_and(|index| row.index() == index.cursor) {
                                visible.insert(0, path.clone());
                            } else {
                                visible.push(path.clone());
                            }
                        }
                        (row, path)
                    })
                    .collect();
                let room_path = display.room_artwork();
                if !room_path.is_empty() && !visible.contains(&room_path) {
                    visible.insert(0, room_path.clone());
                }
                DisplayArtwork {
                    room_path,
                    display: (*display).clone(),
                    path: display.artwork(),
                    rows,
                }
            })
            .collect();
        let path = state.artwork();
        // A cold return has a committed destination. Admit its cover before
        // adjacent shelf tiles, without the moving cursor's debounce.
        if state.launcher().transporting() {
            let returning = if state.launcher().tab() == 0 {
                retained.shelf.selected_artwork()
            } else {
                retained.catalog.artwork()
            };
            if !returning.is_empty() {
                visible.retain(|other| other != &returning);
                visible.insert(0, returning);
            }
        }
        let mut neighbors = state.artwork_neighbors();
        if retained.deck.enabled() {
            neighbors.insert(0, retained.shelf.artwork());
            neighbors.insert(1, retained.catalog.artwork());
        }
        if path != loader.path || neighbors != loader.neighbors {
            loader.prefetch = neighbors
                .iter()
                .filter(|path| !path.is_empty())
                .take(4)
                .cloned()
                .map(source_key)
                .collect();
            loader.neighbors = neighbors;
        }
        if path != loader.path || loader.visible.iter().map(|key| &key.0).ne(visible.iter()) {
            loader.visible = visible.into_iter().map(source_key).collect();
        }
        if path != loader.path {
            loader.path = path;
            loader.key = source_key(loader.path.clone());
            loader.changed = Instant::now();
            loader.pending = !loader.path.is_empty();
        }
        loader.retire();
        loader.bindings_dirty = true;
        loader.plan = Some((count, revisions));
    }
    loader.refresh_sources();
    let visible = std::mem::take(&mut loader.visible);
    for key in &visible {
        if !loader.request(key.clone(), &textures) {
            break;
        }
    }
    loader.visible = visible;
    if loader.pending
        && (loader.requests.iter().any(|entry| entry.key == loader.key)
            || loader.changed.elapsed() >= DEBOUNCE)
    {
        let key = loader.key.clone();
        if loader.request(key, &textures) {
            loader.pending = false;
        }
    }
    if !loader.pending && loader.loading() == 0 && loader.changed.elapsed() >= DEBOUNCE {
        while let Some(key) = loader.prefetch.front().cloned() {
            let existed = loader.requests.iter().any(|entry| entry.key == key);
            if loader.request(key, &textures) {
                loader.prefetch.pop_front();
            }
            if !existed {
                break;
            }
        }
    }
    if loader.bindings_dirty {
        loader.bind_targets(&textures);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CartridgePart {
    Shell,
    Label,
    Fold,
    Contacts,
}

#[compose]
pub(super) fn preview(state: model!(DisplayState), metrics: Metrics) -> Entity {
    let card = res!(super::state::DisplayRuntime).with(|runtime| runtime.card_face.clone());
    ui! {
        Column (
            grow: 1.0,
            min_width: 0,
            min_height: 0,
            bg_color: PANEL,
            padding: Padding::all(2),
            justify: JustifyContent::Center,
            row_gap: metrics.gap
        ) {
            Column (
                grow: 1.0,
                min_width: 0,
                min_height: 0,
                visible: ${ card.flight().is_none_or(|flight| flight.shelf_index.is_some()) },
                transform: ${ state.sleeve_pose().tilt() }
            ) [
                CartridgePart::Shell,
                super::material::CardOrigin::Preview(state.clone()),
                mirui::ui::OffscreenRender::default(),
            ] {
                sleeve_face (
                    state.cover_bounds(),
                    ${ state.sleeve_pose() },
                    ${ state.selected_platform() },
                    metrics,
                    true,
                    Fixed::ZERO
                )
            }
        }
    }
}

#[compose]
pub(super) fn sleeve_face(
    bounds: model!(CoverBounds),
    pose: prop!(super::binding::Pose),
    platform: prop!(super::consoles::Platform),
    metrics: Metrics,
    measure_source: bool,
    fit: prop!(Fixed),
) -> Entity {
    use mirui::ui::theme::ThemedColor;
    let frame = fit.clone();
    let backing = pose.clone();
    let cover = bounds.clone();
    let insert = fit.clone();
    let pins = fit.clone();
    let corner = metrics.gap * 3;
    let label = pose.clone();
    let folded = pose.clone();
    let flat = fit.clone();
    let fold = pose.clone();
    let contacts = pose.clone();
    let absolute = bounds.clone();
    let height = bounds.clone();
    ui! {
        Column (
            grow: 1.0,
            min_width: 0,
            min_height: 0,
            padding: Padding::all(metrics.gap),
            bg_color: ${
                if frame.get() > Fixed::ZERO {
                    ThemedColor::from(Color::rgba(0, 0, 0, 0))
                } else {
                    ThemedColor::from(if pose.get().mounted() { SHELL } else { PANEL })
                }
            }
        ) [
            super::material::MeasureCard(measure_source),
        ] {
            Column (
                grow: 1.0,
                min_width: 0,
                min_height: 0,
                bg_color: ${
                    if insert.get() > Fixed::ZERO && cover.token().is_none() {
                        ThemedColor::from(if backing.get().mounted() { SHELL } else { PANEL })
                    } else {
                        ThemedColor::from(Color::rgba(0, 0, 0, 0))
                    }
                },
                transform: ${ label.get().label_fit(metrics, fit.get()) }
            ) [
                CartridgePart::Label,
            ] {
                preview_cover (bounds, platform, measure_source)
                View (
                    position: Position::Absolute,
                    top: 0,
                    left: ${ (absolute.size().width - Fixed::from_int(corner)).max(Fixed::ZERO) },
                    width: corner,
                    height: corner,
                    visible: ${ flat.get() == Fixed::ZERO && folded.get().folded() },
                    transform: ${ fold.get().fold() }
                ) [
                    CartridgePart::Fold,
                ] {
                    Image (
                        position: Position::Absolute,
                        width: corner,
                        height: corner,
                        viewbox: 16,
                        src: path!(M 0 0 H 16 V 16 Z),
                        color: WARNING
                    )
                    Image (
                        position: Position::Absolute,
                        width: corner,
                        height: corner,
                        viewbox: 16,
                        src: path!(M 0 0 H 3 L 16 13 V 16 Z),
                        color: SHELL_EDGE
                    )
                }
            }
            Image (
                position: Position::Absolute,
                left: metrics.gap,
                top: ${ height.size().height + Fixed::from_int(metrics.gap) },
                visible: ${ pins.get() == Fixed::ZERO && contacts.get().mounted() },
                width: 22,
                height: 22,
                viewbox: 22,
                color: WARNING,
                src: path!(
                    M 0 0 H 2 V 3 H 0 Z M 5 0 H 7 V 3 H 5 Z M 10 0 H 12 V 3 H 10 Z M 15 0 H 17 V 3 H
                    15 Z M 20 0 H 22 V 3 H 20 Z
                )
            ) [
                CartridgePart::Contacts,
            ]
        }
    }
}

#[compose]
pub(super) fn room_preview(state: model!(DisplayState)) -> Entity {
    let bounds = state.room_cover_bounds();
    let resize = bounds.clone();
    ui! {
        View (
            grow: 1.0,
            min_height: 0,
            min_width: 0,
            container: true,
            clip_children: true,
            bg_color: PANEL
        ) {
            bitmap (bounds.clone())
        } on SizeChanged { resize.resize(event.new); }
    }
}

#[compose]
pub(super) fn cover(
    bounds: model!(CoverBounds),
    platform: prop!(super::consoles::Platform),
) -> Entity {
    ui! {
        preview_cover (bounds, platform, false)
    }
}

#[compose]
fn preview_cover(
    bounds: model!(CoverBounds),
    platform: prop!(super::consoles::Platform),
    animate_changes: bool,
) -> Entity {
    let departure = bounds.clone();
    let fallback = bounds.clone();
    ui! {
        Column (
            grow: 1.0,
            min_height: 0,
            min_width: 0,
            container: true,
            clip_children: true,
            align: AlignItems::Center,
            justify: JustifyContent::Center
        ) {
            bitmap (bounds)
            if ${ fallback.token().is_none() } {
                Column (grow: 1.0, min_height: 0, width: Dimension::percent(100)) {
                    walk ${ std::iter::once(platform.get()) } with kind by kind {
                        console (kind)
                    }
                }
            }
            if animate_changes {
                View (
                    position: Position::Absolute,
                    top: 0,
                    left: 0,
                    width: Dimension::percent(100),
                    height: Dimension::percent(100)
                ) [
                    transition::LeavingArtwork::new(departure),
                    mirui::ui::IgnoreHitTest,
                ]
            }
        } on SizeChanged { bounds.resize(event.new); }
    }
}

// Share the shelf's asset binding. The strip must never resize the
// full-size cartridge's CoverBounds or request a second decode.
#[compose]
pub(super) fn strip_cover(row: model!(super::rows::Row), width: i32, height: i32) -> Entity {
    let bounds = row.cover_bounds();
    let source = bounds.clone();
    let horizontal = bounds.clone();
    let vertical = bounds.clone();
    let w = Fixed::from_int(width);
    let h = Fixed::from_int(height);
    ui! {
        Column (
            grow: 1.0,
            min_height: 0,
            min_width: 0,
            align: AlignItems::Center,
            justify: JustifyContent::Center,
            clip_children: true
        ) {
            if ${ bounds.token().is_some() } {
                Image (
                    src: ${ source.source() },
                    width: ${ w.max(h * horizontal.aspect()) },
                    height: ${ h.max(w / vertical.aspect()) },
                    shrink: 0.0
                )
            } else {
                View (
                    grow: 1.0,
                    min_height: 0,
                    width: Dimension::percent(100),
                    bg_color: CARTRIDGE_RECESS
                ) {
                    walk ${ std::iter::once(row.platform()) } with platform by platform {
                        console (platform)
                    }
                }
            }
        }
    }
}

#[compose]
fn bitmap(bounds: model!(CoverBounds)) -> Entity {
    let visible = bounds.clone();
    let source = bounds.clone();
    let height = bounds.clone();
    let horizontal = bounds.clone();
    let vertical = bounds.clone();
    ui! {
        Image (
            src: ${ source.source() },
            visible: ${ visible.token().is_some() },
            position: Position::Absolute,
            shrink: 0.0,
            width: ${ bounds.size().width.max(bounds.size().height * bounds.aspect()) },
            height: ${ height.size().height.max(height.size().width / height.aspect()) },
            left: ${
                (horizontal.size().width
                    - horizontal.size().width.max(horizontal.size().height * horizontal.aspect()))
                    / 2
            },
            top: ${
                (vertical.size().height
                    - vertical.size().height.max(vertical.size().width / vertical.aspect())) / 2
            }
        )
    }
}

#[component]
struct Print {
    image: ResourceHandle<Texture<'static>>,
    state: model!(crate::launcher::Launcher),
    shell: Option<super::cartridge::Shell>,
}

#[compose]
pub(super) fn photograph(
    state: model!(crate::launcher::Launcher),
    token: String,
    shell: Option<super::cartridge::Shell>,
) -> Entity {
    let image = res!(ResourceManager<Texture<'static>>).with(|textures| textures.load(token));
    ui! {
        View (
            position: Position::Absolute,
            left: 0,
            top: 0,
            width: Dimension::percent(100),
            height: Dimension::percent(100)
        ) [
            Print { image, state, shell },
            mirui::ui::IgnoreHitTest,
        ]
    }
}

#[view(component=Print,invalidation=Visual)]
pub(super) fn develop(
    photo: component!(),
    state: model!(component.state, watch(shutter)),
    paint: paint!(),
) {
    use mirui::render::command::{CompositeMode, DrawCommand};
    let phase = if photo.shell.is_some() {
        state.shutter
    } else {
        Fixed::ONE
    };
    if phase <= Fixed::ZERO {
        return;
    }
    let image = photo.image.get();
    if image.width() <= 1 || image.height() <= 1 {
        return;
    }
    // Only a grid image still includes the molded rails and platform strip.
    let rect = match photo.shell {
        Some(super::cartridge::Shell::Grid) => super::library::artwork_window(paint.rect()),
        Some(super::cartridge::Shell::Rack) | None => paint.rect(),
    };
    if rect.w <= Fixed::ZERO || rect.h <= Fixed::ZERO {
        return;
    }
    let aspect = Fixed::from_ratio(i32::from(image.width()), i32::from(image.height()));
    let width = rect.w.max(rect.h * aspect);
    let height = rect.h.max(rect.w / aspect);
    let transform = paint.transform();
    let area = Rect::new(
        rect.x + (rect.w - width) / 2,
        rect.y + (rect.h - height) / 2,
        width,
        height,
    );
    let image = DrawCommand::Blit {
        pos: Point::new(area.x, area.y),
        size: Point::new(width, height),
        transform,
        quad: Some(transform.apply_rect(area)),
        texture: &image,
        opa: 255,
        radius: Fixed::ZERO,
        composite: CompositeMode::SourceOver,
    };
    if phase == Fixed::ONE {
        paint.draw_clipped(&image, transform.apply_rect_bbox(rect));
        return;
    }
    // Use one texture and crop only the moving strips. At rest this is a single blit.
    const SLATS: i32 = 10;
    for index in 0..SLATS {
        let open = (phase * 2 - Fixed::from_ratio(index, SLATS - 1)).clamp(Fixed::ZERO, Fixed::ONE);
        let start = (rect.w * index / SLATS).round();
        let end = (rect.w * (index + 1) / SLATS).round();
        let width = ((end - start) * open).round();
        if width > Fixed::ZERO {
            let x = if index % 2 == 0 { start } else { end - width };
            paint.draw_clipped(
                &image,
                transform.apply_rect_bbox(Rect::new(rect.x + x, rect.y, width, rect.h)),
            );
        }
    }
}
