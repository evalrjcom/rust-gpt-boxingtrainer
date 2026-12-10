use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Stance {
    #[default]
    Orthodox,
    Southpaw,
}

impl Stance {
    pub fn mirror(self) -> f32 {
        match self {
            Self::Orthodox => 1.0,
            Self::Southpaw => -1.0,
        }
    }

    pub fn lead_side(self) -> &'static str {
        match self {
            Self::Orthodox => "left",
            Self::Southpaw => "right",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Move {
    Jab,
    Cross,
    LeadHook,
    RearHook,
    LeadUppercut,
    RearUppercut,
    Forward,
    Back,
    LeadStep,
    RearStep,
    Pivot,
    Guard,
    LeadSlip,
    RearSlip,
    Bob,
    Weave,
}

pub const MOVES: [Move; 16] = [
    Move::Jab,
    Move::Cross,
    Move::LeadHook,
    Move::RearHook,
    Move::LeadUppercut,
    Move::RearUppercut,
    Move::Forward,
    Move::Back,
    Move::LeadStep,
    Move::RearStep,
    Move::Pivot,
    Move::Guard,
    Move::LeadSlip,
    Move::RearSlip,
    Move::Bob,
    Move::Weave,
];

impl Move {
    pub fn name(self) -> &'static str {
        use Move::*;
        match self {
            Jab => "Jab",
            Cross => "Cross",
            LeadHook => "Lead hook",
            RearHook => "Rear hook",
            LeadUppercut => "Lead uppercut",
            RearUppercut => "Rear uppercut",
            Forward => "Step forward",
            Back => "Step back",
            LeadStep => "Step lead side",
            RearStep => "Step rear side",
            Pivot => "Pivot",
            Guard => "High guard",
            LeadSlip => "Lead-side slip",
            RearSlip => "Rear-side slip",
            Bob => "Bob",
            Weave => "Weave",
        }
    }

    pub fn cue(self) -> &'static str {
        use Move::*;
        match self {
            Jab => "Extend the lead glove and bring it straight back to guard.",
            Cross => "Turn the rear hip and let the rear heel turn with it.",
            LeadHook => "Turn the lead hip as the bent lead arm moves across.",
            RearHook => "Rotate through the rear hip and bring the glove back to guard.",
            LeadUppercut => "Bend the knees slightly and let the lead glove rise close to you.",
            RearUppercut => "Let the rear hip and knees drive the glove upward.",
            Forward => "Move the lead foot first, then bring the rear foot along.",
            Back => "Move the rear foot first and recover your stance width.",
            LeadStep => "Step with the lead-side foot and keep your feet apart.",
            RearStep => "Step with the rear-side foot and keep your feet apart.",
            Pivot => "Turn around the lead foot while the rear foot arcs around it.",
            Guard => "Bring both gloves up and keep the elbows close.",
            LeadSlip => "Shift your head toward the lead side with a small knee bend.",
            RearSlip => "Shift your head toward the rear side and stay balanced.",
            Bob => "Lower your head by bending both knees, then rise back to stance.",
            Weave => "Bend your knees and trace a shallow U with your head.",
        }
    }

    pub fn punch(self) -> bool {
        MOVES[..6].contains(&self)
    }

    pub fn footwork(self) -> bool {
        MOVES[6..11].contains(&self)
    }

    pub fn lead_hand(self) -> bool {
        matches!(self, Self::Jab | Self::LeadHook | Self::LeadUppercut)
    }

    pub fn duration(self) -> u32 {
        match self {
            Self::Jab => 25,
            Self::Cross => 31,
            Self::LeadHook | Self::RearHook | Self::LeadUppercut | Self::RearUppercut => 33,
            Self::Weave => 40,
            Self::Guard => 38,
            _ => 30,
        }
    }

    pub fn reach(self) -> f32 {
        match self {
            Self::Jab | Self::Cross => 2.0,
            Self::LeadHook | Self::RearHook => 1.64,
            _ => 1.49,
        }
    }
}

pub const DRILL_NAMES: [&str; 3] = ["Slip & straight", "Weave & hook", "Block & return"];
/// A stage is also its index in the existing profile's score and medal arrays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Footwork = 0,
    Defense = 1,
    Counters = 2,
    Mixed = 3,
}

impl Stage {
    pub const ALL: [Self; 4] = [Self::Footwork, Self::Defense, Self::Counters, Self::Mixed];

    pub fn name(self) -> &'static str {
        match self {
            Self::Footwork => "Footwork",
            Self::Defense => "Defense",
            Self::Counters => "Counters",
            Self::Mixed => "Mixed round",
        }
    }

    pub fn goal(self) -> (u32, &'static str) {
        match self {
            Self::Footwork => (5, "Complete five called steps"),
            Self::Defense => (5, "Make five clean defenses"),
            Self::Counters => (5, "Land five counters"),
            Self::Mixed => (3, "Link three clean reps"),
        }
    }
}
