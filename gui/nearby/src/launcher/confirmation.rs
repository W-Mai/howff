use super::popup::Track;
use mirui::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Kind {
    Save,
    Configuration,
    Management,
    System,
    Network,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Symbol {
    #[default]
    Save,
    Guard,
    Settings,
    Friend,
    Home,
    Update,
    Network,
    Power,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Copy {
    pub title: String,
    pub item: String,
    pub detail: String,
    pub time: String,
    pub impact: String,
    pub note: String,
    pub danger: bool,
    pub symbol: Symbol,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Snapshot {
    pub kind: Kind,
    pub copy: Copy,
    pub actions: Vec<String>,
    pub selected: usize,
}

#[model]
pub(crate) struct Confirmation {
    #[observe]
    pub snapshot: Option<Snapshot>,
    #[observe]
    pub progress: Fixed,
    presence: Track,
}

impl Default for Confirmation {
    fn default() -> Self {
        Self {
            snapshot: None,
            progress: Fixed::ZERO,
            presence: Track::visibility(),
        }
    }
}

#[model]
impl Confirmation {
    pub fn sync(&mut self, snapshot: Option<Snapshot>, now: u64) {
        self.presence.show(snapshot.is_some());
        if let Some(snapshot) = snapshot
            && self.snapshot.as_ref() != Some(&snapshot)
        {
            self.snapshot = Some(snapshot);
        }
        self.progress = self.presence.tick(now);
        if !self.presence.visible() {
            self.snapshot = None;
        }
    }

    #[observe]
    pub fn kind(&self) -> Option<Kind> {
        self.snapshot.as_ref().map(|snapshot| snapshot.kind)
    }

    #[observe]
    pub fn copy(&self) -> Copy {
        self.snapshot
            .as_ref()
            .map(|snapshot| snapshot.copy.clone())
            .unwrap_or_default()
    }

    #[observe]
    pub fn action_count(&self) -> usize {
        self.snapshot
            .as_ref()
            .map_or(0, |snapshot| snapshot.actions.len())
    }

    #[observe]
    pub fn selected(&self) -> usize {
        self.snapshot
            .as_ref()
            .map_or(0, |snapshot| snapshot.selected)
    }
}

impl ConfirmationHandle {
    pub fn action(&self, index: usize) -> String {
        self.snapshot()
            .and_then(|snapshot| snapshot.actions.into_iter().nth(index))
            .unwrap_or_default()
    }
}
