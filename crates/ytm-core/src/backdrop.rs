use crate::theme::Theme;

/// Full Kawarp shader source extracted verbatim from shipped ytm-rs binary (GLSL + WGSL).
pub const KAWARP_SHADERS_RAW: &str = include_str!("../../../assets/shaders/kawarp_all.txt");

pub fn extract_wgsl_shader() -> &'static str {
    let slice = if let Some(pos) = KAWARP_SHADERS_RAW.find("struct U {") {
        &KAWARP_SHADERS_RAW[pos..]
    } else {
        KAWARP_SHADERS_RAW
    };
    if let Some(end) = slice.rfind('}') {
        &slice[..=end]
    } else {
        slice.trim_end()
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KawarpUniforms {
    pub resolution: [f32; 2],
    pub time: f32,
    pub speed: f32,
    pub color1: [f32; 4],
    pub color2: [f32; 4],
    pub color3: [f32; 4],
    pub color4: [f32; 4],
    pub intensity: f32,
    pub saturation: f32,
    pub scale: f32,
    pub dither: f32,
    pub reactive: f32,
    pub dark_mode: f32,
    pub _pad: [f32; 2],
}

impl Default for KawarpUniforms {
    fn default() -> Self {
        Self {
            resolution: [1080.0, 1920.0],
            time: 0.0,
            speed: 1.0,
            color1: [0.32, 0.16, 0.54, 1.0],
            color2: [0.10, 0.34, 0.52, 1.0],
            color3: [0.46, 0.14, 0.32, 1.0],
            color4: [0.06, 0.07, 0.12, 1.0],
            intensity: 0.85,
            saturation: 1.2,
            scale: 1.0,
            dither: 0.02,
            reactive: 0.0,
            dark_mode: 1.0,
            _pad: [0.0; 2],
        }
    }
}

pub struct BackdropAnimator {
    pub current: KawarpUniforms,
    pub target_palette: [[f32; 4]; 4],
    pub smoothed_energy: f32,
}

impl Default for BackdropAnimator {
    fn default() -> Self {
        let def = KawarpUniforms::default();
        Self {
            target_palette: [def.color1, def.color2, def.color3, def.color4],
            current: def,
            smoothed_energy: 0.0,
        }
    }
}

impl BackdropAnimator {
    pub fn set_palette(&mut self, palette: [[f32; 4]; 4]) {
        self.target_palette = palette;
    }

    pub fn step(&mut self, dt_secs: f32, audio_energy: f32, theme: &Theme, speed_mult: f32, dark_mode: bool) {
        let dt = dt_secs.clamp(0.0, 0.1);
        let beat_thresh = theme.background.beat_threshold.unwrap_or(0.08);
        let reactive_gain = theme.background.reactive.unwrap_or(0.45);
        let beat = ((audio_energy - beat_thresh).max(0.0) * 3.0).min(1.0);
        self.smoothed_energy += (beat - self.smoothed_energy) * (dt * 8.0).min(1.0);

        let base_speed = theme.background.speed.unwrap_or(1.0) * speed_mult.max(0.0);
        let audio_speed = theme.background.audio_speed.unwrap_or(0.4);
        self.current.speed = base_speed * (1.0 + self.smoothed_energy * audio_speed);
        self.current.time += dt * self.current.speed;
        self.current.reactive = self.smoothed_energy * reactive_gain;
        self.current.intensity = theme.background.intensity.unwrap_or(0.85);
        self.current.saturation = theme.background.saturation.unwrap_or(1.2);
        self.current.scale = theme.background.scale.unwrap_or(1.0);
        self.current.dither = theme.background.dither.unwrap_or(0.02);
        self.current.dark_mode = if dark_mode { 1.0 } else { 0.0 };

        let blend = (dt * 2.5).min(1.0);
        self.current.color1 = lerp4(self.current.color1, self.target_palette[0], blend);
        self.current.color2 = lerp4(self.current.color2, self.target_palette[1], blend);
        self.current.color3 = lerp4(self.current.color3, self.target_palette[2], blend);
        self.current.color4 = lerp4(self.current.color4, self.target_palette[3], blend);
    }
}

fn lerp4(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
        a[3] + (b[3] - a[3]) * t,
    ]
}

/// Extracts 4 visually distinct vivid colors from RGBA/RGB pixels for Kawarp & accent theming.
pub fn extract_palette_from_rgb(pixels: &[u8], channels: usize) -> [[f32; 4]; 4] {
    if pixels.len() < channels * 4 || channels < 3 {
        return KawarpAnimatorDefault::palette();
    }
    let step = (pixels.len() / channels / 256).max(1);
    // 12 hue buckets x 3 brightness bands -> simple vivid color clustering
    let mut buckets: Vec<(f32, [f32; 3], f32)> = vec![(0.0, [0.0; 3], 0.0); 18];
    let mut idx = 0usize;
    while idx + channels <= pixels.len() {
        let r = f32::from(pixels[idx]) / 255.0;
        let g = f32::from(pixels[idx + 1]) / 255.0;
        let b = f32::from(pixels[idx + 2]) / 255.0;
        let max_c = r.max(g).max(b);
        let min_c = r.min(g).min(b);
        let chroma = max_c - min_c;
        let luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        // Skip near-black / near-white letterboxing
        if luma > 0.06 && luma < 0.94 {
            let hue = if chroma < 0.05 {
                12
            } else if max_c == r {
                (((g - b) / chroma).rem_euclid(6.0) * 2.0) as usize
            } else if max_c == g {
                ((((b - r) / chroma) + 2.0) * 2.0) as usize
            } else {
                ((((r - g) / chroma) + 4.0) * 2.0) as usize
            };
            let bi = if luma < 0.25 {
                13
            } else if chroma < 0.1 {
                14
            } else {
                hue.min(11)
            };
            let weight = 0.35 + chroma * 2.2;
            buckets[bi].0 += weight;
            buckets[bi].1[0] += r * weight;
            buckets[bi].1[1] += g * weight;
            buckets[bi].1[2] += b * weight;
            buckets[bi].2 += weight;
        }
        idx += channels * step;
    }

    let mut ranked: Vec<(f32, [f32; 3])> = buckets
        .into_iter()
        .filter(|b| b.2 > 0.0)
        .map(|b| (b.0, [b.1[0] / b.2, b.1[1] / b.2, b.1[2] / b.2]))
        .collect();
    ranked.sort_by(|a, b| b.0.total_cmp(&a.0));

    let def = KawarpAnimatorDefault::palette();
    if ranked.is_empty() {
        return def;
    }
    let mut out = def;
    for i in 0..4 {
        let pick = &ranked[i % ranked.len()].1;
        out[i] = [pick[0], pick[1], pick[2], 1.0];
    }
    out
}

struct KawarpAnimatorDefault;
impl KawarpAnimatorDefault {
    fn palette() -> [[f32; 4]; 4] {
        let d = KawarpUniforms::default();
        [d.color1, d.color2, d.color3, d.color4]
    }
}

#[cfg(test)]
mod tests {
    use super::extract_wgsl_shader;

    #[test]
    fn wgsl_shader_extract_has_no_trailing_grid_size_literal() {
        let wgsl = extract_wgsl_shader().replace("GRID_SIZE", "32");
        assert!(wgsl.contains("const GRID: u32 = 32u;"));
        assert!(wgsl.trim_end().ends_with('}'));
    }
}
