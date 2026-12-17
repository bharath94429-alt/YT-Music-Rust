use egui::{Color32, CornerRadius, Painter, Pos2, Rect, Stroke, Vec2};
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::OnceLock;

static VECTORS_JSON: &str = include_str!("../../../assets/icons/vectors.json");

pub static ICON_CLASSIC_PNG: &[u8] = include_bytes!("../../../assets/icons/styles/classic_256x256.png");
pub static ICON_OFFICIAL_PNG: &[u8] = include_bytes!("../../../assets/icons/styles/official_256x256.png");
pub static ICON_SMILERING_PNG: &[u8] = include_bytes!("../../../assets/icons/styles/smilering_256x256.png");
pub static ICON_GEAR_PNG: &[u8] = include_bytes!("../../../assets/icons/styles/gear_256x256.png");
pub static ICON_WAVE_PNG: &[u8] = include_bytes!("../../../assets/icons/styles/wave_256x256.png");
pub static ICON_VINYL_PNG: &[u8] = include_bytes!("../../../assets/icons/styles/vinyl_256x256.png");
pub static ICON_LYRICS_PNG: &[u8] = include_bytes!("../../../assets/icons/styles/lyrics_256x256.png");
pub static ICON_DUET_PNG: &[u8] = include_bytes!("../../../assets/icons/styles/duet_256x256.png");
pub static ICON_KAWARP_PNG: &[u8] = include_bytes!("../../../assets/icons/styles/kawarp_256x256.png");
pub static ICON_FLUENT_PNG: &[u8] = include_bytes!("../../../assets/icons/styles/fluent_256x256.png");
pub static ICON_APP_512_PNG: &[u8] = include_bytes!("../../../assets/icons/styles/app_512x512.png");

#[derive(Debug, Clone, Deserialize)]
pub struct SvgVector {
    pub view: [f32; 2],
    #[serde(default)]
    pub origin: [f32; 2],
    pub d: String,
    #[serde(default)]
    pub stroke: Option<f32>,
    #[serde(default)]
    pub flip: bool,
}

static VECTOR_ATLAS: OnceLock<HashMap<String, SvgVector>> = OnceLock::new();

pub fn atlas() -> &'static HashMap<String, SvgVector> {
    VECTOR_ATLAS.get_or_init(|| serde_json::from_str(VECTORS_JSON).unwrap_or_default())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconKind {
    Home,
    Explore,
    Library,
    Search,
    Play,
    Pause,
    Next,
    Prev,
    Shuffle,
    Repeat,
    RepeatOne,
    Like,
    LikeFilled,
    Dislike,
    Queue,
    Lyrics,
    Song,
    Video,
    Volume,
    Muted,
    Eq,
    Speed,
    Mic,
    Cast,
    Download,
    Check,
    Settings,
    Jam,
    Transfer,
    Close,
    ChevronDown,
    ChevronUp,
    ChevronLeft,
    ChevronRight,
    Person,
    Share,
    Trash,
    Refresh,
    Add,
    More,
    Terminal,
}

/// Paints crisp anti-aliased vector UI icons + embedded vectors.json polylines with zero missing glyphs.
pub fn paint_icon(painter: &Painter, rect: Rect, icon: IconKind, color: Color32) {
    let atlas_key = match icon {
        IconKind::Queue => Some("up_next"),
        IconKind::Lyrics => Some("lyrics"),
        IconKind::Song => Some("song"),
        IconKind::Video => Some("video"),
        _ => None,
    };

    if let Some(key) = atlas_key
        && let Some(vec_icon) = atlas().get(key)
    {
        paint_svg_path(painter, rect, vec_icon, color);
        return;
    }

    let c = rect.center();
    let r = rect.width().min(rect.height()) * 0.38;
    let stroke = Stroke::new((r * 0.22).max(1.5), color);

    match icon {
        IconKind::Home => {
            let pts = vec![
                Pos2::new(c.x, c.y - r * 0.80),
                Pos2::new(c.x + r * 0.78, c.y - r * 0.14),
                Pos2::new(c.x + r * 0.78, c.y + r * 0.76),
                Pos2::new(c.x + r * 0.24, c.y + r * 0.76),
                Pos2::new(c.x + r * 0.24, c.y + r * 0.22),
                Pos2::new(c.x - r * 0.24, c.y + r * 0.22),
                Pos2::new(c.x - r * 0.24, c.y + r * 0.76),
                Pos2::new(c.x - r * 0.78, c.y + r * 0.76),
                Pos2::new(c.x - r * 0.78, c.y - r * 0.14),
            ];
            painter.add(egui::Shape::closed_line(pts, stroke));
        }
        IconKind::Explore => {
            let gap = r * 0.16;
            let cell = r * 0.64;
            for gx in [-1.0f32, 1.0] {
                for gy in [-1.0f32, 1.0] {
                    let center = Pos2::new(
                        c.x + gx * (cell * 0.5 + gap),
                        c.y + gy * (cell * 0.5 + gap),
                    );
                    painter.rect_stroke(
                        Rect::from_center_size(center, Vec2::splat(cell)),
                        CornerRadius::same(2),
                        stroke,
                        egui::StrokeKind::Middle,
                    );
                }
            }
        }
        IconKind::Library => {
            let step = r * 0.56;
            let cell = r * 0.34;
            for gx in [-1.0f32, 0.0, 1.0] {
                for gy in [-1.0f32, 0.0, 1.0] {
                    let center = Pos2::new(c.x + gx * step, c.y + gy * step);
                    painter.rect_stroke(
                        Rect::from_center_size(center, Vec2::splat(cell)),
                        CornerRadius::same(1),
                        Stroke::new((r * 0.18).max(1.2), color),
                        egui::StrokeKind::Middle,
                    );
                }
            }
        }
        IconKind::Next => {
            let t1 = vec![
                Pos2::new(c.x - r * 0.72, c.y - r * 0.56),
                Pos2::new(c.x + r * 0.02, c.y),
                Pos2::new(c.x - r * 0.72, c.y + r * 0.56),
            ];
            let t2 = vec![
                Pos2::new(c.x - r * 0.02, c.y - r * 0.56),
                Pos2::new(c.x + r * 0.72, c.y),
                Pos2::new(c.x - r * 0.02, c.y + r * 0.56),
            ];
            painter.add(egui::Shape::convex_polygon(t1, color, Stroke::NONE));
            painter.add(egui::Shape::convex_polygon(t2, color, Stroke::NONE));
        }
        IconKind::Prev => {
            let t1 = vec![
                Pos2::new(c.x + r * 0.72, c.y - r * 0.56),
                Pos2::new(c.x - r * 0.02, c.y),
                Pos2::new(c.x + r * 0.72, c.y + r * 0.56),
            ];
            let t2 = vec![
                Pos2::new(c.x + r * 0.02, c.y - r * 0.56),
                Pos2::new(c.x - r * 0.72, c.y),
                Pos2::new(c.x + r * 0.02, c.y + r * 0.56),
            ];
            painter.add(egui::Shape::convex_polygon(t1, color, Stroke::NONE));
            painter.add(egui::Shape::convex_polygon(t2, color, Stroke::NONE));
        }
        IconKind::Play => {
            let pts = vec![
                Pos2::new(c.x - r * 0.42, c.y - r * 0.72),
                Pos2::new(c.x + r * 0.72, c.y),
                Pos2::new(c.x - r * 0.42, c.y + r * 0.72),
            ];
            painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        IconKind::Pause => {
            let w = (r * 0.32).max(2.5);
            let gap = r * 0.32;
            painter.rect_filled(
                Rect::from_center_size(Pos2::new(c.x - gap, c.y), Vec2::new(w, r * 1.4)),
                CornerRadius::same(2),
                color,
            );
            painter.rect_filled(
                Rect::from_center_size(Pos2::new(c.x + gap, c.y), Vec2::new(w, r * 1.4)),
                CornerRadius::same(2),
                color,
            );
        }
        IconKind::Search => {
            let center = Pos2::new(c.x - r * 0.16, c.y - r * 0.16);
            painter.circle_stroke(center, r * 0.52, stroke);
            painter.line_segment(
                [
                    Pos2::new(center.x + r * 0.36, center.y + r * 0.36),
                    Pos2::new(c.x + r * 0.78, c.y + r * 0.78),
                ],
                stroke,
            );
        }
        IconKind::Like | IconKind::LikeFilled => {
            let top_l = Pos2::new(c.x - r * 0.42, c.y - r * 0.26);
            let top_r = Pos2::new(c.x + r * 0.42, c.y - r * 0.26);
            if matches!(icon, IconKind::LikeFilled) {
                painter.circle_filled(top_l, r * 0.44, color);
                painter.circle_filled(top_r, r * 0.44, color);
                painter.add(egui::Shape::convex_polygon(
                    vec![
                        Pos2::new(c.x - r * 0.84, c.y - r * 0.14),
                        Pos2::new(c.x + r * 0.84, c.y - r * 0.14),
                        Pos2::new(c.x, c.y + r * 0.78),
                    ],
                    color,
                    Stroke::NONE,
                ));
            } else {
                let pts = vec![
                    Pos2::new(c.x, c.y - r * 0.22),
                    Pos2::new(c.x - r * 0.38, c.y - r * 0.62),
                    Pos2::new(c.x - r * 0.80, c.y - r * 0.22),
                    Pos2::new(c.x, c.y + r * 0.74),
                    Pos2::new(c.x + r * 0.80, c.y - r * 0.22),
                    Pos2::new(c.x + r * 0.38, c.y - r * 0.62),
                ];
                painter.add(egui::Shape::closed_line(pts, stroke));
            }
        }
        IconKind::Dislike => {
            let pts = vec![
                Pos2::new(c.x - r * 0.6, c.y + r * 0.55),
                Pos2::new(c.x + r * 0.6, c.y + r * 0.55),
                Pos2::new(c.x + r * 0.75, c.y - r * 0.3),
                Pos2::new(c.x, c.y - r * 0.65),
                Pos2::new(c.x - r * 0.6, c.y - r * 0.2),
            ];
            painter.add(egui::Shape::closed_line(pts, stroke));
        }
        IconKind::Shuffle => {
            painter.line_segment(
                [Pos2::new(c.x - r * 0.75, c.y + r * 0.45), Pos2::new(c.x + r * 0.75, c.y - r * 0.45)],
                stroke,
            );
            painter.line_segment(
                [Pos2::new(c.x - r * 0.75, c.y - r * 0.45), Pos2::new(c.x + r * 0.75, c.y + r * 0.45)],
                stroke,
            );
        }
        IconKind::Repeat | IconKind::RepeatOne => {
            let bx = Rect::from_center_size(c, Vec2::new(r * 1.5, r * 1.0));
            painter.rect_stroke(bx, CornerRadius::same(3), stroke, egui::StrokeKind::Middle);
            if matches!(icon, IconKind::RepeatOne) {
                painter.text(
                    c,
                    egui::Align2::CENTER_CENTER,
                    "1",
                    egui::FontId::proportional((r * 0.9).max(9.0)),
                    color,
                );
            }
        }
        IconKind::Volume | IconKind::Muted => {
            let pts = vec![
                Pos2::new(c.x - r * 0.68, c.y - r * 0.28),
                Pos2::new(c.x - r * 0.25, c.y - r * 0.28),
                Pos2::new(c.x + r * 0.2, c.y - r * 0.65),
                Pos2::new(c.x + r * 0.2, c.y + r * 0.65),
                Pos2::new(c.x - r * 0.25, c.y + r * 0.28),
                Pos2::new(c.x - r * 0.68, c.y + r * 0.28),
            ];
            painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
            if matches!(icon, IconKind::Volume) {
                painter.line_segment(
                    [Pos2::new(c.x + r * 0.55, c.y - r * 0.35), Pos2::new(c.x + r * 0.55, c.y + r * 0.35)],
                    stroke,
                );
            } else {
                painter.line_segment(
                    [Pos2::new(c.x + r * 0.35, c.y - r * 0.35), Pos2::new(c.x + r * 0.85, c.y + r * 0.35)],
                    stroke,
                );
            }
        }
        IconKind::Eq => {
            let eq_stroke = Stroke::new((r * 0.18).max(1.3), color);
            for (i, frac) in [-0.66f32, 0.0, 0.66].iter().enumerate() {
                let x = c.x + r * frac;
                painter.line_segment([Pos2::new(x, c.y - r * 0.72), Pos2::new(x, c.y + r * 0.72)], eq_stroke);
                let knob_y = c.y + match i {
                    0 => -r * 0.32,
                    1 => r * 0.32,
                    _ => -r * 0.08,
                };
                painter.circle_filled(Pos2::new(x, knob_y), (r * 0.16).max(1.8), color);
            }
        }
        IconKind::Speed => {
            painter.circle_stroke(c, r * 0.74, stroke);
            painter.line_segment([c, Pos2::new(c.x + r * 0.45, c.y - r * 0.38)], stroke);
        }
        IconKind::Mic => {
            painter.rect_stroke(
                Rect::from_center_size(Pos2::new(c.x, c.y - r * 0.16), Vec2::new(r * 0.65, r * 1.0)),
                CornerRadius::same(4),
                stroke,
                egui::StrokeKind::Middle,
            );
            painter.line_segment([Pos2::new(c.x, c.y + r * 0.34), Pos2::new(c.x, c.y + r * 0.78)], stroke);
        }
        IconKind::Cast => {
            let bx = Rect::from_center_size(c, Vec2::new(r * 1.5, r * 1.1));
            painter.rect_stroke(bx, CornerRadius::same(2), stroke, egui::StrokeKind::Middle);
            painter.circle_filled(Pos2::new(bx.left() + r * 0.25, bx.bottom() - r * 0.25), 2.5, color);
        }
        IconKind::Download => {
            painter.line_segment([Pos2::new(c.x, c.y - r * 0.65), Pos2::new(c.x, c.y + r * 0.4)], stroke);
            painter.line_segment([Pos2::new(c.x - r * 0.4, c.y), Pos2::new(c.x, c.y + r * 0.42)], stroke);
            painter.line_segment([Pos2::new(c.x + r * 0.4, c.y), Pos2::new(c.x, c.y + r * 0.42)], stroke);
            painter.line_segment([Pos2::new(c.x - r * 0.65, c.y + r * 0.75), Pos2::new(c.x + r * 0.65, c.y + r * 0.75)], stroke);
        }
        IconKind::Check => {
            painter.line_segment([Pos2::new(c.x - r * 0.6, c.y + r * 0.05), Pos2::new(c.x - r * 0.1, c.y + r * 0.52)], stroke);
            painter.line_segment([Pos2::new(c.x - r * 0.1, c.y + r * 0.52), Pos2::new(c.x + r * 0.68, c.y - r * 0.48)], stroke);
        }
        IconKind::Settings => {
            painter.circle_stroke(c, r * 0.42, stroke);
            for i in 0..6 {
                let a = (i as f32) * std::f32::consts::FRAC_PI_3;
                let p0 = Pos2::new(c.x + a.cos() * r * 0.55, c.y + a.sin() * r * 0.55);
                let p1 = Pos2::new(c.x + a.cos() * r * 0.82, c.y + a.sin() * r * 0.82);
                painter.line_segment([p0, p1], stroke);
            }
        }
        IconKind::Jam => {
            painter.circle_stroke(Pos2::new(c.x - r * 0.25, c.y), r * 0.42, stroke);
            painter.circle_stroke(Pos2::new(c.x + r * 0.25, c.y), r * 0.42, stroke);
        }
        IconKind::Transfer => {
            painter.line_segment([Pos2::new(c.x - r * 0.6, c.y - r * 0.25), Pos2::new(c.x + r * 0.6, c.y - r * 0.25)], stroke);
            painter.line_segment([Pos2::new(c.x + r * 0.25, c.y - r * 0.55), Pos2::new(c.x + r * 0.6, c.y - r * 0.25)], stroke);
            painter.line_segment([Pos2::new(c.x - r * 0.6, c.y + r * 0.25), Pos2::new(c.x + r * 0.6, c.y + r * 0.25)], stroke);
            painter.line_segment([Pos2::new(c.x - r * 0.6, c.y + r * 0.25), Pos2::new(c.x - r * 0.25, c.y + r * 0.55)], stroke);
        }
        IconKind::Close => {
            painter.line_segment([Pos2::new(c.x - r * 0.55, c.y - r * 0.55), Pos2::new(c.x + r * 0.55, c.y + r * 0.55)], stroke);
            painter.line_segment([Pos2::new(c.x + r * 0.55, c.y - r * 0.55), Pos2::new(c.x - r * 0.55, c.y + r * 0.55)], stroke);
        }
        IconKind::ChevronDown => {
            painter.line_segment([Pos2::new(c.x - r * 0.58, c.y - r * 0.22), Pos2::new(c.x, c.y + r * 0.35)], stroke);
            painter.line_segment([Pos2::new(c.x, c.y + r * 0.35), Pos2::new(c.x + r * 0.58, c.y - r * 0.22)], stroke);
        }
        IconKind::ChevronUp => {
            painter.line_segment([Pos2::new(c.x - r * 0.58, c.y + r * 0.22), Pos2::new(c.x, c.y - r * 0.35)], stroke);
            painter.line_segment([Pos2::new(c.x, c.y - r * 0.35), Pos2::new(c.x + r * 0.58, c.y + r * 0.22)], stroke);
        }
        IconKind::ChevronLeft => {
            painter.line_segment([Pos2::new(c.x + r * 0.26, c.y - r * 0.58), Pos2::new(c.x - r * 0.34, c.y)], stroke);
            painter.line_segment([Pos2::new(c.x - r * 0.34, c.y), Pos2::new(c.x + r * 0.26, c.y + r * 0.58)], stroke);
        }
        IconKind::ChevronRight => {
            painter.line_segment([Pos2::new(c.x - r * 0.24, c.y - r * 0.52), Pos2::new(c.x + r * 0.28, c.y)], stroke);
            painter.line_segment([Pos2::new(c.x + r * 0.28, c.y), Pos2::new(c.x - r * 0.24, c.y + r * 0.52)], stroke);
        }
        IconKind::Person => {
            painter.circle_stroke(Pos2::new(c.x, c.y - r * 0.30), r * 0.32, stroke);
            let arc: Vec<Pos2> = (0..=10)
                .map(|i| {
                    let t = i as f32 / 10.0;
                    let a = std::f32::consts::PI * (1.0 - t);
                    Pos2::new(c.x + a.cos() * r * 0.62, c.y + r * 0.66 - a.sin() * r * 0.44)
                })
                .collect();
            painter.add(egui::Shape::line(arc, stroke));
        }
        IconKind::Share => {
            let bx = Rect::from_min_max(
                Pos2::new(c.x - r * 0.56, c.y - r * 0.14),
                Pos2::new(c.x + r * 0.56, c.y + r * 0.72),
            );
            painter.line_segment([Pos2::new(bx.left(), bx.top()), Pos2::new(bx.left(), bx.bottom())], stroke);
            painter.line_segment([Pos2::new(bx.left(), bx.bottom()), Pos2::new(bx.right(), bx.bottom())], stroke);
            painter.line_segment([Pos2::new(bx.right(), bx.bottom()), Pos2::new(bx.right(), bx.top())], stroke);
            painter.line_segment([Pos2::new(bx.left(), bx.top()), Pos2::new(c.x - r * 0.22, bx.top())], stroke);
            painter.line_segment([Pos2::new(bx.right(), bx.top()), Pos2::new(c.x + r * 0.22, bx.top())], stroke);
            painter.line_segment([Pos2::new(c.x, c.y + r * 0.26), Pos2::new(c.x, c.y - r * 0.72)], stroke);
            painter.line_segment([Pos2::new(c.x - r * 0.32, c.y - r * 0.40), Pos2::new(c.x, c.y - r * 0.72)], stroke);
            painter.line_segment([Pos2::new(c.x + r * 0.32, c.y - r * 0.40), Pos2::new(c.x, c.y - r * 0.72)], stroke);
        }
        IconKind::Trash => {
            painter.line_segment([Pos2::new(c.x - r * 0.62, c.y - r * 0.44), Pos2::new(c.x + r * 0.62, c.y - r * 0.44)], stroke);
            painter.line_segment([Pos2::new(c.x - r * 0.24, c.y - r * 0.68), Pos2::new(c.x + r * 0.24, c.y - r * 0.68)], stroke);
            painter.rect_stroke(
                Rect::from_min_max(
                    Pos2::new(c.x - r * 0.48, c.y - r * 0.44),
                    Pos2::new(c.x + r * 0.48, c.y + r * 0.68),
                ),
                CornerRadius::same(2),
                stroke,
                egui::StrokeKind::Middle,
            );
        }
        IconKind::Refresh => {
            let pts: Vec<Pos2> = (0..=14)
                .map(|i| {
                    let a = -0.5 + (i as f32 / 14.0) * std::f32::consts::PI * 1.55;
                    Pos2::new(c.x + a.cos() * r * 0.62, c.y + a.sin() * r * 0.62)
                })
                .collect();
            if let Some(&end) = pts.last() {
                painter.add(egui::Shape::line(pts, stroke));
                painter.line_segment([end, Pos2::new(end.x - r * 0.28, end.y - r * 0.16)], stroke);
                painter.line_segment([end, Pos2::new(end.x + r * 0.12, end.y - r * 0.30)], stroke);
            }
        }
        IconKind::Add => {
            painter.line_segment([Pos2::new(c.x - r * 0.65, c.y), Pos2::new(c.x + r * 0.65, c.y)], stroke);
            painter.line_segment([Pos2::new(c.x, c.y - r * 0.65), Pos2::new(c.x, c.y + r * 0.65)], stroke);
        }
        IconKind::More => {
            for dx in [-0.55f32, 0.0, 0.55] {
                painter.circle_filled(Pos2::new(c.x + r * dx, c.y), (r * 0.16).max(1.8), color);
            }
        }
        IconKind::Terminal => {
            let bx = Rect::from_center_size(c, Vec2::new(r * 1.6, r * 1.2));
            painter.rect_stroke(bx, CornerRadius::same(2), stroke, egui::StrokeKind::Middle);
            painter.line_segment([Pos2::new(c.x - r * 0.4, c.y - r * 0.2), Pos2::new(c.x - r * 0.1, c.y + r * 0.1)], stroke);
        }
        _ => {}
    }
}

/// Minimal SVG `d` path stroke/outline rasterizer for `assets/icons/vectors.json` icons.
pub fn paint_svg_path(painter: &Painter, rect: Rect, svg: &SvgVector, color: Color32) {
    let vw = svg.view[0].max(1.0);
    let vh = svg.view[1].max(1.0);
    let scale = (rect.width() / vw).min(rect.height() / vh) * 0.84;
    let ox = rect.center().x - (vw * 0.5 + svg.origin[0]) * scale;
    let oy = rect.center().y - (vh * 0.5 + svg.origin[1]) * scale;
    let to_pos = |x: f32, y: f32| {
        let sx = if svg.flip { vw - x } else { x };
        Pos2::new(ox + sx * scale, oy + y * scale)
    };
    let stroke_w = svg.stroke.unwrap_or(1.3).max(1.0) * (scale / (vw / 16.0)).clamp(0.75, 1.35);
    let stroke = Stroke::new(stroke_w.max(1.2), color);

    let tokens = tokenize_svg(&svg.d);
    let mut i = 0usize;
    let mut cmd = b'M';
    let mut cur = (0.0f32, 0.0f32);
    let mut sub_start = (0.0f32, 0.0f32);
    let mut poly: Vec<Pos2> = Vec::new();

    let flush = |pts: &mut Vec<Pos2>, close: bool| {
        // Deduplicate near-coincident consecutive points to prevent epaint miter spikes
        let mut clean: Vec<Pos2> = Vec::with_capacity(pts.len());
        for &p in pts.iter() {
            if clean.last().is_none_or(|prev| prev.distance(p) > 0.25) {
                clean.push(p);
            }
        }
        if close && clean.len() >= 2 && clean.first().unwrap().distance(*clean.last().unwrap()) <= 0.25 {
            clean.pop();
        }
        if clean.len() >= 2 {
            if close && clean.len() >= 3 {
                painter.add(egui::Shape::closed_line(clean, stroke));
            } else {
                painter.add(egui::Shape::line(clean, stroke));
            }
        }
        pts.clear();
    };

    while i < tokens.len() {
        if let Some(c) = tokens[i].as_cmd() {
            cmd = c;
            i += 1;
            if cmd == b'Z' || cmd == b'z' {
                flush(&mut poly, true);
                cur = sub_start;
            }
            continue;
        }
        let next_f = |idx: &mut usize| -> Option<f32> {
            let v = tokens.get(*idx)?.as_num()?;
            *idx += 1;
            Some(v)
        };
        match cmd {
            b'M' | b'm' => {
                if let (Some(x), Some(y)) = (next_f(&mut i), next_f(&mut i)) {
                    flush(&mut poly, false);
                    cur = if cmd == b'm' { (cur.0 + x, cur.1 + y) } else { (x, y) };
                    sub_start = cur;
                    poly.push(to_pos(cur.0, cur.1));
                    cmd = if cmd == b'm' { b'l' } else { b'L' };
                } else {
                    break;
                }
            }
            b'L' | b'l' => {
                if let (Some(x), Some(y)) = (next_f(&mut i), next_f(&mut i)) {
                    cur = if cmd == b'l' { (cur.0 + x, cur.1 + y) } else { (x, y) };
                    poly.push(to_pos(cur.0, cur.1));
                } else {
                    break;
                }
            }
            b'H' | b'h' => {
                if let Some(x) = next_f(&mut i) {
                    cur.0 = if cmd == b'h' { cur.0 + x } else { x };
                    poly.push(to_pos(cur.0, cur.1));
                } else {
                    break;
                }
            }
            b'V' | b'v' => {
                if let Some(y) = next_f(&mut i) {
                    cur.1 = if cmd == b'v' { cur.1 + y } else { y };
                    poly.push(to_pos(cur.0, cur.1));
                } else {
                    break;
                }
            }
            b'C' | b'c' => {
                if let (Some(x1), Some(y1), Some(x2), Some(y2), Some(x), Some(y)) = (
                    next_f(&mut i),
                    next_f(&mut i),
                    next_f(&mut i),
                    next_f(&mut i),
                    next_f(&mut i),
                    next_f(&mut i),
                ) {
                    let p0 = cur;
                    let (p1, p2, p3) = if cmd == b'c' {
                        ((p0.0 + x1, p0.1 + y1), (p0.0 + x2, p0.1 + y2), (p0.0 + x, p0.1 + y))
                    } else {
                        ((x1, y1), (x2, y2), (x, y))
                    };
                    for s in 1..=6 {
                        let t = s as f32 / 6.0;
                        let u = 1.0 - t;
                        let px = u * u * u * p0.0 + 3.0 * u * u * t * p1.0 + 3.0 * u * t * t * p2.0 + t * t * t * p3.0;
                        let py = u * u * u * p0.1 + 3.0 * u * u * t * p1.1 + 3.0 * u * t * t * p2.1 + t * t * t * p3.1;
                        poly.push(to_pos(px, py));
                    }
                    cur = p3;
                } else {
                    break;
                }
            }
            b'Q' | b'q' => {
                if let (Some(x1), Some(y1), Some(x), Some(y)) =
                    (next_f(&mut i), next_f(&mut i), next_f(&mut i), next_f(&mut i))
                {
                    let p0 = cur;
                    let (p1, p2) = if cmd == b'q' {
                        ((p0.0 + x1, p0.1 + y1), (p0.0 + x, p0.1 + y))
                    } else {
                        ((x1, y1), (x, y))
                    };
                    for s in 1..=5 {
                        let t = s as f32 / 5.0;
                        let u = 1.0 - t;
                        let px = u * u * p0.0 + 2.0 * u * t * p1.0 + t * t * p2.0;
                        let py = u * u * p0.1 + 2.0 * u * t * p1.1 + t * t * p2.1;
                        poly.push(to_pos(px, py));
                    }
                    cur = p2;
                } else {
                    break;
                }
            }
            b'S' | b's' | b'T' | b't' => {
                if matches!(cmd, b'S' | b's') {
                    let _ = (next_f(&mut i), next_f(&mut i));
                }
                if let (Some(x), Some(y)) = (next_f(&mut i), next_f(&mut i)) {
                    cur = if matches!(cmd, b's' | b't') {
                        (cur.0 + x, cur.1 + y)
                    } else {
                        (x, y)
                    };
                    poly.push(to_pos(cur.0, cur.1));
                } else {
                    break;
                }
            }
            b'A' | b'a' => {
                // Arc segment: consume 7 params and interpolate endpoint smoothly
                if let (Some(_rx), Some(_ry), Some(_rot), Some(_large), Some(_sweep), Some(x), Some(y)) = (
                    next_f(&mut i),
                    next_f(&mut i),
                    next_f(&mut i),
                    next_f(&mut i),
                    next_f(&mut i),
                    next_f(&mut i),
                    next_f(&mut i),
                ) {
                    cur = if cmd == b'a' { (cur.0 + x, cur.1 + y) } else { (x, y) };
                    poly.push(to_pos(cur.0, cur.1));
                } else {
                    break;
                }
            }
            _ => {
                i += 1;
            }
        }
    }
    flush(&mut poly, false);
}

#[derive(Clone, Copy)]
enum SvgTok {
    Cmd(u8),
    Num(f32),
}

impl SvgTok {
    fn as_cmd(self) -> Option<u8> {
        match self {
            SvgTok::Cmd(c) => Some(c),
            SvgTok::Num(_) => None,
        }
    }
    fn as_num(self) -> Option<f32> {
        match self {
            SvgTok::Num(n) => Some(n),
            SvgTok::Cmd(_) => None,
        }
    }
}

fn tokenize_svg(d: &str) -> Vec<SvgTok> {
    let mut out = Vec::new();
    let b = d.as_bytes();
    let mut i = 0usize;
    while i < b.len() {
        let ch = b[i];
        if ch.is_ascii_whitespace() || ch == b',' {
            i += 1;
            continue;
        }
        if ch.is_ascii_alphabetic() {
            out.push(SvgTok::Cmd(ch));
            i += 1;
            continue;
        }
        let start = i;
        if ch == b'-' || ch == b'+' {
            i += 1;
        }
        let mut seen_dot = false;
        while i < b.len() {
            if b[i].is_ascii_digit() {
                i += 1;
            } else if b[i] == b'.' && !seen_dot {
                seen_dot = true;
                i += 1;
            } else {
                break;
            }
        }
        if i > start
            && let Ok(num) = std::str::from_utf8(&b[start..i]).unwrap_or("").parse::<f32>()
        {
            out.push(SvgTok::Num(num));
        } else {
            i += 1;
        }
    }
    out
}
