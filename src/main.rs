#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod arena;

use arena::{ACCENT, AQUA, BG, EDGE, INK, MUTED, PANEL, color, label, rect};
use boxingtrainer::{
    lesson::{DRILL_NAMES, MOVES, Move, Stage, Stance},
    profile::{DEFAULT_KEYS, Profile},
    sim::{
        Camera, DRILLS, Difficulty, HZ, LESSON_TICKS, Phase, Rep, Round, Session, Stats,
        lesson_frame,
    },
};
use fltk::{
    app,
    button::Button,
    dialog,
    enums::{Align, Event, Font, FrameType, Key, Shortcut},
    frame::Frame,
    menu::Choice,
    prelude::*,
    valuator::HorNiceSlider,
    window::DoubleWindow,
};
use std::{cell::RefCell, collections::HashSet, path::PathBuf, rc::Rc, time::Instant};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Learn,
    Drill,
    Challenge,
}

impl Mode {
    const ALL: [Self; 3] = [Self::Learn, Self::Drill, Self::Challenge];
    fn name(self) -> &'static str {
        match self {
            Self::Learn => "Learn",
            Self::Drill => "Drill",
            Self::Challenge => "Challenge",
        }
    }
}

#[derive(Clone, Copy)]
enum Message {
    Mode(Mode),
    Camera(Camera),
    Select(usize),
    Speed(usize),
    Difficulty(usize),
    Play,
    Step,
    Restart,
    Seek(usize),
    Loop,
    Overlay(usize),
    Stance,
    Motion,
    Replay(bool),
    Adaptive,
    Ghost,
    Retry,
    Action(Move),
    Bindings,
}

struct Ghost {
    rep: Rep,
    player_recording: bool,
}

struct Replay {
    rep: Rep,
    cursor: usize,
    previous_camera: Camera,
    ghost: Option<Ghost>,
}

impl Replay {
    fn ghost_frame(&self) -> Option<boxingtrainer::sim::Frame> {
        let ghost = self.ghost.as_ref()?;
        let tick = self.rep.aligned_tick(&ghost.rep, self.cursor)?;
        ghost.rep.frames.get(tick).copied()
    }
}

struct Studio {
    profile: Profile,
    path: PathBuf,
    mode: Mode,
    lesson: usize,
    drill: usize,
    stage: Stage,
    camera: Camera,
    difficulty: Difficulty,
    playing: bool,
    cursor: u32,
    replay: Option<Replay>,
    session: Option<Session>,
    suspended: Option<(Session, Camera)>,
    editing_bindings: bool,
    accumulator: f64,
    seed: u64,
    save_error: Option<String>,
}

impl Studio {
    fn new() -> Self {
        let path = Profile::location();
        let (profile, save_error) = match Profile::load(&path) {
            Ok(profile) => (profile, None),
            Err(error) => (
                Profile::default(),
                Some(format!("Profile could not be read: {error}")),
            ),
        };
        Self::with_profile(path, profile, save_error)
    }

    fn with_profile(path: PathBuf, profile: Profile, save_error: Option<String>) -> Self {
        let difficulty = Difficulty::ALL[profile.difficulty];
        Self {
            profile,
            path,
            mode: Mode::Learn,
            lesson: MOVES.len(),
            drill: 0,
            stage: Stage::Footwork,
            camera: Camera::Stance,
            difficulty,
            playing: false,
            cursor: 0,
            replay: None,
            session: None,
            suspended: None,
            editing_bindings: false,
            accumulator: 0.0,
            seed: 419_227,
            save_error,
        }
    }

    fn save(&mut self) {
        self.save_error = self
            .profile
            .save(&self.path)
            .err()
            .map(|error| format!("Profile could not be saved: {error}"));
    }

    fn reset(&mut self) {
        self.session = None;
        self.suspended = None;
        self.replay = None;
        self.playing = false;
        self.cursor = 0;
        self.accumulator = 0.0;
    }

    fn start(&mut self, round: Round) {
        self.replay = None;
        self.session = Some(Session::new(
            round,
            self.profile.stance,
            self.difficulty,
            self.seed,
        ));
        self.playing = true;
        self.accumulator = 0.0;
    }

    fn control(&mut self, msg: Message) {
        match msg {
            Message::Mode(mode) if mode != self.mode => {
                self.mode = mode;
                self.reset();
                self.camera = if mode == Mode::Learn {
                    Camera::Stance
                } else {
                    Camera::First
                };
            }
            Message::Camera(camera) => self.camera = camera,
            Message::Select(index) => {
                let changed = match self.mode {
                    Mode::Learn => {
                        if index >= DRILL_NAMES.len() + MOVES.len() {
                            return;
                        }
                        let lesson = if index < DRILL_NAMES.len() {
                            MOVES.len() + index
                        } else {
                            index - DRILL_NAMES.len()
                        };
                        std::mem::replace(&mut self.lesson, lesson) != lesson
                    }
                    Mode::Drill if index < DRILLS.len() => {
                        std::mem::replace(&mut self.drill, index) != index
                    }
                    Mode::Challenge => {
                        let Some(&stage) = Stage::ALL.get(index) else {
                            return;
                        };
                        std::mem::replace(&mut self.stage, stage) != stage
                    }
                    _ => false,
                };
                if changed {
                    self.reset();
                }
            }
            Message::Speed(speed) if speed < 3 => {
                self.profile.speed = speed;
                self.save();
            }
            Message::Difficulty(index) => {
                if let Some(&difficulty) = Difficulty::ALL.get(index) {
                    self.difficulty = difficulty;
                    self.profile.difficulty = index;
                    self.save();
                    if self.session.is_some() {
                        self.reset();
                    }
                }
            }
            Message::Play => {
                if self.replay.is_some() || self.mode == Mode::Learn {
                    if !self.playing {
                        if let Some(replay) = &mut self.replay {
                            if replay.cursor + 1 == replay.rep.frames.len() {
                                replay.cursor = 0;
                            }
                        } else if self.cursor >= LESSON_TICKS - 1 {
                            self.cursor = 0;
                        }
                    }
                    self.playing = !self.playing;
                } else if self.session.as_ref().is_some_and(|round| !round.finished) {
                    self.playing = !self.playing;
                } else {
                    let round = self
                        .session
                        .as_ref()
                        .map(|session| session.round)
                        .unwrap_or_else(|| {
                            if self.mode == Mode::Drill && self.profile.adaptive {
                                Round::Adaptive(DRILLS[self.drill])
                            } else if self.mode == Mode::Drill {
                                Round::Drill(DRILLS[self.drill])
                            } else {
                                Round::Challenge(self.stage)
                            }
                        });
                    self.start(round);
                }
            }
            Message::Step => {
                self.playing = false;
                if self.mode == Mode::Learn || self.replay.is_some() {
                    self.tick();
                }
            }
            Message::Restart => {
                if let Some(replay) = self.replay.take() {
                    self.camera = replay.previous_camera;
                    self.playing = false;
                } else if let Some((round, camera)) = self.suspended.take() {
                    self.session = Some(round);
                    self.camera = camera;
                    self.playing = false;
                    self.accumulator = 0.0;
                } else {
                    self.reset();
                }
            }
            Message::Seek(tick) => {
                self.playing = false;
                if let Some(replay) = &mut self.replay {
                    replay.cursor = tick.min(replay.rep.frames.len() - 1);
                } else if self.mode == Mode::Learn {
                    self.cursor = tick.min((LESSON_TICKS - 1) as usize) as u32;
                }
            }
            Message::Loop => {
                self.profile.looping = !self.profile.looping;
                self.save();
            }
            Message::Overlay(index) => {
                let value = match index {
                    0 => &mut self.profile.guides.feet,
                    1 => &mut self.profile.guides.head,
                    2 => &mut self.profile.guides.punch,
                    _ => &mut self.profile.guides.guard,
                };
                *value = !*value;
                self.save();
            }
            Message::Stance => {
                self.profile.stance = match self.profile.stance {
                    Stance::Orthodox => Stance::Southpaw,
                    Stance::Southpaw => Stance::Orthodox,
                };
                self.reset();
                self.save();
            }
            Message::Motion => {
                self.profile.reduced_motion = !self.profile.reduced_motion;
                self.save();
            }
            Message::Adaptive if self.mode == Mode::Drill && self.session.is_none() => {
                self.profile.adaptive = !self.profile.adaptive;
                self.save();
            }
            Message::Ghost if self.replay.is_some() => {
                self.profile.ghost = !self.profile.ghost;
                self.save();
            }
            Message::Replay(missed) => {
                if let Some(session) = &self.session
                    && let Some(rep) = if missed {
                        &session.missed
                    } else {
                        &session.last
                    }
                {
                    let ghost = if rep.clean {
                        None
                    } else if let Some(clean) = session.clean_reference(rep) {
                        Some(Ghost {
                            rep: clean.clone(),
                            player_recording: true,
                        })
                    } else {
                        rep.reference(session.difficulty).map(|rep| Ghost {
                            rep,
                            player_recording: false,
                        })
                    };
                    self.replay = Some(Replay {
                        rep: rep.clone(),
                        cursor: 0,
                        previous_camera: self
                            .replay
                            .as_ref()
                            .map_or(self.camera, |r| r.previous_camera),
                        ghost,
                    });
                    self.camera = Camera::Left;
                    self.playing = true;
                }
            }
            Message::Retry => {
                if let Some((round, previous_camera)) = self
                    .replay
                    .as_ref()
                    .map(|review| (review.rep.retry_round(), review.previous_camera))
                {
                    // Retrying is a separate practice session. Keep the timed round and its
                    // recordings available when the player goes back.
                    if self.suspended.is_none()
                        && let Some(session) = self.session.take()
                    {
                        self.suspended = Some((session, previous_camera));
                    }
                    self.start(round);
                }
            }
            Message::Action(action) if self.playing && self.replay.is_none() => {
                if let Some(session) = &mut self.session {
                    session.input(action);
                }
            }
            _ => {}
        }
    }

    fn tick(&mut self) {
        if let Some(replay) = &mut self.replay {
            if replay.cursor + 1 >= replay.rep.frames.len() {
                if self.profile.looping {
                    replay.cursor = 0;
                } else {
                    self.playing = false;
                }
            } else {
                replay.cursor += 1;
            }
        } else if self.mode == Mode::Learn {
            if self.cursor + 1 >= LESSON_TICKS {
                if self.profile.looping {
                    self.cursor = 0;
                } else {
                    self.playing = false;
                }
            } else {
                self.cursor += 1;
            }
        } else if let Some(session) = &mut self.session {
            session.tick();
            if session.finished {
                self.playing = false;
                if let Round::Challenge(stage) = session.round {
                    self.profile
                        .update_record(stage, session.stats.score, session.medal());
                    self.save();
                }
            }
        }
    }

    fn advance(&mut self, elapsed: f64) -> bool {
        if !self.playing {
            self.accumulator = 0.0;
            return false;
        }
        let speed = if self.timed_live_round() {
            1.0
        } else {
            [0.35, 0.65, 1.0][self.profile.speed]
        };
        self.accumulator += elapsed * speed * HZ as f64;
        let advanced = self.accumulator >= 1.0;
        while self.accumulator >= 1.0 && self.playing {
            self.accumulator -= 1.0;
            self.tick();
        }
        advanced
    }

    fn timed_live_round(&self) -> bool {
        self.mode == Mode::Challenge && self.replay.is_none() && self.suspended.is_none()
    }

    fn view(&self) -> (boxingtrainer::sim::Frame, bool) {
        if let Some(replay) = &self.replay {
            return (replay.rep.frames[replay.cursor], true);
        }
        if let Some(session) = &self.session {
            return (session.frame(), true);
        }
        if self.mode == Mode::Learn {
            (
                lesson_frame(self.profile.stance, self.lesson, self.cursor)
                    .expect("selection is validated by Studio::control"),
                self.lesson >= MOVES.len(),
            )
        } else {
            let drill = if self.mode == Mode::Drill {
                self.drill
            } else {
                0
            };
            (
                lesson_frame(self.profile.stance, MOVES.len() + drill, 0)
                    .expect("drill catalog matches the lesson catalog"),
                true,
            )
        }
    }

    fn title(&self) -> &'static str {
        if let Some(replay) = &self.replay {
            return replay.rep.pattern.name();
        }
        if self.suspended.is_some()
            && let Some(session) = &self.session
        {
            return session.frame().pattern.name();
        }
        match self.mode {
            Mode::Learn if self.lesson < MOVES.len() => MOVES[self.lesson].name(),
            Mode::Learn => DRILL_NAMES[self.lesson - MOVES.len()],
            Mode::Drill => DRILL_NAMES[self.drill],
            Mode::Challenge => self.stage.name(),
        }
    }

    fn instruction(&self) -> String {
        if let Some(replay) = &self.replay {
            return replay.rep.cue.into();
        }
        let (frame, _) = self.view();
        if self.mode == Mode::Learn {
            if let Some(action) = frame.player {
                return action.action.cue().into();
            }
            if self.lesson < MOVES.len() {
                return MOVES[self.lesson].cue().into();
            }
            return match frame.phase {
                Phase::Telegraph | Phase::Active => {
                    "Watch the partner’s glove and shoulder.".into()
                }
                Phase::Counter => "Return as the partner starts to recover.".into(),
                Phase::Recover => "Finish back in high guard.".into(),
                _ => "Start in stance and watch for the incoming punch.".into(),
            };
        }
        if let Some(session) = &self.session {
            if session.finished {
                if self.suspended.is_some() {
                    return session
                        .last
                        .as_ref()
                        .map_or(session.cue(), |rep| rep.cue)
                        .into();
                }
                return "Round complete. Review a rep to see what happened.".into();
            }
            if session.winding_down() {
                return "Final rep complete. Reset in your stance.".into();
            }
            if frame.phase == Phase::Step {
                return format!(
                    "{} [{}]    {}",
                    session.target().name(),
                    self.profile.key_for(session.target()).to_ascii_uppercase(),
                    session.cue()
                );
            }
            let guided = self.mode == Mode::Drill || self.suspended.is_some();
            if guided
                && matches!(frame.phase, Phase::Telegraph | Phase::Active)
                && frame.pattern.counter().is_some()
                && session.defense_prompt()
            {
                return format!(
                    "{} [{}] as the punch comes forward.",
                    session.target().name(),
                    self.profile.key_for(session.target()).to_ascii_uppercase()
                );
            }
            if frame.phase == Phase::Counter
                && guided
                && let Some(counter) = frame.pattern.counter()
            {
                return format!(
                    "Counter now with {} [{}].",
                    counter.name(),
                    self.profile.key_for(counter).to_ascii_uppercase()
                );
            }
            if frame.phase == Phase::Ready
                && let Some(rep) = &session.last
            {
                return rep.cue.into();
            }
            return session.cue().into();
        }
        "Start the round when you are ready.".into()
    }

    fn stats(&self) -> Stats {
        self.session
            .as_ref()
            .map_or(Stats::default(), |session| session.stats)
    }
}

fn bindings(current: &[char; 16]) -> Option<[char; 16]> {
    let mut profile = Profile {
        keys: *current,
        ..Profile::default()
    };
    loop {
        let list = MOVES
            .iter()
            .enumerate()
            .map(|(index, action)| {
                format!(
                    "{:2}  {:<16}  {}",
                    index + 1,
                    action.name(),
                    profile.keys[index].to_ascii_uppercase()
                )
            })
            .collect::<Vec<_>>()
            .join("\n");
        let prompt = format!(
            "{list}\n\nEnter a number and a letter, such as 1 g.\nEnter reset to restore defaults or done to save.\nAn assigned letter swaps the two actions."
        );
        let entry = dialog::input_default(&prompt, "");
        let entry = entry.as_deref()?.trim().to_ascii_lowercase();
        if entry == "done" {
            return Some(profile.keys);
        }
        if entry == "reset" {
            profile.keys = DEFAULT_KEYS;
            continue;
        }
        let mut fields = entry.split_whitespace();
        let index = fields
            .next()
            .and_then(|v| v.parse::<usize>().ok())
            .and_then(|n| n.checked_sub(1));
        let value = fields
            .next()
            .filter(|v| v.len() == 1)
            .and_then(|v| v.chars().next());
        if let (Some(index), Some(key)) = (index, value)
            && index < MOVES.len()
            && key.is_ascii_lowercase()
            && fields.next().is_none()
        {
            profile.bind(MOVES[index], key);
        }
    }
}

fn button(text: &str, sender: app::Sender<Message>, msg: Message) -> Button {
    let mut button = Button::new(0, 0, 0, 0, "");
    button.set_label(text);
    button.set_frame(FrameType::FlatBox);
    button.set_label_font(Font::HelveticaBold);
    button.set_label_size(13);
    button.set_color(color(EDGE));
    button.set_selection_color(color(AQUA));
    button.set_label_color(color(INK));
    button.emit(sender, msg);
    // Space is reserved for the round. Enter still activates a focused button.
    button.handle(|button, event| {
        if event == Event::KeyDown
            && app::event_key() == Key::Enter
            && app::focus().is_some_and(|focused| focused.as_widget_ptr() == button.as_widget_ptr())
        {
            button.do_callback();
            return true;
        }
        false
    });
    button
}

fn choice() -> Choice {
    let mut input = Choice::new(0, 0, 0, 0, "");
    input.set_frame(FrameType::FlatBox);
    input.set_down_frame(FrameType::FlatBox);
    input.set_color(color(EDGE));
    input.set_text_color(color(INK));
    input.set_text_size(14);
    input
}

struct Controls {
    canvas: Frame,
    modes: Vec<Button>,
    cameras: Vec<Button>,
    selection: Choice,
    speed: Choice,
    difficulty: Choice,
    play: Button,
    step: Button,
    restart: Button,
    looping: Button,
    slider: HorNiceSlider,
    overlays: Vec<Button>,
    stance: Button,
    motion: Button,
    bindings: Button,
    replay: Button,
    missed: Button,
    retry: Button,
    adaptive: Button,
    ghost: Button,
    active_mode: Option<Mode>,
}

const SIDE: i32 = 282;
const PAD: i32 = 20;
const TOP: i32 = 126;

fn geometry(w: i32, h: i32) -> (i32, i32, i32) {
    (w - SIDE - PAD * 3, h - 328, w - SIDE - PAD)
}

impl Controls {
    fn new(sender: app::Sender<Message>) -> Self {
        let canvas = Frame::new(0, 0, 0, 0, "");
        let modes = Mode::ALL
            .into_iter()
            .map(|mode| button(mode.name(), sender, Message::Mode(mode)))
            .collect();
        let cameras = Camera::ALL
            .into_iter()
            .map(|camera| button(camera.name(), sender, Message::Camera(camera)))
            .collect();
        let mut selection = choice();
        selection.set_callback(move |input| {
            if input.value() >= 0 {
                sender.send(Message::Select(input.value() as usize));
            }
        });
        let mut speed = choice();
        speed.add_choice("0.35x|0.65x|1.0x");
        speed.set_callback(move |input| sender.send(Message::Speed(input.value() as usize)));
        let mut difficulty = choice();
        difficulty.add_choice("Rookie|Club|Pro");
        difficulty
            .set_callback(move |input| sender.send(Message::Difficulty(input.value() as usize)));
        let mut slider = HorNiceSlider::new(0, 0, 0, 0, "");
        slider.set_color(color(EDGE));
        slider.set_selection_color(color(AQUA));
        slider.set_step(1.0, 1);
        slider.set_callback(move |input| sender.send(Message::Seek(input.value() as usize)));
        let overlays = ["Foot markers", "Head path", "Punch path", "Guard guides"]
            .into_iter()
            .enumerate()
            .map(|(i, name)| button(name, sender, Message::Overlay(i)))
            .collect();
        Self {
            canvas,
            modes,
            cameras,
            selection,
            speed,
            difficulty,
            slider,
            overlays,
            play: button("Play", sender, Message::Play),
            step: button("Step frame", sender, Message::Step),
            restart: button("Reset", sender, Message::Restart),
            looping: button("Loop", sender, Message::Loop),
            stance: button("Orthodox", sender, Message::Stance),
            motion: button("Camera motion", sender, Message::Motion),
            bindings: button("Remap keys", sender, Message::Bindings),
            replay: button("Replay last rep", sender, Message::Replay(false)),
            missed: button("Review missed rep", sender, Message::Replay(true)),
            retry: button("Retry this rep", sender, Message::Retry),
            adaptive: button("Adaptive timing", sender, Message::Adaptive),
            ghost: button("Show ghost", sender, Message::Ghost),
            active_mode: None,
        }
    }

    fn layout(&mut self, w: i32, h: i32) {
        let (ring_w, ring_h, side) = geometry(w, h);
        self.canvas.resize(0, 0, w, h);
        for (i, button) in self.modes.iter_mut().enumerate() {
            button.resize(w - PAD - 323 + i as i32 * 109, 20, 105, 34);
        }
        for (i, button) in self.cameras.iter_mut().enumerate() {
            button.resize(PAD + i as i32 * 111, 78, 105, 30);
        }
        self.selection.resize(side + 15, TOP + 43, SIDE - 30, 34);
        self.speed.resize(side + 15, TOP + 99, 120, 32);
        self.difficulty.resize(side + 146, TOP + 99, 121, 32);
        self.stance.resize(side + 15, TOP + 180, 120, 30);
        self.motion.resize(side + 146, TOP + 180, 121, 30);
        for (i, button) in self.overlays.iter_mut().enumerate() {
            button.resize(
                side + 15 + i as i32 % 2 * 131,
                TOP + 231 + i as i32 / 2 * 34,
                120,
                28,
            );
        }
        self.bindings.resize(side + 15, TOP + 403, SIDE - 30, 30);
        let playback_y = TOP + ring_h + 17;
        self.play.resize(PAD, playback_y, 112, 32);
        self.restart.resize(PAD + 120, playback_y, 106, 32);
        self.step.resize(PAD + 234, playback_y, 84, 32);
        self.looping.resize(PAD + 326, playback_y, 65, 32);
        self.slider
            .resize(PAD + 406, playback_y + 3, ring_w - 406, 26);
        self.replay.resize(PAD + 234, playback_y, 129, 32);
        self.missed.resize(PAD + 371, playback_y, 140, 32);
        self.retry.resize(side + 15, TOP + 323, 120, 30);
        self.ghost.resize(side + 146, TOP + 323, 121, 30);
        self.adaptive.resize(side + 15, TOP + 374, SIDE - 30, 24);
    }

    fn sync(&mut self, state: &Studio) {
        if self.active_mode != Some(state.mode) {
            self.selection.clear();
            match state.mode {
                Mode::Learn => {
                    for name in DRILL_NAMES {
                        self.selection.add_choice(&name.replace('&', "&&"));
                    }
                    for action in MOVES {
                        self.selection.add_choice(action.name());
                    }
                }
                Mode::Drill => {
                    for name in DRILL_NAMES {
                        self.selection.add_choice(&name.replace('&', "&&"));
                    }
                }
                Mode::Challenge => {
                    for stage in Stage::ALL {
                        self.selection.add_choice(stage.name());
                    }
                }
            }
            self.active_mode = Some(state.mode);
        }
        let selection = match state.mode {
            Mode::Learn if state.lesson >= MOVES.len() => state.lesson - MOVES.len(),
            Mode::Learn => state.lesson + DRILL_NAMES.len(),
            Mode::Drill => state.drill,
            Mode::Challenge => state.stage as usize,
        };
        set_choice(&mut self.selection, selection);
        set_choice(&mut self.speed, state.profile.speed);
        set_choice(&mut self.difficulty, state.difficulty as usize);
        set_active(&mut self.speed, !state.timed_live_round());
        set_active(
            &mut self.difficulty,
            state.mode != Mode::Learn && state.session.is_none(),
        );
        for (i, mode) in Mode::ALL.into_iter().enumerate() {
            paint_button(&mut self.modes[i], state.mode == mode);
        }
        for (i, camera) in Camera::ALL.into_iter().enumerate() {
            paint_button(&mut self.cameras[i], state.camera == camera);
        }
        let overlay_states = [
            state.profile.guides.feet,
            state.profile.guides.head,
            state.profile.guides.punch,
            state.profile.guides.guard,
        ];
        for (button, active) in self.overlays.iter_mut().zip(overlay_states) {
            paint_button(button, active);
        }
        self.stance.set_label(match state.profile.stance {
            Stance::Orthodox => "Orthodox",
            Stance::Southpaw => "Southpaw",
        });
        self.motion.set_label(if state.profile.reduced_motion {
            "Reduced motion"
        } else {
            "Camera motion"
        });
        paint_button(&mut self.motion, state.profile.reduced_motion);
        let playback = state.mode == Mode::Learn || state.replay.is_some();
        let live = state
            .session
            .as_ref()
            .is_some_and(|session| !session.finished);
        self.play.set_label(if state.playing {
            "Pause"
        } else if playback {
            "Play"
        } else if live {
            "Resume"
        } else {
            "Start round"
        });
        paint_button(&mut self.play, true);
        self.restart.set_label(if state.replay.is_some() {
            "Close replay"
        } else if state.suspended.is_some() {
            "Back to round"
        } else {
            "Reset"
        });
        set_active(&mut self.stance, state.session.is_none());
        set_active(&mut self.selection, state.suspended.is_none());
        set_visible(&mut self.step, playback);
        set_visible(&mut self.looping, playback);
        paint_button(&mut self.looping, state.profile.looping);
        set_visible(&mut self.slider, playback);
        let (tick, max) = state.replay.as_ref().map_or(
            (state.cursor as usize, LESSON_TICKS as usize - 1),
            |replay| (replay.cursor, replay.rep.frames.len() - 1),
        );
        if playback && self.slider.maximum() != max as f64 {
            self.slider.set_bounds(0.0, max as f64);
        }
        if playback && self.slider.value() != tick as f64 {
            self.slider.set_value(tick as f64);
        }
        set_visible(&mut self.replay, !playback);
        set_visible(&mut self.missed, !playback);
        set_active(
            &mut self.replay,
            state
                .session
                .as_ref()
                .is_some_and(|round| round.last.is_some()),
        );
        set_active(
            &mut self.missed,
            state
                .session
                .as_ref()
                .is_some_and(|round| round.missed.is_some()),
        );
        set_visible(&mut self.retry, state.replay.is_some());
        let has_ghost = state
            .replay
            .as_ref()
            .is_some_and(|replay| replay.ghost.is_some());
        set_visible(&mut self.ghost, has_ghost);
        let ghost_on = has_ghost && state.profile.ghost;
        self.ghost
            .set_label(if ghost_on { "Hide ghost" } else { "Show ghost" });
        paint_button(&mut self.ghost, ghost_on);
        set_visible(
            &mut self.adaptive,
            state.mode == Mode::Drill && state.replay.is_none() && state.suspended.is_none(),
        );
        set_active(&mut self.adaptive, state.session.is_none());
        paint_button(&mut self.adaptive, state.profile.adaptive);
    }
}

fn set_choice(choice: &mut Choice, index: usize) {
    if choice.value() != index as i32 {
        choice.set_value(index as i32);
    }
}

fn set_active(widget: &mut impl WidgetExt, enabled: bool) {
    if widget.active() != enabled {
        if enabled {
            widget.activate();
        } else {
            widget.deactivate();
        }
    }
}

fn set_visible(widget: &mut impl WidgetExt, visible: bool) {
    if widget.visible() != visible {
        if visible {
            widget.show();
        } else {
            widget.hide();
        }
    }
}

fn paint_button(button: &mut Button, active: bool) {
    let background = color(if active { ACCENT } else { EDGE });
    let foreground = color(if active { BG } else { INK });
    if button.color() != background || button.label_color() != foreground {
        button.set_color(background);
        button.set_label_color(foreground);
        button.redraw();
    }
}

fn small(text: &str, x: i32, y: i32, width: i32, color: u32) {
    label(
        text,
        (x, y, width, 20),
        11,
        color,
        Font::HelveticaBold,
        Align::Left,
    );
}

fn title(text: &str, x: i32, y: i32, width: i32, size: i32) {
    label(
        text,
        (x, y, width, size + 12),
        size,
        INK,
        Font::HelveticaBold,
        Align::Left,
    );
}

fn draw_replay_markers(replay: &Replay, ghost: Option<&Ghost>, ring_w: i32, y: i32) {
    let x = PAD + 414;
    let width = (ring_w - 422).max(1);
    let last = replay.rep.frames.len().saturating_sub(1).max(1) as i64;
    let rows = [
        (Some(&replay.rep), ACCENT, 0),
        (ghost.map(|ghost| &ghost.rep), AQUA, 5),
    ];
    for (recording, color, row) in rows {
        if let Some(recording) = recording {
            let offset = i64::from(replay.rep.events.contact) - i64::from(recording.events.contact);
            for (index, tick) in recording.events.markers().into_iter().enumerate() {
                if let Some(tick) = tick {
                    let aligned = i64::from(tick) + offset;
                    if (0..=last).contains(&aligned) {
                        let marker_x = x + (aligned * i64::from(width) / last) as i32;
                        rect(
                            marker_x - 1,
                            y + row,
                            if index == 0 { 3 } else { 2 },
                            4,
                            color,
                        );
                    }
                }
            }
        }
    }
}

fn replay_event_table(replay: &Replay, ghost: Option<&Ghost>, side: i32) {
    let timing = |tick: Option<u32>| match tick {
        Some(tick) => format!("{:.2}s", f64::from(tick) / f64::from(HZ)),
        None => "—".into(),
    };
    let ours = replay.rep.events.markers();
    let reference = ghost.map_or([None; 4], |ghost| ghost.rep.events.markers());
    let offset = ghost.map_or(0, |ghost| {
        i64::from(replay.rep.events.contact) - i64::from(ghost.rep.events.contact)
    });
    small("REPLAY TIME", side + 15, TOP + 438, 100, MUTED);
    small("YOU", side + 122, TOP + 438, 60, ACCENT);
    if ghost.is_some() {
        small("GHOST", side + 193, TOP + 438, 65, AQUA);
    }
    let events: &[&str] = match replay.rep.pattern {
        boxingtrainer::sim::Pattern::Step => &["Step cue"],
        boxingtrainer::sim::Pattern::Feint => &["Feint"],
        _ => &["Contact", "Defense", "Counter", "Guard"],
    };
    for (index, name) in events.iter().enumerate() {
        let y = TOP + 456 + index as i32 * 17;
        small(name, side + 15, y, 100, INK);
        small(&timing(ours[index]), side + 122, y, 60, ACCENT);
        if ghost.is_some() {
            let aligned =
                reference[index].and_then(|tick| u32::try_from(i64::from(tick) + offset).ok());
            small(&timing(aligned), side + 193, y, 65, AQUA);
        }
    }
}

fn display(canvas: &mut Frame, state: &Studio, ring: &mut arena::RingRenderer) {
    let (w, h) = (canvas.w(), canvas.h());
    let (ring_w, ring_h, side) = geometry(w, h);
    rect(0, 0, w, h, BG);
    rect(PAD, 25, 4, 23, ACCENT);
    title("Corner Coach", PAD + 15, 17, 300, 27);
    rect(PAD, 65, w - 2 * PAD, 1, EDGE);
    let (frame, partner) = state.view();
    let scale = canvas
        .window()
        .map_or(1.0, |window| app::screen_scale(window.screen_num()));
    ring.render(
        (PAD, TOP, ring_w, ring_h),
        frame,
        arena::Scene {
            camera: state.camera,
            reduced_motion: state.profile.reduced_motion,
            guides: state.profile.guides,
            show_partner: partner,
            ghost: if state.profile.ghost {
                state.replay.as_ref().and_then(Replay::ghost_frame)
            } else {
                None
            },
            scale,
        },
    );
    rect(PAD + 15, TOP + 14, 110, 25, BG);
    small(frame.phase.name(), PAD + 26, TOP + 17, 100, ACCENT);

    let stats = state.stats();
    if state.mode != Mode::Learn || state.replay.is_some() {
        let x = PAD + ring_w - 241;
        rect(x, TOP + 14, 225, 47, BG);
        let limit = state.session.as_ref().map_or(0, Session::limit);
        let clock = if let Some(session) = &state.session {
            let ticks = if limit == 0 {
                session.elapsed
            } else {
                limit.saturating_sub(session.elapsed)
            };
            let seconds = if limit == 0 {
                ticks / HZ
            } else {
                ticks.div_ceil(HZ)
            };
            format!("{:02}:{:02}", seconds / 60, seconds % 60)
        } else if state.mode == Mode::Challenge && state.stage == Stage::Footwork {
            "00:30".into()
        } else if state.mode == Mode::Challenge {
            "00:45".into()
        } else {
            "00:00".into()
        };
        for (index, (name, value)) in [
            ("TIME", clock),
            ("SCORE", stats.score.to_string()),
            ("STREAK", stats.streak.to_string()),
        ]
        .into_iter()
        .enumerate()
        {
            let sx = x + 12 + index as i32 * 73;
            small(name, sx, TOP + 14, 65, MUTED);
            title(&value, sx, TOP + 30, 63, 17);
        }
    }

    rect(side, TOP, SIDE, h - TOP - 20, PANEL);
    small(
        match state.mode {
            Mode::Learn => "TECHNIQUE LIBRARY",
            Mode::Drill => "PARTNER DRILL",
            Mode::Challenge => "TRAINING CHALLENGE",
        },
        side + 15,
        TOP + 11,
        SIDE - 30,
        ACCENT,
    );
    small("SPEED", side + 15, TOP + 79, 120, MUTED);
    small("PARTNER", side + 146, TOP + 79, 120, MUTED);
    rect(side + 15, TOP + 145, SIDE - 30, 1, EDGE);
    small("STANCE & GUIDES", side + 15, TOP + 152, 235, MUTED);
    small(
        if state.profile.stance == Stance::Orthodox {
            "LEFT FOOT LEADS"
        } else {
            "RIGHT FOOT LEADS"
        },
        side + 15,
        TOP + 209,
        240,
        MUTED,
    );

    if state.replay.is_none() {
        if state.mode == Mode::Challenge && state.suspended.is_none() {
            for (index, stage) in Stage::ALL.into_iter().enumerate() {
                let y = TOP + 315 + index as i32 * 19;
                small(
                    stage.name(),
                    side + 15,
                    y,
                    105,
                    if state.stage == stage { INK } else { MUTED },
                );
                let medal =
                    ["—", "Bronze", "Silver", "Gold"][state.profile.medals[index].min(3) as usize];
                small(
                    &format!("{medal}   /   {} pts", state.profile.best[index]),
                    side + 127,
                    y,
                    137,
                    if state.profile.medals[index] > 0 {
                        ACCENT
                    } else {
                        MUTED
                    },
                );
            }
        } else if state.mode == Mode::Drill {
            let pattern = DRILLS[state.drill];
            let sequence = [
                pattern.response(),
                pattern.counter().unwrap_or(Move::Jab),
                Move::Guard,
            ];
            for (index, action) in sequence.into_iter().enumerate() {
                small(
                    &format!(
                        "{}   {}",
                        state.profile.key_for(action).to_ascii_uppercase(),
                        action.name()
                    ),
                    side + 15,
                    TOP + 316 + index as i32 * 22,
                    SIDE - 30,
                    AQUA,
                );
            }
        }
    }

    if let Some(replay) = &state.replay {
        let ghost = replay.ghost.as_ref().filter(|_| state.profile.ghost);
        draw_replay_markers(replay, ghost, ring_w, TOP + ring_h + 48);
        replay_event_table(replay, ghost, side);
        if let Some(ghost) = ghost {
            let source = if ghost.player_recording {
                "YOUR CLEAN REP"
            } else {
                "COACH EXAMPLE"
            };
            small(
                &format!("CYAN  /  {source}"),
                side + 15,
                TOP + 376,
                SIDE - 30,
                AQUA,
            );
        }
    }

    let coach = TOP + ring_h + 63;
    rect(PAD, coach, ring_w, 120, PANEL);
    rect(PAD, coach, 3, 120, ACCENT);
    let heading = if state
        .session
        .as_ref()
        .is_some_and(|session| session.finished)
        && state.replay.is_none()
    {
        "Round complete"
    } else {
        state.title()
    };
    small(
        if state.replay.is_some() {
            "REP REVIEW"
        } else {
            "COACH"
        },
        PAD + 14,
        coach + 5,
        130,
        ACCENT,
    );
    title(heading, PAD + 14, coach + 22, ring_w - 28, 22);
    label(
        &state.instruction(),
        (PAD + 14, coach + 53, ring_w - 28, 24),
        14,
        INK,
        Font::Helvetica,
        Align::Left | Align::Wrap,
    );
    let detail = if let Some(error) = &state.save_error {
        error.clone()
    } else if state.replay.is_some() {
        "Scrub the timeline to compare contact, defense, counter and guard timing across camera views."
            .into()
    } else if state
        .session
        .as_ref()
        .is_some_and(|session| session.finished)
    {
        format!(
            "{} defenses   /   {} counters   /   {} steps   /   {} guard resets   /   {} early   /   {} late",
            stats.defenses, stats.counters, stats.footwork, stats.recovery, stats.early, stats.late
        )
    } else if state.timed_live_round() {
        let (done, goal, name) = state
            .session
            .as_ref()
            .map(Session::goal)
            .unwrap_or_else(|| {
                let (goal, name) = state.stage.goal();
                (0, goal, name)
            });
        format!(
            "{name}  {done}/{goal}   /   Step +100   Defense +100   Counter +150   Guard reset +25"
        )
    } else if let Some(session) = &state.session
        && matches!(session.round, Round::Adaptive(_))
    {
        session.adjustment().cue().into()
    } else if state.mode == Mode::Drill || state.suspended.is_some() {
        let format_keys = |actions: &[Move]| {
            actions
                .iter()
                .map(|action| state.profile.key_for(*action).to_ascii_uppercase())
                .collect::<String>()
        };
        format!(
            "{} Move   {} Pivot   {} Slip   {} Bob   {} Weave   {} Guard   {} Punch",
            format_keys(&MOVES[6..10]),
            format_keys(&[Move::Pivot]),
            format_keys(&MOVES[12..14]),
            format_keys(&[Move::Bob]),
            format_keys(&[Move::Weave]),
            format_keys(&[Move::Guard]),
            format_keys(&MOVES[..6])
        )
    } else {
        format!(
            "{} leads   /   Space play or pause   /   1–4 switch cameras",
            state.profile.stance.lead_side().to_uppercase()
        )
    };
    label(
        &detail,
        (PAD + 14, coach + 84, ring_w - 28, 32),
        11,
        MUTED,
        Font::HelveticaBold,
        Align::Left | Align::Wrap,
    );
}

struct Keyboard {
    window: app::WindowPtr,
    state: Rc<RefCell<Studio>>,
    sender: app::Sender<Message>,
    held: HashSet<Key>,
}

thread_local! {
    static KEYBOARD: RefCell<Option<Keyboard>> = const { RefCell::new(None) };
}

impl Keyboard {
    fn event(&mut self, event: Event, window: app::WindowPtr) -> bool {
        if window != self.window {
            return false;
        }
        let key = app::event_key();
        match event {
            Event::Unfocus => self.held.clear(),
            Event::KeyUp => {
                self.held.remove(&key);
            }
            Event::KeyDown => {
                let Ok(model) = self.state.try_borrow() else {
                    return false;
                };
                if model.editing_bindings
                    || app::grab().is_some()
                    || app::modal().is_some()
                    || app::event_state()
                        .intersects(Shortcut::Ctrl | Shortcut::Alt | Shortcut::Meta)
                {
                    return false;
                }
                let message = if key == Key::from_char(' ') {
                    Some(Message::Play)
                } else if let Some(index) = "1234".chars().position(|ch| key == Key::from_char(ch))
                {
                    Some(Message::Camera(Camera::ALL[index]))
                } else {
                    model
                        .profile
                        .keys
                        .iter()
                        .position(|&ch| key == Key::from_char(ch))
                        .map(|index| Message::Action(MOVES[index]))
                };
                if let Some(message) = message {
                    if self.held.insert(key) {
                        self.sender.send(message);
                    }
                    return true;
                }
            }
            _ => {}
        }
        false
    }
}

fn dispatch(event: Event, window: app::WindowPtr) -> bool {
    let handled = KEYBOARD.with(|keyboard| {
        keyboard
            .borrow_mut()
            .as_mut()
            .is_some_and(|input| input.event(event, window))
    });
    // FLTK supplies this pointer for the duration of dispatch. Forward every
    // event we didn't consume to its default handler after releasing the borrow.
    handled || unsafe { app::handle_raw(event, window) }
}

fn main() {
    let _app = app::App::default().with_scheme(app::Scheme::Gtk);
    app::background(17, 18, 25);
    app::foreground(246, 245, 243);
    let (sender, receiver) = app::channel::<Message>();
    let state = Rc::new(RefCell::new(Studio::new()));
    let mut window = DoubleWindow::new(80, 45, 1180, 740, "Corner Coach | Boxing Trainer");
    window.set_color(color(BG));
    let mut controls = Controls::new(sender);
    let drawing = Rc::clone(&state);
    let mut ring = arena::RingRenderer::default();
    controls
        .canvas
        .draw(move |frame| display(frame, &drawing.borrow(), &mut ring));
    controls.layout(window.w(), window.h());
    controls.sync(&state.borrow());
    window.end();
    window.size_range(930, 690, 0, 0);
    window.make_resizable(true);
    window.show();

    KEYBOARD.with(|keyboard| {
        *keyboard.borrow_mut() = Some(Keyboard {
            window: window.as_widget_ptr() as app::WindowPtr,
            state: Rc::clone(&state),
            sender,
            held: HashSet::new(),
        });
    });
    // Route training shortcuts before FLTK pushes whichever button has focus.
    // The callback is static and only stores the live main window's identity.
    unsafe {
        app::event_dispatch(dispatch);
    }

    let mut previous = Instant::now();
    let mut size = (window.w(), window.h());
    while window.shown() {
        if state.borrow().playing {
            if app::wait_for(1.0 / f64::from(HZ)).is_err() {
                break;
            }
        } else if !app::wait() {
            break;
        }
        let now = Instant::now();
        let elapsed = (now - previous).as_secs_f64().min(0.25);
        previous = now;
        let mut model = state.borrow_mut();
        // Idle windows block for input. During playback redraw only when a tick or UI event changes the view.
        let mut refresh = model.advance(elapsed);
        while let Some(message) = receiver.recv() {
            if matches!(message, Message::Bindings) {
                model.playing = false;
                model.editing_bindings = true;
                let keys = model.profile.keys;
                drop(model);
                let updated = bindings(&keys);
                model = state.borrow_mut();
                model.editing_bindings = false;
                previous = Instant::now();
                if let Some(updated) = updated {
                    model.profile.keys = updated;
                    model.save();
                }
            } else {
                model.control(message);
            }
            refresh = true;
        }
        if size != (window.w(), window.h()) {
            size = (window.w(), window.h());
            controls.layout(size.0, size.1);
            refresh = true;
        }
        if refresh {
            controls.sync(&model);
            window.redraw();
        }
    }
    KEYBOARD.with(|keyboard| {
        keyboard.borrow_mut().take();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switching_cameras_keeps_the_live_and_recorded_frame() {
        let mut studio = Studio::with_profile(PathBuf::new(), Profile::default(), None);
        studio.control(Message::Mode(Mode::Drill));
        studio.control(Message::Play);
        for _ in 0..112 {
            studio.tick();
        }
        let live = studio.view();
        let elapsed = studio.session.as_ref().unwrap().elapsed;
        studio.control(Message::Camera(Camera::Right));
        assert_eq!(studio.view(), live);
        assert_eq!(studio.session.as_ref().unwrap().elapsed, elapsed);

        for _ in 112..290 {
            studio.tick();
        }
        studio.control(Message::Replay(false));
        studio.control(Message::Seek(145));
        let recorded = studio.view();
        studio.control(Message::Camera(Camera::First));
        assert_eq!(studio.view(), recorded);
        assert_eq!(studio.replay.as_ref().unwrap().cursor, 145);
    }
    #[test]
    fn retry_keeps_the_original_session_and_its_review() {
        let mut studio = Studio::with_profile(PathBuf::new(), Profile::default(), None);
        studio.control(Message::Mode(Mode::Drill));
        studio.control(Message::Play);
        for _ in 0..290 {
            studio.tick();
        }
        studio.control(Message::Replay(true));
        studio.control(Message::Retry);
        assert!(matches!(
            studio.session.as_ref().unwrap().round,
            Round::Retry { .. }
        ));
        for _ in 0..289 {
            studio.tick();
        }
        assert!(studio.session.as_ref().unwrap().finished);
        studio.control(Message::Restart);
        let original = studio.session.as_ref().unwrap();
        assert_eq!(original.round, Round::Drill(DRILLS[0]));
        assert_eq!(original.elapsed, 290);
        assert_eq!(studio.camera, Camera::First);
        assert!(!studio.playing);
        assert!(original.missed.is_some());
    }

    #[test]
    fn pausing_on_last_frame_does_not_seek_to_start() {
        let mut studio = Studio::with_profile(PathBuf::new(), Profile::default(), None);
        studio.cursor = LESSON_TICKS - 1;
        studio.playing = true;
        studio.control(Message::Play);
        assert_eq!(studio.cursor, LESSON_TICKS - 1);
        assert!(!studio.playing);
        studio.control(Message::Play);
        assert_eq!(studio.cursor, 0);
        assert!(studio.playing);
    }
}
