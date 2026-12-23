use crate::model::Action;
use crate::render::motion::timing::{SMOOTH, SNAPPY};
use howff_menu::power::{Input, Policy};
use howff_menu::{Level, SystemLevel};
use howff_platform::device::Status;
use mirui::anim::{Spring, TweenConfig, ease};
use mirui::prelude::*;

const PLUG_IN: TweenConfig = TweenConfig::new(250, &ease::OUT_CUBIC);
const PLUG_OUT: TweenConfig = TweenConfig::new(220, &ease::IN_OUT_CUBIC);
const PLUG_HOLD: u64 = 650;
const CHARGE_DISPLAY: u64 = 8_000;
const CHARGE_STEP: u64 = 160;
const UNLOCK_GAP: u64 = 1_800;
const UNLOCK_PAUSE: u64 = 170;
const LATCH_PAUSE: u64 = 240;
const SIDE_HOLD: u64 = 1_250;
const SIDE_REPEAT_DELAY: u64 = 350;
const SIDE_REPEAT_INTERVAL: u64 = 90;

#[derive(Default)]
pub struct LevelHold(Option<HeldLevel>);

struct HeldLevel {
    control: SystemLevel,
    increase: bool,
    repeat_at: u64,
}

impl LevelHold {
    pub fn press(&mut self, control: SystemLevel, increase: bool, now: u64) -> Option<Input> {
        if self.0.as_ref().is_some_and(|key| key.increase == increase) {
            return None;
        }
        self.0 = Some(HeldLevel {
            control,
            increase,
            repeat_at: now + SIDE_REPEAT_DELAY,
        });
        Some(Input::Adjust { control, increase })
    }

    pub fn release(&mut self, increase: bool) {
        if self.0.as_ref().is_some_and(|key| key.increase == increase) {
            self.cancel();
        }
    }

    pub fn cancel(&mut self) {
        self.0 = None;
    }

    pub fn tick(&mut self, now: u64) -> Option<Input> {
        let key = self.0.as_mut().filter(|key| now >= key.repeat_at)?;
        key.repeat_at = now + SIDE_REPEAT_INTERVAL;
        Some(Input::Adjust {
            control: key.control,
            increase: key.increase,
        })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Phase {
    #[default]
    Awake,
    Closing,
    Off,
    Charging,
    Unlocking,
    Unlocked,
    Unlatched,
    Opening,
    Suspended,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Plug {
    pub offset: Fixed,
    pub accent: Fixed,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Charging {
    pub percent: Option<u8>,
    pub segment: Option<u8>,
    pub connector: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Charge,
    Lock,
    Tap(u8),
    Open,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backlight {
    Normal,
    Dim,
    Lock,
    Wake,
    Off,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Key(u16, &'static str);

impl Key {
    pub const POWER: Self = Self(116, "电源");

    pub fn volume(increase: bool) -> Self {
        if increase {
            Self(115, "音量 +")
        } else {
            Self(114, "音量 −")
        }
    }

    pub fn gamepad(code: u16, action: Action) -> Self {
        Self(
            code,
            match action {
                Action::Confirm => "A",
                Action::Back => "B",
                Action::Refresh => "X",
                Action::Auxiliary | Action::Theme => "Y",
                Action::Up => "↑",
                Action::Down => "↓",
                Action::Left => "←",
                Action::Right => "→",
                Action::LauncherHome => "SELECT",
                Action::Start => "START",
                Action::PageUp => "L",
                Action::PageDown => "R",
                Action::Favorite => "Y",
            },
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Meter {
    pub level: Level,
    pub position: Fixed,
    pub fill: Fixed,
}

struct Gauge {
    deadline: u64,
    level: Level,
    slide: Spring,
    fill: Spring,
}

#[model]
#[derive(Default)]
pub struct Power {
    pub policy: Policy,
    #[observe]
    pub phase: Phase,
    #[observe]
    pub closure: Fixed,
    #[observe]
    pub plug: Option<Plug>,
    #[observe]
    pub charging: Charging,
    #[observe]
    pub latch: Fixed,
    #[observe]
    pub key: String,
    #[observe]
    pub taps: u8,
    #[observe]
    pub pip: Fixed,
    #[observe]
    pub left: Option<Meter>,
    #[observe]
    pub right: Option<Meter>,
    start: u64,
    supply: Option<bool>,
    battery: Option<howff_platform::device::Battery>,
    plug_at: Option<u64>,
    last_activity: Option<u64>,
    key_id: Option<Key>,
    held: Option<Key>,
    deadline: u64,
    dimmed: bool,
    wake_release: bool,
    tone: Option<Tone>,
    gauges: [Option<Gauge>; 2],
    aperture_motion: Option<Spring>,
    pip_motion: Option<Spring>,
    latch_motion: Option<Spring>,
    last_tick: u64,
}

#[model]
impl Power {
    pub fn configure(&mut self, policy: Policy) {
        self.policy = policy;
    }

    pub fn activity(&mut self, now: u64) {
        if self.phase == Phase::Awake {
            self.last_activity = Some(now);
            self.dimmed = false;
        }
    }

    pub fn toggle(&mut self, now: u64) {
        if self.phase == Phase::Awake {
            self.close(now);
        }
    }

    fn close(&mut self, now: u64) {
        self.phase = Phase::Closing;
        self.start = now;
        self.aperture_motion = Some(Spring::preset(self.closure, Fixed::ONE, SMOOTH));
        self.tone = Some(Tone::Lock);
        self.key_id = None;
        self.held = None;
        self.key.clear();
        self.taps = 0;
        self.plug_at = None;
        self.plug = None;
        self.latch = Fixed::ZERO;
        self.latch_motion = None;
    }

    fn open(&mut self, now: u64) {
        self.start = now;
        self.aperture_motion = Some(Spring::preset(self.closure, Fixed::ZERO, SMOOTH));
        self.phase = Phase::Opening;
    }

    pub fn captures(&self) -> bool {
        self.phase != Phase::Awake
    }

    pub fn edge(&mut self, key: Key, pressed: bool, now: u64) {
        if !self.captures() {
            if pressed {
                self.activity(now);
            }
            return;
        }
        if self.phase == Phase::Suspended {
            if key == Key::POWER {
                self.wake_release = pressed;
            }
            return;
        }
        if self.wake_release && key == Key::POWER {
            self.wake_release = pressed;
            return;
        }
        if !pressed {
            if self.held == Some(key) {
                self.held = None;
            }
            return;
        }
        if !matches!(self.phase, Phase::Off | Phase::Charging | Phase::Unlocking)
            || self.held == Some(key)
        {
            return;
        }
        self.phase = Phase::Unlocking;
        self.taps = if self.key_id == Some(key) && now < self.deadline {
            self.taps + 1
        } else {
            1
        };
        self.deadline = now + UNLOCK_GAP;
        self.key_id = Some(key);
        self.held = Some(key);
        self.key = key.1.into();
        self.pip_motion = Some(Spring::preset(Fixed::from_ratio(2, 3), Fixed::ONE, SNAPPY));
        self.pip = Fixed::from_ratio(2, 3);
        if self.taps == 3 {
            self.phase = Phase::Unlocked;
            self.start = now;
        }
        self.tone = Some(Tone::Tap(self.taps));
    }

    pub fn supply(&mut self, status: Status, now: u64) {
        self.battery = status.battery;
        let Some(online) = status.external_power else {
            return;
        };
        let attached = self.supply == Some(false) && online;
        self.supply = Some(online);
        if !online {
            self.plug_at = None;
            if self.phase == Phase::Charging {
                self.sleep(now, false);
            }
        } else if attached {
            match self.phase {
                Phase::Awake => {
                    self.plug_at = Some(now);
                    self.tone = Some(Tone::Charge);
                }
                Phase::Off => self.sleep(now, true),
                _ => (),
            }
        }
        self.charge_visual(now);
    }

    fn sleep(&mut self, now: u64, show_charge: bool) {
        self.phase = if show_charge && self.supply == Some(true) {
            Phase::Charging
        } else {
            Phase::Off
        };
        self.start = now;
        self.charge_visual(now);
    }

    fn charge_visual(&mut self, now: u64) {
        let plug = self.plug_at.and_then(|start| {
            let age = now.saturating_sub(start);
            let departing = age.saturating_sub(PLUG_HOLD);
            (age < PLUG_HOLD + u64::from(PLUG_OUT.duration_ms)).then(|| {
                let connect = progress(PLUG_IN, age);
                let leave = progress(PLUG_OUT, departing);
                Plug {
                    offset: Fixed::ONE - connect + leave,
                    accent: connect * (Fixed::ONE - leave),
                }
            })
        });
        if self.plug != plug {
            self.plug = plug;
        }
        if self.phase != Phase::Charging {
            return;
        }
        let age = now.saturating_sub(self.start);
        let step = age / CHARGE_STEP;
        let battery = self.battery;
        let percent = battery.and_then(|battery| battery.percent);
        let segment =
            (step > 1 && battery.is_some_and(|battery| battery.charging) && percent != Some(100))
                .then_some((step % 9) as u8);
        let visual = Charging {
            percent,
            segment,
            connector: if step == 0 {
                12
            } else if step == 1 {
                4
            } else {
                0
            },
        };
        if self.charging != visual {
            self.charging = visual;
        }
    }

    pub fn tick(&mut self, now: u64, passive_only: bool) {
        let idle = now.saturating_sub(*self.last_activity.get_or_insert(now));
        let due = |limit: Option<u64>| {
            limit.is_some_and(|secs| secs > 0 && idle >= secs.saturating_mul(1_000))
        };
        match self.phase {
            Phase::Awake => {
                self.dimmed = due(self.policy.dim_after);
                if !passive_only && due(self.policy.lock_after) {
                    self.close(now);
                }
            }
            Phase::Closing | Phase::Opening => {
                if let Some(spring) = self.aperture_motion.as_mut() {
                    let elapsed = now.saturating_sub(self.last_tick.max(self.start));
                    spring.tick(elapsed.min(32) as u16);
                    let closure = spring.value().clamp(Fixed::ZERO, Fixed::ONE);
                    if self.closure != closure {
                        self.closure = closure;
                    }
                    if spring.is_settled() {
                        self.aperture_motion = None;
                    }
                }
                if self.phase == Phase::Opening
                    && self.aperture_motion.is_none()
                    && self.held.is_none()
                {
                    self.phase = Phase::Awake;
                    self.activity(now);
                }
            }
            Phase::Unlocking if now >= self.deadline => {
                self.key_id = None;
                self.key.clear();
                self.taps = 0;
                self.sleep(now, true);
            }
            Phase::Charging
                if !self.supply.unwrap_or(false)
                    || now.saturating_sub(self.start) >= CHARGE_DISPLAY =>
            {
                self.sleep(now, false);
            }
            Phase::Unlocked if now.saturating_sub(self.start) >= UNLOCK_PAUSE => {
                self.phase = Phase::Unlatched;
                self.start = now;
                self.latch_motion = Some(Spring::preset(Fixed::ZERO, Fixed::ONE, SNAPPY));
                self.tone = Some(Tone::Open);
            }
            Phase::Unlatched if now.saturating_sub(self.start) >= LATCH_PAUSE => self.open(now),
            _ => {}
        }
        self.charge_visual(now);
        let dt = now.saturating_sub(self.last_tick).min(32) as u16;
        self.last_tick = now;
        if let Some(spring) = self.pip_motion.as_mut() {
            spring.tick(dt);
            self.pip = spring.value();
            if spring.is_settled() {
                self.pip_motion = None;
            }
        }
        if let Some(spring) = self.latch_motion.as_mut() {
            spring.tick(dt);
            self.latch = spring.value();
            if spring.is_settled() {
                self.latch_motion = None;
            }
        }
        [self.right, self.left] = std::array::from_fn(|index| {
            let gauge = self.gauges[index].as_mut()?;
            if now >= gauge.deadline && gauge.slide.target != Fixed::ZERO {
                gauge.slide.retarget(Fixed::ZERO, None);
            }
            gauge.slide.tick(dt);
            gauge.fill.tick(dt);
            let position = gauge.slide.value().clamp(Fixed::ZERO, Fixed::ONE);
            if position == Fixed::ZERO && gauge.slide.is_settled() && now >= gauge.deadline {
                self.gauges[index] = None;
                return None;
            }
            Some(Meter {
                level: gauge.level,
                fill: gauge.fill.value().clamp(Fixed::ZERO, Fixed::ONE),
                position,
            })
        });
    }

    pub fn presented(&mut self, now: u64) {
        if self.phase == Phase::Closing && self.aperture_motion.is_none() {
            self.sleep(now, true);
        }
    }

    pub fn dark_suspend_delay(&self) -> Option<u64> {
        (self.phase == Phase::Off)
            .then_some(self.policy.suspend_after)
            .flatten()
    }

    pub fn suspend_requested(&mut self) {
        self.phase = Phase::Suspended;
    }

    pub fn suspend_aborted(&mut self) {
        self.wake_release = false;
        self.phase = Phase::Off;
    }

    pub fn system_woke(&mut self, now: u64) {
        if self.phase == Phase::Suspended {
            self.phase = Phase::Unlocking;
            self.deadline = now + UNLOCK_GAP;
        }
    }

    pub fn fail(&mut self, now: u64) {
        self.held = None;
        self.aperture_motion = None;
        self.closure = Fixed::ZERO;
        self.phase = Phase::Awake;
        self.activity(now);
    }

    pub fn backlight(&self) -> Backlight {
        match self.phase {
            Phase::Closing => Backlight::Lock,
            Phase::Off | Phase::Suspended => Backlight::Off,
            Phase::Charging | Phase::Unlocking | Phase::Unlocked | Phase::Unlatched => {
                Backlight::Wake
            }
            Phase::Opening => Backlight::Lock,
            Phase::Awake if self.dimmed => Backlight::Dim,
            Phase::Awake => Backlight::Normal,
        }
    }

    pub fn set_meter(&mut self, control: SystemLevel, level: Level, now: u64) {
        let Some(value) = level.value.filter(|_| !level.pending) else {
            return;
        };
        let amount = Fixed::from_ratio(i32::from(value), 100);
        let gauge = self.gauges[control.index()].get_or_insert_with(|| Gauge {
            deadline: 0,
            level,
            slide: Spring::preset(Fixed::ZERO, Fixed::ONE, SNAPPY),
            fill: Spring::preset(amount, amount, SNAPPY),
        });
        gauge.deadline = now + SIDE_HOLD;
        gauge.level = level;
        gauge.slide.retarget(Fixed::ONE, None);
        gauge.fill.retarget(amount, None);
    }

    #[effects]
    fn tone(&mut self) -> Option<Tone> {
        self.tone.take()
    }
}

fn progress(config: TweenConfig, elapsed: u64) -> Fixed {
    let mut tween = mirui::anim::Tween::preset(Fixed::ZERO, Fixed::ONE, config);
    tween.elapsed_ms = elapsed.min(u64::from(config.duration_ms)) as u16;
    tween.value()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn held_side_keys_repeat_the_original_control_until_release() {
        let mut key = LevelHold::default();
        let up = |input| {
            matches!(
                input,
                Some(Input::Adjust {
                    control: SystemLevel::Brightness,
                    increase: true
                })
            )
        };
        assert!(up(key.press(SystemLevel::Brightness, true, 0)));
        assert!(key.press(SystemLevel::Volume, true, 100).is_none());
        assert!(key.tick(349).is_none());
        assert!(up(key.tick(350)));
        assert!(key.tick(439).is_none());
        assert!(up(key.tick(440)));
        assert!(up(key.tick(2_000)));
        assert!(key.tick(2_000).is_none());
        key.release(false);
        assert!(up(key.tick(2_090)));
        key.release(true);
        assert!(key.tick(2_180).is_none());
        assert!(matches!(
            key.press(SystemLevel::Volume, false, 2_200),
            Some(Input::Adjust {
                control: SystemLevel::Volume,
                increase: false
            })
        ));
        key.cancel();
        assert!(key.tick(3_000).is_none());
    }

    fn tick_frames(power: &mut Power, from: u64, to: u64) {
        for at in (from + 16..to).step_by(16) {
            power.tick(at, false);
        }
        power.tick(to, false);
    }

    #[test]
    fn final_fold_requires_a_present_and_unlock_requires_distinct_edges() {
        let mut power = Power::default();
        let a = Key::gamepad(305, Action::Confirm);
        let b = Key::gamepad(304, Action::Back);
        power.toggle(10);
        tick_frames(&mut power, 10, 330);
        assert_eq!(power.backlight(), Backlight::Lock);
        assert!(power.closure > Fixed::ZERO && power.closure < Fixed::ONE);
        power.presented(330);
        assert_eq!(power.backlight(), Backlight::Lock);
        let dark = 1_010;
        tick_frames(&mut power, 330, dark);
        assert_eq!(power.closure, Fixed::ONE);
        assert_eq!(power.backlight(), Backlight::Lock);
        power.presented(dark);
        assert_eq!(power.backlight(), Backlight::Off);
        power.edge(a, true, dark + 5);
        power.edge(a, true, dark + 6);
        assert_eq!(power.taps, 1);
        power.edge(a, false, dark + 7);
        power.edge(b, true, dark + 10);
        assert_eq!(power.taps, 1);
        power.edge(b, false, dark + 11);
        power.edge(b, true, dark + 15);
        power.edge(b, false, dark + 16);
        let third_tap = dark + 35;
        power.edge(b, true, third_tap);
        assert_eq!(power.phase, Phase::Unlocked);
        power.tick(third_tap + UNLOCK_PAUSE - 1, false);
        assert_eq!(power.phase, Phase::Unlocked);
        power.tick(third_tap + UNLOCK_PAUSE, false);
        assert_eq!(power.phase, Phase::Unlatched);
        let opening = third_tap + UNLOCK_PAUSE + LATCH_PAUSE;
        power.tick(opening - 1, false);
        assert_eq!(power.phase, Phase::Unlatched);
        power.tick(opening, false);
        assert_eq!(power.phase, Phase::Opening);
        tick_frames(&mut power, opening, opening + 1_000);
        assert_eq!(power.closure, Fixed::ZERO);
        assert!(power.captures());
        power.edge(b, false, opening + 1_001);
        power.tick(opening + 1_002, false);
        assert_eq!(power.phase, Phase::Awake);
    }

    #[test]
    fn suspend_delay_starts_after_blank_and_restarts_for_each_wake() {
        let mut power = Power::default();
        let mut delay = howff_menu::power::DarkDelay::default();
        let elapsed = |power: &Power, delay: &mut howff_menu::power::DarkDelay, now, blank| {
            delay.elapsed(
                now,
                if blank {
                    power.dark_suspend_delay()
                } else {
                    None
                },
            )
        };
        power.toggle(20);
        tick_frames(&mut power, 20, 1_020);
        assert!(!elapsed(&power, &mut delay, 1_020, false));
        power.presented(1_020);
        assert!(!elapsed(&power, &mut delay, 9_000, true));
        assert!(!elapsed(&power, &mut delay, 68_999, true));
        assert!(elapsed(&power, &mut delay, 69_000, true));
        assert!(!elapsed(&power, &mut delay, 69_000, false));
        assert!(!elapsed(&power, &mut delay, 100_000, true));

        power.edge(Key::POWER, true, 100_100);
        power.edge(Key::POWER, false, 100_120);
        assert!(!elapsed(&power, &mut delay, 100_120, false));
        power.tick(102_000, false);
        assert_eq!(power.phase, Phase::Off);
        assert!(!elapsed(&power, &mut delay, 102_000, true));
        assert!(elapsed(&power, &mut delay, 162_000, true));
        power.suspend_requested();
        power.edge(Key::POWER, true, 162_010);
        assert_eq!(power.phase, Phase::Suspended);
        power.system_woke(162_500);
        power.edge(Key::POWER, false, 162_520);
        assert_eq!(power.taps, 0);
        power.edge(Key::POWER, true, 162_530);
        assert_eq!(power.taps, 1);
    }

    #[test]
    fn rooms_can_dim_without_automatic_lock_or_suspend() {
        let mut power = Power::default();
        power.configure(Policy {
            suspend_after: Some(300),
            ..Policy::default()
        });
        power.tick(0, true);
        power.tick(300_000, true);
        assert_eq!(power.backlight(), Backlight::Dim);
        assert_eq!(power.dark_suspend_delay(), None);
        power.activity(300_100);
        assert_eq!(power.backlight(), Backlight::Normal);
        power.toggle(300_200);
        tick_frames(&mut power, 300_200, 301_200);
        power.presented(301_200);
        power.edge(Key::POWER, true, 301_206);
        power.edge(Key::POWER, false, 301_210);
        power.tick(303_100, false);
        assert_eq!(power.phase, Phase::Off);
        assert_eq!(power.taps, 0);
    }
}
