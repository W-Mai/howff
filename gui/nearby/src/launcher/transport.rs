use crate::render::motion::advance_spring;
use mirui::anim::{Spring, ease};
use mirui::prelude::Fixed;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stroke {
    Grip,
    Clip,
    Unclip,
    Contact,
    Latch,
    Power,
    Unlock,
    Pop,
    Return,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Insert,
    Eject,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pose {
    pub casing: Fixed,
    pub fit: Fixed,
    pub press: Fixed,
    pub lift: Fixed,
    pub travel: Fixed,
    pub dock: Fixed,
    pub contact: Fixed,
    pub depth: Fixed,
    pub recoil: Fixed,
    pub pulse: Fixed,
    pub powered: bool,
    pub seated: bool,
}

const CLIP: u16 = 288;
const ASSEMBLE: u16 = 416;
const SEAT_PRESS_MS: u16 = 72;
const ALIGN: u16 = 400;
const HOVER: u16 = ALIGN + 128;
const CONTACT: u16 = HOVER + 80;
const PRESS: u16 = CONTACT + 112;
const LATCH: u16 = PRESS + 176;
const POWER: u16 = LATCH + 80;
const READY: u16 = POWER + 224;

const UNLOCK: u16 = 64;
const POP: u16 = 192;
const SETTLE_MS: u16 = 352;
const FLOAT: u16 = POP + SETTLE_MS;
const RETRACT: u16 = FLOAT + 144;
const HOME: u16 = RETRACT + ALIGN;
const BEAT_WINDOW_MS: u16 = 80;

pub(super) struct Transport {
    pub direction: Direction,
    assembly_ms: u16,
    start: Option<u64>,
    elapsed: u16,
    recoil: Spring,
    lift: Spring,
}

fn span(time: u16, start: u16, end: u16) -> Fixed {
    Fixed::from_ratio(
        i32::from(time.clamp(start, end) - start),
        i32::from(end - start),
    )
}

impl Transport {
    pub fn new(direction: Direction, library: bool) -> Self {
        Self {
            direction,
            assembly_ms: if library { ASSEMBLE } else { 0 },
            start: None,
            elapsed: 0,
            recoil: Spring::new(
                Fixed::from_int(3),
                Fixed::ZERO,
                224,
                Fixed::from_ratio(1, 2),
            ),
            lift: Spring::new(Fixed::ONE, Fixed::ZERO, 292, Fixed::from_ratio(2, 5)),
        }
    }

    pub fn pose(&self) -> Pose {
        let t = self.elapsed.saturating_sub(self.pre_roll());
        let assembly = if self.assembly_ms == 0 {
            ASSEMBLE
        } else {
            match self.direction {
                Direction::Insert => self.elapsed.min(ASSEMBLE),
                Direction::Eject => (HOME + ASSEMBLE).saturating_sub(t).min(ASSEMBLE),
            }
        };
        let flight = match self.direction {
            Direction::Insert => t.min(ALIGN),
            Direction::Eject => HOME.saturating_sub(t).min(ALIGN),
        };
        let path = Pose {
            casing: ease::OUT_CUBIC.sample(span(assembly, 0, CLIP)),
            fit: ease::IN_OUT_QUAD.sample(span(assembly, 0, CLIP)),
            press: ease::OUT_QUAD.sample(span(flight, 0, SEAT_PRESS_MS)),
            lift: ease::OUT_CUBIC.sample(span(flight, SEAT_PRESS_MS, 326)),
            travel: ease::IN_OUT_QUAD.sample(span(flight, SEAT_PRESS_MS, ALIGN)),
            dock: ease::OUT_CUBIC.sample(span(flight, 128, ALIGN)),
            ..Pose::default()
        };
        match self.direction {
            Direction::Insert => Pose {
                contact: ease::IN_QUAD.sample(span(t, HOVER, CONTACT)),
                depth: ease::IN_QUAD.sample(span(t, PRESS, LATCH)),
                recoil: if (LATCH..READY).contains(&t) {
                    self.recoil.value()
                } else {
                    Fixed::ZERO
                },
                pulse: span(t, POWER, READY),
                powered: t >= POWER,
                seated: t >= READY,
                ..path
            },
            Direction::Eject => Pose {
                contact: Fixed::ONE - ease::OUT_QUAD.sample(span(t, POP, POP + 144)),
                depth: if t < FLOAT {
                    self.lift.value()
                } else {
                    Fixed::ZERO
                },
                recoil: if t < POP {
                    span(t, UNLOCK, POP) * 3
                } else if t < FLOAT {
                    self.recoil.value()
                } else {
                    Fixed::ZERO
                },
                pulse: Fixed::ONE - span(t, UNLOCK, POP),
                powered: t < UNLOCK,
                ..path
            },
        }
    }

    fn pre_roll(&self) -> u16 {
        if self.direction == Direction::Insert {
            self.assembly_ms
        } else {
            0
        }
    }

    pub fn done(&self) -> bool {
        self.elapsed
            >= self.assembly_ms
                + match self.direction {
                    Direction::Insert => READY,
                    Direction::Eject => HOME,
                }
    }

    pub fn tick(&mut self, now: u64) -> Option<Stroke> {
        use Stroke::*;
        let previous = self.elapsed;
        let elapsed = now
            .saturating_sub(*self.start.get_or_insert(now))
            .min(u16::MAX as u64) as u16;
        self.elapsed = elapsed.max(previous);
        let (impact, beats) = match self.direction {
            Direction::Insert => (LATCH, [(CONTACT, Contact), (LATCH, Latch), (POWER, Power)]),
            Direction::Eject => (
                POP,
                [(UNLOCK, Unlock), (POP, Pop), (HOME - SEAT_PRESS_MS, Return)],
            ),
        };
        let offset = self.pre_roll();
        let impact = impact + offset;
        let dt = self
            .elapsed
            .min(impact + SETTLE_MS)
            .saturating_sub(impact.max(previous));
        advance_spring(&mut self.recoil, dt);
        if self.direction == Direction::Eject {
            advance_spring(&mut self.lift, dt);
        }
        // A late frame plays only its latest physical edge, never a queue of stale hits.
        // The rails meet the cover halfway through the fitting motion.
        let clip = (self.assembly_ms != 0).then_some(match self.direction {
            Direction::Insert => (CLIP / 2, Clip),
            Direction::Eject => (HOME + ASSEMBLE - CLIP / 2, Unclip),
        });
        beats
            .into_iter()
            .map(|(at, stroke)| (at + offset, stroke))
            .chain(clip)
            .filter(|(at, _)| {
                previous < *at && *at <= self.elapsed && self.elapsed - *at < BEAT_WINDOW_MS
            })
            .max_by_key(|(at, _)| *at)
            .map(|(_, stroke)| stroke)
    }
}
