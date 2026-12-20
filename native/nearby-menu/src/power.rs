use crate::{Level, SystemLevel};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct Policy {
    pub dim_after: Option<u64>,
    pub lock_after: Option<u64>,
    pub suspend_after: Option<u64>,
}

impl Default for Policy {
    fn default() -> Self {
        Self {
            dim_after: Some(30),
            lock_after: Some(120),
            suspend_after: Some(DEFAULT_SUSPEND_DELAY),
        }
    }
}

pub const DEFAULT_SUSPEND_DELAY: u64 = 60;

/// Count continuous dark time only while the current session permits suspend.
#[derive(Default)]
pub struct DarkDelay(Option<u64>);

impl DarkDelay {
    pub fn elapsed(&mut self, now: u64, delay: Option<u64>) -> bool {
        let Some(seconds) = delay.filter(|delay| *delay > 0) else {
            self.reset();
            return false;
        };
        now.saturating_sub(*self.0.get_or_insert(now)) >= seconds.saturating_mul(1_000)
    }

    pub fn reset(&mut self) {
        self.0 = None;
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum Input {
    Adjust {
        control: SystemLevel,
        increase: bool,
    },
    Poweroff,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct Reading {
    pub sequence: u64,
    pub control: SystemLevel,
    pub level: Level,
}
