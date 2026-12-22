//! Movimento por molas: interrompível, contínuo e com repouso de verdade.

use eframe::egui::{Context, Id};
use std::sync::atomic::{AtomicBool, Ordering};

static REDUCED: AtomicBool = AtomicBool::new(false);

pub fn set_reduced(reduced: bool) {
    REDUCED.store(reduced, Ordering::Relaxed);
}

pub fn reduced() -> bool {
    REDUCED.load(Ordering::Relaxed)
}

#[derive(Clone, Copy)]
pub struct Feel {
    stiffness: f32,
    damping: f32,
}

/// Resposta a toque e cursor.
pub const SNAPPY: Feel = Feel {
    stiffness: 480.0,
    damping: 38.0,
};
/// Deslocamentos grandes.
pub const SOFT: Feel = Feel {
    stiffness: 130.0,
    damping: 21.0,
};
/// Líquido: passa do ponto e volta.
pub const LIQUID: Feel = Feel {
    stiffness: 46.0,
    damping: 6.5,
};

#[derive(Clone, Copy, Debug, Default)]
pub struct Spring {
    pub value: f32,
    pub velocity: f32,
}

impl Spring {
    pub fn at(value: f32) -> Self {
        Self { value, velocity: 0.0 }
    }

    /// Avança `dt` segundos. Devolve `true` enquanto houver movimento.
    pub fn step(&mut self, target: f32, dt: f32, feel: Feel) -> bool {
        const MAX_STEP: f32 = 1.0 / 240.0;
        let dt = dt.min(0.1);
        let steps = (dt / MAX_STEP).ceil().max(1.0);
        let h = dt / steps;
        for _ in 0..steps as u32 {
            let force = (target - self.value) * feel.stiffness - self.velocity * feel.damping;
            self.velocity += force * h;
            self.value += self.velocity * h;
        }
        let scale = target.abs().max(1.0);
        let moving = (target - self.value).abs() > 0.0008 * scale || self.velocity.abs() > 0.008 * scale;
        if !moving {
            *self = Self::at(target);
        }
        moving
    }
}

pub fn delta(ctx: &Context) -> f32 {
    ctx.input(|i| i.stable_dt).min(1.0 / 20.0)
}

/// Valor que persegue `target` entre quadros. Começa já no alvo.
/// Chame uma única vez por quadro para cada `id`.
pub fn spring(ctx: &Context, id: Id, target: f32, feel: Feel) -> f32 {
    let mut spring = ctx.data(|d| d.get_temp::<Spring>(id)).unwrap_or(Spring::at(target));
    if reduced() {
        spring = Spring::at(target);
    } else if spring.step(target, delta(ctx), feel) {
        ctx.request_repaint();
    }
    ctx.data_mut(|d| d.insert_temp(id, spring));
    spring.value
}

pub fn toggle(ctx: &Context, id: Id, on: bool, feel: Feel) -> f32 {
    spring(ctx, id, if on { 1.0 } else { 0.0 }, feel)
}

pub fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(4)
}

/// Entrada escalonada: item `index` de uma tela aberta em `since`.
pub fn entrance(ctx: &Context, since: f64, index: usize) -> f32 {
    if reduced() {
        return 1.0;
    }
    let elapsed = (ctx.input(|i| i.time) - since) as f32 - index.min(12) as f32 * 0.045;
    if elapsed < 0.5 {
        ctx.request_repaint();
    }
    ease_out(elapsed / 0.5)
}

pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settle(feel: Feel, dt: f32) -> (f32, f32) {
        let mut spring = Spring::at(0.0);
        let (mut time, mut peak) = (0.0, 0.0f32);
        while spring.step(1.0, dt, feel) {
            time += dt;
            peak = peak.max(spring.value);
            assert!(time < 5.0, "a mola nunca repousa");
        }
        assert_eq!(spring.value, 1.0);
        (time, peak)
    }

    #[test]
    fn springs_rest_at_any_frame_rate() {
        for feel in [SNAPPY, SOFT, LIQUID] {
            for dt in [1.0 / 240.0, 1.0 / 60.0, 1.0 / 15.0] {
                settle(feel, dt);
            }
        }
    }

    #[test]
    fn only_liquid_visibly_overshoots() {
        assert!(settle(SNAPPY, 1.0 / 60.0).1 < 1.03);
        assert!(settle(LIQUID, 1.0 / 60.0).1 > 1.1);
    }

    #[test]
    fn easing_is_bounded() {
        assert_eq!(ease_out(-1.0), 0.0);
        assert_eq!(ease_out(2.0), 1.0);
    }
}
