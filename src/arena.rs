use boxingtrainer::{
    lesson::{Move, Stance},
    profile::Guides,
    sim::{Camera, Frame, Motion},
};
use fltk::{
    draw,
    draw::LineStyle,
    enums::{Align, Color, Font},
};

pub const BG: u32 = 0x111219;
pub const PANEL: u32 = 0x1b1e28;
pub const EDGE: u32 = 0x303442;
pub const INK: u32 = 0xf6f5f3;
pub const MUTED: u32 = 0xa7afc1;
pub const ACCENT: u32 = 0xeafa84;
pub const AQUA: u32 = 0x81d5cf;
const FLOOR: u32 = 0x303b53;

pub fn color(rgb: u32) -> Color {
    Color::from_hex(rgb)
}

pub fn rect(x: i32, y: i32, w: i32, h: i32, rgb: u32) {
    draw::draw_rect_fill(x, y, w, h, color(rgb));
}

pub fn label(
    text: &str,
    rect: (i32, i32, i32, i32),
    size: i32,
    rgb: u32,
    font: Font,
    align: Align,
) {
    draw::set_draw_color(color(rgb));
    draw::set_font(font, size);
    draw::draw_text2(text, rect.0, rect.1, rect.2, rect.3, align | Align::Inside);
}

type Pt = (f32, f32);
type Vec3 = (f32, f32, f32);

#[derive(Clone, Copy)]
struct View {
    camera: Camera,
    width: f32,
    height: f32,
    x: i32,
    y: i32,
    distance: f32,
    shift: Pt,
}

impl View {
    fn project(&self, point: Vec3) -> (Pt, f32) {
        self.project_fighter(point, point.2)
    }

    fn project_fighter(&self, (x, y, z): Vec3, anchor_depth: f32) -> (Pt, f32) {
        let (u, v, scale) = match self.camera {
            Camera::First => {
                let depth = (z + 1.25).max(0.8);
                let zoom = 0.89 / depth;
                (
                    (x - self.shift.0) * zoom,
                    (1.46 + self.shift.1 - y) * zoom,
                    zoom,
                )
            }
            Camera::Left | Camera::Right => {
                let side = if self.camera == Camera::Left {
                    1.0
                } else {
                    -1.0
                };
                let zoom = 0.27 * (1.0 + side * x * 0.10);
                (
                    side * (z - self.distance / 2.0) * 0.27 + x * 0.05,
                    (1.07 - y) * zoom + side * x * 0.028,
                    zoom,
                )
            }
            Camera::Stance => {
                // Assign a whole fighter to one panel. An extended glove may pass
                // the depth midpoint but belongs in the same panel as its shoulder.
                let zoom = if anchor_depth < self.distance / 2.0 {
                    0.31
                } else {
                    0.24
                };
                let offset = if anchor_depth < self.distance / 2.0 {
                    -0.34
                } else {
                    0.43
                };
                (-x * zoom + offset, (1.11 - y) * zoom - z * 0.048, zoom)
            }
        };
        // A tall, narrow window must also fit the boxers horizontally.
        let unit = self.height.min(self.width * 0.65);
        (
            (
                self.x as f32 + self.width / 2.0 + u * unit,
                self.y as f32 + self.height * 0.49 + v * unit,
            ),
            scale * unit,
        )
    }
}

fn dot((x, y): Pt, rx: f32, ry: f32, rgb: u32) {
    draw::set_draw_color(color(rgb));
    draw::draw_pie(
        (x - rx).round() as i32,
        (y - ry).round() as i32,
        (2.0 * rx).round().max(1.0) as i32,
        (2.0 * ry).round().max(1.0) as i32,
        0.0,
        360.0,
    );
}

fn outline((x, y): Pt, width: f32, height: f32) {
    draw::set_draw_color(color(AQUA));
    draw::set_line_style(LineStyle::Dash, 2);
    draw::draw_arc(
        (x - width) as i32,
        (y - height) as i32,
        (2.0 * width) as i32,
        (2.0 * height) as i32,
        0.0,
        360.0,
    );
    draw::set_line_style(LineStyle::Solid, 0);
}

fn line((x1, y1): Pt, (x2, y2): Pt, rgb: u32, width: i32) {
    draw::set_draw_color(color(rgb));
    draw::set_line_style(LineStyle::Solid, width);
    draw::draw_line(x1 as i32, y1 as i32, x2 as i32, y2 as i32);
    draw::set_line_style(LineStyle::Solid, 0);
}

fn polygon(points: &[Pt], rgb: u32) {
    draw::set_draw_color(color(rgb));
    draw::begin_complex_polygon();
    for &(x, y) in points {
        draw::vertex(x as f64, y as f64);
    }
    draw::end_complex_polygon();
}

fn capsule(a: Pt, b: Pt, width: f32, rgb: u32) {
    line(a, b, rgb, (width * 2.0).round() as i32);
    dot(a, width, width, rgb);
    dot(b, width, width, rgb);
}

fn mix(a: u32, b: u32, ratio: f32) -> u32 {
    let channel = |shift: u32| {
        let aa = ((a >> shift) & 255) as f32;
        let bb = ((b >> shift) & 255) as f32;
        ((aa + (bb - aa) * ratio) as u32) << shift
    };
    channel(16) | channel(8) | channel(0)
}

fn motion_arc(progress: f32) -> f32 {
    // sin(PI) can round below zero. Keep fractional powers of the arc finite at recovery.
    (std::f32::consts::PI * progress).sin().max(0.0)
}

fn get_bend(motion: Option<Motion>) -> (f32, f32) {
    let Some(Motion { action, progress }) = motion else {
        return (0.0, 0.0);
    };
    let amount = motion_arc(progress);
    match action {
        Move::LeadSlip => (-0.31 * amount, 0.075 * amount),
        Move::RearSlip => (0.31 * amount, 0.075 * amount),
        Move::Bob => (0.0, 0.33 * amount),
        Move::Weave => (
            -0.36 * (2.0 * std::f32::consts::PI * progress).sin(),
            0.36 * amount,
        ),
        _ => (0.0, 0.0),
    }
}

struct Fighter<'a> {
    view: &'a View,
    x: f32,
    z: f32,
    facing: f32,
    stance: Stance,
    motion: Option<Motion>,
    rival: bool,
}

impl Fighter<'_> {
    fn point(&self, x: f32, y: f32, z: f32) -> Pt {
        self.view
            .project_fighter(
                (
                    self.x + x * self.stance.mirror() * self.facing,
                    y,
                    self.z + z * self.facing,
                ),
                self.z,
            )
            .0
    }

    fn draw(&self, overlays: Guides, ghost: bool) {
        let scale = self.view.project((self.x, 0.0, self.z)).1;
        let motion = self.motion;
        let (lean, drop) = get_bend(motion);
        let (action, progress) = motion.map_or((Move::Guard, 0.0), |m| (m.action, m.progress));
        let arc = motion_arc(progress);
        let turn = match action {
            Move::Pivot => 0.72 * arc,
            Move::Cross | Move::RearHook | Move::RearUppercut => -0.46 * arc,
            Move::LeadHook | Move::LeadUppercut => 0.40 * arc,
            _ => 0.0,
        };
        let main = if self.rival { 0xe8796d } else { 0x71c7ca };
        let deep = mix(main, 0x192536, 0.68);
        let skin = if self.rival { 0xd09272 } else { 0xb9795c };
        let shade = mix(skin, 0x34283b, 0.45);
        let ground = self.point(0.0, 0.0, 0.0);
        if !ghost {
            dot(ground, scale * 0.49, scale * 0.12, 0x252e42);
        }

        let mut feet = [(0.0, 0.0); 2];
        for (index, side) in [1.0, -1.0].into_iter().enumerate() {
            let lead = index == 1;
            let step = if action.footwork() {
                let delay = match action {
                    Move::Forward | Move::LeadStep => !lead,
                    Move::Back | Move::RearStep => lead,
                    _ => false,
                };
                let t = ((progress - if delay { 0.32 } else { 0.0 }) / 0.68).clamp(0.0, 1.0);
                (std::f32::consts::PI * t).sin() * 0.29
            } else {
                0.0
            };
            let (offset_x, offset_z) = match action {
                Move::Forward => (0.0, step),
                Move::Back => (0.0, -step),
                Move::LeadStep => (-step, 0.0),
                Move::RearStep => (step, 0.0),
                Move::Pivot if !lead => (0.26 * arc, 0.18 * arc),
                _ => (0.0, 0.0),
            };
            let hip = self.point(side * 0.15 + lean * 0.23, 0.91 - drop * 0.56, 0.0);
            let knee = self.point(
                side * 0.22 + offset_x / 2.0,
                0.48 - drop * 0.19,
                side * -0.13 + offset_z / 2.0 + drop / 2.0,
            );
            let ankle = self.point(side * 0.23 + offset_x, 0.10, side * -0.28 + offset_z);
            let shoe = self.point(
                side * 0.23 + offset_x,
                0.048,
                side * -0.28 + offset_z + 0.08,
            );
            feet[index] = shoe;
            if ghost {
                line(hip, knee, AQUA, 1);
                line(knee, ankle, AQUA, 1);
                outline(shoe, scale * 0.136, scale * 0.055);
            } else {
                capsule(hip, knee, scale * 0.108, if lead { main } else { deep });
                capsule(knee, ankle, scale * 0.064, if lead { skin } else { shade });
                dot(shoe, scale * 0.136, scale * 0.055, 0x111721);
                dot(
                    (shoe.0, shoe.1 - scale * 0.024),
                    scale * 0.084,
                    scale * 0.025,
                    0xc1c6cd,
                );
            }
        }

        let upper = |x: f32, y: f32, z: f32| self.point(x + lean, y - drop, z);
        let shoulders = [
            upper(-0.29, 1.48, -turn * 0.32),
            upper(0.29, 1.48, turn * 0.32),
        ];
        let torso = [
            shoulders[0],
            shoulders[1],
            self.point(0.20 + lean * 0.32, 0.95 - drop * 0.6, 0.0),
            self.point(-0.20 + lean * 0.32, 0.95 - drop * 0.6, 0.0),
        ];
        let head = upper(0.0, 1.68, 0.032);
        let neck = upper(0.0, 1.48, 0.035);
        if ghost {
            for index in 0..torso.len() {
                line(torso[index], torso[(index + 1) % torso.len()], AQUA, 1);
            }
            outline(head, scale * 0.126, scale * 0.166);
        } else {
            polygon(&torso, mix(main, 0x151622, 0.42));
            polygon(
                &[torso[0], upper(0.07, 1.43, 0.0), torso[2], torso[3]],
                deep,
            );
            line(torso[2], torso[3], main, (scale * 0.046) as i32);

            capsule(neck, head, scale * 0.062, shade);
            dot(head, scale * 0.126, scale * 0.166, 0x242131);
            let face = upper(0.0, 1.65, 0.10);
            dot(face, scale * 0.099, scale * 0.113, skin);
            let brow1 = upper(-0.061, 1.69, 0.19);
            let brow2 = upper(0.061, 1.69, 0.19);
            line(brow1, brow2, shade, 2);
        }

        for (index, side) in [-1.0, 1.0].into_iter().enumerate() {
            let lead = index == 0;
            let strikes = action.punch() && action.lead_hand() == lead;
            let extension = if strikes { arc.powf(1.65) } else { 0.0 };
            let chamber = if strikes && progress < 0.24 {
                (progress / 0.24 * std::f32::consts::PI).sin()
            } else {
                0.0
            };
            let high_guard = if action == Move::Guard {
                0.17 * arc
            } else {
                0.0
            };
            let hook = strikes && matches!(action, Move::LeadHook | Move::RearHook);
            let uppercut = strikes && matches!(action, Move::LeadUppercut | Move::RearUppercut);
            let elbow = upper(
                side * (0.30 + if hook { extension * 0.25 } else { 0.0 }),
                1.13 + extension * 0.28,
                0.17 + extension * 0.34,
            );
            let glove = upper(
                side * (0.24 - extension * if hook { 0.44 } else { 0.19 }),
                1.49 + high_guard
                    + if uppercut {
                        extension * 0.36 - chamber * 0.28
                    } else {
                        0.09 * extension
                    },
                0.32 + extension * if hook { 0.53 } else { 0.82 } - chamber * 0.16,
            );
            if ghost {
                line(shoulders[index], elbow, AQUA, 1);
                line(elbow, glove, AQUA, 1);
                outline(glove, scale * 0.137, scale * 0.123);
                continue;
            }
            capsule(shoulders[index], elbow, scale * 0.087, shade);
            capsule(elbow, glove, scale * 0.074, skin);
            glove_shape(glove, scale * 0.137, main);
            if overlays.guard {
                let target = upper(side * 0.24, 1.49, 0.32);
                line(target, head, 0x7995aa, 1);
                dot(target, 3.0, 3.0, AQUA);
            }
            if strikes && overlays.punch {
                let start = upper(side * 0.24, 1.49, 0.32);
                guide(start, glove, ACCENT);
            }
        }
        if !ghost && overlays.feet {
            for (index, foot) in feet.into_iter().enumerate() {
                let text = if index == 0 { "REAR" } else { "LEAD" };
                label(
                    text,
                    (foot.0 as i32 - 26, foot.1 as i32 + 11, 52, 20),
                    10,
                    AQUA,
                    Font::HelveticaBold,
                    Align::Center,
                );
            }
            let balance = self.point(lean * 0.7 - turn * 0.27, 0.05, turn * 0.43);
            guide(
                (ground.0, ground.1 + 8.0),
                (balance.0, balance.1 + 8.0),
                ACCENT,
            );
        }
        if !ghost && overlays.head && (lean != 0.0 || drop != 0.0) {
            let neutral = self.point(0.0, 1.68, 0.032);
            if action == Move::Weave {
                let bottom = self.point(lean / 2.0, 1.68 - drop * 1.12, 0.032);
                guide(neutral, bottom, AQUA);
                guide(bottom, head, AQUA);
            } else {
                guide(neutral, head, AQUA);
            }
        }
    }
}

fn guide(start: Pt, end: Pt, rgb: u32) {
    for i in 0..=7 {
        let t = i as f32 / 7.0;
        dot(
            (
                start.0 + (end.0 - start.0) * t,
                start.1 + (end.1 - start.1) * t,
            ),
            2.4,
            2.4,
            rgb,
        );
    }
}

fn glove_shape(point: Pt, size: f32, rgb: u32) {
    dot(point, size, size * 0.90, mix(rgb, 0x151622, 0.49));
    dot(
        (point.0 - size * 0.13, point.1 - size * 0.14),
        size * 0.85,
        size * 0.74,
        rgb,
    );
    dot(
        (point.0 - size * 0.28, point.1 - size * 0.32),
        size * 0.42,
        size * 0.24,
        mix(rgb, 0xffffff, 0.25),
    );
    line(
        (point.0 - size * 0.48, point.1 + size * 0.48),
        (point.0 + size * 0.53, point.1 + size * 0.39),
        mix(rgb, 0x151622, 0.60),
        (size / 8.0).max(1.0) as i32,
    );
}

fn floor(view: &View) {
    let p = |x, y, z| view.project((x, y, z)).0;
    if view.camera == Camera::Stance {
        let horizon = view.y + (view.height * 0.63) as i32;
        rect(
            view.x,
            horizon,
            view.width as i32,
            view.height as i32,
            FLOOR,
        );
        for index in -12..=12 {
            let x = view.x as f32 + view.width * 0.5;
            line(
                (x + index as f32 * 24.0, horizon as f32),
                (x + index as f32 * 74.0, view.y as f32 + view.height),
                0x48526a,
                1,
            );
        }
        for index in 1..=6 {
            let y = horizon as f32 + (index * index * 6) as f32;
            line(
                (view.x as f32, y),
                (view.x as f32 + view.width, y),
                0x48526a,
                1,
            );
        }
        for height in [0.72, 1.14, 1.49] {
            let y = view.y as f32 + view.height * (0.71 - height * 0.23);
            line(
                (view.x as f32, y),
                (view.x as f32 + view.width, y),
                0x536480,
                2,
            );
        }
        return;
    }
    let (back, front) = (
        4.4,
        if view.camera == Camera::First {
            -0.36
        } else {
            -2.05
        },
    );
    polygon(
        &[
            p(-2.6, 0.0, back),
            p(2.6, 0.0, back),
            p(2.6, 0.0, front),
            p(-2.6, 0.0, front),
        ],
        FLOOR,
    );
    for index in -5..=5 {
        let x = index as f32 * 0.5;
        line(p(x, 0.001, front), p(x, 0.001, back), 0x434f69, 1);
    }
    for index in 0..=13 {
        let z = back - index as f32 * 0.5;
        if z >= front {
            line(p(-2.6, 0.0, z), p(2.6, 0.0, z), 0x434f69, 1);
        }
    }
    let rope = if view.camera == Camera::First {
        0x7689ae
    } else {
        0x536480
    };
    let far = if view.camera == Camera::Left {
        2.57
    } else {
        -2.57
    };
    for height in [0.67, 1.03, 1.36] {
        line(p(-2.57, height, back), p(2.57, height, back), rope, 3);
        line(p(far, height, front), p(far, height, back), rope, 3);
        if view.camera == Camera::First {
            line(p(2.57, height, front), p(2.57, height, back), rope, 3);
        }
    }
    for x in [-2.57, 2.57] {
        capsule(
            p(x, 0.0, back),
            p(x, 1.44, back),
            view.height * 0.014,
            0x8594b5,
        );
    }
}

fn glove_motion(action: Move, progress: f32, lead_glove: bool) -> (f32, f32, f32) {
    let arc = motion_arc(progress);
    if action == Move::Guard {
        return (0.0, arc * 0.18, 0.0);
    }
    if !action.punch() || action.lead_hand() != lead_glove {
        return (0.0, 0.0, 0.0);
    }
    // First-person drills need distinct trajectories, just like the full-body rig.
    let (advance, lift) = match action {
        Move::LeadHook | Move::RearHook => (arc * 0.32, arc * 0.11),
        Move::LeadUppercut | Move::RearUppercut => {
            let chamber = (std::f32::consts::PI * (progress / 0.32).clamp(0.0, 1.0)).sin();
            (arc * 0.14, arc * 0.29 - chamber * 0.28)
        }
        _ => (arc * 0.17, arc * 0.25),
    };
    (advance, lift, arc)
}

fn paint_background(view: &View) {
    let h = view.height as i32;
    for i in 0..28 {
        rect(
            view.x,
            view.y + i * h / 28,
            view.width as i32,
            (i + 1) * h / 28 - i * h / 28,
            mix(0x171c30, 0x273959, i as f32 / 28.0),
        );
    }
    floor(view);
}

fn paint_first_person(view: &View, frame: Frame, guides: Guides, ghost: bool) {
    let (lean, drop) = get_bend(frame.player);
    let (action, progress) = frame
        .player
        .map_or((Move::Guard, 0.0), |m| (m.action, m.progress));
    let mirrored_lean = lean * frame.stance.mirror();
    for side in [-1.0, 1.0] {
        let hand = side * frame.stance.mirror() < 0.0;
        let origin = (
            view.x as f32 + view.width * (0.5 + side * 0.27),
            view.y as f32 + view.height * 0.77,
        );
        let (advance, lift, extend) = glove_motion(action, progress, hand);
        let glove = (
            origin.0 - side * advance * view.width + mirrored_lean * 19.0,
            origin.1 - lift * view.height + drop * 30.0,
        );
        let size = view.height * (0.104 - extend * 0.033);
        let elbow = (
            glove.0 + side * size * 1.1,
            view.y as f32 + view.height + size * 0.1,
        );
        if ghost {
            line(elbow, glove, AQUA, 1);
            outline(glove, size, size * 0.9);
        } else {
            capsule(elbow, glove, size * 0.53, 0x387280);
            glove_shape(glove, size, 0x71c7ca);
            if guides.guard {
                dot(origin, 3.0, 3.0, AQUA);
            }
            if extend > 0.0 && guides.punch {
                guide(origin, glove, ACCENT);
            }
        }
    }
}

fn paint_fighters(
    view: &View,
    frame: Frame,
    overlays: Guides,
    show_partner: bool,
    ghost: Option<Frame>,
) {
    if show_partner {
        let partner = Fighter {
            view,
            x: 0.0,
            z: frame.distance,
            facing: -1.0,
            stance: Stance::Orthodox,
            motion: frame.partner,
            rival: true,
        };
        partner.draw(
            Guides {
                feet: false,
                ..Guides::default()
            },
            false,
        );
    }
    for (pose, ghost) in [(Some(frame), false), (ghost, true)] {
        if let Some(pose) = pose {
            if view.camera == Camera::First {
                paint_first_person(view, pose, overlays, ghost);
            } else {
                let boxer = Fighter {
                    view,
                    x: pose.lateral * pose.stance.mirror(),
                    z: 0.0,
                    facing: 1.0,
                    stance: pose.stance,
                    motion: pose.player,
                    rival: false,
                };
                boxer.draw(overlays, ghost);
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
struct RingKey {
    camera: Camera,
    size: (i32, i32),
    scale: f32,
    projection: Pt,
}

impl RingKey {
    fn new(view: &View, scale: f32) -> Self {
        let projection = match view.camera {
            Camera::First => view.shift,
            Camera::Left | Camera::Right => (view.distance, 0.0),
            Camera::Stance => (0.0, 0.0),
        };
        Self {
            camera: view.camera,
            size: (view.width as i32, view.height as i32),
            scale,
            projection,
        }
    }
}

#[derive(Default)]
pub struct RingRenderer {
    previous: Option<RingKey>,
    cached: Option<(RingKey, Option<draw::Offscreen>)>,
}

pub struct Scene {
    pub camera: Camera,
    pub reduced_motion: bool,
    pub guides: Guides,
    pub show_partner: bool,
    pub ghost: Option<Frame>,
    pub scale: f32,
}

impl RingRenderer {
    fn background(&mut self, view: &View, scale: f32) {
        let key = RingKey::new(view, scale);
        let stable = self.previous.replace(key) == Some(key);
        if !self
            .cached
            .as_ref()
            .is_some_and(|(current, _)| *current == key)
            && stable
        {
            // Keep one surface and allocate only after consecutive identical projections.
            // During slips, pans or resize, draw the moving floor directly.
            let surface = draw::Offscreen::new(key.size.0, key.size.1);
            if let Some(surface) = &surface {
                surface.begin();
                paint_background(&View {
                    x: 0,
                    y: 0,
                    ..*view
                });
                surface.end();
            }
            self.cached = Some((key, surface));
        }
        if let Some((current, Some(surface))) = &self.cached
            && *current == key
        {
            surface.copy(view.x, view.y, key.size.0, key.size.1, 0, 0);
        } else {
            paint_background(view);
        }
    }

    pub fn render(&mut self, bounds: (i32, i32, i32, i32), frame: Frame, scene: Scene) {
        let (x, y, w, h) = bounds;
        if w <= 0 || h <= 0 {
            return;
        }
        let (lean, drop) = get_bend(frame.player);
        let view = View {
            camera: scene.camera,
            x,
            y,
            width: w as f32,
            height: h as f32,
            distance: frame.distance,
            shift: if scene.reduced_motion {
                (0.0, 0.0)
            } else {
                (
                    lean * frame.stance.mirror() * 0.43 + frame.lateral * 0.13,
                    -drop * 0.31,
                )
            },
        };
        draw::push_clip(x, y, w, h);
        self.background(&view, scene.scale);
        paint_fighters(&view, frame, scene.guides, scene.show_partner, scene.ghost);
        rect(x, y, w, 1, EDGE);
        rect(x, y + h - 1, w, 1, EDGE);
        draw::pop_clip();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fltk::prelude::*;

    #[test]
    fn stance_view_mirrors_lead_foot_around_boxer_center() {
        let view = View {
            camera: Camera::Stance,
            width: 800.0,
            height: 480.0,
            x: 0,
            y: 0,
            distance: 1.72,
            shift: (0.0, 0.0),
        };
        let mut boxer = Fighter {
            view: &view,
            x: 0.0,
            z: 0.0,
            facing: 1.0,
            stance: Stance::Orthodox,
            motion: None,
            rival: false,
        };
        let center = boxer.point(0.0, 0.0, 0.28);
        let orthodox = boxer.point(-0.23, 0.0, 0.28);
        boxer.stance = Stance::Southpaw;
        let southpaw = boxer.point(-0.23, 0.0, 0.28);
        assert!(orthodox.0 > center.0 && southpaw.0 < center.0);
        assert_eq!(orthodox.1, southpaw.1);
        assert!((orthodox.0 + southpaw.0 - center.0 * 2.0).abs() < 0.001);
    }
    #[test]
    fn stance_projection_keeps_an_extended_glove_with_its_fighter() {
        let view = View {
            camera: Camera::Stance,
            width: 800.0,
            height: 480.0,
            x: 0,
            y: 0,
            distance: 1.49,
            shift: (0.0, 0.0),
        };
        let boxer = Fighter {
            view: &view,
            x: 0.0,
            z: 0.0,
            facing: 1.0,
            stance: Stance::Orthodox,
            motion: None,
            rival: false,
        };
        assert_eq!(
            boxer.point(-0.2, 1.4, 0.73).0,
            boxer.point(-0.2, 1.4, 0.78).0
        );
    }

    #[test]
    fn first_person_distinguishes_the_three_punch_trajectories() {
        let straight = glove_motion(Move::Jab, 0.5, true);
        let hook = glove_motion(Move::LeadHook, 0.5, true);
        let uppercut = glove_motion(Move::LeadUppercut, 0.5, true);
        assert!(hook.0 > straight.0 && straight.0 > uppercut.0);
        assert!(uppercut.1 > straight.1 && straight.1 > hook.1);
        assert_eq!(glove_motion(Move::Jab, 0.5, false), (0.0, 0.0, 0.0));
    }
    #[test]
    fn resolved_punch_has_finite_extension_at_recovery() {
        assert_eq!(motion_arc(1.0).powf(1.65), 0.0);
    }
    #[test]
    #[ignore = "requires a graphical display and reports drawing time"]
    fn profile_ring_rendering() {
        let _app = fltk::app::App::default();
        let mut window = fltk::window::Window::new(0, 0, 838, 412, "Ring graphics benchmark");
        window.end();
        window.show();
        fltk::app::flush();
        let surface = draw::Offscreen::new(838, 412).expect("offscreen buffer");
        let frame = boxingtrainer::sim::lesson_frame(Stance::Orthodox, 16, 67).unwrap();
        let draw_repeated = |draw: &mut dyn FnMut()| {
            let start = std::time::Instant::now();
            surface.begin();
            for _ in 0..750 {
                draw();
            }
            surface.end();
            fltk::app::flush();
            start.elapsed().as_secs_f64() * 1000.0 / 750.0
        };
        for camera in Camera::ALL {
            let view = View {
                camera,
                width: 838.0,
                height: 412.0,
                x: 0,
                y: 0,
                distance: frame.distance,
                shift: (0.0, 0.0),
            };
            let ring = draw_repeated(&mut || paint_background(&view));
            let boxers =
                draw_repeated(&mut || paint_fighters(&view, frame, Guides::default(), true, None));
            let mut renderer = RingRenderer::default();
            let cached = draw_repeated(&mut || renderer.background(&view, 1.0));
            println!(
                "{}: ring {ring:.3} ms, cached ring {cached:.3} ms, fighters {boxers:.3} ms",
                camera.name()
            );
        }
    }
    #[test]
    fn ring_cache_key_tracks_only_the_active_projection() {
        let mut view = View {
            camera: Camera::First,
            width: 838.0,
            height: 412.0,
            x: 20,
            y: 126,
            distance: 1.72,
            shift: (0.0, 0.0),
        };
        let first = RingKey::new(&view, 1.0);
        view.distance -= 0.27;
        assert!(first == RingKey::new(&view, 1.0));
        assert!(first != RingKey::new(&view, 2.0));
        view.shift.0 = 0.01;
        assert!(first != RingKey::new(&view, 1.0));
        view.camera = Camera::Left;
        let side = RingKey::new(&view, 1.0);
        view.distance += 0.27;
        assert!(side != RingKey::new(&view, 1.0));
        view.camera = Camera::Stance;
        let stance = RingKey::new(&view, 1.0);
        view.distance -= 0.27;
        view.shift.0 = 0.0;
        assert!(stance == RingKey::new(&view, 1.0));
    }
    #[test]
    fn tall_ring_keeps_staggered_stance_in_the_viewport() {
        let view = View {
            camera: Camera::Stance,
            width: 588.0,
            height: 1400.0,
            x: 20,
            y: 126,
            distance: 1.49,
            shift: (0.0, 0.0),
        };
        for point in [(1.10, 1.40, 0.31), (-0.35, 1.40, 1.60)] {
            let ((x, _), _) = view.project(point);
            assert!((20.0..608.0).contains(&x));
        }
    }
}
