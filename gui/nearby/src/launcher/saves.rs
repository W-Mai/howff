use super::confirmation::{Copy as DialogCopy, Kind as DialogKind, Snapshot};
use crate::model::Action;
use crate::render::motion::timing::{SMOOTH, SNAPPY};
use howff_menu::details::Fact;
use howff_menu::input::{Generation, Sourced};
use howff_menu::saves::{Kind, Operation, Record, Request, SourceMatch, Tab, View};
use mirui::anim::{Spring, Tween, TweenConfig, ease};
use mirui::prelude::*;

#[model]
#[derive(Default)]
pub struct Film {
    #[observe]
    pub area: Option<LayoutSize>,
}
#[model]
impl Film {
    pub fn resize(&mut self, area: LayoutSize) {
        self.area = Some(area);
    }
}
impl Default for FilmOwned {
    fn default() -> Self {
        Film::default().into()
    }
}
impl FilmHandle {
    pub fn crop(&self, size: (u32, u32)) -> Rect {
        let Some(area) = self.area() else {
            return Rect::new(Fixed::ZERO, Fixed::ZERO, Fixed::ZERO, Fixed::ZERO);
        };
        let ratio = Fixed::from_ratio(size.0.max(1) as i32, size.1.max(1) as i32);
        let width = area.width.max(area.height * ratio);
        let height = width / ratio;
        Rect::new(
            (area.width - width) / 2,
            (area.height - height) / 2,
            width,
            height,
        )
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Browse,
    Options,
    Confirm(Operation),
    Location,
    Failure,
    Room,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FactContext {
    Panel,
    Reading,
}

const COPY_OUT: TweenConfig = TweenConfig::new(280, &ease::IN_OUT_CUBIC);
const COPY_IN: TweenConfig = TweenConfig::new(260, &ease::OUT_CUBIC);
const SEATED_MS: u64 = 220;

fn tab_index(tab: Tab) -> i32 {
    match tab {
        Tab::States | Tab::Backups => 0,
        Tab::Sram => 1,
        Tab::Session => 2,
    }
}

struct Transfer {
    key: String,
    completed: u64,
    travel: Tween,
    since: Option<u64>,
}

#[model]
pub struct Manager {
    input_generation: Generation,
    view: Option<View>,
    // View changes invalidate records. Navigation has independent Model observations.
    #[observe]
    revision: u64,
    #[observe]
    shown: bool,
    #[observe]
    pub tab: Tab,
    #[observe]
    pub page: Page,
    #[observe]
    pub dialog_page: Page,
    #[observe]
    pub dialog_progress: Fixed,
    #[observe]
    pub dialog_selection: usize,
    dialog_motion: super::popup::Track,
    #[observe]
    pub selected: usize,
    #[observe]
    pub age: u16,
    #[observe]
    pub tab_marker: Fixed,
    #[observe]
    pub playhead: Fixed,
    #[observe]
    strip_center: usize,
    #[observe]
    pub strip_width: Fixed,
    tab_motion: Spring,
    preview_motion: Spring,
    #[observe]
    pub rows: usize,
    #[observe]
    pub modal_rows: usize,
    #[observe]
    pub span_start: Fixed,
    #[observe]
    pub span_end: Fixed,
    pub film: model!(owned Film),
    pub second: model!(owned Film),
    pub third: model!(owned Film),
    pub fourth: model!(owned Film),
    pub fifth: model!(owned Film),
    #[observe]
    pub reading_offset: Fixed,
    #[observe]
    fact_layout_revision: u64,
    fact_measurements: [Vec<Option<(Fact, Fixed)>>; 2],
    #[observe]
    pub reading_limit: Fixed,
    chosen: String,
    return_index: usize,
    return_key: String,
    backup_parent: (Tab, String),
    now: u64,
    changed_at: u64,
    request: Option<Request>,
    transfer: Option<Transfer>,
    #[observe]
    pub copying: Option<Operation>,
    #[observe]
    pub copy_title: String,
    #[observe]
    pub copy_target: String,
    #[observe]
    pub copy_progress: Fixed,
    #[observe]
    pub delivered: bool,
}
impl Default for Manager {
    fn default() -> Self {
        Self {
            input_generation: Generation::default(),
            view: None,
            revision: 0,
            shown: false,
            tab: Tab::States,
            page: Page::Browse,
            dialog_page: Page::Browse,
            dialog_progress: Fixed::ZERO,
            dialog_selection: 0,
            dialog_motion: super::popup::Track::visibility(),
            selected: 0,
            age: 0,
            tab_marker: Fixed::ZERO,
            playhead: Fixed::ZERO,
            strip_center: 0,
            strip_width: Fixed::ZERO,
            tab_motion: Spring::preset(Fixed::ZERO, Fixed::ZERO, SNAPPY),
            preview_motion: Spring::preset(Fixed::ZERO, Fixed::ZERO, SMOOTH),
            rows: 3,
            modal_rows: 3,
            span_start: Fixed::ZERO,
            span_end: Fixed::ONE,
            film: Film::default().into(),
            second: Film::default().into(),
            third: Film::default().into(),
            fourth: Film::default().into(),
            fifth: Film::default().into(),
            reading_offset: Fixed::ZERO,
            fact_layout_revision: 0,
            fact_measurements: std::array::from_fn(|_| Vec::new()),
            reading_limit: Fixed::ZERO,
            chosen: String::new(),
            return_index: 0,
            return_key: String::new(),
            backup_parent: (Tab::States, String::new()),
            now: 0,
            changed_at: 0,
            request: None,
            transfer: None,
            copying: None,
            copy_title: String::new(),
            copy_target: String::new(),
            copy_progress: Fixed::ZERO,
            delivered: false,
        }
    }
}
#[model]
impl Manager {
    pub fn measure_fact(&mut self, context: FactContext, index: usize, height: Fixed) {
        let facts = self.snapshot_facts();
        let Some(fact) = facts.get(index) else {
            return;
        };
        let rows = &mut self.fact_measurements[context as usize];
        rows.resize_with(facts.len(), || None);
        let measurement = (fact.clone(), height);
        if rows[index].as_ref() != Some(&measurement) {
            rows[index] = Some(measurement);
            self.fact_layout_revision += 1;
        }
    }

    fn snapshot_fact_height(&self, context: FactContext, index: usize) -> Fixed {
        let facts = self.snapshot_facts();
        self.fact_measurements[context as usize]
            .get(index)
            .and_then(|entry| entry.as_ref())
            .filter(|(fact, _)| facts.get(index) == Some(fact))
            .map(|(_, height)| *height)
            .unwrap_or_default()
    }

    pub fn bind_input(&mut self, generation: Generation) {
        if self.input_generation != generation {
            self.request = None;
            self.input_generation = generation;
        }
    }

    pub fn sync(&mut self, view: Option<&View>) {
        self.shown = view.is_some();
        let Some(view) = view else {
            self.end_transfer();
            return;
        };
        let fresh = self.view.as_ref().is_none_or(|old| old.epoch != view.epoch);
        if fresh {
            self.end_transfer();
        } else if !view.busy
            && view.error.is_empty()
            && !self.delivered
            && self
                .transfer
                .as_ref()
                .is_some_and(|flight| flight.completed == view.completed)
        {
            // A view queued before the worker accepted this request can still arrive.
            return;
        }
        let complete = self.view.as_ref().is_some_and(|old| old.busy && !view.busy);
        let error =
            self.view.as_ref().map(|v| &v.error) != Some(&view.error) && !view.error.is_empty();
        let key = if self.page == Page::Browse {
            self.record()
                .map(|r| r.key.clone())
                .unwrap_or_else(|| self.return_key.clone())
        } else {
            self.return_key.clone()
        };
        if self.view.as_ref() != Some(view) {
            self.view = Some(view.clone());
            self.revision += 1;
        }
        if fresh {
            self.tab = view.return_tab;
            self.tab_marker = Fixed::from_int(tab_index(self.tab));
            self.tab_motion = Spring::preset(self.tab_marker, self.tab_marker, SNAPPY);
            self.page = Page::Browse;
            self.selected = 0;
            self.chosen.clear();
            self.return_key = view.return_key.clone();
            self.restore(&view.return_key);
            self.changed_at = self.now;
        } else if complete {
            self.page = Page::Browse;
            self.selected = self.return_index;
            self.restore(&key);
            self.changed_at = self.now;
        }
        if complete && self.transfer.is_some() {
            let destination = view.copied_to.as_ref().and_then(|key| {
                view.document
                    .as_ref()?
                    .records
                    .iter()
                    .find(|record| &record.key == key)
            });
            if let Some(dest) = destination
                && view.error.is_empty()
                && let Some(flight) = self.transfer.as_mut()
                && flight.completed != view.completed
                && flight.key == view.return_key
            {
                if dest.tab() == Tab::Backups {
                    self.backup_parent = (self.tab, flight.key.clone());
                }
                self.tab = dest.tab();
                self.restore(&dest.key);
                let flight = self.transfer.as_mut().unwrap();
                flight.travel.retarget(Fixed::ONE, COPY_IN);
                flight.since = None;
                self.delivered = true;
            } else {
                self.end_transfer();
            }
        }
        if error {
            self.end_transfer();
            self.remember();
            self.page = Page::Failure;
            self.selected = 0;
            self.changed_at = self.now;
        }
    }
    #[observe]
    pub fn active(&self) -> bool {
        self.shown
    }
    #[observe]
    pub fn busy(&self) -> bool {
        let _ = self.revision;
        self.view.as_ref().is_some_and(|v| v.busy)
    }
    #[observe]
    pub fn modal(&self) -> bool {
        self.page != Page::Browse
    }
    fn restore(&mut self, key: &str) {
        let found = self.records().position(|r| r.key == key);
        self.selected =
            found.unwrap_or(self.selected.min(self.records().count().saturating_sub(1)));
    }
    fn remember(&mut self) {
        if self.page == Page::Browse {
            self.return_index = self.selected;
            self.return_key = self.record().map(|r| r.key.clone()).unwrap_or_default();
            self.chosen = self.return_key.clone();
        }
    }
    fn back(&mut self) {
        if self.page != Page::Browse {
            self.page = Page::Browse;
            self.selected = self.return_index;
            let key = self.return_key.clone();
            self.restore(&key);
        } else if self.tab == Tab::Backups {
            self.tab = self.backup_parent.0;
            self.selected = 0;
            let key = self.backup_parent.1.clone();
            self.restore(&key);
        } else if let Some(view) = &self.view {
            self.request = Some(Request::Close { epoch: view.epoch });
        }
    }
    fn options(&self) -> Vec<(String, Option<Operation>)> {
        let mut values = Vec::new();
        if let Some(record) = self.record() {
            if record.can(Operation::Fresh) {
                values.push(("从头开始".into(), Some(Operation::Fresh)));
            }
            if record.can(Operation::Backup) {
                values.push(("创建备份".into(), Some(Operation::Backup)));
            }
            if record.kind == Kind::State {
                values.push(("查看备份".into(), None));
            }
            values.push(("查看位置".into(), None));
            if record.can(Operation::Delete) {
                values.push(("删除存档".into(), Some(Operation::Delete)));
            }
        }
        values.push(("返回".into(), None));
        values
    }
    fn do_operation(&mut self, operation: Operation) {
        let Some(view) = self.view.as_mut() else {
            return;
        };
        if view.document.as_ref().is_some_and(|d| d.room_active) {
            self.page = Page::Room;
            self.selected = 0;
            return;
        }
        let epoch = view.epoch;
        let Some(record) = self.record().cloned() else {
            return;
        };
        if !record.can(operation) {
            return;
        }
        if matches!(operation, Operation::Backup | Operation::Restore) {
            self.copying = Some(operation);
            self.copy_title = record.title.clone();
            self.copy_target = match (operation, record.slot) {
                (Operation::Backup, _) => "存档备份".into(),
                (_, Some(-1)) => "自动存档".into(),
                (_, Some(slot)) => format!("槽位 {slot}"),
                _ => "当前进度".into(),
            };
            self.copy_progress = Fixed::ZERO;
            self.delivered = false;
            self.transfer = Some(Transfer {
                key: record.key.clone(),
                completed: self.view.as_ref().unwrap().completed,
                travel: Tween::preset(Fixed::ZERO, Fixed::from_ratio(2, 3), COPY_OUT),
                since: None,
            });
        }
        self.request = Some(Request::Manage {
            epoch,
            key: record.key,
            revision: record.revision,
            operation,
            tab: self.tab,
        });
        if let Some(view) = self.view.as_mut() {
            view.busy = true;
            view.error.clear();
            view.notice.clear();
        }
        self.revision += 1;
    }
    fn start(&mut self) {
        let Some(view) = self.view.as_mut() else {
            return;
        };
        if view.document.as_ref().is_some_and(|d| d.room_active) {
            self.page = Page::Room;
            self.selected = 0;
        } else {
            self.request = Some(Request::Start {
                epoch: view.epoch,
                tab: self.tab,
            });
            view.busy = true;
            self.revision += 1;
        }
    }
    pub fn input(&mut self, action: Action) {
        if action == Action::Back
            && !self.busy()
            && self.page == Page::Browse
            && self.dialog_page != Page::Browse
        {
            return;
        }
        if self.delivered {
            self.end_transfer();
        }
        let previous = (self.page, self.tab, self.selected);
        if self.busy() {
            if action == Action::Back
                && let Some(view) = &self.view
            {
                self.request = Some(Request::Close { epoch: view.epoch });
            }
            return;
        }
        let reading_page = self.session_info() || self.page == Page::Location;
        let scroll = if reading_page {
            matches!(action, Action::Up | Action::Down)
        } else {
            self.page != Page::Browse && matches!(action, Action::PageUp | Action::PageDown)
        };
        if scroll {
            let upward = matches!(action, Action::Up | Action::PageUp);
            self.reading_offset = (self.reading_offset
                + Fixed::from_int(if upward { -24 } else { 24 }))
            .clamp(Fixed::ZERO, self.reading_limit);
            return;
        }
        match action {
            Action::Back => self.back(),
            Action::Refresh
                if self.page == Page::Browse && !self.session_info() && self.record().is_some() =>
            {
                self.remember();
                self.page = Page::Options;
                self.selected = 0;
            }
            Action::Left | Action::Right | Action::PageUp | Action::PageDown
                if self.page == Page::Browse =>
            {
                let previous = matches!(action, Action::Left | Action::PageUp);
                let horizontal = matches!(action, Action::Left | Action::Right);
                let step = if previous { -1 } else { 1 };
                if horizontal
                    && let Some(index) = self.selected.checked_add_signed(step)
                    && index < self.count()
                {
                    self.selected = index;
                } else {
                    self.tab = self.tab.cycle(if previous { -1 } else { 1 });
                    self.selected = if action == Action::Left {
                        self.count().saturating_sub(1)
                    } else {
                        0
                    };
                    self.chosen.clear();
                }
            }
            Action::Up | Action::Down | Action::Left | Action::Right
                if self.page != Page::Browse || matches!(action, Action::Up | Action::Down) =>
            {
                let step = if matches!(action, Action::Up | Action::Left) {
                    -1
                } else {
                    1
                };
                self.selected = (self.selected as isize + step)
                    .clamp(0, self.count().saturating_sub(1) as isize)
                    as usize;
            }
            Action::Confirm => match self.page {
                Page::Browse if self.session_info() => {}
                Page::Browse => {
                    if let Some(record) = self.record() {
                        let operation = match record.kind {
                            Kind::State | Kind::Checkpoint | Kind::Room => Operation::Load,
                            Kind::Backup => Operation::Restore,
                            Kind::Sram => Operation::Start,
                        };
                        if record.can(operation) {
                            self.remember();
                            if operation == Operation::Start {
                                self.do_operation(operation);
                            } else {
                                self.page = Page::Confirm(operation);
                                self.selected = usize::from(operation == Operation::Delete);
                            }
                        } else {
                            self.remember();
                            self.page = Page::Options;
                            self.selected = 0;
                        }
                    } else {
                        self.start();
                    }
                }
                Page::Options => {
                    let item = self.options().get(self.selected).cloned();
                    match item {
                        Some((_, Some(Operation::Backup))) => self.do_operation(Operation::Backup),
                        Some((_, Some(operation))) => {
                            self.page = Page::Confirm(operation);
                            self.selected = usize::from(operation == Operation::Delete);
                        }
                        Some((name, None)) if name == "查看备份" => {
                            self.backup_parent = (self.tab, self.return_key.clone());
                            self.tab = Tab::Backups;
                            self.page = Page::Browse;
                            self.selected = 0;
                        }
                        Some((name, None)) if name == "查看位置" => {
                            self.page = Page::Location;
                            self.selected = 0;
                        }
                        _ => self.back(),
                    }
                }
                Page::Confirm(operation) => {
                    if self.selected == 0 {
                        self.do_operation(operation)
                    } else {
                        self.back()
                    }
                }
                Page::Failure => {
                    if self.selected == 0
                        && let Some(view) = self.view.as_mut()
                    {
                        self.request = Some(Request::Reload { epoch: view.epoch });
                        view.busy = true;
                        view.error.clear();
                        self.revision += 1;
                    } else {
                        self.back();
                    }
                }
                Page::Location | Page::Room => self.back(),
            },
            _ => {}
        }
        if previous != (self.page, self.tab, self.selected) {
            self.reading_offset = Fixed::ZERO;
            self.reading_limit = Fixed::ZERO;
        }
        if previous.0 == Page::Browse
            && self.page == Page::Browse
            && (previous.1 != self.tab || previous.2 != self.selected)
        {
            self.changed_at = self.now;
            let target = Fixed::from_int(self.selected as i32);
            if previous.1 != self.tab {
                let side = if matches!(action, Action::Right | Action::PageDown) {
                    -1
                } else {
                    1
                };
                self.playhead = target + Fixed::from_ratio(side, 2);
                self.preview_motion = Spring::preset(self.playhead, target, SMOOTH);
            } else {
                self.preview_motion.retarget(target, None);
            }
        }
    }
    pub fn reading_bounds(&mut self, max_y: Fixed) {
        self.reading_limit = max_y.max(Fixed::ZERO);
        self.reading_offset = self.reading_offset.clamp(Fixed::ZERO, self.reading_limit);
    }
    pub fn resize_strip(&mut self, width: Fixed) {
        self.strip_width = width;
    }
    pub fn viewport(&mut self, height: Fixed, extent: i32) {
        self.rows = ((height.to_int() / extent.max(1)).max(1) as usize).min(8);
    }
    pub fn modal_viewport(&mut self, height: Fixed, extent: i32) {
        self.modal_rows = ((height.to_int() / extent.max(1)).max(1) as usize).min(8);
    }
    fn end_transfer(&mut self) {
        if self.transfer.take().is_some() {
            self.copying = None;
            self.delivered = false;
            self.copy_progress = Fixed::ZERO;
            self.copy_title.clear();
            self.copy_target.clear();
        }
    }
    pub fn tick(&mut self, now: u64) {
        if self.page != Page::Browse {
            self.dialog_page = self.page;
            self.dialog_selection = self.selected;
        }
        self.dialog_motion
            .show(self.shown && self.page != Page::Browse);
        self.dialog_progress = self.dialog_motion.tick(now);
        if !self.dialog_motion.visible() {
            self.dialog_page = Page::Browse;
        }
        let dt = now.saturating_sub(self.now).min(32) as u16;
        let tab = Fixed::from_int(tab_index(self.tab));
        if self.tab_motion.target != tab {
            self.tab_motion.retarget(tab, None);
        }
        if !self.tab_motion.is_settled() {
            self.tab_motion.tick(dt);
            self.tab_marker = self
                .tab_motion
                .value()
                .clamp(Fixed::ZERO, Fixed::from_int(2));
        }
        if self.page == Page::Browse
            && self.preview_motion.target != Fixed::from_int(self.selected as i32)
        {
            self.playhead = Fixed::from_int(self.selected as i32);
            self.preview_motion = Spring::preset(self.playhead, self.playhead, SMOOTH);
        }
        if !self.preview_motion.is_settled() {
            self.preview_motion.tick(dt);
            self.playhead = self.preview_motion.value();
        }
        self.strip_center = self.playhead.round().to_int().max(0) as usize;
        if let Some(flight) = self.transfer.as_mut() {
            let since = *flight.since.get_or_insert(now);
            let elapsed = now.saturating_sub(since);
            flight.travel.elapsed_ms = elapsed.min(u64::from(flight.travel.duration_ms)) as u16;
            self.copy_progress = flight.travel.value();
            if self.delivered && elapsed >= u64::from(flight.travel.duration_ms) + SEATED_MS {
                self.end_transfer();
            }
        }
        self.now = now;
        self.age = now.saturating_sub(self.changed_at).min(800) as u16;
        if self.busy() {
            (self.span_start, self.span_end) = super::wifi::loading_span(now);
        }
    }
    #[observe]
    pub fn session_info(&self) -> bool {
        let _ = self.revision;
        self.tab == Tab::Session
            && (self.records().next().is_none()
                || self
                    .view
                    .as_ref()
                    .and_then(|v| v.document.as_ref())
                    .is_some_and(|d| d.room_active))
    }

    #[observe]
    pub fn count(&self) -> usize {
        let _ = self.revision;
        self.count_for(self.page)
    }
    fn count_for(&self, page: Page) -> usize {
        match page {
            Page::Browse => {
                if self.session_info() {
                    0
                } else {
                    self.records().count().max(1)
                }
            }
            Page::Options => self.options().len(),
            Page::Confirm(_) | Page::Failure => 2,
            _ => 1,
        }
    }
    #[observe]
    pub fn dialog_count(&self) -> usize {
        let _ = self.revision;
        self.count_for(self.dialog_page)
    }
    fn snapshot_identity(&self) -> String {
        {
            self.view
                .as_ref()
                .and_then(|v| v.document.as_ref())
                .map(|d| d.title.clone())
                .unwrap_or_default()
        }
    }
    fn snapshot_record_row(&self, index: usize) -> (String, String) {
        self.records()
            .nth(index)
            .map(|r| (r.title.clone(), r.time_label.clone()))
            .unwrap_or_else(|| ("开始游戏".into(), String::new()))
    }
    #[observe]
    pub fn list_selection(&self) -> usize {
        let _ = self.revision;
        if self.page == Page::Browse {
            self.selected
        } else {
            self.return_index
        }
    }
    #[observe]
    pub fn list_count(&self) -> usize {
        let _ = self.revision;
        self.records().count().max(1)
    }
    fn snapshot_row(&self, index: usize) -> (String, String) {
        self.row_for(self.page, index)
    }
    fn row_for(&self, page: Page, index: usize) -> (String, String) {
        match page {
            Page::Browse => self
                .records()
                .nth(index)
                .map(|r| {
                    (
                        r.title.clone(),
                        format!("{}  {} KB", r.time_label, r.bytes.div_ceil(1024)),
                    )
                })
                .unwrap_or_else(|| ("开始游戏".into(), String::new())),
            Page::Options => (
                self.options()
                    .get(index)
                    .map(|v| v.0.clone())
                    .unwrap_or_default(),
                String::new(),
            ),
            Page::Confirm(operation) => (
                if index == 1 {
                    "返回"
                } else {
                    match operation {
                        Operation::Delete => {
                            if self.record().is_some_and(|r| r.kind == Kind::Backup) {
                                "删除备份"
                            } else {
                                "备份并删除"
                            }
                        }
                        Operation::Restore => {
                            if self.record().is_some_and(|r| r.slot.is_some()) {
                                "恢复存档"
                            } else {
                                "恢复并启动"
                            }
                        }
                        Operation::Load if self.record().is_some_and(|r| r.kind == Kind::Room) => {
                            "创建房间"
                        }
                        Operation::Fresh => "从头开始",
                        _ => {
                            if self
                                .record()
                                .is_some_and(|r| r.source == SourceMatch::Unrecorded)
                            {
                                "尝试载入"
                            } else {
                                "载入并开始"
                            }
                        }
                    }
                }
                .into(),
                String::new(),
            ),
            Page::Failure => (
                if index == 0 { "重新读取" } else { "返回" }.into(),
                String::new(),
            ),
            _ => ("返回".into(), String::new()),
        }
    }
    fn snapshot_dialog_row(&self, index: usize) -> String {
        self.row_for(self.dialog_page, index).0
    }
    pub fn confirmation_snapshot(&self) -> Option<Snapshot> {
        if !self.shown
            || self.busy()
            || !matches!(self.page, Page::Confirm(_) | Page::Failure | Page::Room)
        {
            return None;
        }
        let view = self.view.as_ref();
        let document = view.and_then(|view| view.document.as_ref());
        let record = self.record();
        let mut display = DialogCopy::default();
        if let Some(record) = record {
            display.item = record.title.clone();
            display.detail = document.map(|doc| doc.title.clone()).unwrap_or_default();
            display.time = record.time_label.clone();
        }
        let (title, impact) = match self.page {
            Page::Confirm(Operation::Restore) => {
                ("恢复备份", "替换所选位置，原存档将先备份。".into())
            }
            Page::Confirm(Operation::Delete) => {
                display.danger = true;
                if record.is_some_and(|record| record.kind == Kind::Backup) {
                    ("删除存档", "此备份将被删除。".into())
                } else {
                    ("删除存档", "从即时存档移除，可在备份中恢复。".into())
                }
            }
            Page::Confirm(Operation::Fresh) => {
                display.item = document.map(|doc| doc.title.clone()).unwrap_or_default();
                display.detail.clear();
                display.time.clear();
                ("从头开始", "本次从标题画面开始，自动存档保留。".into())
            }
            Page::Confirm(Operation::Load) if record.is_some_and(|r| r.kind == Kind::Room) => {
                ("从联机存档继续", "创建房间后，好友将同步这份进度。".into())
            }
            Page::Confirm(_) => {
                if record.is_some_and(|record| record.source == SourceMatch::Unrecorded)
                    && let Some(name) = document.and_then(|doc| doc.core.split_whitespace().next())
                {
                    display.note = format!("由 {name} 载入，存档的核心版本未知。");
                }
                let has_progress = document
                    .is_some_and(|doc| doc.records.iter().any(|record| record.kind == Kind::Sram));
                (
                    "载入存档",
                    if has_progress {
                        "载入前会备份当前游戏进度。"
                    } else {
                        ""
                    }
                    .into(),
                )
            }
            Page::Failure => (
                "载入失败",
                view.map(|view| view.error.clone()).unwrap_or_default(),
            ),
            Page::Room => ("联机中", "退出房间后可管理单机存档。".into()),
            Page::Location | Page::Options | Page::Browse => return None,
        };
        display.title = title.into();
        display.impact = impact;
        Some(Snapshot {
            kind: DialogKind::Save,
            copy: display,
            actions: (0..self.count_for(self.page))
                .map(|index| self.row_for(self.page, index).0)
                .collect(),
            selected: self.selected,
        })
    }
    fn snapshot_status(&self) -> String {
        {
            self.view
                .as_ref()
                .map(|v| {
                    if v.busy {
                        if v.notice.is_empty() {
                            "正在处理存档".into()
                        } else {
                            v.notice.clone()
                        }
                    } else if self
                        .records()
                        .nth(self.list_selection())
                        .is_some_and(|r| r.source == SourceMatch::Conflict)
                    {
                        "核心不匹配，无法载入".into()
                    } else {
                        v.notice.clone()
                    }
                })
                .unwrap_or_default()
        }
    }
    fn snapshot_photo(&self, index: usize) -> (String, (u32, u32)) {
        self.records()
            .nth(index)
            .map(|r| {
                (
                    crate::render::save_image_source(r.thumbnail.clone(), r.thumbnail_revision),
                    r.thumbnail_size,
                )
            })
            .unwrap_or_default()
    }
    fn snapshot_facts(&self) -> Vec<Fact> {
        self.facts_for_page(self.page)
    }
    fn facts_for_page(&self, page: Page) -> Vec<Fact> {
        {
            let d = self.view.as_ref().and_then(|v| v.document.as_ref());
            if self.session_info() {
                return d.map(|d| d.session.clone()).unwrap_or_default();
            }
            let Some(r) = self.record() else {
                return vec![];
            };
            if page == Page::Location {
                return vec![
                    Fact::new("文件", &r.path),
                    Fact::new("大小", format!("{} 字节", r.bytes)),
                ];
            }
            let mut facts = vec![
                Fact::new("存档", &r.title),
                Fact::new("时间", &r.time_label),
                Fact::new(
                    "保存核心",
                    if r.core.is_empty() {
                        "未记录"
                    } else {
                        &r.core
                    },
                ),
            ];
            if r.source != SourceMatch::Matched {
                facts.push(Fact::new(
                    "当前核心",
                    d.map(|d| d.core.as_str()).unwrap_or_default(),
                ));
            }
            if r.kind != Kind::Room
                && matches!(page, Page::Confirm(Operation::Load | Operation::Restore))
                || page == Page::Confirm(Operation::Delete) && r.kind != Kind::Backup
            {
                facts.push(Fact::new(
                    if page == Page::Confirm(Operation::Load) || r.slot.is_none() {
                        "原进度"
                    } else {
                        "原存档"
                    },
                    "操作前备份",
                ));
            }
            facts
        }
    }
    #[effects]
    fn take_input(&mut self) -> Option<Sourced<Request>> {
        self.take_request()
            .map(|request| self.input_generation.bind(request))
    }
}
impl ManagerHandle {
    pub fn dialog_row(&self, index: usize) -> String {
        self.revision();
        self.dialog_page();
        self.tab();
        self.list_selection();
        self.snapshot_dialog_row(index)
    }
    pub fn heading(&self) -> String {
        if self.tab() == Tab::Backups {
            "存档备份"
        } else {
            "存档"
        }
        .into()
    }
    pub fn identity(&self) -> String {
        self.revision();
        self.snapshot_identity()
    }
    pub fn dialog_window(&self) -> std::ops::Range<usize> {
        let n = self.dialog_count();
        let selected = self.dialog_selection();
        let rows = self.modal_rows();
        let first = selected
            .saturating_sub(rows / 2)
            .min(n.saturating_sub(rows));
        first..(first + rows).min(n)
    }
    pub fn record_row(&self, index: usize) -> (String, String) {
        self.revision();
        self.tab();
        self.snapshot_record_row(index)
    }
    pub fn list_window(&self) -> std::ops::Range<usize> {
        let n = self.list_count();
        let rows = self.rows();
        let first = self
            .list_selection()
            .saturating_sub(rows / 2)
            .min(n.saturating_sub(rows));
        first..(first + rows).min(n)
    }
    pub fn row(&self, index: usize) -> (String, String) {
        self.revision();
        self.tab();
        self.page();
        self.list_selection();
        self.snapshot_row(index)
    }
    pub fn status(&self) -> String {
        self.revision();
        self.list_selection();
        self.tab();
        self.snapshot_status()
    }
    pub fn photo(&self, index: usize) -> (String, (u32, u32)) {
        self.revision();
        self.tab();
        self.snapshot_photo(index)
    }

    pub fn strip(&self) -> std::ops::Range<usize> {
        let center = self.strip_center();
        center.saturating_sub(2)..(center + 3).min(self.list_count())
    }

    pub fn print_pose(&self, index: usize) -> mirui::types::Transform {
        print_pose(
            Fixed::from_int(index as i32) - self.playhead(),
            self.strip_width(),
        )
    }

    pub fn fact_height(&self, context: FactContext, index: usize) -> Fixed {
        self.fact_layout_revision();
        self.revision();
        self.selected();
        self.tab();
        self.page();
        self.snapshot_fact_height(context, index)
    }

    pub fn facts(&self) -> Vec<Fact> {
        self.revision();
        self.selected();
        self.tab();
        self.page();
        self.snapshot_facts()
    }
}

impl Manager {
    fn records(&self) -> impl Iterator<Item = &Record> {
        self.view
            .as_ref()
            .and_then(|v| v.document.as_ref())
            .into_iter()
            .flat_map(|d| &d.records)
            .filter(|r| r.tab() == self.tab)
    }
    fn record(&self) -> Option<&Record> {
        if self.page == Page::Browse {
            self.records().nth(self.selected)
        } else {
            self.view
                .as_ref()?
                .document
                .as_ref()?
                .records
                .iter()
                .find(|r| r.key == self.chosen)
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    #[test]
    fn browse_traverses_cards_before_sections_and_retargets_in_flight() {
        let mut m = Manager::default();
        m.sync(Some(&fixture()));
        m.tick(1);
        m.input(Action::Right);
        m.tick(31);
        assert_eq!(m.selected, 1);
        let halfway = m.playhead;
        assert!(halfway > Fixed::ZERO && halfway < Fixed::ONE);
        m.input(Action::Left);
        assert_eq!(m.playhead, halfway);
        m.input(Action::PageDown);
        assert_ne!(m.tab, Tab::States);
        m.input(Action::Left);
        assert_eq!(m.tab, Tab::States);
        assert_eq!(m.selected, 11);
        m.input(Action::Right);
        assert_ne!(m.tab, Tab::States);
    }

    pub fn fixture() -> View {
        let records = (0..12)
            .map(|i| Record {
                key: format!("state{i}"),
                kind: Kind::State,
                slot: Some(i),
                title: format!("槽位 {i}"),
                path: format!("/roms/snes/Snes9x/超级炸弹人5.state{i}"),
                bytes: 1024,
                modified: 10,
                time_label: "11-04 10:20".into(),
                revision: "a".repeat(64),
                thumbnail: String::new(),
                thumbnail_size: (0, 0),
                thumbnail_revision: None,
                source: SourceMatch::Unrecorded,
                core: String::new(),
            })
            .chain([Record {
                key: "sram".into(),
                kind: Kind::Sram,
                slot: None,
                title: "当前进度".into(),
                path: "/roms/snes/Snes9x/超级炸弹人5.srm".into(),
                bytes: 8192,
                modified: 9,
                time_label: "11-04 10:19".into(),
                revision: "b".repeat(64),
                thumbnail: String::new(),
                thumbnail_size: (0, 0),
                thumbnail_revision: None,
                source: SourceMatch::Unrecorded,
                core: String::new(),
            }])
            .collect();
        View {
            epoch: 4,
            document: Some(howff_menu::saves::Document {
                title: "超级炸弹人5".into(),
                core: "Snes9x".into(),
                revision: "c".repeat(64),
                records,
                session: vec![Fact::new("联机会话", "未在房间中")],
                room_active: false,
            }),
            ..Default::default()
        }
    }
    #[test]
    fn record_identity_and_scoped_effect_survive_modal_return_and_async_completion() {
        let mut m = Manager::default();
        let mut v = fixture();
        m.sync(Some(&v));
        m.input(Action::Down);
        m.input(Action::Down);
        m.input(Action::Refresh);
        assert_eq!(m.page, Page::Options);
        m.input(Action::Back);
        assert_eq!(m.selected, 2);
        m.input(Action::Confirm);
        assert_eq!(m.page, Page::Confirm(Operation::Load));
        m.input(Action::Confirm);
        assert!(
            matches!(m.take_request(),Some(Request::Manage{epoch:4,key,operation:Operation::Load,..}) if key=="state2")
        );
        v.completed = 1;
        m.sync(Some(&v));
        assert_eq!(m.selected, 2);
        assert_eq!(m.page, Page::Browse);
        m.input(Action::PageDown);
        assert_eq!(m.tab, Tab::Sram);
        m.input(Action::Refresh);
        assert_eq!(
            m.options()
                .iter()
                .filter(|(_, op)| *op == Some(Operation::Delete))
                .count(),
            0
        );
        m.input(Action::Back);
        m.input(Action::PageDown);
        assert_eq!(m.tab, Tab::Session);
        m.input(Action::Confirm);
        assert!(m.take_request().is_none());
    }
    #[test]
    fn destructive_actions_default_to_return_and_busy_close_emits_no_file_operation() {
        let mut m = Manager::default();
        let mut v = fixture();
        m.sync(Some(&v));
        m.input(Action::Refresh);
        while m.selected + 1 < m.options().len() {
            m.input(Action::Down);
        }
        m.input(Action::Up);
        m.input(Action::Confirm);
        assert_eq!(m.page, Page::Confirm(Operation::Delete));
        assert_eq!(m.selected, 1);
        m.input(Action::Confirm);
        assert!(m.take_request().is_none());
        v.busy = true;
        m.sync(Some(&v));
        m.input(Action::Confirm);
        assert!(m.take_request().is_none());
        m.input(Action::Back);
        assert_eq!(m.take_request(), Some(Request::Close { epoch: 4 }));
        v.busy = false;
        v.epoch = 5;
        v.return_key = "state7".into();
        m.sync(Some(&v));
        assert_eq!(m.selected, 7);
        assert_eq!(m.page, Page::Browse);
    }
}

#[cfg(test)]
mod reading_tests {
    use super::*;
    #[test]
    fn room_history_can_only_start_an_idle_host_and_preserves_the_selected_generation() {
        for active in [true, false] {
            let mut view = super::tests::fixture();
            let document = view.document.as_mut().unwrap();
            document.room_active = active;
            for record in document.records.iter_mut().take(2) {
                record.kind = Kind::Room;
                record.source = SourceMatch::Matched;
                record.slot = None;
            }
            let mut model = Manager::default();
            model.sync(Some(&view));
            model.input(Action::PageUp);
            assert_eq!(model.session_info(), active);
            model.input(Action::Down);
            if active {
                model.input(Action::Refresh);
                model.input(Action::Confirm);
                assert_eq!(model.page, Page::Browse);
                assert!(model.take_request().is_none());
            } else {
                model.input(Action::Confirm);
                assert_eq!(model.page, Page::Confirm(Operation::Load));
                model.input(Action::Back);
                assert_eq!(model.selected, 1);
                model.input(Action::Confirm);
                model.input(Action::Confirm);
                assert!(
                    matches!(model.take_request(), Some(Request::Manage {tab: Tab::Session, key, operation: Operation::Load, ..}) if key=="state1")
                );
            }
        }
    }
    #[test]
    fn read_only_session_scroll_is_bounded_and_never_emits_a_file_action() {
        let mut view = super::tests::fixture();
        view.document.as_mut().unwrap().session = (0..8)
            .map(|i| Fact::new(format!("目录{i}"), "/private/session/path".repeat(12)))
            .collect();
        let mut model = Manager::default();
        model.sync(Some(&view));
        model.input(Action::PageUp);
        assert_eq!(model.tab, Tab::Session);
        model.reading_bounds(Fixed::from_int(344));
        for _ in 0..40 {
            model.input(Action::Down);
            model.input(Action::Confirm);
        }
        assert_eq!(model.reading_offset, Fixed::from_int(344));
        assert!(model.take_request().is_none());
        model.input(Action::Right);
        assert_eq!(model.reading_offset, Fixed::ZERO);
        assert_eq!(model.tab, Tab::States);
    }
}

#[cfg(test)]
mod identity_tests {
    use super::*;

    #[test]
    fn owned_room_blocks_file_effects_and_keeps_the_record_return_identity() {
        for (kind, operation) in [
            (Kind::State, Operation::Backup),
            (Kind::State, Operation::Load),
            (Kind::State, Operation::Delete),
            (Kind::Backup, Operation::Restore),
            (Kind::Sram, Operation::Start),
        ] {
            let mut view = tests::fixture();
            let document = view.document.as_mut().unwrap();
            document.room_active = true;
            document.records.retain(|record| record.kind == Kind::State);
            document.records[2].kind = kind;
            let tab = document.records[2].tab();
            document
                .records
                .iter_mut()
                .for_each(|record| record.kind = kind);
            view.return_tab = tab;
            view.return_key = "state2".into();
            let mut manager = Manager::default();
            manager.sync(Some(&view));
            assert!(manager.record().unwrap().can(operation));
            manager.remember();
            manager.do_operation(operation);
            assert_eq!(manager.page, Page::Room);
            assert!(manager.take_request().is_none());
            view.document.as_mut().unwrap().records.swap(1, 2);
            manager.sync(Some(&view));
            manager.input(Action::Back);
            assert_eq!(manager.page, Page::Browse);
            assert_eq!(manager.record().unwrap().key, "state2");
            assert!(manager.take_request().is_none());
        }
        let mut view = tests::fixture();
        let document = view.document.as_mut().unwrap();
        document.records.clear();
        document.room_active = true;
        let mut manager = Manager::default();
        manager.sync(Some(&view));
        manager.input(Action::Confirm);
        assert_eq!(manager.page, Page::Room);
        assert!(manager.take_request().is_none());
    }

    #[test]
    fn backups_return_to_the_origin_identity_after_inventory_reordering() {
        let mut view = tests::fixture();
        let mut manager = Manager::default();
        manager.sync(Some(&view));
        manager.input(Action::Down);
        manager.input(Action::Down);
        manager.input(Action::Refresh);
        manager.input(Action::Down);
        manager.input(Action::Confirm);
        assert_eq!(manager.tab, Tab::Backups);
        view.document.as_mut().unwrap().records.swap(1, 2);
        manager.sync(Some(&view));
        manager.input(Action::Back);
        assert_eq!(manager.tab, Tab::States);
        assert_eq!(manager.record().unwrap().key, "state2");
    }

    #[test]
    fn identical_read_errors_preserve_the_retry_route() {
        let mut view = tests::fixture();
        view.document = None;
        view.error = "Read failed".into();
        let mut manager = Manager::default();
        manager.sync(Some(&view));
        assert_eq!(manager.page, Page::Failure);
        manager.input(Action::Confirm);
        assert!(matches!(
            manager.take_request(),
            Some(Request::Reload { .. })
        ));
        manager.sync(Some(&view));
        assert_eq!(manager.page, Page::Failure);
    }
}

impl Manager {
    fn take_request(&mut self) -> Option<Request> {
        self.request.take()
    }
}

#[cfg(test)]
mod input_contract {
    use super::*;

    #[test]
    fn queued_requests_keep_their_origin_and_rebinding_discards_unsent_requests() {
        let mut model = Manager::default();
        let mut generation = Generation::FIRST;
        model.bind_input(generation);
        model.selected = 3;
        model.request = Some(Request::Close { epoch: 1 });
        let queued = model.take_input().unwrap();
        model.request = Some(Request::Close { epoch: 1 });
        generation.advance();
        model.bind_input(generation);
        assert!(model.take_input().is_none());
        assert_eq!(queued.generation, Generation::FIRST);
        assert_eq!(model.selected, 3);
        model.request = Some(Request::Close { epoch: 1 });
        assert_eq!(model.take_input().unwrap().generation, generation);
    }
}

#[cfg(test)]
mod copy_tests {
    use super::*;
    #[test]
    fn only_the_requested_write_can_finish_a_copy() {
        let mut m = Manager::default();
        let mut v = tests::fixture();
        m.sync(Some(&v));
        m.input(Action::Refresh);
        m.input(Action::Back);
        assert!(m.take_request().is_none());
        m.input(Action::Refresh);
        m.input(Action::Confirm);
        assert!(matches!(
            m.take_request(),
            Some(Request::Manage {
                operation: Operation::Backup,
                ..
            })
        ));
        m.input(Action::Confirm);
        assert!(m.take_request().is_none());
        m.sync(Some(&v));
        m.tick(10);
        m.tick(60000);
        assert!(m.busy());
        assert!(m.copy_progress > Fixed::ZERO && m.copy_progress < Fixed::ONE);
        assert!(!m.delivered);
        v.error = "写入失败".into();
        m.sync(Some(&v));
        assert_eq!(m.page, Page::Failure);
        assert!(m.copying.is_none());
        assert_eq!(m.view.as_ref().unwrap().document, v.document);
        m.input(Action::Back);
        assert_eq!(m.record().unwrap().key, "state0");
        v.error.clear();
        m.sync(Some(&v));
        m.input(Action::Refresh);
        m.input(Action::Confirm);
        m.input(Action::Back);
        assert!(matches!(m.take_request(), Some(Request::Close { .. })));
        m.sync(None);
        v.epoch += 1;
        m.sync(Some(&v));
        assert!(!m.delivered && m.copying.is_none());
    }
}

pub(crate) fn print_pose(delta: Fixed, width: Fixed) -> mirui::types::Transform {
    use mirui::types::Transform;
    let edge = delta.clamp(-Fixed::ONE, Fixed::ONE);
    let scale = Fixed::ONE - edge.abs() / 5;
    Transform::translate(delta * width * 51 / 100, edge.abs() * 6)
        .compose(&Transform::rotate_deg(edge * 4))
        .compose(&Transform::scale(scale, scale))
}
