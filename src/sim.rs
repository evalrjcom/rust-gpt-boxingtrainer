use crate::lesson::{MOVES, Move, Stage, Stance};
use serde::{Deserialize, Serialize};
use std::{collections::VecDeque, sync::Arc};

pub const HZ: u32 = 60;
const ACTIVE: u32 = 10;
const RECOVERY: u32 = 26;
const WINDUP: u32 = 12;
const DEFENSE_LEAD: u32 = 16;
const FINISH_BUFFER: u32 = 55;
const DRILL_IDLE: u32 = 64;
// Include the full guard reset after the longest combination.
pub const LESSON_TICKS: u32 = 174;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Camera {
    First,
    Left,
    Right,
    Stance,
}

impl Camera {
    pub const ALL: [Self; 4] = [Self::First, Self::Left, Self::Right, Self::Stance];

    pub fn name(self) -> &'static str {
        match self {
            Self::First => "First person",
            Self::Left => "Left side",
            Self::Right => "Right side",
            Self::Stance => "Stance",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Pattern {
    Jab,
    Hook,
    Cross,
    Feint,
    Step,
}

impl Pattern {
    pub const ALL: [Self; 5] = [Self::Jab, Self::Hook, Self::Cross, Self::Feint, Self::Step];

    pub fn attack_name(self) -> &'static str {
        match self {
            Self::Jab => "Jab",
            Self::Hook => "Hook",
            Self::Cross => "Cross",
            Self::Feint => "Feint",
            Self::Step => "Footwork",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Jab => "Slip & straight",
            Self::Hook => "Weave & hook",
            Self::Cross => "Block & return",
            Self::Feint => "Read the feint",
            Self::Step => "Footwork",
        }
    }

    fn punch(self) -> Option<Move> {
        match self {
            Self::Jab | Self::Feint => Some(Move::Jab),
            Self::Hook => Some(Move::LeadHook),
            Self::Cross => Some(Move::Cross),
            Self::Step => None,
        }
    }

    pub fn response(self) -> Move {
        match self {
            Self::Jab => Move::RearSlip,
            Self::Hook => Move::Weave,
            Self::Cross | Self::Feint => Move::Guard,
            Self::Step => Move::Forward,
        }
    }

    pub fn counter(self) -> Option<Move> {
        match self {
            Self::Jab | Self::Cross => Some(Move::Cross),
            Self::Hook => Some(Move::LeadHook),
            _ => None,
        }
    }

    fn target_distance(self) -> f32 {
        if self == Self::Hook { 1.49 } else { 1.72 }
    }
}

pub const DRILLS: [Pattern; 3] = [Pattern::Jab, Pattern::Hook, Pattern::Cross];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Difficulty {
    Rookie,
    Club,
    Pro,
}

impl Difficulty {
    pub const ALL: [Self; 3] = [Self::Rookie, Self::Club, Self::Pro];

    fn telegraph(self) -> u32 {
        match self {
            Self::Rookie => 78,
            Self::Club => 52,
            Self::Pro => 33,
        }
    }

    fn opening(self) -> u32 {
        match self {
            Self::Rookie => 82,
            Self::Club => 57,
            Self::Pro => 37,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Adjustment {
    #[default]
    Standard,
    Early,
    Late,
    Range,
}

impl Adjustment {
    pub fn cue(self) -> &'static str {
        match self {
            Self::Standard => "Looking for a pattern in recent reps.",
            Self::Early => "Early reactions. A shorter windup brings the glove forward sooner.",
            Self::Late => {
                "Late reactions. Read the longer windup and use the wider counter window."
            }
            Self::Range => "Out of range. Start closer and check your distance before returning.",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Round {
    Drill(Pattern),
    Adaptive(Pattern),
    Challenge(Stage),
    Retry {
        pattern: Pattern,
        target: Move,
        idle: u32,
        defense_only: bool,
        adjustment: Adjustment,
    },
}

const FOOTWORK: [Move; 5] = [
    Move::Forward,
    Move::Back,
    Move::LeadStep,
    Move::RearStep,
    Move::Pivot,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Ready,
    Telegraph,
    Step,
    Demonstrate,
    Active,
    Counter,
    Recover,
    Feint,
}

impl Phase {
    pub fn name(self) -> &'static str {
        match self {
            Self::Ready => "READY",
            Self::Telegraph => "READ",
            Self::Step => "STEP",
            Self::Demonstrate => "DEMO",
            Self::Active => "DEFEND",
            Self::Counter => "COUNTER",
            Self::Recover => "RESET",
            Self::Feint => "FEINT",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motion {
    pub action: Move,
    pub progress: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub stance: Stance,
    pub lateral: f32,
    pub distance: f32,
    pub player: Option<Motion>,
    pub partner: Option<Motion>,
    pub phase: Phase,
    pub pattern: Pattern,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub score: u32,
    pub defenses: u32,
    pub counters: u32,
    pub recovery: u32,
    pub footwork: u32,
    pub early: u32,
    pub late: u32,
    pub streak: u32,
    pub best_streak: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TimingErrors {
    pub early: u32,
    pub late: u32,
    pub range: u32,
}

impl TimingErrors {
    fn plus(self, other: Self) -> Self {
        Self {
            early: self.early.saturating_add(other.early),
            late: self.late.saturating_add(other.late),
            range: self.range.saturating_add(other.range),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct RecordedInput {
    /// Exchange-local simulation tick, before the engine advances to the next frame.
    pub tick: u32,
    pub action: Move,
    pub accepted: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Miss {
    Early,
    Late,
    Wrong,
    Range,
    NoInput,
    Feint,
}

#[derive(Clone, Copy)]
struct Action {
    kind: Move,
    start: u32,
}

impl Action {
    fn motion(self, tick: u32) -> Option<Motion> {
        let age = tick.checked_sub(self.start)?;
        (age < self.kind.duration()).then_some(Motion {
            action: self.kind,
            progress: age as f32 / self.kind.duration() as f32,
        })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RepEvents {
    pub contact: u32,
    pub defense: Option<u32>,
    pub counter: Option<u32>,
    pub guard: Option<u32>,
}

impl RepEvents {
    pub fn markers(self) -> [Option<u32>; 4] {
        [Some(self.contact), self.defense, self.counter, self.guard]
    }
}

#[derive(Clone)]
pub struct Rep {
    pub frames: Arc<[Frame]>,
    inputs: Arc<[RecordedInput]>,
    pub cue: &'static str,
    pub pattern: Pattern,
    pub target: Move,
    pub clean: bool,
    pub events: RepEvents,
    step_tick: Option<u32>,
    difficulty: Difficulty,
    retry: Round,
}

impl Rep {
    pub fn inputs(&self) -> &[RecordedInput] {
        &self.inputs
    }

    pub fn retry_segment(&self, start: usize, end: usize) -> Option<Session> {
        if start >= end || end >= self.frames.len() {
            return None;
        }
        let (start, end) = (u32::try_from(start).ok()?, u32::try_from(end).ok()?);
        let stance = self.frames.first()?.stance;
        let mut session = Session::new(self.retry, stance, self.difficulty, 0);
        let mut inputs = self.inputs.iter().filter(|event| event.accepted).peekable();
        // Restore all inputs before the selection so an in-flight action, guard
        // or foot position at the start matches the recording.
        while session.elapsed < start && !session.finished {
            while let Some(event) = inputs.next_if(|event| event.tick == session.elapsed) {
                session.input(event.action);
            }
            session.tick();
        }
        if session.finished {
            return None;
        }
        session.stats = Stats::default();
        session.exchange.errors = TimingErrors::default();
        // Earlier timing feedback belongs to the source recording. A reaction
        // to a feint, however, is part of the state carried into the segment.
        if session.exchange.pattern != Pattern::Feint {
            session.exchange.miss = None;
        }
        session.exchange.cue = "Practice the selected timing.";
        session.segment = Some((start, end + 1));
        Some(session)
    }

    pub fn retry_round(&self) -> Round {
        self.retry
    }

    pub fn timeline_ticks(&self) -> [Option<usize>; 4] {
        let mut marks = self.events.markers();
        if self.pattern == Pattern::Step {
            marks[1] = self.step_tick;
        }
        marks.map(|tick| {
            tick.map(|tick| tick as usize)
                .filter(|&tick| tick < self.frames.len())
        })
    }

    fn comparison_key(&self) -> (Pattern, Move, Option<Stance>) {
        (
            self.pattern,
            self.target,
            self.frames.first().map(|frame| frame.stance),
        )
    }

    /// Align comparable recordings at contact (or the step cue), within both timelines.
    pub fn aligned_tick(&self, reference: &Self, tick: usize) -> Option<usize> {
        if tick >= self.frames.len() || self.comparison_key() != reference.comparison_key() {
            return None;
        }
        let local = tick
            .checked_add(reference.events.contact as usize)?
            .checked_sub(self.events.contact as usize)?;
        (local < reference.frames.len()).then_some(local)
    }

    pub fn recorded_reference(&self) -> Option<Self> {
        // Use the captured settings even when the UI has since selected another difficulty.
        self.reference(self.difficulty)
    }

    pub fn reference(&self, difficulty: Difficulty) -> Option<Self> {
        let stance = self.frames.first()?.stance;
        let mut session = Session::new(self.retry, stance, difficulty, 0);
        let rep = &session.exchange;
        let target = rep.target;
        let impact = rep.impact(difficulty);
        let actions = if rep.pattern == Pattern::Step {
            [Some((rep.idle, target)), None, None]
        } else if let Some(counter) = rep.pattern.counter() {
            [
                Some((impact - WINDUP, target)),
                Some((impact + ACTIVE, counter)),
                Some((impact + ACTIVE + counter.duration(), Move::Guard)),
            ]
        } else {
            // Holding guard is the successful response to a feint.
            [None; 3]
        };
        let mut actions = actions.into_iter().flatten().peekable();
        while !session.finished {
            if actions
                .peek()
                .is_some_and(|(tick, _)| *tick == session.elapsed)
                && let Some((_, action)) = actions.next()
            {
                session.input(action);
            }
            session.tick();
        }
        session.last.filter(|rep| rep.clean)
    }
}

struct Exchange {
    tick: u32,
    idle: u32,
    adjustment: Adjustment,
    events: RepEvents,
    pattern: Pattern,
    target: Move,
    action: Option<Action>,
    pending: Option<Action>,
    defense: Option<Move>,
    contact_in_range: Option<bool>,
    step_tick: Option<u32>,
    counter: bool,
    reset: bool,
    miss: Option<Miss>,
    lateral: f32,
    distance: f32,
    step_motion: Option<((f32, f32), (f32, f32))>,
    frames: Vec<Frame>,
    inputs: Vec<RecordedInput>,
    errors: TimingErrors,
    cue: &'static str,
}

impl Exchange {
    fn new(pattern: Pattern, target: Move, idle: u32, adjustment: Adjustment) -> Self {
        Self {
            tick: 0,
            idle,
            adjustment,
            events: RepEvents::default(),
            pattern,
            target,
            action: None,
            pending: None,
            defense: None,
            contact_in_range: None,
            step_tick: None,
            counter: false,
            reset: false,
            miss: None,
            lateral: 0.0,
            distance: pattern.target_distance()
                - if adjustment == Adjustment::Range {
                    0.18
                } else {
                    0.0
                },
            step_motion: None,
            frames: Vec::new(),
            inputs: Vec::new(),
            errors: TimingErrors::default(),
            cue: if pattern == Pattern::Step {
                "Wait for the footwork cue."
            } else {
                "Read the partner’s movement."
            },
        }
    }

    fn note_error(&mut self, stats: &mut Stats, miss: Miss, cue: &'static str) {
        match miss {
            Miss::Early => {
                stats.early = stats.early.saturating_add(1);
                self.errors.early = self.errors.early.saturating_add(1);
            }
            Miss::Late => {
                stats.late = stats.late.saturating_add(1);
                self.errors.late = self.errors.late.saturating_add(1);
            }
            Miss::Range => self.errors.range = self.errors.range.saturating_add(1),
            _ => {}
        }
        self.miss = Some(miss);
        self.cue = cue;
    }

    fn impact(&self, difficulty: Difficulty) -> u32 {
        let telegraph = difficulty.telegraph();
        self.idle
            + match self.adjustment {
                Adjustment::Early => telegraph - 12,
                Adjustment::Late => telegraph + 18,
                _ => telegraph,
            }
    }

    fn opening(&self, difficulty: Difficulty) -> u32 {
        self.impact(difficulty)
            + ACTIVE
            + difficulty.opening()
            + if self.adjustment == Adjustment::Late {
                18
            } else {
                0
            }
    }

    fn end(&self, difficulty: Difficulty) -> u32 {
        self.opening(difficulty) + FINISH_BUFFER
    }

    fn motion_frame(&self, stance: Stance, difficulty: Difficulty) -> Frame {
        let impact = self.impact(difficulty);
        let opening_end = self.opening(difficulty);
        let phase = if self.tick < self.idle {
            Phase::Ready
        } else if self.pattern == Pattern::Step {
            if self.step_tick.is_none() && self.tick <= opening_end - WINDUP {
                Phase::Step
            } else {
                Phase::Recover
            }
        } else if self.pattern == Pattern::Feint {
            if self.tick < impact {
                Phase::Telegraph
            } else if self.tick < impact + RECOVERY {
                Phase::Feint
            } else {
                Phase::Recover
            }
        } else if self.tick < impact - WINDUP {
            Phase::Telegraph
        } else if self.tick < impact + ACTIVE {
            Phase::Active
        } else if self.tick <= opening_end - WINDUP && self.defense.is_some() && !self.counter {
            Phase::Counter
        } else {
            Phase::Recover
        };
        let partner = self.pattern.punch().and_then(|action| {
            (self.tick >= self.idle && self.tick <= impact + RECOVERY).then(|| {
                // Extend continuously through impact so the visible glove matches the timing cue.
                let launch = impact - WINDUP;
                let progress = if self.pattern == Pattern::Feint {
                    if self.tick < impact {
                        0.12 * (self.tick - self.idle) as f32 / (impact - self.idle) as f32
                    } else {
                        0.12 * (1.0 - (self.tick - impact) as f32 / RECOVERY as f32)
                    }
                } else if self.tick < launch {
                    0.12 * (self.tick - self.idle) as f32 / (launch - self.idle) as f32
                } else if self.tick < impact {
                    0.12 + 0.38 * (self.tick - launch) as f32 / WINDUP as f32
                } else {
                    0.50 + (self.tick - impact) as f32 / RECOVERY as f32 * 0.50
                };
                Motion { action, progress }
            })
        });
        let player = self.action.and_then(|action| action.motion(self.tick));
        let (lateral, distance) = match (player, self.step_motion) {
            (Some(motion), Some(((x, z), (next_x, next_z)))) => {
                // Use continuous travel for the drawing while scoring uses the committed step.
                let t = motion.progress;
                let eased = t * t * (3.0 - 2.0 * t);
                (x + (next_x - x) * eased, z + (next_z - z) * eased)
            }
            _ => (self.lateral, self.distance),
        };
        Frame {
            stance,
            distance,
            lateral,
            player,
            partner,
            phase,
            pattern: self.pattern,
        }
    }
}

pub struct Session {
    pub stance: Stance,
    pub round: Round,
    pub difficulty: Difficulty,
    pub stats: Stats,
    pub elapsed: u32,
    pub finished: bool,
    pub last: Option<Rep>,
    pub missed: Option<Rep>,
    clean_reps: Vec<Rep>,
    recent_misses: VecDeque<Option<Miss>>,
    seed: u64,
    exchange: Exchange,
    closing: bool,
    reps: u32,
    timing: [TimingErrors; Pattern::ALL.len()],
    segment: Option<(u32, u32)>,
}

impl Session {
    pub fn new(round: Round, stance: Stance, difficulty: Difficulty, seed: u64) -> Self {
        let mut session = Self {
            round,
            stance,
            difficulty,
            seed,
            stats: Stats::default(),
            elapsed: 0,
            finished: false,
            last: None,
            missed: None,
            clean_reps: Vec::new(),
            recent_misses: VecDeque::new(),
            exchange: Exchange::new(Pattern::Jab, Move::RearSlip, 0, Adjustment::Standard),
            closing: false,
            reps: 0,
            timing: [TimingErrors::default(); Pattern::ALL.len()],
            segment: None,
        };
        session.exchange = session.next_exchange();
        session
    }

    pub fn limit(&self) -> u32 {
        match self.round {
            Round::Challenge(Stage::Footwork) => 30 * HZ,
            Round::Challenge(_) => 45 * HZ,
            _ => 0,
        }
    }

    pub fn timing_errors(&self, pattern: Pattern) -> TimingErrors {
        let completed = self.timing[pattern as usize];
        if self.exchange.pattern == pattern {
            completed.plus(self.exchange.errors)
        } else {
            completed
        }
    }

    pub fn segment_remaining(&self) -> Option<u32> {
        self.segment
            .map(|(_, end)| end.saturating_sub(self.exchange.tick))
    }

    pub fn target(&self) -> Move {
        self.exchange.target
    }
    pub fn cue(&self) -> &'static str {
        let rep = &self.exchange;
        // The display reaches the prompt frame before the next simulation update.
        if rep.pattern == Pattern::Step && rep.tick == rep.idle {
            rep.target.cue()
        } else {
            rep.cue
        }
    }

    pub fn defense_prompt(&self) -> bool {
        self.exchange.defense.is_none()
            && self.exchange.tick + WINDUP < self.exchange.impact(self.difficulty) + ACTIVE
    }

    pub fn frame(&self) -> Frame {
        self.exchange.motion_frame(self.stance, self.difficulty)
    }

    pub fn adjustment(&self) -> Adjustment {
        self.exchange.adjustment
    }

    pub fn clean_reference(&self, rep: &Rep) -> Option<&Rep> {
        self.clean_reps
            .iter()
            .find(|entry| entry.comparison_key() == rep.comparison_key())
    }

    fn next_adjustment(&self) -> Adjustment {
        // Two of the last three reps must agree before changing the next drill.
        for (miss, adjustment) in [
            (Miss::Early, Adjustment::Early),
            (Miss::Late, Adjustment::Late),
            (Miss::Range, Adjustment::Range),
        ] {
            if self
                .recent_misses
                .iter()
                .filter(|&&entry| entry == Some(miss))
                .count()
                >= 2
            {
                return adjustment;
            }
        }
        Adjustment::Standard
    }

    fn random(&mut self, limit: usize) -> usize {
        self.seed = self.seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        ((self.seed >> 32) as usize) % limit
    }

    fn next_exchange(&mut self) -> Exchange {
        let (pattern, target) = match self.round {
            Round::Drill(pattern) | Round::Adaptive(pattern) => (pattern, pattern.response()),
            Round::Retry {
                pattern, target, ..
            } => (pattern, target),
            Round::Challenge(Stage::Footwork) => {
                (Pattern::Step, FOOTWORK[self.random(FOOTWORK.len())])
            }
            Round::Challenge(stage) => {
                let patterns = [Pattern::Jab, Pattern::Hook, Pattern::Cross, Pattern::Feint];
                let pattern = patterns[self.random(if stage == Stage::Mixed { 4 } else { 3 })];
                (pattern, pattern.response())
            }
        };
        let idle = match self.round {
            Round::Retry { idle, .. } => idle.min(DRILL_IDLE),
            Round::Challenge(_) if self.reps == 0 => 50,
            Round::Challenge(_) => 18 + self.random(37) as u32,
            Round::Drill(_) | Round::Adaptive(_) => DRILL_IDLE,
        };
        let adjustment = match self.round {
            Round::Adaptive(_) => self.next_adjustment(),
            Round::Retry { adjustment, .. } => adjustment,
            _ => Adjustment::Standard,
        };
        Exchange::new(pattern, target, idle, adjustment)
    }

    pub fn input(&mut self, action: Move) {
        if self.finished || self.closing {
            return;
        }
        let rep = &mut self.exchange;
        let accepted = rep.pending.is_none()
            && rep.action.is_none_or(|current| {
                let age = rep.tick - current.start;
                age >= current.kind.duration()
                    || (rep.defense == Some(current.kind) && age >= WINDUP && action.punch())
            });
        let event = RecordedInput {
            tick: rep.tick,
            action,
            accepted,
        };
        if rep.inputs.last() != Some(&event) {
            rep.inputs.push(event);
        }
        if !accepted {
            return;
        }
        let accepted = Action {
            kind: action,
            start: rep.tick,
        };
        rep.action = Some(accepted);
        rep.pending = Some(accepted);
        let (x, z) = (rep.lateral, rep.distance);
        let destination = match action {
            Move::Forward => Some((x, (z - 0.27).max(1.12))),
            Move::Back => Some((x, (z + 0.27).min(2.55))),
            Move::LeadStep => Some(((x - 0.29).max(-0.87), z)),
            Move::RearStep => Some(((x + 0.29).min(0.87), z)),
            Move::Pivot => Some((x * 0.5, z)),
            _ => None,
        };
        rep.step_motion = destination.map(|end| ((x, z), end));
    }

    pub fn tick(&mut self) {
        if self.finished {
            return;
        }
        let limit = self.limit();
        self.elapsed = self.elapsed.saturating_add(1);
        if !self.closing {
            self.resolve();
            let frame = self.frame();
            self.exchange.frames.push(frame);
            self.exchange.tick += 1;
            let end = self
                .segment
                .map_or_else(|| self.exchange.end(self.difficulty), |(_, end)| end);
            if self.exchange.tick >= end {
                self.complete_rep();
                if matches!(self.round, Round::Retry { .. }) {
                    self.finished = true;
                } else {
                    // Use the seeded exchange's actual idle time. A rep that fits exactly
                    // may finish on the buzzer and still gets scored and recorded.
                    let upcoming = self.next_exchange();
                    if limit > 0 && self.elapsed + upcoming.end(self.difficulty) > limit {
                        self.closing = true;
                    } else {
                        self.exchange = upcoming;
                    }
                }
            }
        }
        self.finished |= limit > 0 && self.elapsed >= limit;
    }

    fn resolve(&mut self) {
        let rep = &mut self.exchange;
        let impact = rep.impact(self.difficulty);
        let opening = rep.opening(self.difficulty);
        if rep.tick == rep.idle {
            rep.cue = if rep.pattern == Pattern::Step {
                rep.target.cue()
            } else {
                "Watch the partner’s gloves and shoulders."
            };
        }
        if let Some(action) = rep.pending {
            let ready = action.start + WINDUP;
            let defense = !action.kind.punch()
                && !action.kind.footwork()
                && rep.pattern.punch().is_some()
                && rep.pattern != Pattern::Feint
                && rep.defense.is_none();
            // A valid pre-impact defense is judged at contact, so it cannot be canceled
            // into a counter before the partner's punch arrives.
            let evaluate = if defense && ready + DEFENSE_LEAD >= impact {
                ready.max(impact)
            } else {
                ready
            };
            if rep.tick >= evaluate {
                rep.pending = None;
                if let Some((_, end)) = rep.step_motion {
                    (rep.lateral, rep.distance) = end;
                }
                Self::judge(rep, &mut self.stats, action, impact, opening);
            }
        }
        if rep.tick == impact {
            // Record reach after same-tick movement has resolved. Movement during
            // recovery must not change whether the earlier punch reached the boxer.
            rep.contact_in_range = Some(Self::partner_in_range(rep));
        }
        if rep.tick == impact + ACTIVE
            && rep.defense.is_none()
            && rep.pattern.punch().is_some()
            && rep.pattern != Pattern::Feint
            && rep.miss.is_none()
        {
            // Keep the more specific timing or range diagnosis from an attempted defense.
            if rep.contact_in_range == Some(true) {
                rep.cue = "The partner’s punch got through.";
            } else {
                rep.note_error(
                    &mut self.stats,
                    Miss::Range,
                    "You stepped out of reach. Reset your distance for the drill.",
                );
            }
        }
    }

    fn judge(rep: &mut Exchange, stats: &mut Stats, action: Action, impact: u32, opening: u32) {
        let tick = rep.tick;
        let kind = action.kind;
        if rep.pattern == Pattern::Feint {
            // Movement during the idle and reset portions of a rep is unrelated to the feint.
            if kind != Move::Guard && action.start >= rep.idle && action.start < impact + RECOVERY {
                rep.miss = Some(Miss::Feint);
                rep.cue = "That was a feint. Keep your guard and wait.";
            }
            return;
        }
        if rep.pattern == Pattern::Step {
            if rep.step_tick.is_none() {
                if action.start < rep.idle {
                    rep.note_error(stats, Miss::Early, "Early step. Wait for the footwork cue.");
                } else if tick > opening {
                    rep.note_error(
                        stats,
                        Miss::Late,
                        "Late step. Move while the footwork cue is active.",
                    );
                } else if kind == rep.target {
                    rep.step_tick = Some(tick);
                    rep.miss = None;
                    stats.footwork += 1;
                    stats.score += 100;
                    rep.cue = "Clean step. Finish balanced in stance.";
                } else {
                    rep.miss = Some(Miss::Wrong);
                    rep.cue = rep.target.cue();
                }
            }
            return;
        }
        if rep.counter && !rep.reset && kind == Move::Guard && tick <= opening + 42 {
            rep.reset = true;
            rep.events.guard = Some(tick);
            stats.recovery += 1;
            stats.score += 25;
            rep.cue = "Clean rep. Back in guard.";
        } else if !rep.counter && kind.punch() {
            if tick < impact + ACTIVE {
                rep.note_error(
                    stats,
                    Miss::Early,
                    "The counter came before the attack cleared.",
                );
            } else if tick > opening {
                rep.note_error(
                    stats,
                    Miss::Late,
                    "Your counter came after the opening closed.",
                );
            } else if rep.defense.is_none() || !counter_matches(rep.pattern, kind) {
                rep.miss = Some(Miss::Wrong);
                rep.cue = if rep.defense.is_none() {
                    "Defend the incoming punch before returning."
                } else {
                    "Use the return shown in the drill."
                };
            } else if rep.distance.hypot(rep.lateral) > kind.reach() {
                rep.note_error(
                    stats,
                    Miss::Range,
                    "The counter fell short. Check your distance.",
                );
            } else {
                rep.counter = true;
                rep.events.counter = Some(tick);
                rep.miss = None;
                stats.counters += 1;
                stats.score += 150;
                rep.cue = "Counter landed. Return to high guard.";
            }
        } else if rep.defense.is_none() && !kind.footwork() {
            if tick + DEFENSE_LEAD < impact {
                rep.note_error(
                    stats,
                    Miss::Early,
                    "Early defense. Wait for the glove to come forward.",
                );
            } else if tick >= impact + ACTIVE {
                rep.note_error(
                    stats,
                    Miss::Late,
                    "Late defense. Move as the punch comes forward.",
                );
            } else if !rep
                .contact_in_range
                .unwrap_or_else(|| Self::partner_in_range(rep))
            {
                rep.note_error(
                    stats,
                    Miss::Range,
                    "You were outside the punch’s reach. Reset your distance for the drill.",
                );
            } else if !defense_matches(rep.pattern, kind) || rep.lateral.abs() > 0.64 {
                rep.miss = Some(Miss::Wrong);
                rep.cue = "That movement missed the drill’s defensive line.";
            } else {
                stats.defenses += 1;
                stats.score += 100;
                rep.defense = Some(kind);
                rep.events.defense = Some(tick);
                rep.miss = None;
                rep.cue = "Clean defense. Look for the opening.";
            }
        }
    }

    fn partner_in_range(rep: &Exchange) -> bool {
        rep.pattern
            .punch()
            .is_some_and(|punch| rep.distance.hypot(rep.lateral) <= punch.reach())
    }

    fn complete_rep(&mut self) {
        let rep = &mut self.exchange;
        let defense_only = matches!(
            self.round,
            Round::Challenge(Stage::Defense)
                | Round::Retry {
                    defense_only: true,
                    ..
                }
        );
        let clean = if let Some((start, _)) = self.segment {
            if rep.pattern == Pattern::Feint {
                let reveal = rep.impact(self.difficulty);
                start <= reveal && rep.tick > reveal && rep.miss.is_none()
            } else {
                self.stats.score > 0 && rep.miss.is_none()
            }
        } else {
            match rep.pattern {
                Pattern::Step => rep.step_tick.is_some(),
                Pattern::Feint => rep.miss.is_none(),
                _ => rep.defense.is_some() && (defense_only || rep.counter),
            }
        };
        let cue = if self.segment.is_some() {
            if clean && rep.pattern == Pattern::Feint {
                "Good read. You held your guard."
            } else if self.stats.score == 0 && rep.miss.is_none() {
                "Segment complete. No action scored inside this selection."
            } else {
                rep.cue
            }
        } else if clean {
            self.stats.streak += 1;
            self.stats.best_streak = self.stats.best_streak.max(self.stats.streak);
            if rep.pattern == Pattern::Feint {
                "Good read. You held your guard."
            } else {
                rep.cue
            }
        } else {
            self.stats.streak = 0;
            let miss = rep.miss.unwrap_or(Miss::NoInput);
            if miss == Miss::NoInput {
                if rep.defense.is_some() {
                    "Clean defense. Try a counter during the opening."
                } else if rep.pattern == Pattern::Step {
                    "Follow the footwork cue while the prompt is active."
                } else {
                    "Watch the replay to see when the punch came forward."
                }
            } else {
                rep.cue
            }
        };
        if matches!(self.round, Round::Adaptive(_)) {
            if self.recent_misses.len() == 3 {
                self.recent_misses.pop_front();
            }
            self.recent_misses
                .push_back(if clean { None } else { rep.miss });
        }
        rep.events.contact = if rep.pattern == Pattern::Step {
            rep.idle
        } else {
            rep.impact(self.difficulty)
        };
        let row = &mut self.timing[rep.pattern as usize];
        *row = row.plus(std::mem::take(&mut rep.errors));
        let recording = Rep {
            inputs: std::mem::take(&mut rep.inputs).into(),
            // Live review and the missed-rep slot can share the same immutable recording.
            frames: std::mem::take(&mut rep.frames).into(),
            cue,
            clean,
            events: rep.events,
            step_tick: rep.step_tick,
            difficulty: self.difficulty,
            pattern: rep.pattern,
            target: rep.target,
            retry: Round::Retry {
                pattern: rep.pattern,
                target: rep.target,
                idle: rep.idle,
                defense_only,
                adjustment: rep.adjustment,
            },
        };
        if recording.clean {
            if let Some(previous) = self
                .clean_reps
                .iter_mut()
                .find(|entry| entry.comparison_key() == recording.comparison_key())
            {
                *previous = recording.clone();
            } else {
                self.clean_reps.push(recording.clone());
            }
        } else {
            self.missed = Some(recording.clone());
        }
        self.last = Some(recording);
        self.reps = self.reps.saturating_add(1);
    }

    pub fn goal(&self) -> (u32, u32, &'static str) {
        let Round::Challenge(stage) = self.round else {
            return (self.stats.counters, 1, "Defend, counter, return to guard");
        };
        let achieved = match stage {
            Stage::Footwork => self.stats.footwork,
            Stage::Defense => self.stats.defenses,
            Stage::Counters => self.stats.counters,
            Stage::Mixed => self.stats.best_streak,
        };
        let (target, name) = stage.goal();
        (achieved, target, name)
    }

    pub fn medal(&self) -> u8 {
        let (achieved, target, _) = self.goal();
        if achieved >= target + 2 {
            3
        } else if achieved >= target {
            2
        } else if achieved > 0 {
            1
        } else {
            0
        }
    }

    pub fn winding_down(&self) -> bool {
        self.closing && self.exchange.frames.is_empty()
    }
}

fn defense_matches(pattern: Pattern, action: Move) -> bool {
    action == pattern.response()
        || (pattern == Pattern::Jab && action == Move::LeadSlip)
        || (pattern == Pattern::Hook && action == Move::Bob)
}

fn counter_matches(pattern: Pattern, action: Move) -> bool {
    match pattern {
        Pattern::Jab | Pattern::Cross => matches!(action, Move::Jab | Move::Cross),
        Pattern::Hook => matches!(action, Move::LeadHook | Move::RearHook),
        _ => false,
    }
}

pub fn lesson_frame(stance: Stance, lesson: usize, tick: u32) -> Option<Frame> {
    let tick = tick.min(LESSON_TICKS - 1);
    let (primary, combination) = if let Some(&action) = MOVES.get(lesson) {
        (action, None)
    } else {
        let pattern = *DRILLS.get(lesson - MOVES.len())?;
        (pattern.response(), Some(pattern))
    };
    let pattern = combination.unwrap_or(Pattern::Jab);
    let motion = |kind, start| Action { kind, start }.motion(tick);
    let (player, phase) = if let Some(counter) = combination.and_then(Pattern::counter) {
        let defense_start = 56;
        let counter_start = defense_start + primary.duration().max(34);
        let reset_start = counter_start + counter.duration();
        let player = motion(primary, defense_start)
            .or_else(|| motion(counter, counter_start))
            .or_else(|| motion(Move::Guard, reset_start));
        let phase = if tick < 50 {
            Phase::Ready
        } else if tick < defense_start {
            Phase::Telegraph
        } else if tick < counter_start {
            Phase::Active
        } else if tick < reset_start {
            Phase::Counter
        } else {
            Phase::Recover
        };
        (player, phase)
    } else {
        // Solo techniques have no opponent or counter phase.
        let player = motion(primary, 48);
        let phase = if tick < 48 {
            Phase::Ready
        } else if player.is_some() && primary.footwork() {
            Phase::Step
        } else if player.is_some() {
            Phase::Demonstrate
        } else {
            Phase::Recover
        };
        (player, phase)
    };
    Some(Frame {
        stance,
        distance: pattern.target_distance(),
        lateral: 0.0,
        player,
        partner: combination
            .and_then(Pattern::punch)
            .and_then(|action| motion(action, 50)),
        pattern,
        phase,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drill() -> Session {
        Session::new(
            Round::Drill(Pattern::Jab),
            Stance::Orthodox,
            Difficulty::Rookie,
            9,
        )
    }

    fn until(session: &mut Session, tick: u32) {
        while session.elapsed < tick {
            session.tick();
        }
    }

    #[test]
    fn awards_one_defense_counter_and_reset_per_rep() {
        let mut session = drill();
        until(&mut session, 128);
        session.input(Move::RearSlip);
        until(&mut session, 153);
        session.input(Move::Cross);
        until(&mut session, 184);
        session.input(Move::Guard);
        session.input(Move::Guard);
        until(&mut session, 289);
        assert_eq!(session.stats.score, 275);
        assert_eq!(session.stats.defenses, 1);
        assert_eq!(session.stats.counters, 1);
        assert_eq!(session.stats.recovery, 1);
        assert!(session.last.as_ref().unwrap().clean);
    }

    #[test]
    fn early_and_late_inputs_have_distinct_feedback() {
        for (tick, early, late) in [(75, 1, 0), (155, 0, 1)] {
            let mut session = drill();
            until(&mut session, tick);
            session.input(Move::RearSlip);
            until(&mut session, 289);
            assert_eq!((session.stats.early, session.stats.late), (early, late));
            assert_eq!(session.stats.score, 0);
        }
    }

    #[test]
    fn corrected_rep_keeps_its_early_attempt_in_the_round_breakdown() {
        let mut session = drill();
        until(&mut session, 75);
        session.input(Move::RearSlip);
        until(&mut session, 128);
        session.input(Move::RearSlip);
        until(&mut session, 153);
        session.input(Move::Cross);
        until(&mut session, 289);
        assert_eq!(session.stats.early, 1);
        assert!(session.last.as_ref().unwrap().clean);
    }

    #[test]
    fn late_counter_does_not_score() {
        let mut session = drill();
        until(&mut session, 128);
        session.input(Move::RearSlip);
        until(&mut session, 230);
        session.input(Move::Cross);
        until(&mut session, 289);
        assert_eq!(
            (
                session.stats.defenses,
                session.stats.counters,
                session.stats.late
            ),
            (1, 0, 1)
        );
    }

    #[test]
    fn deterministic_recordings_are_equal_for_same_inputs() {
        let mut first = drill();
        let mut second = drill();
        for tick in 0..290 {
            if tick == 128 {
                first.input(Move::RearSlip);
                second.input(Move::RearSlip);
            }
            first.tick();
            second.tick();
        }
        assert_eq!(first.last.unwrap().frames, second.last.unwrap().frames);
    }

    #[test]
    fn challenge_uses_seed_and_stops_at_round_limit() {
        let run = |seed| {
            let mut session = Session::new(
                Round::Challenge(Stage::Footwork),
                Stance::Southpaw,
                Difficulty::Club,
                seed,
            );
            let mut sequence = Vec::new();
            while !session.finished {
                if session.exchange.tick == session.exchange.idle && !session.winding_down() {
                    let target = session.target();
                    sequence.push(target);
                    session.input(target);
                }
                session.tick();
            }
            assert_eq!(session.elapsed, 30 * HZ);
            assert!(session.stats.footwork >= 5);
            assert!(session.medal() >= 2);
            sequence
        };
        assert_eq!(run(10), run(10));
        assert_ne!(run(10), run(11));
    }
    #[test]
    fn defense_is_confirmed_at_impact_and_cannot_be_canceled_early() {
        let mut session = drill();
        let impact = session.exchange.impact(session.difficulty);
        until(&mut session, impact - 20);
        session.input(Move::RearSlip);
        until(&mut session, impact - 3);
        session.input(Move::Cross);
        assert_eq!(session.stats.defenses, 0);
        assert_eq!(session.frame().player.unwrap().action, Move::RearSlip);
        until(&mut session, impact + 1);
        assert_eq!(session.stats.defenses, 1);
    }

    #[test]
    fn stepping_out_of_reach_is_not_scored_as_a_slip() {
        let mut session = drill();
        session.input(Move::Back);
        until(&mut session, 32);
        session.input(Move::Back);
        until(&mut session, 128);
        session.input(Move::RearSlip);
        until(&mut session, 289);
        assert_eq!(session.stats.defenses, 0);
        assert!(session.last.unwrap().cue.contains("outside"));
    }

    #[test]
    fn steps_before_and_after_the_visible_prompt_are_timing_errors() {
        let mut session = Session::new(
            Round::Challenge(Stage::Footwork),
            Stance::Orthodox,
            Difficulty::Rookie,
            9,
        );
        let target = session.target();
        let idle = session.exchange.idle;
        let opening = session.exchange.opening(session.difficulty);
        until(&mut session, idle - 1);
        assert_eq!(session.frame().phase, Phase::Ready);
        session.input(target);
        until(&mut session, idle + 20);
        assert_eq!(session.frame().phase, Phase::Step);
        assert_eq!(session.stats.early, 1);
        until(&mut session, opening - WINDUP + 1);
        assert_eq!(session.frame().phase, Phase::Recover);
        session.input(target);
        until(&mut session, opening + 2);
        assert_eq!((session.stats.footwork, session.stats.late), (0, 1));
    }

    #[test]
    fn a_rep_can_finish_on_the_buzzer() {
        let mut session = Session::new(
            Round::Challenge(Stage::Footwork),
            Stance::Orthodox,
            Difficulty::Rookie,
            9,
        );
        session.elapsed = session.limit() - session.exchange.end(session.difficulty);
        session.exchange.tick = session.exchange.idle;
        session.elapsed += session.exchange.idle;
        session.input(session.target());
        while !session.finished {
            session.tick();
        }
        assert_eq!(session.elapsed, session.limit());
        assert_eq!(session.stats.footwork, 1);
        assert!(session.last.unwrap().clean);
    }

    #[test]
    fn feint_ignores_idle_movement_but_scores_a_reaction_during_the_fake() {
        let retry = Round::Retry {
            pattern: Pattern::Feint,
            target: Move::Guard,
            idle: 64,
            defense_only: false,
            adjustment: Adjustment::Standard,
        };
        let mut early = Session::new(retry, Stance::Orthodox, Difficulty::Rookie, 1);
        early.input(Move::Forward);
        until(&mut early, 289);
        assert!(early.last.unwrap().clean);
        let mut reaction = Session::new(retry, Stance::Orthodox, Difficulty::Rookie, 1);
        until(&mut reaction, 90);
        reaction.input(Move::Forward);
        until(&mut reaction, 289);
        assert!(!reaction.last.unwrap().clean);
    }

    #[test]
    fn lessons_keep_their_pose_and_phase_in_sync() {
        assert!(lesson_frame(Stance::Orthodox, usize::MAX, 0).is_none());
        let frame = lesson_frame(Stance::Orthodox, 0, 100).unwrap();
        assert_eq!(frame.phase, Phase::Recover);
        assert!(frame.partner.is_none());
        let frame = lesson_frame(Stance::Orthodox, MOVES.len() + 1, 128).unwrap();
        assert_eq!(frame.player.unwrap().action, Move::LeadHook);
        assert_eq!(frame.phase, Phase::Counter);
        let frame = lesson_frame(Stance::Orthodox, MOVES.len() + 1, 130).unwrap();
        assert_eq!(frame.player.unwrap().action, Move::Guard);
        assert_eq!(frame.phase, Phase::Recover);
    }
    #[test]
    fn footwork_animation_interpolates_through_scoring_tick() {
        let mut session = drill();
        let start = session.frame().distance;
        session.input(Move::Forward);
        assert_eq!(session.frame().distance, start);
        until(&mut session, WINDUP);
        let first = session.frame().distance;
        session.tick();
        let second = session.frame().distance;
        assert!(second < first && first - second < 0.025);
        until(&mut session, Move::Forward.duration());
        assert!((session.frame().distance - (start - 0.27)).abs() < 0.001);
    }
    #[test]
    fn every_drill_accepts_the_displayed_sequence_in_both_stances() {
        for pattern in DRILLS {
            for difficulty in Difficulty::ALL {
                for stance in [Stance::Orthodox, Stance::Southpaw] {
                    let mut session = Session::new(Round::Drill(pattern), stance, difficulty, 1);
                    let impact = session.exchange.impact(difficulty);
                    until(&mut session, impact - WINDUP);
                    session.input(pattern.response());
                    until(&mut session, impact + ACTIVE);
                    let counter = pattern.counter().unwrap();
                    session.input(counter);
                    until(&mut session, impact + ACTIVE + counter.duration());
                    session.input(Move::Guard);
                    let end = session.exchange.end(difficulty);
                    until(&mut session, end);
                    assert_eq!(
                        session.stats.score, 275,
                        "{pattern:?} {difficulty:?} {stance:?}"
                    );
                }
            }
        }
    }
    #[test]
    fn adaptive_drills_adjust_for_each_repeated_miss_and_then_reset() {
        for expected in [Adjustment::Early, Adjustment::Late, Adjustment::Range] {
            let mut session = Session::new(
                Round::Adaptive(Pattern::Jab),
                Stance::Orthodox,
                Difficulty::Rookie,
                7,
            );
            for rep_index in 0..2 {
                let start = session.elapsed;
                let impact = session.exchange.impact(session.difficulty);
                let end = session.exchange.end(session.difficulty);
                let action_tick = match expected {
                    Adjustment::Early => 10,
                    Adjustment::Late => impact + ACTIVE,
                    Adjustment::Range => {
                        session.input(Move::Back);
                        until(&mut session, start + 32);
                        session.input(Move::Back);
                        impact - WINDUP
                    }
                    _ => unreachable!(),
                };
                until(&mut session, start + action_tick);
                session.input(Move::RearSlip);
                until(&mut session, start + end);
                assert_eq!(
                    session.adjustment(),
                    if rep_index == 0 {
                        Adjustment::Standard
                    } else {
                        expected
                    }
                );
            }

            let start = session.elapsed;
            let distance = session.frame().distance;
            let impact = session.exchange.impact(session.difficulty);
            let end = session.exchange.end(session.difficulty);
            match expected {
                Adjustment::Early => assert_eq!(impact, 130),
                Adjustment::Late => assert_eq!(impact, 160),
                Adjustment::Range => assert!(distance < Pattern::Jab.target_distance()),
                _ => unreachable!(),
            }
            // Repeat the successful example twice so two old misses do not remain in the sample.
            for _ in 0..2 {
                let rep_start = session.elapsed;
                until(&mut session, rep_start + impact - WINDUP);
                session.input(Move::RearSlip);
                until(&mut session, rep_start + impact + ACTIVE);
                session.input(Move::Cross);
                until(&mut session, rep_start + end);
            }
            assert_eq!(session.stats.counters, 2);
            assert!(session.elapsed > start);
            assert_eq!(session.adjustment(), Adjustment::Standard);
        }
    }

    #[test]
    fn challenge_timing_does_not_adapt() {
        let mut session = Session::new(
            Round::Challenge(Stage::Mixed),
            Stance::Orthodox,
            Difficulty::Rookie,
            20,
        );
        session.recent_misses.extend([Some(Miss::Late); 3]);
        session.exchange = session.next_exchange();
        assert_eq!(session.adjustment(), Adjustment::Standard);
    }

    #[test]
    fn reference_uses_the_recorded_timing_and_marks_scored_events() {
        let mut missed = Session::new(
            Round::Retry {
                pattern: Pattern::Hook,
                target: Move::Weave,
                idle: 31,
                defense_only: false,
                adjustment: Adjustment::Late,
            },
            Stance::Southpaw,
            Difficulty::Pro,
            0,
        );
        while !missed.finished {
            missed.tick();
        }
        let rep = missed.last.unwrap();
        let ghost = rep.recorded_reference().unwrap();
        assert!(!rep.clean && ghost.clean);
        assert_eq!(rep.events.contact, ghost.events.contact);
        assert_eq!(rep.frames.len(), ghost.frames.len());
        assert_eq!(ghost.events.defense, Some(rep.events.contact));
        assert!(ghost.events.counter.unwrap() < ghost.events.guard.unwrap());
        assert_eq!(ghost.frames[0].stance, Stance::Southpaw);
        assert_eq!(
            rep.aligned_tick(&ghost, rep.events.contact as usize),
            Some(ghost.events.contact as usize)
        );
    }

    #[test]
    fn player_ghost_matches_pattern_and_aligns_different_windups() {
        let mut session = drill();
        until(&mut session, 128);
        session.input(Move::RearSlip);
        until(&mut session, 153);
        session.input(Move::Cross);
        until(&mut session, 289);
        let mut missed = Session::new(
            Round::Retry {
                pattern: Pattern::Jab,
                target: Move::RearSlip,
                idle: 31,
                defense_only: false,
                adjustment: Adjustment::Early,
            },
            Stance::Orthodox,
            Difficulty::Rookie,
            0,
        );
        while !missed.finished {
            missed.tick();
        }
        let rep = missed.last.unwrap();
        let ghost = session.clean_reference(&rep).unwrap();
        assert_ne!(rep.events.contact, ghost.events.contact);
        assert_eq!(
            rep.aligned_tick(ghost, rep.events.contact as usize),
            Some(ghost.events.contact as usize)
        );
        assert_eq!(ghost.aligned_tick(&rep, 0), None);
    }
    #[test]
    fn footwork_prompt_matches_the_scoring_window_and_records_the_step() {
        let mut session = Session::new(
            Round::Challenge(Stage::Footwork),
            Stance::Orthodox,
            Difficulty::Rookie,
            14,
        );
        let cue = session.exchange.idle;
        let end = session.exchange.end(session.difficulty);
        until(&mut session, cue);
        assert_eq!(session.frame().phase, Phase::Step);
        assert_eq!(session.cue(), session.target().cue());

        session.input(session.target());
        until(&mut session, cue + WINDUP + 1);
        assert_eq!(session.frame().phase, Phase::Recover);
        assert_eq!(session.cue(), "Clean step. Finish balanced in stance.");
        until(&mut session, end);
        let rep = session.last.unwrap();
        assert_eq!(
            rep.timeline_ticks(),
            [
                Some(cue as usize),
                Some((cue + WINDUP) as usize),
                None,
                None
            ]
        );
    }

    #[test]
    fn replay_does_not_align_a_ghost_event_beyond_the_slider() {
        let mut missed = drill();
        until(&mut missed, 289);
        let rep = missed.last.unwrap();
        let mut session = Session::new(
            Round::Retry {
                pattern: Pattern::Jab,
                target: Move::RearSlip,
                idle: DRILL_IDLE,
                defense_only: false,
                adjustment: Adjustment::Late,
            },
            Stance::Orthodox,
            Difficulty::Rookie,
            0,
        );
        let impact = session.exchange.impact(session.difficulty);
        let opening = session.exchange.opening(session.difficulty);
        let end = session.exchange.end(session.difficulty);
        until(&mut session, impact - WINDUP);
        session.input(Move::RearSlip);
        until(&mut session, impact + ACTIVE);
        session.input(Move::Cross);
        // The extended opening permits a guard reset past the end of the shorter replay.
        until(&mut session, opening + 42 - WINDUP);
        session.input(Move::Guard);
        until(&mut session, end);
        let mut ghost = session.last.unwrap();
        let guard = ghost.events.guard.unwrap() as usize;
        assert_eq!(ghost.aligned_tick(&rep, guard), None);
        assert_eq!(rep.aligned_tick(&ghost, rep.frames.len()), None);
        ghost.target = Move::LeadSlip;
        assert_eq!(rep.aligned_tick(&ghost, rep.events.contact as usize), None);
    }

    #[test]
    fn moving_in_after_contact_does_not_turn_a_short_punch_into_a_hit() {
        let mut session = drill();
        session.input(Move::Back);
        until(&mut session, 32);
        session.input(Move::RearStep);
        let impact = session.exchange.impact(session.difficulty);
        until(&mut session, impact - 4);
        session.input(Move::Forward);
        until(&mut session, impact + ACTIVE + 1);
        assert!(Session::partner_in_range(&session.exchange));
        assert_eq!(session.exchange.contact_in_range, Some(false));
        assert!(session.cue().contains("out of reach"));
    }
}
