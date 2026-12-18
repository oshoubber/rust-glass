//! Slider, stepper and drag value.

use std::ops::RangeInclusive;

use crate::accessibility::{Action, Role};
use crate::animation::Tuning;
use crate::color::Color;
use crate::context::{Cursor, Response, Sense};
use crate::geometry::{Rect, vec2};
use crate::input::Key;
use crate::material::Corner;
use crate::text::{TextStyle, Weight};
use crate::ui::{Ui, Widget};
use crate::widgets::text_edit::TextEdit;
use crate::widgets::thumb::{load_thumb, store_thumb, thumb_glass};

#[derive(Default, Clone)]
struct NumberEdit(String);

/// Slider with a droplet thumb. Double-click the thumb or press Enter
/// while focused for numeric entry. While held the thumb is a clear lens, so the
/// end of the filled track stays visible under the finger.
pub struct Slider<'a> {
    value: &'a mut f32,
    range: RangeInclusive<f32>,
    step: Option<f32>,
    width: Option<f32>,
    scale: f32,
    tint: Option<Color>,
    knob: Option<Color>,
    track: Option<Color>,
}

impl<'a> Slider<'a> {
    /// Creates a slider for `value` within `range`.
    pub fn new(value: &'a mut f32, range: RangeInclusive<f32>) -> Self {
        Self { value, range, step: None, width: None, scale: 1.0, tint: None, knob: None, track: None }
    }
    /// Snap to multiples of `s`.
    pub fn step(mut self, s: f32) -> Self {
        self.step = (s.is_finite() && s > 0.0).then_some(s);
        self
    }
    /// Sets the width. The default is the width left, at most 420.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }
    /// Enlarge track and thumb.
    pub fn scale(mut self, s: f32) -> Self {
        self.scale = s;
        self
    }
    /// Sets the color of the filled part. The default is the accent color.
    pub fn tint(mut self, color: Color) -> Self {
        self.tint = Some(color);
        self
    }
    /// Sets the color of the thumb at rest.
    pub fn thumb_color(mut self, color: Color) -> Self {
        self.knob = Some(color);
        self
    }
    /// Sets the color of the empty part of the track.
    pub fn track_color(mut self, color: Color) -> Self {
        self.track = Some(color);
        self
    }
}

impl Widget for Slider<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let k = self.scale.clamp(0.1, 10.0);
        let rest = vec2(37.0, 24.0) * k;
        let lifted = vec2(50.4, 34.6) * k;
        let track_h = 7.2 * k;
        let hit = (rest + vec2(7.0, 14.0)).max(vec2(44.0, 38.0));
        let inset = (hit.x * 0.5).max(lifted.x * 0.5 + 4.0);
        let w = self.width.unwrap_or_else(|| ui.available_width().clamp(80.0, 420.0)).max(2.0 * inset + 1.0);
        let h = hit.y.max(lifted.y + 8.0).max(ui.ctx.theme.control_height);
        let (lo, hi) = (*self.range.start(), *self.range.end());
        let span = (hi - lo).max(1e-6);
        let snap = |v: f32| {
            let v = v.clamp(lo, hi);
            if let Some(s) = self.step
                && v > lo
                && v < hi
            {
                return (lo + ((v - lo) / s).round() * s).clamp(lo, hi);
            }
            v
        };
        let before = *self.value;
        let id = ui.peek_id();
        if !ui.ctx.is_hidden()
            && let Some(mut edit) = ui.ctx.try_get::<Option<NumberEdit>>(id).flatten()
        {
            if ui.enabled && ui.ctx.focus == Some(id) {
                let commit = ui.ctx.input.key(Key::Enter) && ui.ctx.input.preedit.is_none();
                let hint = before.to_string();
                let old_height = std::mem::replace(&mut ui.ctx.theme.control_height, h);
                let mut r = ui.add(TextEdit::new(&mut edit.0).hint(&hint).width(w));
                ui.ctx.theme.control_height = old_height;
                if commit
                    && let Ok(value) = edit.0.trim().parse::<f32>()
                    && value.is_finite()
                {
                    *self.value = snap(value);
                }
                if !r.focused {
                    ui.ctx.set_focus(Some(id));
                    ui.ctx.request_repaint();
                }
                ui.ctx.set(id, r.focused.then_some(edit));
                r.changed = before != *self.value;
                return r;
            }
            ui.ctx.set(id, None::<NumberEdit>);
        }
        let mut r = ui.allocate_response(vec2(w, h), Sense::Drag);
        if ui.enabled {
            ui.ctx.focusable(id);
        }
        let mut d = load_thumb(ui.ctx, id);
        let ox = r.rect.min.x;
        let travel = w - 2.0 * inset;
        let to_x = |v: f32| inset + travel * ((v - lo) / span).clamp(0.0, 1.0);
        #[derive(Clone, Copy, Default)]
        struct Grab(f32);
        if ui.enabled && (r.double_clicked || (r.focused && ui.ctx.input.take_key(Key::Enter))) {
            ui.ctx.set(id, Some(NumberEdit::default()));
            ui.ctx.set_focus(Some(id));
            ui.ctx.request_repaint();
        } else if ui.enabled
            && (r.held || r.released)
            && let Some(p) = ui.ctx.input.release_position.or(r.pointer)
        {
            if r.pressed {
                ui.ctx.set(id, Grab(ui.ctx.input.press_origin.x - ox - to_x(before)));
            }
            let grab: Grab = ui.ctx.get(id);
            let x = p.x - ox - grab.0;
            if p.x != ui.ctx.input.press_origin.x || !r.pressed {
                *self.value = snap(lo + span * ((x - inset) / travel).clamp(0.0, 1.0));
            }
        }
        if ui.enabled && r.focused {
            let s = self.step.unwrap_or(span / 40.0);
            if ui.ctx.input.take_key(Key::Right) || ui.ctx.input.take_key(Key::Up) {
                *self.value = snap(*self.value + s);
            }
            if ui.ctx.input.take_key(Key::Left) || ui.ctx.input.take_key(Key::Down) {
                *self.value = snap(*self.value - s);
            }
            if ui.ctx.input.take_key(Key::Home) {
                *self.value = lo;
            }
            if ui.ctx.input.take_key(Key::End) {
                *self.value = hi;
            }
        }
        if ui.enabled
            && let Some(v) = ui.ctx.take_access_number(id)
            && v.is_finite()
        {
            *self.value = snap(v as f32);
        }
        if let Some(n) = ui.access(id, Role::Slider, r.rect) {
            n.numeric(*self.value as f64, lo as f64, hi as f64, self.step.map(|s| s as f64));
        }
        r.changed = before != *self.value;
        if r.hovered || r.held {
            ui.ctx.cursor = Cursor::Grab;
        }
        // Lift blends from the hovered size into the full lens. Keeping hover
        // active through a press avoids a second size pulse on release.
        let hover = ui.ctx.animate_bool(id.with("hover"), r.hovered || r.held, Tuning::SNAP);
        let rest = if ui.ctx.theme.reduce_motion { rest } else { rest * (1.0 + 0.06 * hover) };
        let target = to_x(*self.value);
        let follow = if r.held { Tuning::new(0.085, 1.0) } else { Tuning::new(0.24, 1.0) };
        let f = d.step(ui.ctx, target, follow, r.held, rest, lifted);
        store_thumb(ui.ctx, id, d);
        let px = ox + d.pos.value.clamp(inset, w - inset);

        let cy = r.rect.center().y;
        let accent = self.tint.unwrap_or(ui.ctx.theme.accent);
        let track_c = self.track.unwrap_or(ui.surface.strong_fill_color());
        let knob = self.knob.unwrap_or(ui.surface.thumb_color());
        let track = Rect::from_center_size(r.rect.center(), vec2(w, track_h));
        // The lift spring can be at rest while hover is still changing.
        // Rounding the edges independently shifts both the lens and its target.
        let center = vec2(px, cy);
        let thumb = Rect::from_center_size(center, f.size);
        ui.ctx.restrict_hit(id, Rect::from_center_size(center, hit));
        let knob = knob.lerp(accent, 0.18 * hover);
        let glass = thumb_glass(ui.ctx, thumb, &f, knob, k);
        let step = self.step;
        let mut p = ui.painter();
        p.fill(track, Corner::Circular(track_h), track_c);
        let fill = Rect { min: track.min, max: vec2(px.max(track.min.x + track_h), track.max.y) };
        p.fill(fill, Corner::Circular(track_h), accent);
        if let Some(s) = step {
            let n = (span / s).round() as i32;
            if (1..=12).contains(&n) {
                for i in 0..=n {
                    let x = ox + to_x(lo + s * i as f32);
                    let c = Color::black(0.16);
                    p.fill(
                        Rect::from_center_size(vec2(x, cy), vec2(2.0, 2.0) * k),
                        Corner::Circular(1.0 * k),
                        c,
                    );
                }
            }
        }
        p.glass(&glass);
        ui.focus_ring(r.id, thumb, Corner::Capsule);
        r
    }
}

/// Drag left and right, or use the arrows, to change a number.
pub struct DragValue<'a> {
    value: &'a mut f32,
    speed: f32,
    range: RangeInclusive<f32>,
    decimals: usize,
    suffix: &'a str,
}

impl<'a> DragValue<'a> {
    /// Creates a field for `value`.
    pub fn new(value: &'a mut f32) -> Self {
        Self { value, speed: 0.1, range: f32::MIN..=f32::MAX, decimals: 1, suffix: "" }
    }
    /// Sets how much the value changes per point of pointer movement.
    pub fn speed(mut self, speed: f32) -> Self {
        self.speed = speed;
        self
    }
    /// Keeps the value within `range`.
    pub fn range(mut self, range: RangeInclusive<f32>) -> Self {
        self.range = range;
        self
    }
    /// Sets the number of decimals shown.
    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = decimals;
        self
    }
    /// Shows `suffix` after the number, such as a unit.
    pub fn suffix(mut self, suffix: &'a str) -> Self {
        self.suffix = suffix;
        self
    }
}

impl Widget for DragValue<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let text = format!("{:.*}{}", self.decimals, *self.value, self.suffix);
        let st = TextStyle::new(ui.ctx.theme.body_size).weight(Weight::Medium);
        let l = ui.layout_text(&text, &st);
        let mut r = ui.allocate_response(vec2((l.size.x + 26.0).max(64.0), 30.0), Sense::Drag);
        ui.ctx.focusable(r.id);
        if r.hovered || r.held {
            ui.ctx.cursor = Cursor::ResizeHorizontal;
        }
        let (lo, hi) = (*self.range.start(), *self.range.end());
        let before = *self.value;
        if r.held {
            *self.value = (*self.value + r.delta.x * self.speed).clamp(lo, hi);
        }
        if r.focused {
            let d = ui.ctx.input.key(Key::Right) as i32 - ui.ctx.input.key(Key::Left) as i32;
            *self.value = (*self.value + d as f32 * self.speed).clamp(lo, hi);
        }
        if let Some(v) = ui.ctx.take_access_number(r.id) {
            *self.value = (v as f32).clamp(lo, hi);
        }
        if let Some(n) = ui.access(r.id, Role::SpinButton, r.rect) {
            n.numeric(*self.value as f64, lo as f64, hi as f64, Some(self.speed as f64)).value(text.clone());
        }
        r.changed = before != *self.value;
        let gel = crate::widgets::press::PressEffect::update(ui.ctx, &r, 0.6);
        let (c, t) = (ui.surface.fill_color(), ui.surface.text_color());
        let mut p = ui.painter();
        p.fill(gel.rect, 9.0, c.fade(1.0 + gel.hover * 0.6));
        p.text_centered(gel.rect, &l, t, gel.scale);
        ui.focus_ring(r.id, gel.rect, 9.0);
        r
    }
}

/// Minus and plus buttons on one capsule.
pub struct Stepper<'a> {
    value: &'a mut i32,
    range: RangeInclusive<i32>,
}

impl<'a> Stepper<'a> {
    /// Creates a stepper that changes `value` by one within `range`.
    pub fn new(value: &'a mut i32, range: RangeInclusive<i32>) -> Self {
        Self { value, range }
    }
}

impl Widget for Stepper<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let size = vec2(92.0, 32.0);
        let rect = ui.allocate(size);
        let id = ui.next_id();
        let mut res = ui.interact(id, rect, Sense::Hover);
        let mid = rect.center().x;
        let l = Rect { min: rect.min, max: vec2(mid, rect.max.y) };
        let rr = Rect { min: vec2(mid, rect.min.y), max: rect.max };
        let a = ui.interact(id.with(0), l, Sense::Click);
        let b = ui.interact(id.with(1), rr, Sense::Click);
        let before = *self.value;
        if a.clicked || ui.ctx.access_requested(id, &Action::Decrement) {
            *self.value -= 1;
        }
        if b.clicked || ui.ctx.access_requested(id, &Action::Increment) {
            *self.value += 1;
        }
        if let Some(v) = ui.ctx.take_access_number(id) {
            *self.value = v.round() as i32;
        }
        *self.value = (*self.value).clamp(*self.range.start(), *self.range.end());
        let (lo, hi) = (*self.range.start() as f64, *self.range.end() as f64);
        if let Some(n) = ui.access(id, Role::SpinButton, rect) {
            n.numeric(*self.value as f64, lo, hi, Some(1.0));
        }
        if let Some(n) = ui.access(a.id, Role::Button, l) {
            n.label("Decrease");
        }
        if let Some(n) = ui.access(b.id, Role::Button, rr) {
            n.label("Increase");
        }
        res.changed = before != *self.value;
        let ga = crate::widgets::press::PressEffect::update(ui.ctx, &a, 1.0);
        let gb = crate::widgets::press::PressEffect::update(ui.ctx, &b, 1.0);
        let mut bar = rect;
        for g in [&ga, &gb] {
            if g.amount.abs() > 0.001 {
                bar = bar.union(g.rect);
            }
        }
        let can = (*self.value > *self.range.start(), *self.value < *self.range.end());
        let mut color = ui.surface.text_color();
        if ui.surface.is_glass() {
            let c = ui.surface.fill_color();
            ui.painter().fill(bar, Corner::Capsule, c);
        } else {
            let m = ui.ctx.theme.regular;
            let mut g = crate::material::Glass::new(bar, Corner::Capsule, m);
            color = ui.ctx.prepare_glass(id, &mut g, true).surface().text_color();
            g.brightness = 0.02 * ga.amount.max(gb.amount).max(0.0);
            g.glow = ga.glow.into_iter().chain(gb.glow).max_by(|a, b| a.1.total_cmp(&b.1));
            ui.painter().glass(&g);
        }
        let sep = color.alpha(0.16);
        let mut p = ui.painter();
        p.icon(
            ga.rect.center(),
            16.0 * ga.scale,
            crate::icon::Icon::Minus,
            color.fade(if can.0 { 1.0 } else { 0.3 }),
        );
        p.icon(
            gb.rect.center(),
            16.0 * gb.scale,
            crate::icon::Icon::Plus,
            color.fade(if can.1 { 1.0 } else { 0.3 }),
        );
        p.line(vec2(mid, rect.min.y + 8.0), vec2(mid, rect.max.y - 8.0), 1.0, sep);
        res
    }
}

impl Ui<'_> {
    /// Adds a slider for `value` within `range`.
    pub fn slider(&mut self, value: &mut f32, range: RangeInclusive<f32>) -> Response {
        self.add(Slider::new(value, range))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::Event;
    use crate::prelude::{Context, region};
    use crate::{Vec2, rect};

    // Inspect the geometry sent to the glass shader, including any pixel rounding.
    fn frame(ctx: &mut Context, scale: f32, point: Vec2) -> (Vec2, f32) {
        let time = ctx.time + 1.0 / 240.0;
        ctx.begin_frame(vec2(400., 120.), scale, time, &[Event::PointerMoved(point)]);
        let mut value = 0.5;
        region(ctx, "slider", rect(10., 10., 300., 80.), |ui| {
            ui.slider(&mut value, 0.0..=1.0);
        });
        ctx.end_frame();
        let shape = ctx.paint.data.gshapes[0];
        (vec2(shape.center[0], shape.center[1]), shape.half[0] * 2.)
    }

    #[test]
    fn hover_is_centered_and_continuous_through_reversal() {
        for scale in [1., 1.25, 1.5, 2.] {
            let mut ctx = Context::new();
            let outside = vec2(60., 31.);
            let (center, rest) = frame(&mut ctx, scale, outside);
            let inside = center / scale + vec2(21.9, 0.);
            let mut last = rest;
            // Reverse while entering, then complete a full enter and exit.
            for (point, count) in [(inside, 12), (outside, 8), (inside, 100), (outside, 100)] {
                for i in 0..count {
                    let (at, width) = frame(&mut ctx, scale, point);
                    assert!((at - center).length() < 0.001, "center moved at {scale}x: {center:?} -> {at:?}");
                    if count == 12 {
                        assert!(width > last, "repeated hover pose on frame {i} at {scale}x");
                    }
                    assert!((width - last).abs() < 0.2 * scale);
                    last = width;
                }
                if count == 100 {
                    assert!(!ctx.wants_repaint());
                    if point == inside {
                        assert!(last > rest);
                    }
                }
            }
            assert_eq!(last, rest);
        }
    }

    #[test]
    fn reduced_motion_keeps_hover_geometry_still() {
        let mut ctx = Context::new();
        ctx.theme.reduce_motion = true;
        let idle = frame(&mut ctx, 1.25, Vec2::ZERO);
        for _ in 0..100 {
            assert_eq!(frame(&mut ctx, 1.25, vec2(160., 31.)), idle);
        }
        assert!(!ctx.wants_repaint());
    }
}
