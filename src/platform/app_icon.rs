//! Desenho da marca (gota redonda com o nível da maré), feito por código.
//! Também é incluído pelo build.rs, então não depende de nada do app.

/// Cor da maré por nível: água, ouro-claro, âmbar, coral.
pub fn tide_rgb(level: f32) -> [u8; 3] {
    const STOPS: [(f32, [f32; 3]); 4] = [
        (0.64, [52.0, 214.0, 188.0]),
        (0.74, [206.0, 212.0, 104.0]),
        (0.82, [245.0, 177.0, 76.0]),
        (0.93, [255.0, 104.0, 86.0]),
    ];
    let mut color = STOPS[0].1;
    for pair in STOPS.windows(2) {
        let ((from, a), (to, b)) = (pair[0], pair[1]);
        let t = ((level - from) / (to - from)).clamp(0.0, 1.0);
        if level > from {
            color = std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t);
        }
    }
    color.map(|c| c.round() as u8)
}

/// Imagem RGBA (alfa não multiplicado) de `size` × `size`.
pub fn render(size: u32, level: f32, color: [u8; 3]) -> Vec<u8> {
    const SAMPLES: u32 = 4;
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let mut sum = [0.0f32; 4];
            for s in 0..SAMPLES * SAMPLES {
                let at = |v: u32, s: u32| ((v as f32 + (s as f32 + 0.5) / SAMPLES as f32) / size as f32) * 2.0 - 1.0;
                let [r, g, b, a] = sample(at(x, s % SAMPLES), at(y, s / SAMPLES), level, color);
                sum = [sum[0] + r * a, sum[1] + g * a, sum[2] + b * a, sum[3] + a];
            }
            let alpha = sum[3].max(1e-4);
            out.extend([sum[0] / alpha, sum[1] / alpha, sum[2] / alpha].map(|c| c as u8));
            out.push((sum[3] / (SAMPLES * SAMPLES) as f32 * 255.0) as u8);
        }
    }
    out
}

fn sample(x: f32, y: f32, level: f32, color: [u8; 3]) -> [f32; 4] {
    let radius = (x * x + y * y).sqrt() / 0.96;
    if radius > 1.0 {
        return [0.0; 4];
    }
    let color = color.map(f32::from);
    let shade = |k: f32| [color[0] * k, color[1] * k, color[2] * k, 1.0];
    if radius > 0.87 {
        return shade(1.0);
    }
    let surface = 0.75 - 1.5 * level.clamp(0.08, 0.92);
    if y > surface + 0.11 * (x * 3.6).sin() {
        shade(0.92)
    } else if y > surface - 0.13 - 0.10 * (x * 3.6 + 0.8).sin() {
        shade(0.5)
    } else {
        [17.0, 24.0, 25.0, 1.0]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_has_transparent_corners_and_opaque_center() {
        let image = render(32, 0.5, [1, 2, 3]);
        assert_eq!(image.len(), 32 * 32 * 4);
        assert_eq!(image[3], 0);
        assert_eq!(image[(16 * 32 + 16) * 4 + 3], 255);
    }

    #[test]
    fn color_goes_from_water_to_coral() {
        assert_eq!(tide_rgb(0.0), [52, 214, 188]);
        assert_eq!(tide_rgb(0.82), [245, 177, 76]);
        assert_eq!(tide_rgb(1.0), [255, 104, 86]);
    }
}
