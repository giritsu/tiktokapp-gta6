//! Timed touch gestures for feed swipes and centre taps.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use crate::tinydroid::{SCREEN_WIDTH, TouchPhase};

const SWIPE_DURATION: Duration = Duration::from_millis(160);
const SWIPE_STEPS: u32 = 10;
const TAP_HOLD: Duration = Duration::from_millis(40);
const SETTLE: Duration = Duration::from_millis(150);
const MAX_PENDING: usize = 3;

const X: u16 = SCREEN_WIDTH as u16 / 2;
const TOP: u16 = 240;
const BOTTOM: u16 = 820;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gesture {
    Tap {
        x: u16,
        y: u16,
    },
    /// Finger moves from the lower half to the upper half; the feed advances.
    SwipeUp,
    /// Finger moves from the upper half to the lower half; the feed goes back.
    SwipeDown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step {
    pub phase: TouchPhase,
    pub x: u16,
    pub y: u16,
}

#[derive(Clone, Copy)]
struct Active {
    gesture: Gesture,
    start: Instant,
    step: u32,
}

pub struct Runner {
    queue: VecDeque<Gesture>,
    active: Option<Active>,
    settle_until: Option<Instant>,
}

impl Runner {
    pub fn new() -> Self {
        Self {
            queue: VecDeque::new(),
            active: None,
            settle_until: None,
        }
    }

    /// Drops requests beyond the short queue so held inputs cannot pile up.
    pub fn request(&mut self, gesture: Gesture) {
        if self.queue.len() < MAX_PENDING {
            self.queue.push_back(gesture);
        }
    }

    /// Whether a touch is currently down between its press and release steps.
    pub fn active(&self) -> bool {
        self.active.is_some()
    }

    /// Returns the next touch step due at `now`, if any.
    pub fn next(&mut self, now: Instant) -> Option<Step> {
        let Some(mut active) = self.active else {
            if self.settle_until.is_some_and(|until| now < until) {
                return None;
            }
            self.settle_until = None;
            let gesture = self.queue.pop_front()?;
            let (x, y) = match gesture {
                Gesture::Tap { x, y } => (x, y),
                Gesture::SwipeUp | Gesture::SwipeDown => (X, start_y(gesture)),
            };
            self.active = Some(Active {
                gesture,
                start: now,
                step: 1,
            });
            return Some(Step {
                phase: TouchPhase::Down,
                x,
                y,
            });
        };

        let elapsed = now.saturating_duration_since(active.start);
        match active.gesture {
            Gesture::Tap { x, y } => {
                if elapsed < TAP_HOLD {
                    return None;
                }
                self.active = None;
                self.settle_until = Some(now + SETTLE);
                Some(Step {
                    phase: TouchPhase::Up,
                    x,
                    y,
                })
            }
            Gesture::SwipeUp | Gesture::SwipeDown => {
                if active.step < SWIPE_STEPS {
                    let due =
                        SWIPE_DURATION.mul_f64(f64::from(active.step) / f64::from(SWIPE_STEPS));
                    if elapsed < due {
                        return None;
                    }
                    let fraction = f64::from(active.step) / f64::from(SWIPE_STEPS);
                    active.step += 1;
                    self.active = Some(active);
                    Some(Step {
                        phase: TouchPhase::Move,
                        x: X,
                        y: swipe_y(active.gesture, fraction),
                    })
                } else {
                    if elapsed < SWIPE_DURATION {
                        return None;
                    }
                    self.active = None;
                    self.settle_until = Some(now + SETTLE);
                    Some(Step {
                        phase: TouchPhase::Up,
                        x: X,
                        y: swipe_y(active.gesture, 1.0),
                    })
                }
            }
        }
    }
}

impl Default for Runner {
    fn default() -> Self {
        Self::new()
    }
}

fn start_y(gesture: Gesture) -> u16 {
    match gesture {
        Gesture::Tap { y, .. } => y,
        Gesture::SwipeUp => BOTTOM,
        Gesture::SwipeDown => TOP,
    }
}

fn swipe_y(gesture: Gesture, fraction: f64) -> u16 {
    let (start, end) = match gesture {
        Gesture::SwipeUp => (f64::from(BOTTOM), f64::from(TOP)),
        Gesture::SwipeDown => (f64::from(TOP), f64::from(BOTTOM)),
        Gesture::Tap { y, .. } => return y,
    };
    (start + (end - start) * fraction).round() as u16
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tinydroid::SCREEN_HEIGHT;

    const CENTER_Y: u16 = SCREEN_HEIGHT as u16 / 2;

    fn collect(runner: &mut Runner, from: Instant, ms: u64) -> Vec<Step> {
        let mut steps = Vec::new();
        for tick in 0..=ms {
            let now = from + Duration::from_millis(tick);
            while let Some(step) = runner.next(now) {
                steps.push(step);
            }
        }
        steps
    }

    #[test]
    fn tap_presses_and_releases_after_hold() {
        let base = Instant::now();
        let mut runner = Runner::new();
        let tap = Gesture::Tap { x: 100, y: 200 };
        runner.request(tap);
        let steps = collect(&mut runner, base, 300);
        assert_eq!(
            steps,
            vec![
                Step {
                    phase: TouchPhase::Down,
                    x: 100,
                    y: 200,
                },
                Step {
                    phase: TouchPhase::Up,
                    x: 100,
                    y: 200,
                }
            ]
        );
        assert_eq!(runner.next(base + Duration::from_millis(40 + 300)), None);
    }

    #[test]
    fn swipe_up_moves_monotonically_and_ends_at_top() {
        let base = Instant::now();
        let mut runner = Runner::new();
        runner.request(Gesture::SwipeUp);
        let steps = collect(&mut runner, base, 500);
        assert_eq!(steps.first().unwrap().phase, TouchPhase::Down);
        assert_eq!(steps.first().unwrap().y, BOTTOM);
        assert_eq!(steps.last().unwrap().phase, TouchPhase::Up);
        assert_eq!(steps.last().unwrap().y, TOP);
        let moves: Vec<u16> = steps
            .iter()
            .filter(|step| step.phase == TouchPhase::Move)
            .map(|step| step.y)
            .collect();
        assert_eq!(moves.len(), (SWIPE_STEPS - 1) as usize);
        assert!(moves.windows(2).all(|pair| pair[0] > pair[1]));
    }

    #[test]
    fn queued_gesture_waits_for_settle() {
        let base = Instant::now();
        let mut runner = Runner::new();
        runner.request(Gesture::SwipeUp);
        runner.request(Gesture::Tap { x: X, y: CENTER_Y });
        let mut first_up = None;
        let mut tap_down = None;
        for tick in 0..=900u64 {
            let now = base + Duration::from_millis(tick);
            while let Some(step) = runner.next(now) {
                if step.phase == TouchPhase::Up && first_up.is_none() {
                    first_up = Some(now);
                }
                if step.phase == TouchPhase::Down && step.y == CENTER_Y && first_up.is_some() {
                    tap_down.get_or_insert(now);
                }
            }
        }
        let first_up = first_up.unwrap();
        let tap_down = tap_down.unwrap();
        assert!(tap_down >= first_up + SETTLE);
    }

    #[test]
    fn queue_is_bounded() {
        let mut runner = Runner::new();
        for _ in 0..10 {
            runner.request(Gesture::Tap { x: X, y: CENTER_Y });
        }
        assert_eq!(runner.queue.len(), MAX_PENDING);
    }
}
