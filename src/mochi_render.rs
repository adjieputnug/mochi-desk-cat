//! Anti-aliased chubby mochi-doodle vector renderer (premultiplied BGRA).
//! Inspired by minimalist round calico doodle cats with bold black ink strokes,
//! squishy cheeks, dot eyes, `ω` mouth, and flat vivid fur patches.
#![allow(dead_code)]

use std::f32::consts::PI;

pub const CAT_MODELS: &[(&str, &str)] = &[
    ("white_calico", "White Calico Cat"),
    ("orange_white", "Orange White Cat"),
    ("white_gray", "White Gray Cat"),
    ("black", "Black Cat"),
    ("orange", "Orange Cat"),
    ("black_calico", "Black Calico Cat"),
    ("black_white", "Black White Cat"),
];

pub const DEFAULT_CAT_ID: &str = "white_calico";

#[derive(Clone, Copy)]
pub struct CatCoat {
    pub body: (u8, u8, u8),
    pub shade: (u8, u8, u8),
    pub patch_a: (u8, u8, u8),
    pub patch_b: (u8, u8, u8),
    pub ear_left: (u8, u8, u8),
    pub ear_right: (u8, u8, u8),
    pub ink: (u8, u8, u8),
    pub eye: (u8, u8, u8),
    pub mouth: (u8, u8, u8),
    pub blush: (u8, u8, u8),
}

pub fn coat_for(cat_id: &str) -> CatCoat {
    match cat_id {
        // Default: classic chubby white calico with bold black & orange patches
        "white_calico" => CatCoat {
            body: (255, 255, 255),
            shade: (242, 238, 235),
            patch_a: (245, 136, 43),
            patch_b: (26, 26, 28),
            ear_left: (26, 26, 28),
            ear_right: (245, 136, 43),
            ink: (20, 20, 22),
            eye: (20, 20, 22),
            mouth: (20, 20, 22),
            blush: (250, 174, 192),
        },
        "orange_white" => CatCoat {
            body: (255, 253, 248),
            shade: (244, 234, 222),
            patch_a: (244, 142, 54),
            patch_b: (212, 108, 32),
            ear_left: (244, 142, 54),
            ear_right: (244, 142, 54),
            ink: (28, 22, 20),
            eye: (28, 22, 20),
            mouth: (28, 22, 20),
            blush: (248, 166, 184),
        },
        "white_gray" => CatCoat {
            body: (255, 255, 255),
            shade: (234, 238, 244),
            patch_a: (144, 154, 168),
            patch_b: (102, 112, 126),
            ear_left: (144, 154, 168),
            ear_right: (102, 112, 126),
            ink: (24, 26, 30),
            eye: (24, 26, 30),
            mouth: (24, 26, 30),
            blush: (248, 168, 186),
        },
        "black" => CatCoat {
            body: (44, 46, 54),
            shade: (34, 36, 44),
            patch_a: (32, 34, 42),
            patch_b: (56, 58, 68),
            ear_left: (44, 46, 54),
            ear_right: (44, 46, 54),
            ink: (14, 14, 18),
            eye: (248, 202, 74),
            mouth: (244, 178, 194),
            blush: (224, 138, 158),
        },
        "orange" => CatCoat {
            body: (246, 164, 72),
            shade: (224, 134, 48),
            patch_a: (218, 104, 28),
            patch_b: (255, 206, 132),
            ear_left: (218, 104, 28),
            ear_right: (218, 104, 28),
            ink: (28, 22, 20),
            eye: (28, 22, 20),
            mouth: (28, 22, 20),
            blush: (244, 136, 154),
        },
        "black_calico" => CatCoat {
            body: (46, 48, 56),
            shade: (34, 36, 44),
            patch_a: (245, 138, 46),
            patch_b: (255, 252, 246),
            ear_left: (245, 138, 46),
            ear_right: (255, 252, 246),
            ink: (14, 14, 18),
            eye: (248, 202, 74),
            mouth: (244, 178, 194),
            blush: (228, 142, 164),
        },
        "black_white" => CatCoat {
            body: (255, 255, 255),
            shade: (236, 236, 238),
            patch_a: (36, 38, 46),
            patch_b: (22, 24, 30),
            ear_left: (36, 38, 46),
            ear_right: (36, 38, 46),
            ink: (18, 18, 22),
            eye: (18, 18, 22),
            mouth: (18, 18, 22),
            blush: (248, 168, 186),
        },
        _ => coat_for(DEFAULT_CAT_ID),
    }
}

/// Premultiplied BGRA canvas view supporting coordinate X-flip around a logical width.
pub struct Canvas<'a> {
    pub buf: &'a mut [u8],
    pub bw: usize,
    pub bh: usize,
    pub ox: f32,
    pub oy: f32,
    pub s: f32,
    pub flip_x: bool,
    pub width_units: f32,
}

impl<'a> Canvas<'a> {
    pub fn new(
        buf: &'a mut [u8],
        bw: usize,
        bh: usize,
        ox: f32,
        oy: f32,
        s: f32,
        flip_x: bool,
        width_units: f32,
    ) -> Self {
        Self {
            buf,
            bw,
            bh,
            ox,
            oy,
            s,
            flip_x,
            width_units,
        }
    }

    #[inline]
    fn tx(&self, ux: f32) -> f32 {
        let lx = if self.flip_x { self.width_units - ux } else { ux };
        self.ox + lx * self.s
    }

    #[inline]
    fn ty(&self, uy: f32) -> f32 {
        self.oy + uy * self.s
    }

    #[inline]
    fn blend_px(&mut self, px: i32, py: i32, rgb: (u8, u8, u8), cov: f32) {
        if cov <= 0.002 || px < 0 || py < 0 {
            return;
        }
        let (ux, uy) = (px as usize, py as usize);
        if ux >= self.bw || uy >= self.bh {
            return;
        }
        let a = (cov.clamp(0.0, 1.0) * 255.0).round() as u32;
        if a == 0 {
            return;
        }
        let idx = (uy * self.bw + ux) * 4;
        let inv = 255 - a;
        let db = self.buf[idx] as u32;
        let dg = self.buf[idx + 1] as u32;
        let dr = self.buf[idx + 2] as u32;
        let da = self.buf[idx + 3] as u32;

        self.buf[idx] = ((rgb.2 as u32 * a + db * inv + 127) / 255) as u8;
        self.buf[idx + 1] = ((rgb.1 as u32 * a + dg * inv + 127) / 255) as u8;
        self.buf[idx + 2] = ((rgb.0 as u32 * a + dr * inv + 127) / 255) as u8;
        self.buf[idx + 3] = (a + (da * inv + 127) / 255).min(255) as u8;
    }

    pub fn fill_circle(&mut self, cx: f32, cy: f32, r: f32, rgb: (u8, u8, u8)) {
        let px_c = self.tx(cx);
        let py_c = self.ty(cy);
        let pr = (r * self.s).max(0.5);
        let min_x = (px_c - pr - 1.5).floor() as i32;
        let max_x = (px_c + pr + 1.5).ceil() as i32;
        let min_y = (py_c - pr - 1.5).floor() as i32;
        let max_y = (py_c + pr + 1.5).ceil() as i32;
        for py in min_y..=max_y {
            for px in min_x..=max_x {
                let d = ((px as f32 + 0.5 - px_c).powi(2) + (py as f32 + 0.5 - py_c).powi(2)).sqrt() - pr;
                let cov = (0.5 - d).clamp(0.0, 1.0);
                self.blend_px(px, py, rgb, cov);
            }
        }
    }

    pub fn fill_ellipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, rgb: (u8, u8, u8)) {
        let px_c = self.tx(cx);
        let py_c = self.ty(cy);
        let prx = (rx * self.s).max(0.5);
        let pry = (ry * self.s).max(0.5);
        let min_x = (px_c - prx - 1.5).floor() as i32;
        let max_x = (px_c + prx + 1.5).ceil() as i32;
        let min_y = (py_c - pry - 1.5).floor() as i32;
        let max_y = (py_c + pry + 1.5).ceil() as i32;
        for py in min_y..=max_y {
            for px in min_x..=max_x {
                let nx = (px as f32 + 0.5 - px_c) / prx;
                let ny = (py as f32 + 0.5 - py_c) / pry;
                let m = (nx * nx + ny * ny).sqrt();
                let dist_px = (m - 1.0) * prx.min(pry);
                let cov = (0.5 - dist_px).clamp(0.0, 1.0);
                self.blend_px(px, py, rgb, cov);
            }
        }
    }

    pub fn fill_rounded_rect(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
        rgb: (u8, u8, u8),
    ) {
        let x0 = self.tx(x);
        let x1 = self.tx(x + w);
        let (lx0, lx1) = if x0 <= x1 { (x0, x1) } else { (x1, x0) };
        let ly0 = self.ty(y);
        let ly1 = self.ty(y + h);
        let cx = (lx0 + lx1) * 0.5;
        let cy = (ly0 + ly1) * 0.5;
        let hw = (lx1 - lx0) * 0.5;
        let hh = (ly1 - ly0) * 0.5;
        let pr = (r * self.s).min(hw).min(hh).max(0.0);
        let min_x = (lx0 - 1.5).floor() as i32;
        let max_x = (lx1 + 1.5).ceil() as i32;
        let min_y = (ly0 - 1.5).floor() as i32;
        let max_y = (ly1 + 1.5).ceil() as i32;
        for py in min_y..=max_y {
            for px in min_x..=max_x {
                let qx = (px as f32 + 0.5 - cx).abs() - (hw - pr);
                let qy = (py as f32 + 0.5 - cy).abs() - (hh - pr);
                let d = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - pr;
                let cov = (0.5 - d).clamp(0.0, 1.0);
                self.blend_px(px, py, rgb, cov);
            }
        }
    }

    pub fn fill_triangle(&mut self, a: (f32, f32), b: (f32, f32), c: (f32, f32), rgb: (u8, u8, u8)) {
        let pa = (self.tx(a.0), self.ty(a.1));
        let pb = (self.tx(b.0), self.ty(b.1));
        let pc = (self.tx(c.0), self.ty(c.1));
        let min_x = pa.0.min(pb.0).min(pc.0).floor() as i32 - 1;
        let max_x = pa.0.max(pb.0).max(pc.0).ceil() as i32 + 1;
        let min_y = pa.1.min(pb.1).min(pc.1).floor() as i32 - 1;
        let max_y = pa.1.max(pb.1).max(pc.1).ceil() as i32 + 1;

        let edge_dist = |p: (f32, f32), v0: (f32, f32), v1: (f32, f32)| -> f32 {
            let ex = v1.0 - v0.0;
            let ey = v1.1 - v0.1;
            let len = ex.hypot(ey).max(0.001);
            ((p.0 - v0.0) * ey - (p.1 - v0.1) * ex) / len
        };
        let area_sign = ((pb.0 - pa.0) * (pc.1 - pa.1) - (pb.1 - pa.1) * (pc.0 - pa.0)).signum();
        if area_sign == 0.0 {
            return;
        }
        for py in min_y..=max_y {
            for px in min_x..=max_x {
                let p = (px as f32 + 0.5, py as f32 + 0.5);
                let d0 = edge_dist(p, pa, pb) * area_sign;
                let d1 = edge_dist(p, pb, pc) * area_sign;
                let d2 = edge_dist(p, pc, pa) * area_sign;
                let d = d0.max(d1).max(d2);
                let cov = (0.5 - d).clamp(0.0, 1.0);
                self.blend_px(px, py, rgb, cov);
            }
        }
    }

    pub fn stroke_segment(&mut self, p0: (f32, f32), p1: (f32, f32), width: f32, rgb: (u8, u8, u8)) {
        let a = (self.tx(p0.0), self.ty(p0.1));
        let b = (self.tx(p1.0), self.ty(p1.1));
        let hr = (width * self.s * 0.5).max(0.45);
        let min_x = (a.0.min(b.0) - hr - 1.5).floor() as i32;
        let max_x = (a.0.max(b.0) + hr + 1.5).ceil() as i32;
        let min_y = (a.1.min(b.1) - hr - 1.5).floor() as i32;
        let max_y = (a.1.max(b.1) + hr + 1.5).ceil() as i32;
        let vx = b.0 - a.0;
        let vy = b.1 - a.1;
        let vv = vx * vx + vy * vy;
        for py in min_y..=max_y {
            for px in min_x..=max_x {
                let wx = px as f32 + 0.5 - a.0;
                let wy = py as f32 + 0.5 - a.1;
                let t = if vv > 1e-5 { ((wx * vx + wy * vy) / vv).clamp(0.0, 1.0) } else { 0.0 };
                let dx = wx - vx * t;
                let dy = wy - vy * t;
                let d = dx.hypot(dy) - hr;
                let cov = (0.5 - d).clamp(0.0, 1.0);
                self.blend_px(px, py, rgb, cov);
            }
        }
    }

    pub fn stroke_polyline(&mut self, pts: &[(f32, f32)], width: f32, rgb: (u8, u8, u8)) {
        for pair in pts.windows(2) {
            self.stroke_segment(pair[0], pair[1], width, rgb);
        }
    }

    pub fn stroke_arc(
        &mut self,
        cx: f32,
        cy: f32,
        rx: f32,
        ry: f32,
        a0_deg: f32,
        a1_deg: f32,
        width: f32,
        rgb: (u8, u8, u8),
    ) {
        let steps = ((a1_deg - a0_deg).abs() / 8.0).ceil().max(6.0) as usize;
        let mut prev: Option<(f32, f32)> = None;
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let rad = (a0_deg + (a1_deg - a0_deg) * t) * PI / 180.0;
            let pt = (cx + rx * rad.cos(), cy + ry * rad.sin());
            if let Some(p) = prev {
                self.stroke_segment(p, pt, width, rgb);
            }
            prev = Some(pt);
        }
    }

    /// Stroke a smooth quadratic Bezier curve from p0 to p2 via control point p1.
    pub fn stroke_quad_bezier(
        &mut self,
        p0: (f32, f32),
        p1: (f32, f32),
        p2: (f32, f32),
        width: f32,
        rgb: (u8, u8, u8),
    ) {
        const STEPS: usize = 12;
        let mut prev = p0;
        for i in 1..=STEPS {
            let t = i as f32 / STEPS as f32;
            let pt = quad_bezier_pt(p0, p1, p2, t);
            self.stroke_segment(prev, pt, width, rgb);
            prev = pt;
        }
    }

    /// Fill an arbitrary simple polygon (convex or concave) with smooth edge anti-aliasing.
    pub fn fill_polygon(&mut self, pts: &[(f32, f32)], rgb: (u8, u8, u8)) {
        if pts.len() < 3 {
            return;
        }
        let mut tpts: Vec<(f32, f32)> = Vec::with_capacity(pts.len());
        let (mut min_x, mut max_x) = (f32::INFINITY, f32::NEG_INFINITY);
        let (mut min_y, mut max_y) = (f32::INFINITY, f32::NEG_INFINITY);
        for &(ux, uy) in pts {
            let p = (self.tx(ux), self.ty(uy));
            min_x = min_x.min(p.0);
            max_x = max_x.max(p.0);
            min_y = min_y.min(p.1);
            max_y = max_y.max(p.1);
            tpts.push(p);
        }
        let x0 = min_x.floor() as i32 - 1;
        let x1 = max_x.ceil() as i32 + 1;
        let y0 = min_y.floor() as i32 - 1;
        let y1 = max_y.ceil() as i32 + 1;
        let n = tpts.len();
        for py in y0..=y1 {
            let fy = py as f32 + 0.5;
            for px in x0..=x1 {
                let fx = px as f32 + 0.5;
                let mut inside = false;
                let mut min_d2 = f32::INFINITY;
                let mut j = n - 1;
                for i in 0..n {
                    let a = tpts[j];
                    let b = tpts[i];
                    if ((a.1 > fy) != (b.1 > fy))
                        && (fx < (b.0 - a.0) * (fy - a.1) / (b.1 - a.1) + a.0)
                    {
                        inside = !inside;
                    }
                    let vx = b.0 - a.0;
                    let vy = b.1 - a.1;
                    let vv = vx * vx + vy * vy;
                    let t = if vv > 1e-6 {
                        (((fx - a.0) * vx + (fy - a.1) * vy) / vv).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let dx = fx - (a.0 + vx * t);
                    let dy = fy - (a.1 + vy * t);
                    min_d2 = min_d2.min(dx * dx + dy * dy);
                    j = i;
                }
                let dist = min_d2.sqrt();
                let sd = if inside { -dist } else { dist };
                let cov = (0.5 - sd).clamp(0.0, 1.0);
                self.blend_px(px, py, rgb, cov);
            }
        }
    }

    pub fn stroke_closed_polyline(&mut self, pts: &[(f32, f32)], width: f32, rgb: (u8, u8, u8)) {
        if pts.len() < 2 {
            return;
        }
        self.stroke_polyline(pts, width, rgb);
        self.stroke_segment(*pts.last().unwrap(), pts[0], width, rgb);
    }
}

#[inline]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[inline]
fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn quad_bezier_pt(p0: (f32, f32), p1: (f32, f32), p2: (f32, f32), t: f32) -> (f32, f32) {
    let u = 1.0 - t;
    let uu = u * u;
    let tt = t * t;
    (
        uu * p0.0 + 2.0 * u * t * p1.0 + tt * p2.0,
        uu * p0.1 + 2.0 * u * t * p1.1 + tt * p2.1,
    )
}

/// Draw a smooth curved limb/tail with outer ink stroke and inner body fill.
fn draw_outlined_limb(
    c: &mut Canvas,
    p0: (f32, f32),
    p1: (f32, f32),
    p2: (f32, f32),
    width: f32,
    coat: CatCoat,
) {
    c.stroke_quad_bezier(p0, p1, p2, width, coat.ink);
    c.stroke_quad_bezier(p0, p1, p2, (width - 1.35).max(0.8), coat.body);
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum HeadExpr {
    Open,
    Blink,
    Happy,
    Sleep,
    Sparkle,
    Angry,
    Dizzy(u16),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FrontPaws {
    Both,
    RightOnly,
    LeftOnly,
    None,
}

#[derive(Clone, Copy, PartialEq)]
pub enum PetPose {
    Sit {
        t: f32,
        squish: f32,
        blink: bool,
        happy: bool,
    },
    Walk {
        phase: f32,
        speed: f32,
    },
    Jump {
        progress: f32,
    },
    Sleep {
        t: f32,
    },
    Fight {
        t: f32,
    },
    Injured {
        t: f32,
    },
    BedRest {
        t: f32,
    },
    WatchPopcorn {
        cycle: f32,
        t: f32,
    },
    SingDance {
        beat: f32,
    },
    SingGuitar(u8, f32),
    SingDj(f32),
    SingSynth(f32),
    SingDrum(f32),
}

const STROKE_W: f32 = 1.05;

/// Draw a soft, compact rounded-tip cat ear with curved ink edges.
fn draw_rounded_ear(
    c: &mut Canvas,
    base_outer: (f32, f32),
    apex: (f32, f32),
    base_inner: (f32, f32),
    ctrl_outer: (f32, f32),
    ctrl_inner: (f32, f32),
    fill_rgb: (u8, u8, u8),
    ink_rgb: (u8, u8, u8),
) {
    c.fill_triangle(base_outer, apex, base_inner, fill_rgb);
    let tip_center = (
        (apex.0 * 2.0 + base_outer.0 + base_inner.0) * 0.25,
        (apex.1 * 2.0 + base_outer.1 + base_inner.1) * 0.25,
    );
    let inset_apex = (lerp(apex.0, tip_center.0, 0.3), lerp(apex.1, tip_center.1, 0.3));
    c.fill_circle(inset_apex.0, inset_apex.1, 1.0, fill_rgb);
    c.stroke_quad_bezier(base_outer, ctrl_outer, apex, 1.1, fill_rgb);
    c.stroke_quad_bezier(apex, ctrl_inner, base_inner, 1.1, fill_rgb);

    c.stroke_quad_bezier(base_outer, ctrl_outer, apex, STROKE_W, ink_rgb);
    c.stroke_quad_bezier(apex, ctrl_inner, base_inner, STROKE_W, ink_rgb);
}

/// Draw the smooth un-pinched mochi bun head with compact rounded ears and delicate `• ω •` face.
#[allow(clippy::too_many_arguments)]
fn draw_mochi_head(
    c: &mut Canvas,
    coat: CatCoat,
    cx: f32,
    cy: f32,
    expr: HeadExpr,
    headphones: bool,
    with_blush: bool,
    squish_x: f32,
    squish_y: f32,
    cheek_puff: f32,
) {
    let sx = squish_x;
    let sy = squish_y;
    let puff_w = cheek_puff * 0.55;

    // Compact soft rounded ears nestled snugly on top
    draw_rounded_ear(
        c,
        (cx - 7.0 * sx, cy - 2.6 * sy),
        (cx - 6.2 * sx, cy - 7.0 * sy),
        (cx - 2.8 * sx, cy - 5.2 * sy),
        (cx - 7.3 * sx, cy - 5.2 * sy),
        (cx - 4.4 * sx, cy - 6.6 * sy),
        coat.ear_left,
        coat.ink,
    );
    draw_rounded_ear(
        c,
        (cx + 6.8 * sx, cy - 2.1 * sy),
        (cx + 6.0 * sx, cy - 6.4 * sy),
        (cx + 2.8 * sx, cy - 4.8 * sy),
        (cx + 7.1 * sx, cy - 4.5 * sy),
        (cx + 4.3 * sx, cy - 6.0 * sy),
        coat.ear_right,
        coat.ink,
    );

    // Smooth cohesive mochi bun silhouette kept strictly inside the ink outlines
    c.fill_ellipse(cx, cy - 0.1 * sy, 7.6 * sx, 5.2 * sy, coat.body);
    c.fill_ellipse(cx, cy + 1.4 * sy, 8.0 * sx + puff_w * 0.55, 4.0 * sy + puff_w * 0.2, coat.body);

    // Diagonal calico patch nestled cleanly below left ear inside smooth forehead curve
    if coat.patch_a != coat.body {
        c.fill_ellipse(cx - 4.4 * sx, cy - 2.4 * sy, 2.3 * sx, 1.5 * sy, coat.patch_a);
        c.fill_ellipse(cx - 5.7 * sx, cy - 1.1 * sy, 1.5 * sx, 1.2 * sy, coat.patch_a);
    }

    // Broken-line doodle ink strokes: crown + smooth sweeping cheek curves + wide chin
    c.stroke_arc(cx - 0.1 * sx, cy - 0.1 * sy, 7.6 * sx, 5.2 * sy, -104.0, -76.0, STROKE_W, coat.ink);
    c.stroke_quad_bezier(
        (cx - 7.3 * sx, cy - 2.0 * sy),
        (cx - 10.4 * sx - puff_w * 1.15, cy + 1.6 * sy),
        (cx - 5.5 * sx, cy + 4.9 * sy),
        STROKE_W,
        coat.ink,
    );
    c.stroke_quad_bezier(
        (cx + 7.1 * sx, cy - 1.6 * sy),
        (cx + 10.4 * sx + puff_w * 1.15, cy + 1.6 * sy),
        (cx + 5.5 * sx, cy + 4.9 * sy),
        STROKE_W,
        coat.ink,
    );
    c.stroke_quad_bezier(
        (cx - 4.1 * sx, cy + 5.3 * sy),
        (cx, cy + 5.8 * sy),
        (cx + 4.1 * sx, cy + 5.3 * sy),
        STROKE_W * 0.9,
        coat.ink,
    );

    // Optional soft cheek blush (Happy / Sparkle / Angry / Music / Bed / Munch)
    if with_blush
        || expr == HeadExpr::Happy
        || expr == HeadExpr::Sparkle
        || expr == HeadExpr::Angry
        || cheek_puff > 0.05
    {
        c.fill_ellipse(
            cx - 4.8 * sx - puff_w * 0.3,
            cy + 2.1 * sy,
            1.1 + puff_w * 0.3,
            0.6 + puff_w * 0.15,
            coat.blush,
        );
        c.fill_ellipse(
            cx + 4.6 * sx + puff_w * 0.3,
            cy + 2.1 * sy,
            1.1 + puff_w * 0.3,
            0.6 + puff_w * 0.15,
            coat.blush,
        );
    }

    // Crisp wide-set dot eyes
    match expr {
        HeadExpr::Open => {
            c.fill_circle(cx - 3.0 * sx, cy + 1.1 * sy, 0.78, coat.eye);
            c.fill_circle(cx + 2.8 * sx, cy + 1.2 * sy, 0.78, coat.eye);
        }
        HeadExpr::Blink | HeadExpr::Sleep => {
            c.stroke_arc(cx - 3.0 * sx, cy + 1.0 * sy, 1.1, 0.6, 10.0, 170.0, STROKE_W * 0.72, coat.eye);
            c.stroke_arc(cx + 2.8 * sx, cy + 1.0 * sy, 1.1, 0.6, 10.0, 170.0, STROKE_W * 0.72, coat.eye);
        }
        HeadExpr::Happy => {
            c.stroke_arc(cx - 3.0 * sx, cy + 1.4 * sy, 1.1, 0.75, 195.0, 345.0, STROKE_W * 0.78, coat.eye);
            c.stroke_arc(cx + 2.8 * sx, cy + 1.4 * sy, 1.1, 0.75, 195.0, 345.0, STROKE_W * 0.78, coat.eye);
        }
        HeadExpr::Sparkle => {
            c.fill_circle(cx - 2.95 * sx, cy + 1.05 * sy, 1.02, coat.eye);
            c.fill_circle(cx + 2.75 * sx, cy + 1.10 * sy, 1.02, coat.eye);
            c.fill_circle(cx - 3.30 * sx, cy + 0.68 * sy, 0.36, (255, 255, 255));
            c.fill_circle(cx + 2.40 * sx, cy + 0.73 * sy, 0.36, (255, 255, 255));
            c.fill_circle(cx - 2.62 * sx, cy + 1.38 * sy, 0.18, (255, 255, 255));
            c.fill_circle(cx + 3.08 * sx, cy + 1.43 * sy, 0.18, (255, 255, 255));
        }
        HeadExpr::Angry => {
            // Fierce determined eyes + slanted inward angry eyebrows
            c.fill_circle(cx - 3.0 * sx, cy + 1.15 * sy, 0.82, coat.eye);
            c.fill_circle(cx + 2.8 * sx, cy + 1.20 * sy, 0.82, coat.eye);
            c.stroke_segment(
                (cx - 4.4 * sx, cy - 0.55 * sy),
                (cx - 1.6 * sx, cy + 0.35 * sy),
                STROKE_W * 0.82,
                coat.ink,
            );
            c.stroke_segment(
                (cx + 4.2 * sx, cy - 0.50 * sy),
                (cx + 1.4 * sx, cy + 0.40 * sy),
                STROKE_W * 0.82,
                coat.ink,
            );
        }
        HeadExpr::Dizzy(spin_deg) => {
            // Smoothly spinning @_@ spiral eyes rotating in opposite directions (L clockwise, R counter-clockwise)
            let base_ang = (spin_deg as f32).to_radians();
            for (ex, ey, dir) in [
                (cx - 3.05 * sx, cy + 1.15 * sy, 1.0_f32),
                (cx + 2.85 * sx, cy + 1.20 * sy, -1.0_f32),
            ] {
                let mut pts = Vec::with_capacity(20);
                for step in 0..20 {
                    let frac = step as f32 / 19.0;
                    let ang = base_ang * dir + frac * PI * 2.7 * dir;
                    let rad = 0.15 + frac * 1.45;
                    pts.push((ex + ang.cos() * rad, ey + ang.sin() * rad));
                }
                c.stroke_polyline(&pts, STROKE_W * 0.56, coat.eye);
                if let Some(&(tx, ty)) = pts.last() {
                    c.fill_circle(tx, ty, 0.34, coat.eye);
                }
            }
            // Anime dizzy sweatdrop on temple
            c.fill_ellipse(cx + 5.7 * sx, cy - 1.2 * sy, 0.85, 1.2, coat.ink);
            c.fill_ellipse(cx + 5.7 * sx, cy - 1.1 * sy, 0.52, 0.82, (118, 192, 255));
        }
    }

    // Delicate, thin `ω` cat mouth (or wobbly dizzy mouth)
    let my = cy + 2.25 * sy;
    if matches!(expr, HeadExpr::Dizzy(_)) {
        let pts = [
            (cx - 1.6 * sx, my + 0.15),
            (cx - 0.8 * sx, my - 0.35),
            (cx, my + 0.35),
            (cx + 0.8 * sx, my - 0.35),
            (cx + 1.5 * sx, my + 0.15),
        ];
        c.stroke_polyline(&pts, STROKE_W * 0.65, coat.mouth);
    } else {
        if expr == HeadExpr::Sparkle {
            c.fill_ellipse(cx - 0.08 * sx, my + 0.55, 0.58, 0.42, (255, 138, 162));
        } else if expr == HeadExpr::Angry {
            c.fill_ellipse(cx - 0.08 * sx, my + 0.55, 0.95, 0.65, (235, 86, 108));
        }
        c.stroke_quad_bezier(
            (cx - 1.15 * sx, my),
            (cx - 0.6 * sx, my + 0.52 + cheek_puff * 0.22),
            (cx - 0.1 * sx, my - 0.18),
            STROKE_W * 0.68,
            coat.mouth,
        );
        c.stroke_quad_bezier(
            (cx - 0.1 * sx, my - 0.18),
            (cx + 0.4 * sx, my + 0.52 + cheek_puff * 0.22),
            (cx + 0.95 * sx, my),
            STROKE_W * 0.68,
            coat.mouth,
        );
    }

    if headphones {
        draw_mochi_headphones(c, cx, cy, coat.ink, sx, sy);
    }
}

fn draw_mochi_headphones(c: &mut Canvas, cx: f32, cy: f32, ink: (u8, u8, u8), sx: f32, sy: f32) {
    let band_pink = (255, 92, 122);
    let accent_gold = (255, 225, 105);
    c.stroke_arc(cx, cy + 0.1 * sy, 9.4 * sx, 7.8 * sy, 184.0, 356.0, 2.0, ink);
    c.stroke_arc(cx, cy + 0.1 * sy, 9.4 * sx, 7.8 * sy, 190.0, 350.0, 1.2, band_pink);
    c.stroke_arc(cx, cy + 0.1 * sy, 9.6 * sx, 8.0 * sy, 225.0, 315.0, 0.6, accent_gold);

    for side in [-1.0_f32, 1.0_f32] {
        let ex = cx + side * 9.1 * sx;
        let ey = cy + 0.9 * sy;
        c.fill_ellipse(ex, ey, 1.8, 2.6, ink);
        c.fill_ellipse(ex, ey, 1.2, 2.0, band_pink);
        c.fill_ellipse(ex - side * 0.25, ey, 0.55, 1.2, accent_gold);
    }
}

/// Draw the cohesive bell-shaped seated cat body with soft rounded paws and chunky spiral tail.
#[allow(clippy::too_many_arguments)]
fn draw_mochi_seated_body(
    c: &mut Canvas,
    coat: CatCoat,
    cx: f32,
    body_cy: f32,
    squish_x: f32,
    squish_y: f32,
    tail_phase: f32,
    front_paws: FrontPaws,
) {
    let sx = squish_x;
    let sy = squish_y;

    // Chunky curly spiral tail on the right tucked close to the hip
    let sway1 = tail_phase.sin() * 0.9;
    let sway2 = (tail_phase - 0.7).sin() * 1.25;
    let tail_base = (cx + 6.2 * sx, body_cy + 2.8 * sy);
    let tail_ctrl1 = (cx + 11.4 * sx + sway1 * 0.4, body_cy + 2.6 * sy);
    let tail_mid = (cx + 11.0 * sx + sway1 * 0.6, body_cy - 0.5 * sy);
    let tail_ctrl2 = (cx + 10.2 * sx + sway2 * 0.7, body_cy - 3.3 * sy);
    let tail_tip = (cx + 8.3 * sx + sway2, body_cy - 2.3 * sy);

    c.stroke_quad_bezier(tail_base, tail_ctrl1, tail_mid, 2.6, coat.ink);
    c.stroke_quad_bezier(tail_mid, tail_ctrl2, tail_tip, 2.5, coat.ink);
    c.stroke_quad_bezier(tail_base, tail_ctrl1, tail_mid, 1.45, coat.body);
    c.stroke_quad_bezier(tail_mid, tail_ctrl2, tail_tip, 1.4, coat.body);

    if coat.patch_a != coat.body {
        c.fill_circle(tail_mid.0 - 0.4, tail_mid.1 + 0.3, 0.95, coat.patch_a);
    }
    if coat.patch_b != coat.body && coat.patch_b != coat.patch_a {
        c.fill_circle(tail_tip.0 + 0.25, tail_tip.1 + 0.1, 0.6, coat.patch_b);
    }

    // Continuous wide torso kept strictly inside shoulder/flank/foot ink outlines
    c.fill_ellipse(cx - 0.1 * sx, body_cy - 0.8 * sy, 6.6 * sx, 4.6 * sy, coat.body);
    c.fill_ellipse(cx + 0.2 * sx, body_cy + 2.2 * sy, 6.7 * sx, 3.4 * sy, coat.body);
    c.fill_ellipse(cx - 6.0 * sx, body_cy + 3.0 * sy, 2.2 * sx, 1.5 * sy, coat.body);
    c.fill_ellipse(cx - 4.8 * sx, body_cy + 3.7 * sy, 2.1 * sx, 1.2 * sy, coat.body);
    c.fill_ellipse(cx + 2.6 * sx, body_cy + 4.0 * sy, 2.1 * sx, 1.3 * sy, coat.body);

    // Calico flank & hip patches
    if coat.patch_a != coat.body {
        c.fill_ellipse(cx + 4.4 * sx, body_cy - 0.2 * sy, 2.8 * sx, 2.0 * sy, coat.patch_a);
        c.fill_circle(cx - 5.5 * sx, body_cy + 2.2 * sy, 0.72 * sx, coat.patch_a);
    }
    if coat.patch_b != coat.body && coat.patch_b != coat.patch_a {
        c.fill_ellipse(cx + 5.2 * sx, body_cy + 2.4 * sy, 1.9 * sx, 1.45 * sy, coat.patch_b);
        c.fill_circle(cx - 5.2 * sx, body_cy + 3.2 * sy, 0.58 * sx, coat.patch_b);
    }

    // Left shoulder & right flank dropping continuously from under cheeks
    c.stroke_quad_bezier(
        (cx - 6.9 * sx, body_cy - 3.6 * sy),
        (cx - 7.3 * sx, body_cy - 1.8 * sy),
        (cx - 7.2 * sx, body_cy - 0.2 * sy),
        STROKE_W,
        coat.ink,
    );
    c.stroke_quad_bezier(
        (cx + 6.4 * sx, body_cy - 3.5 * sy),
        (cx + 8.0 * sx, body_cy - 0.4 * sy),
        (cx + 7.1 * sx, body_cy + 2.5 * sy),
        STROKE_W,
        coat.ink,
    );
    // Soft rounded left hind leg loop + inner thigh line
    c.stroke_quad_bezier(
        (cx - 7.4 * sx, body_cy + 1.0 * sy),
        (cx - 10.2 * sx, body_cy + 3.9 * sy),
        (cx - 4.8 * sx, body_cy + 4.9 * sy),
        STROKE_W,
        coat.ink,
    );
    c.stroke_segment(
        (cx - 6.6 * sx, body_cy + 0.8 * sy),
        (cx - 4.5 * sx, body_cy + 3.6 * sy),
        STROKE_W * 0.9,
        coat.ink,
    );
    // Right seated hind foot bottom curve
    c.stroke_quad_bezier(
        (cx + 0.2 * sx, body_cy + 5.6 * sy),
        (cx + 2.8 * sx, body_cy + 5.7 * sy),
        (cx + 4.9 * sx, body_cy + 4.7 * sy),
        STROKE_W,
        coat.ink,
    );

    // Soft, rounded, cleanly separated front paws
    let draw_paw = |c: &mut Canvas, px: f32| {
        c.fill_ellipse(px, body_cy + 3.1 * sy, 1.4 * sx, 2.0 * sy, coat.body);
        c.stroke_arc(
            px,
            body_cy + 3.1 * sy,
            1.4 * sx,
            2.0 * sy,
            -10.0,
            190.0,
            STROKE_W * 0.92,
            coat.ink,
        );
    };
    match front_paws {
        FrontPaws::Both => {
            draw_paw(c, cx - 2.9 * sx);
            draw_paw(c, cx - 0.1 * sx);
        }
        FrontPaws::RightOnly => {
            draw_paw(c, cx - 0.1 * sx);
        }
        FrontPaws::LeftOnly => {
            draw_paw(c, cx - 2.9 * sx);
        }
        FrontPaws::None => {}
    }
}

/// Draw a standing/grooving cat body with two clearly visible beat-tapping legs.
#[allow(clippy::too_many_arguments)]
fn draw_mochi_groove_body(
    c: &mut Canvas,
    coat: CatCoat,
    cx: f32,
    body_cy: f32,
    squish_x: f32,
    squish_y: f32,
    tail_phase: f32,
    beat: f32,
) {
    let sx = squish_x;
    let sy = squish_y;

    // Curly spiral tail on the right
    let sway1 = tail_phase.sin() * 0.9;
    let sway2 = (tail_phase - 0.7).sin() * 1.25;
    let tail_base = (cx + 6.0 * sx, body_cy + 2.2 * sy);
    let tail_ctrl1 = (cx + 11.2 * sx + sway1 * 0.4, body_cy + 2.0 * sy);
    let tail_mid = (cx + 10.8 * sx + sway1 * 0.6, body_cy - 1.0 * sy);
    let tail_ctrl2 = (cx + 10.0 * sx + sway2 * 0.7, body_cy - 3.6 * sy);
    let tail_tip = (cx + 8.2 * sx + sway2, body_cy - 2.6 * sy);

    c.stroke_quad_bezier(tail_base, tail_ctrl1, tail_mid, 2.6, coat.ink);
    c.stroke_quad_bezier(tail_mid, tail_ctrl2, tail_tip, 2.5, coat.ink);
    c.stroke_quad_bezier(tail_base, tail_ctrl1, tail_mid, 1.45, coat.body);
    c.stroke_quad_bezier(tail_mid, tail_ctrl2, tail_tip, 1.4, coat.body);

    if coat.patch_a != coat.body {
        c.fill_circle(tail_mid.0 - 0.4, tail_mid.1 + 0.3, 0.95, coat.patch_a);
    }
    if coat.patch_b != coat.body && coat.patch_b != coat.patch_a {
        c.fill_circle(tail_tip.0 + 0.25, tail_tip.1 + 0.1, 0.6, coat.patch_b);
    }

    // Torso kept strictly inside shoulder/flank ink outlines
    c.fill_ellipse(cx - 0.1 * sx, body_cy - 0.8 * sy, 6.4 * sx, 4.4 * sy, coat.body);
    c.fill_ellipse(cx + 0.1 * sx, body_cy + 1.2 * sy, 6.4 * sx, 3.0 * sy, coat.body);

    // Calico patches on right flank
    if coat.patch_a != coat.body {
        c.fill_ellipse(cx + 4.1 * sx, body_cy - 0.6 * sy, 2.4 * sx, 1.7 * sy, coat.patch_a);
    }
    if coat.patch_b != coat.body && coat.patch_b != coat.patch_a {
        c.fill_ellipse(cx + 4.5 * sx, body_cy + 1.4 * sy, 1.6 * sx, 1.15 * sy, coat.patch_b);
    }

    // Broken-line shoulder & flank outlines
    c.stroke_quad_bezier(
        (cx - 6.5 * sx, body_cy - 3.4 * sy),
        (cx - 7.1 * sx, body_cy - 1.2 * sy),
        (cx - 6.2 * sx, body_cy + 1.8 * sy),
        STROKE_W,
        coat.ink,
    );
    c.stroke_quad_bezier(
        (cx + 6.2 * sx, body_cy - 3.3 * sy),
        (cx + 7.5 * sx, body_cy - 0.6 * sy),
        (cx + 6.0 * sx, body_cy + 2.2 * sy),
        STROKE_W,
        coat.ink,
    );

    // Two clearly visible beat-tapping legs underneath the belly
    let l_lift = beat.sin().max(0.0) * 1.1;
    let r_lift = (-beat.sin()).max(0.0) * 1.1;
    let l_hip = (cx - 3.6 * sx, body_cy + 2.8 * sy);
    let r_hip = (cx + 3.0 * sx, body_cy + 2.8 * sy);
    let l_paw = (cx - 4.2 * sx, 28.0 - l_lift);
    let r_paw = (cx + 3.6 * sx, 28.0 - r_lift);
    draw_outlined_limb(
        c,
        l_hip,
        ((l_hip.0 + l_paw.0) * 0.5 - 0.3, (l_hip.1 + l_paw.1) * 0.5),
        l_paw,
        2.7,
        coat,
    );
    draw_outlined_limb(
        c,
        r_hip,
        ((r_hip.0 + r_paw.0) * 0.5 + 0.3, (r_hip.1 + r_paw.1) * 0.5),
        r_paw,
        2.7,
        coat,
    );
    c.fill_circle(l_hip.0, l_hip.1 - 0.15, 1.45, coat.body);
    c.fill_circle(r_hip.0, r_hip.1 - 0.15, 1.45, coat.body);

    // Clean curved belly line connecting between the two legs
    c.stroke_quad_bezier(
        (cx - 2.0 * sx, body_cy + 4.1 * sy),
        (cx - 0.3 * sx, body_cy + 4.4 * sy),
        (cx + 1.4 * sx, body_cy + 4.1 * sy),
        STROKE_W * 0.9,
        coat.ink,
    );
}

#[allow(clippy::too_many_arguments)]
pub fn draw_mochi_keyboard_cat(
    buf: &mut [u8],
    bw: usize,
    bh: usize,
    scale: u16,
    overlay_reserve: usize,
    cat_id: &str,
    expr: HeadExpr,
    t: f32,
    l_tap: f32,
    r_tap: f32,
    headphones: bool,
) {
    let s = scale as f32;
    let coat = coat_for(cat_id);
    let mut c = Canvas::new(buf, bw, bh, 0.0, overlay_reserve as f32, s, false, 40.0);

    let breath = (t * 2.6).sin();
    let tap_bob = (l_tap + r_tap).min(1.0) * 0.4;
    let cx = 20.0;

    // Proportional chest behind desk (smooth transition without neck pinch)
    c.fill_ellipse(cx, 19.6 + tap_bob * 0.4, 8.4 - breath * 0.15, 5.2 + breath * 0.15, coat.body);
    c.stroke_arc(cx, 19.6 + tap_bob * 0.4, 8.4 - breath * 0.15, 5.2 + breath * 0.15, 165.0, 215.0, STROKE_W, coat.ink);
    c.stroke_arc(cx, 19.6 + tap_bob * 0.4, 8.4 - breath * 0.15, 5.2 + breath * 0.15, -35.0, 15.0, STROKE_W, coat.ink);

    // Proportional head
    draw_mochi_head(
        &mut c,
        coat,
        cx,
        10.8 + breath * 0.2 + tap_bob,
        expr,
        headphones,
        headphones || expr == HeadExpr::Sparkle,
        1.0 + tap_bob * 0.05,
        1.0 - tap_bob * 0.04,
        if expr == HeadExpr::Sparkle { 0.12 } else { 0.0 },
    );

    // Warm wooden desk + mechanical keyboard
    c.fill_rounded_rect(3.0, 22.8, 34.0, 6.8, 2.2, coat.ink);
    c.fill_rounded_rect(4.0, 23.7, 32.0, 5.0, 1.6, (138, 98, 74));
    c.fill_rounded_rect(4.5, 23.7, 31.0, 1.8, 1.0, (164, 120, 92));

    // Mechanical keyboard base & keycaps
    c.fill_rounded_rect(8.5, 21.0, 23.0, 5.2, 1.3, coat.ink);
    c.fill_rounded_rect(9.3, 21.7, 21.4, 3.8, 0.9, (236, 228, 218));
    for kx in 0..8 {
        let px = 10.2 + kx as f32 * 2.55;
        c.fill_rounded_rect(px, 22.2, 1.8, 1.1, 0.35, (255, 253, 248));
        c.fill_rounded_rect(px + 0.3, 23.7, 1.7, 1.1, 0.35, (214, 204, 194));
    }

    // Springy smooth-interpolated front paws tapping keyboard
    let l_ease = smoothstep(0.0, 1.0, l_tap);
    let r_ease = smoothstep(0.0, 1.0, r_tap);
    let l_y = lerp(20.4 + breath * 0.15, 22.7, l_ease);
    let r_y = lerp(20.4 + breath * 0.15, 22.7, r_ease);
    for ((px, py), press) in [((13.4_f32, l_y), l_ease), ((26.6_f32, r_y), r_ease)] {
        let rx = 2.1 + press * 0.25;
        let ry = 1.65 - press * 0.18;
        c.fill_ellipse(px, py, rx, ry, coat.ink);
        c.fill_ellipse(px, py, rx - 0.65, ry - 0.6, coat.body);
        c.fill_ellipse(px, py + 0.2, 0.75, 0.45, coat.blush);
    }
}

pub fn draw_mochi_pet(
    buf: &mut [u8],
    bw: usize,
    bh: usize,
    scale: u16,
    overlay_reserve: usize,
    cat_id: &str,
    pose: PetPose,
    flip_x: bool,
) {
    let s = scale as f32;
    let coat = coat_for(cat_id);
    let mut c = Canvas::new(buf, bw, bh, 0.0, overlay_reserve as f32, s, flip_x, 32.0);
    let cx = 16.0;

    match pose {
        PetPose::Sit { t, squish, blink, happy } => {
            let expr = if happy {
                HeadExpr::Happy
            } else if blink {
                HeadExpr::Blink
            } else {
                HeadExpr::Sparkle
            };
            let breath = (t * 2.6).sin();
            let sq_x = 1.0 + squish * 0.1 - breath * 0.02;
            let sq_y = 1.0 - squish * 0.09 + breath * 0.02;
            let scx = cx - 1.2;
            let body_cy = 21.8 + squish * 0.55;
            let head_bob = ((t - 0.35) * 2.6).sin() * 0.22 + squish * 0.8;
            draw_mochi_seated_body(&mut c, coat, scx, body_cy, sq_x, sq_y, t * 2.8, FrontPaws::Both);
            draw_mochi_head(
                &mut c,
                coat,
                scx,
                11.2 + head_bob,
                expr,
                false,
                true,
                1.0 + squish * 0.05,
                1.0 - squish * 0.04,
                0.12,
            );
        }
        PetPose::Walk { phase, speed } => {
            let double_sin = (phase * 2.0).sin();
            let double_cos = (phase * 2.0).cos();
            let bob = -double_sin.abs() * 0.45;
            let sq_y = 1.0 + double_cos * 0.03;
            let sq_x = 1.0 - double_cos * 0.025;

            // Expressive upward-curving tail behind compact walking body
            let sway1 = phase.sin() * 1.15;
            let sway2 = (phase - 0.8).sin() * 1.5;
            let tail_p0 = (cx - 6.4, 22.0 + bob);
            let tail_p1 = (cx - 10.5 + sway1 * 0.4, 19.2 + bob);
            let tail_p2 = (cx - 9.3 + sway2, 15.2 + bob + phase.cos() * 0.55);
            draw_outlined_limb(&mut c, tail_p0, tail_p1, tail_p2, 2.7, coat);
            if coat.patch_a != coat.body {
                c.fill_circle(tail_p2.0, tail_p2.1, 0.75, coat.patch_a);
            }

            // Cute, stubby mochi walking legs clearly visible beneath belly
            let stride_amp = (1.35 * speed).clamp(0.95, 1.75);
            let leg_pos = |base_x: f32, off: f32| -> (f32, f32) {
                let a = phase + off;
                let lx = base_x + a.cos() * stride_amp;
                let lift = a.sin().max(0.0) * 1.1;
                (lx, 28.1 - lift)
            };

            let fl_far = leg_pos(cx + 2.4, PI);
            let bl_far = leg_pos(cx - 4.8, 0.0);
            let fl_near = leg_pos(cx + 4.4, 0.0);
            let bl_near = leg_pos(cx - 2.6, PI);

            // Far-side legs drawn behind torso
            draw_outlined_limb(&mut c, (cx + 2.4, 25.7 + bob), ((cx + 2.4 + fl_far.0) * 0.5, 26.9 + bob * 0.4), fl_far, 2.5, coat);
            draw_outlined_limb(&mut c, (cx - 4.8, 25.7 + bob), ((cx - 4.8 + bl_far.0) * 0.5, 26.9 + bob * 0.4), bl_far, 2.5, coat);

            // Low, grounded, proportional mochi walking torso
            c.fill_ellipse(cx - 0.6, 23.2 + bob, 7.2 * sq_x, 3.7 * sq_y, coat.body);
            if coat.patch_a != coat.body {
                c.fill_ellipse(cx - 3.0, 22.4 + bob, 2.6 * sq_x, 1.7 * sq_y, coat.patch_a);
            }
            if coat.patch_b != coat.body && coat.patch_b != coat.patch_a {
                c.fill_ellipse(cx - 5.4, 23.6 + bob, 1.8 * sq_x, 1.3 * sq_y, coat.patch_b);
            }
            c.stroke_arc(cx - 0.6, 23.2 + bob, 7.2 * sq_x, 3.7 * sq_y, 155.0, 355.0, STROKE_W, coat.ink);
            c.stroke_arc(cx - 0.6, 23.2 + bob, 7.2 * sq_x, 3.7 * sq_y, 18.0, 146.0, STROKE_W * 0.9, coat.ink);

            // Near-side stubby legs connected seamlessly into hips/shoulders
            draw_outlined_limb(&mut c, (cx + 4.4, 25.7 + bob), ((cx + 4.4 + fl_near.0) * 0.5, 26.9 + bob * 0.4), fl_near, 2.6, coat);
            draw_outlined_limb(&mut c, (cx - 2.6, 25.7 + bob), ((cx - 2.6 + bl_near.0) * 0.5, 26.9 + bob * 0.4), bl_near, 2.6, coat);
            c.fill_circle(cx + 4.4, 25.3 + bob, 1.35, coat.body);
            c.fill_circle(cx - 2.6, 25.3 + bob, 1.35, coat.body);

            let head_bounce = (phase * 2.0 - 0.55).sin();
            let head_follow = -head_bounce.abs() * 0.45;
            let head_sx = 1.0 - head_bounce * 0.025;
            let head_sy = 1.0 + head_bounce * 0.025;
            let expr_cycle = phase.rem_euclid(14.0);
            let walk_expr = if expr_cycle > 6.2 && expr_cycle < 6.65 {
                HeadExpr::Blink
            } else if expr_cycle > 10.5 && expr_cycle < 12.6 {
                HeadExpr::Happy
            } else {
                HeadExpr::Sparkle
            };
            draw_mochi_head(
                &mut c,
                coat,
                cx + 5.0 + (phase * 0.5).sin() * 0.25,
                17.0 + head_follow,
                walk_expr,
                false,
                true,
                head_sx,
                head_sy,
                0.12,
            );
        }
        PetPose::Jump { progress } => {
            let p = progress.clamp(0.0, 1.0);
            let arc = (p * PI).sin();
            let stretch = (0.5 - p) * 2.0;

            let tail_p0 = (cx - 7.0, 17.2 - arc * 0.5);
            let tail_p1 = (cx - 10.8, 15.6 + stretch * 1.4);
            let tail_p2 = (cx - 12.2, 12.2 + stretch * 2.2);
            draw_outlined_limb(&mut c, tail_p0, tail_p1, tail_p2, 2.6, coat);

            // Clearly visible outstretched jumping legs
            let back_ext = (cx - 8.6 + p * 1.8, 23.2 - arc * 1.2 + (1.0 - p) * 1.0);
            let back_far = (cx - 5.8 + p * 1.6, 23.8 - arc * 1.0 + (1.0 - p) * 0.8);
            let front_ext = (cx + 8.6 + (1.0 - p) * 1.2, 20.8 - arc * 1.5 + p * 2.0);
            let front_far = (cx + 6.4 + (1.0 - p) * 1.0, 22.0 - arc * 1.2 + p * 1.8);

            draw_outlined_limb(&mut c, (cx - 4.4, 19.2), (cx - 6.2, 21.4), back_far, 2.5, coat);
            draw_outlined_limb(&mut c, (cx + 4.2, 19.0), (cx + 5.6, 20.6), front_far, 2.5, coat);

            let body_rx = 7.6 + arc * 0.4;
            let body_ry = 3.5 - arc * 0.2;
            c.fill_ellipse(cx - 0.4, 17.6, body_rx, body_ry, coat.body);
            if coat.patch_a != coat.body {
                c.fill_ellipse(cx - 3.0, 16.8, 2.5, 1.6, coat.patch_a);
            }
            c.stroke_arc(cx - 0.4, 17.6, body_rx, body_ry, 160.0, 355.0, STROKE_W, coat.ink);
            c.stroke_arc(cx - 0.4, 17.6, body_rx, body_ry, 20.0, 150.0, STROKE_W, coat.ink);

            draw_outlined_limb(&mut c, (cx - 4.6, 19.2), (cx - 6.8, 21.4), back_ext, 2.6, coat);
            draw_outlined_limb(&mut c, (cx + 4.6, 19.0), (cx + 6.8, 20.2), front_ext, 2.6, coat);
            c.fill_circle(cx - 4.5, 19.0, 1.45, coat.body);
            c.fill_circle(cx + 4.5, 18.8, 1.45, coat.body);

            draw_mochi_head(
                &mut c,
                coat,
                cx + 5.6,
                11.4 - arc * 0.6,
                HeadExpr::Happy,
                false,
                true,
                1.0 + arc * 0.04,
                1.0 - arc * 0.03,
                0.18,
            );
        }
        PetPose::Sleep { t } => {
            let breath = (t * 2.0).sin();
            let rx = 9.6 + breath * 0.3;
            let ry = 5.6 - breath * 0.25;
            c.fill_ellipse(cx, 22.4, rx, ry, coat.body);
            if coat.patch_a != coat.body {
                c.fill_ellipse(cx + 3.2, 20.4, 3.0, 1.8, coat.patch_a);
            }
            if coat.patch_b != coat.body && coat.patch_b != coat.patch_a {
                c.fill_ellipse(cx - 3.8, 21.2, 2.4, 1.6, coat.patch_b);
            }
            c.stroke_arc(cx, 22.4, rx, ry, 0.0, 360.0, STROKE_W, coat.ink);
            draw_mochi_head(
                &mut c,
                coat,
                cx - 2.4,
                18.2 + breath * 0.2,
                HeadExpr::Sleep,
                false,
                false,
                1.0,
                1.0,
                0.0,
            );
        }
        PetPose::Fight { t } => {
            let cy = 18.8;
            let spin = t * 7.5;
            let kick = (t * 15.0).sin();
            let punch = (t * 15.0 + 1.8).sin();
            let peek = (t * 6.5).sin();

            // 1. Cat limbs & whipping tail dynamically poking OUT from edges of the fight cloud
            let tail_sway = spin.sin();
            let tail_tip = (cx - 12.6, 10.4 + tail_sway * 2.2);
            draw_outlined_limb(
                &mut c,
                (cx - 4.0, cy - 0.8),
                (cx - 10.2, 14.4 + tail_sway * 2.4),
                tail_tip,
                2.55,
                coat,
            );
            if coat.patch_a != coat.body {
                c.fill_circle(tail_tip.0 + 0.3, tail_tip.1 + 0.2, 0.72, coat.patch_a);
            }

            // Upper-right punching paw jabbing out of the cloud
            let paw_r1 = (cx + 12.4, 11.8 + punch * 2.2);
            draw_outlined_limb(
                &mut c,
                (cx + 3.5, cy - 2.6),
                (cx + 8.8, 13.4 + punch * 1.8),
                paw_r1,
                2.5,
                coat,
            );
            c.fill_circle(paw_r1.0 - 0.3, paw_r1.1, 0.52, coat.blush);

            // Lower-right kicking paw poking out of the cloud
            let paw_r2 = (cx + 11.8, 24.4 + kick * 2.0);
            draw_outlined_limb(
                &mut c,
                (cx + 3.0, cy + 2.4),
                (cx + 8.2, 23.2 + kick * 1.6),
                paw_r2,
                2.5,
                coat,
            );
            c.fill_circle(paw_r2.0 - 0.3, paw_r2.1, 0.52, coat.blush);

            // Lower-left kicking paw poking out of the cloud
            let paw_l = (cx - 11.4, 25.0 - kick * 1.8);
            draw_outlined_limb(
                &mut c,
                (cx - 3.5, cy + 2.6),
                (cx - 8.2, 23.8 - kick * 1.5),
                paw_l,
                2.45,
                coat,
            );
            c.fill_circle(paw_l.0 + 0.3, paw_l.1, 0.52, coat.blush);

            // 2. Classic Tom & Jerry churning cartoon dust cloud
            let puff_specs: [(f32, f32, f32); 7] = [
                (0.0, 0.0, 6.2),
                (-5.6, -1.8, 4.6),
                (5.6, -1.4, 4.6),
                (-3.8, -5.0, 4.2),
                (3.8, -4.8, 4.2),
                (-4.4, 4.4, 4.4),
                (4.4, 4.4, 4.4),
            ];
            let cloud_cream = (255, 247, 228);
            let cloud_hi = (255, 255, 255);
            let wob_x = (t * 14.0).sin() * 0.7;
            let wob_y = (t * 11.0).cos() * 0.55;

            for &(ox, oy, r) in &puff_specs {
                let px = cx + ox + wob_x;
                let py = cy + oy + wob_y;
                c.fill_circle(px, py, r + 1.15, coat.ink);
            }
            for &(ox, oy, r) in &puff_specs {
                let px = cx + ox + wob_x;
                let py = cy + oy + wob_y;
                c.fill_circle(px, py, r, cloud_cream);
            }
            // Inner bright puffs + swirling cartoon motion arcs
            c.fill_circle(cx - 1.6 + wob_x, cy - 1.4 + wob_y, 3.6, cloud_hi);
            c.fill_circle(cx + 2.8 + wob_x, cy + 1.6 + wob_y, 2.5, cloud_hi);
            let arc_off = (t * 280.0) % 360.0;
            c.stroke_arc(cx + wob_x, cy + wob_y, 5.2, 4.2, arc_off, arc_off + 95.0, 0.65, (210, 198, 178));
            c.stroke_arc(cx + wob_x, cy + wob_y, 3.2, 2.6, arc_off + 170.0, arc_off + 275.0, 0.55, (210, 198, 178));

            // 3. Angry cat head popping IN and OUT from inside the top rim of the dust cloud
            if peek > -0.35 {
                let pop = ((peek + 0.35) / 1.35).clamp(0.0, 1.0);
                let hx = cx - 1.8 + peek * 2.4;
                let hy = 13.6 - pop * 3.0;
                draw_mochi_head(
                    &mut c,
                    coat,
                    hx,
                    hy,
                    HeadExpr::Angry,
                    false,
                    true,
                    0.76,
                    0.76,
                    0.18,
                );
                // Foreground cloud puff overlapping lower chin so the head emerges from inside the smoke
                c.fill_circle(cx + 1.2 + wob_x, cy - 1.2 + wob_y, 4.1, coat.ink);
                c.fill_circle(cx + 1.2 + wob_x, cy - 1.2 + wob_y, 3.2, cloud_cream);
                c.fill_circle(cx - 3.0 + wob_x, cy - 0.6 + wob_y, 3.4, cloud_cream);
            }

            // 4. Flying cartoon impact stars/sparks around the cloud perimeter
            for (sx, sy, col) in [
                (cx + 10.6, 7.6 + punch * 1.1, (255, 218, 72)),
                (cx - 11.0, 17.6 - kick * 1.2, (255, 92, 92)),
                (cx + 9.2, 18.8 + kick * 1.0, (255, 225, 110)),
            ] {
                c.stroke_segment((sx - 1.25, sy), (sx + 1.25, sy), 0.85, coat.ink);
                c.stroke_segment((sx, sy - 1.25), (sx, sy + 1.25), 0.85, coat.ink);
                c.fill_circle(sx, sy, 0.78, col);
            }
        }
        PetPose::Injured { t } => {
            let breath = (t * 2.4).sin();
            let sway = (t * 3.8).sin();
            let spin_deg = ((t * 540.0) as u32 % 360) as u16;
            let head_x = cx + sway * 1.15;
            let head_y = 11.7 + sway.abs() * 0.45;
            draw_mochi_seated_body(
                &mut c,
                coat,
                cx,
                21.6,
                1.0 - breath * 0.02,
                1.0 + breath * 0.02,
                t * 1.4,
                FrontPaws::Both,
            );
            draw_mochi_head(
                &mut c,
                coat,
                head_x,
                head_y,
                HeadExpr::Dizzy(spin_deg),
                false,
                true,
                1.0 + sway * 0.02,
                1.0 - sway * 0.02,
                0.08,
            );
            // Forehead bandage strip swaying with the dizzy head
            c.fill_rounded_rect(head_x - 2.6, head_y - 4.4, 5.2, 2.4, 0.8, coat.ink);
            c.fill_rounded_rect(head_x - 2.1, head_y - 3.9, 4.2, 1.4, 0.45, (250, 246, 242));
            c.stroke_segment((head_x - 0.7, head_y - 3.8), (head_x - 0.7, head_y - 2.6), 0.45, (214, 204, 198));
            c.stroke_segment((head_x + 0.7, head_y - 3.8), (head_x + 0.7, head_y - 2.6), 0.45, (214, 204, 198));
        }
        PetPose::BedRest { t } => {
            let breath = (t * 2.0).sin();
            // Cozy plump pet bed
            c.fill_ellipse(cx, 24.0, 12.8, 5.4, coat.ink);
            c.fill_ellipse(cx, 24.0, 11.8, 4.5, (118, 162, 238));
            c.fill_ellipse(cx, 24.2, 9.8, 3.2, (238, 244, 255));
            // Cozy tucked resting body & head
            let head_y = 19.0 + breath * 0.2;
            c.fill_ellipse(cx + 3.2, 22.6, 5.6 - breath * 0.15, 3.0 + breath * 0.15, coat.body);
            if coat.patch_a != coat.body {
                c.fill_ellipse(cx + 4.6, 21.8, 2.2, 1.4, coat.patch_a);
            }
            c.stroke_arc(cx + 3.2, 22.6, 5.6 - breath * 0.15, 3.0 + breath * 0.15, 215.0, 355.0, STROKE_W * 0.9, coat.ink);
            draw_mochi_head(&mut c, coat, cx - 3.2, head_y, HeadExpr::Sleep, false, true, 1.0, 1.0, 0.0);
            c.fill_rounded_rect(cx - 5.4, head_y - 4.0, 4.4, 2.0, 0.65, coat.ink);
            c.fill_rounded_rect(cx - 4.9, head_y - 3.55, 3.4, 1.1, 0.35, (250, 246, 242));
            // Soft blanket fold across lower belly only
            c.fill_ellipse(cx + 3.0, 25.0, 6.0, 1.9, (150, 196, 248));
            c.stroke_arc(cx + 3.0, 25.0, 6.0, 1.9, 15.0, 175.0, STROKE_W * 0.9, coat.ink);
        }
        PetPose::WatchPopcorn { cycle, t } => {
            draw_mochi_popcorn_bucket(&mut c, coat.ink);
            let bcx = cx + 0.8;
            let body_cy = 21.8;
            let breath = (t * 2.6).sin();
            let cyc = cycle.clamp(0.0, 1.0);

            // Strictly 4 limbs: during idle both front paws rest; when left arm moves, only right front paw rests.
            let resting_paw = (bcx - 2.9, body_cy + 3.6);
            let bucket_spot = (5.4, 21.0);
            let mouth_spot = (bcx - 0.8, 13.6);
            let shoulder = (bcx - 5.2, 19.8);

            let watch_expr = if (t % 3.2) < 0.16 {
                HeadExpr::Blink
            } else {
                HeadExpr::Sparkle
            };

            let (front_paws, paw_tip, expr, cheek_puff, head_dx, head_dy, has_kernel) = if cyc < 0.22 {
                (FrontPaws::Both, None, watch_expr, 0.12, 0.0, breath * 0.2, false)
            } else if cyc < 0.40 {
                let u = smoothstep(0.22, 0.40, cyc);
                let px = lerp(resting_paw.0, bucket_spot.0, u);
                let py = lerp(resting_paw.1, bucket_spot.1, u) - (u * PI).sin() * 1.4;
                (FrontPaws::RightOnly, Some((px, py)), watch_expr, 0.12, -0.4 * u, breath * 0.18, false)
            } else if cyc < 0.58 {
                let u = smoothstep(0.40, 0.58, cyc);
                let px = lerp(bucket_spot.0, mouth_spot.0, u);
                let py = lerp(bucket_spot.1, mouth_spot.1, u) - (u * PI).sin() * 1.6;
                (FrontPaws::RightOnly, Some((px, py)), watch_expr, 0.12, -0.4 * (1.0 - u), -0.2 * u, true)
            } else if cyc < 0.82 {
                let u = (cyc - 0.58) / 0.24;
                let chew_wave = (u * 3.0 * PI).sin();
                let puff = chew_wave * chew_wave;
                let drop = smoothstep(0.45, 1.0, u) * 1.4;
                let px = mouth_spot.0 - 0.2;
                let py = mouth_spot.1 + drop + chew_wave.abs() * 0.45;
                (FrontPaws::RightOnly, Some((px, py)), HeadExpr::Happy, puff, 0.0, chew_wave.abs() * 0.35, u < 0.35)
            } else {
                let u = smoothstep(0.82, 1.00, cyc);
                let start = (mouth_spot.0 - 0.2, mouth_spot.1 + 1.4);
                let px = lerp(start.0, resting_paw.0, u);
                let py = lerp(start.1, resting_paw.1, u);
                (FrontPaws::RightOnly, Some((px, py)), watch_expr, 0.12, 0.0, breath * 0.18, false)
            };

            draw_mochi_seated_body(
                &mut c,
                coat,
                bcx,
                body_cy,
                1.0 - breath * 0.02 + cheek_puff * 0.02,
                1.0 + breath * 0.02 - cheek_puff * 0.02,
                t * 2.8,
                front_paws,
            );
            draw_mochi_head(
                &mut c,
                coat,
                bcx + head_dx,
                11.6 + head_dy,
                expr,
                false,
                true,
                1.0,
                1.0 - cheek_puff * 0.03,
                cheek_puff,
            );

            if let Some(tip) = paw_tip {
                let ctrl = ((shoulder.0 + tip.0) * 0.5 - 1.2, (shoulder.1 + tip.1) * 0.5 + 0.8);
                draw_outlined_limb(&mut c, shoulder, ctrl, tip, 2.7, coat);
                c.fill_circle(shoulder.0 + 0.25, shoulder.1, 1.45, coat.body);
                if has_kernel {
                    c.fill_circle(tip.0 - 0.3, tip.1 - 0.7, 1.0, (255, 225, 105));
                }
            }
        }
        PetPose::SingDance { beat } => {
            let bounce = beat.sin().abs();
            let sway = (beat * 0.5).sin();
            let sq_x = 1.0 + bounce * 0.06;
            let sq_y = 1.0 - bounce * 0.05;
            let body_cy = 20.6 + bounce * 0.4;

            // Strictly 4 limbs: 2 waving arms + 2 visible beat-tapping legs
            draw_mochi_groove_body(
                &mut c,
                coat,
                cx + sway * 0.4,
                body_cy,
                sq_x,
                sq_y,
                beat * 1.1,
                beat,
            );

            let l_hand = (cx - 9.2 + sway * 0.5, 17.8 + beat.sin() * 2.2);
            let r_hand = (cx + 9.2 + sway * 0.5, 17.8 - beat.sin() * 2.2);
            let l_sh = (cx - 4.8 + sway * 0.4, 18.6 + bounce * 0.4);
            let r_sh = (cx + 4.8 + sway * 0.4, 18.6 + bounce * 0.4);
            draw_outlined_limb(&mut c, l_sh, ((l_sh.0 + l_hand.0) * 0.5, l_sh.1 + 0.9), l_hand, 2.7, coat);
            draw_outlined_limb(&mut c, r_sh, ((r_sh.0 + r_hand.0) * 0.5, r_sh.1 + 0.9), r_hand, 2.7, coat);
            c.fill_circle(l_sh.0 + 0.25, l_sh.1, 1.45, coat.body);
            c.fill_circle(r_sh.0 - 0.25, r_sh.1, 1.45, coat.body);

            draw_mochi_head(
                &mut c,
                coat,
                cx + sway * 0.85,
                10.8 + bounce * 0.55,
                HeadExpr::Happy,
                true,
                true,
                1.0 + bounce * 0.04,
                1.0 - bounce * 0.04,
                0.0,
            );
        }
        PetPose::SingGuitar(model, beat) => {
            let bounce = beat.sin().abs();
            draw_mochi_groove_body(
                &mut c,
                coat,
                cx,
                20.6 + bounce * 0.3,
                1.0 + bounce * 0.04,
                1.0 - bounce * 0.04,
                beat,
                beat,
            );
            draw_mochi_head(
                &mut c,
                coat,
                cx + (beat * 0.5).sin() * 0.4,
                10.8 + bounce * 0.4,
                HeadExpr::Happy,
                true,
                true,
                1.0,
                1.0,
                0.0,
            );
            draw_mochi_guitar(&mut c, coat, model, beat);
        }
        PetPose::SingDj(beat) => {
            let bounce = beat.sin().abs();
            draw_mochi_seated_body(&mut c, coat, cx, 21.8 + bounce * 0.3, 1.0 + bounce * 0.04, 1.0 - bounce * 0.04, beat, FrontPaws::None);
            draw_mochi_head(&mut c, coat, cx + (beat * 0.5).sin() * 0.45, 11.6 + bounce * 0.45, HeadExpr::Happy, true, true, 1.0, 1.0, 0.0);
            draw_mochi_dj(&mut c, coat, beat);
        }
        PetPose::SingSynth(beat) => {
            let bounce = beat.sin().abs();
            draw_mochi_seated_body(&mut c, coat, cx, 21.8 + bounce * 0.3, 1.0 + bounce * 0.04, 1.0 - bounce * 0.04, beat, FrontPaws::None);
            draw_mochi_head(&mut c, coat, cx + (beat * 0.5).sin() * 0.4, 11.6 + bounce * 0.45, HeadExpr::Happy, true, true, 1.0, 1.0, 0.0);
            draw_mochi_synth(&mut c, coat, beat);
        }
        PetPose::SingDrum(beat) => {
            let bounce = beat.sin().abs();
            draw_mochi_seated_body(&mut c, coat, cx, 21.8 + bounce * 0.3, 1.0 + bounce * 0.04, 1.0 - bounce * 0.04, beat, FrontPaws::None);
            draw_mochi_head(&mut c, coat, cx, 11.3 + bounce * 0.5, HeadExpr::Happy, true, true, 1.0, 1.0, 0.0);
            draw_mochi_drum_kit(&mut c, coat, beat);
        }
    }
}

fn draw_mochi_popcorn_bucket(c: &mut Canvas, ink: (u8, u8, u8)) {
    // Striped red & cream cinema bucket on lower left
    c.fill_rounded_rect(1.4, 21.8, 7.6, 8.2, 1.2, ink);
    c.fill_rounded_rect(2.1, 22.5, 6.2, 6.8, 0.7, (252, 248, 244));
    for sx in [2.6_f32, 4.7, 6.8] {
        c.fill_rounded_rect(sx, 22.6, 1.2, 6.5, 0.2, (242, 74, 104));
    }
    for (px, py) in [(2.6_f32, 21.2), (4.6, 20.6), (6.6, 21.1), (3.6, 22.0), (5.8, 22.0)] {
        c.fill_circle(px, py, 1.4, ink);
        c.fill_circle(px, py, 0.9, (255, 225, 105));
    }
}

fn draw_mochi_guitar(c: &mut Canvas, coat: CatCoat, model: u8, beat: f32) {
    let silver = (242, 246, 255);
    let chrome = (212, 218, 228);
    let chrome_dark = (140, 146, 160);
    let cream = (248, 242, 226);
    let white_guard = (248, 248, 244);

    // Fretboard colors matching reference photos (dark rosewood for Les Paul, warm rosewood for Tele & Strat)
    let neck_wood = if model == 0 { (66, 42, 34) } else { (122, 82, 54) };
    let maple_head = (228, 196, 138);

    // Neck & fretboard running cleanly to nut at (26.2, 20.7)
    c.stroke_segment((12.0, 21.1), (26.3, 20.7), 2.35, coat.ink);
    c.stroke_segment((12.0, 21.1), (26.3, 20.7), 1.45, neck_wood);
    for (idx, fx) in [14.4_f32, 16.4, 18.4, 20.4, 22.4, 24.4].iter().enumerate() {
        let t = (*fx - 12.0) / (26.3 - 12.0);
        let fy = lerp(21.1, 20.7, t);
        c.stroke_segment((*fx, fy - 0.62), (*fx, fy + 0.62), 0.24, (176, 164, 152));
        if idx % 2 == 0 {
            if model == 0 {
                c.fill_rounded_rect(*fx - 0.9, fy - 0.35, 0.55, 0.7, 0.12, cream);
            } else {
                c.fill_circle(*fx - 0.9, fy, 0.2, white_guard);
            }
        }
    }

    // Authentic reference headstock polygons
    match model {
        // 0 = Gibson Les Paul Classic (black symmetrical 3+3 open-book headstock)
        0 => {
            let lp_head: &[(f32, f32)] = &[
                (26.2, 20.1),
                (27.3, 19.0),
                (30.3, 18.9),
                (29.9, 20.7),
                (30.3, 22.5),
                (27.3, 22.4),
                (26.2, 21.3),
            ];
            c.stroke_closed_polyline(lp_head, 1.0, coat.ink);
            c.fill_polygon(lp_head, (28, 28, 32));
            for px in [27.3_f32, 28.4, 29.5] {
                c.fill_circle(px, 18.7, 0.34, silver);
                c.fill_circle(px, 22.7, 0.34, silver);
            }
        }
        // 1 = Fender Telecaster (slim maple 6-in-a-row headstock)
        1 => {
            let tele_head: &[(f32, f32)] = &[
                (26.2, 20.1),
                (27.2, 19.2),
                (30.5, 19.4),
                (30.6, 20.4),
                (29.6, 20.9),
                (27.4, 20.9),
                (26.2, 21.3),
            ];
            c.stroke_closed_polyline(tele_head, 1.0, coat.ink);
            c.fill_polygon(tele_head, maple_head);
            for px in [27.0_f32, 27.9, 28.8, 29.7] {
                c.fill_circle(px, 19.0, 0.32, silver);
            }
        }
        // 2 = Fender Stratocaster (larger curved maple headstock with rounded nose bulb)
        _ => {
            let strat_head: &[(f32, f32)] = &[
                (26.2, 20.0),
                (27.2, 18.9),
                (30.4, 19.2),
                (30.8, 20.4),
                (29.8, 21.1),
                (27.6, 20.9),
                (26.2, 21.3),
            ];
            c.stroke_closed_polyline(strat_head, 1.0, coat.ink);
            c.fill_circle(29.7, 20.1, 1.05, coat.ink);
            c.fill_polygon(strat_head, maple_head);
            c.fill_circle(29.7, 20.1, 0.65, maple_head);
            for px in [27.0_f32, 27.9, 28.8, 29.7] {
                c.fill_circle(px, 18.8, 0.32, silver);
            }
        }
    }

    // Authentic reference body polygons, pickguards, and hardware
    match model {
        // 0 = Gibson Les Paul Classic (Heritage Cherry Sunburst + cream pickguard + 2 humbuckers)
        0 => {
            let cherry = (188, 24, 34);
            let amber = (236, 118, 34);
            let honey = (252, 198, 82);
            let lp_body: &[(f32, f32)] = &[
                (1.6, 21.2),
                (1.8, 22.5),
                (2.5, 23.7),
                (3.6, 24.5),
                (4.9, 24.8),
                (6.3, 24.5),
                (7.3, 23.9),
                (8.1, 23.35),
                (9.2, 23.85),
                (10.4, 23.95),
                (11.5, 23.5),
                (12.2, 22.7),
                (12.4, 22.0),
                (12.4, 20.4),
                (12.0, 20.0),
                (12.3, 19.45),
                (13.1, 19.15),
                (12.5, 18.65),
                (11.4, 18.45),
                (10.2, 18.5),
                (9.1, 18.75),
                (8.1, 19.05),
                (7.3, 18.5),
                (6.3, 17.9),
                (4.9, 17.6),
                (3.6, 17.9),
                (2.5, 18.7),
                (1.8, 19.9),
            ];
            c.stroke_closed_polyline(lp_body, 1.25, coat.ink);
            c.stroke_closed_polyline(lp_body, 0.35, cream);
            c.fill_polygon(lp_body, cherry);
            c.fill_ellipse(5.8, 21.2, 3.5, 2.35, amber);
            c.fill_ellipse(5.6, 21.2, 2.0, 1.45, honey);

            // Cream triangular Les Paul pickguard + lower-shoulder toggle switch + 4 gold knobs
            c.fill_polygon(&[(8.4, 20.5), (11.5, 20.5), (12.1, 19.2), (9.0, 19.1)], cream);
            c.fill_circle(10.3, 23.05, 0.40, cream);
            c.fill_circle(10.3, 23.05, 0.18, silver);
            for (kx, ky) in [(4.1_f32, 19.4), (5.3, 18.8), (5.5, 19.8), (6.7, 19.2)] {
                c.fill_circle(kx, ky, 0.34, (234, 176, 56));
            }

            // Stopbar tailpiece + Tune-O-Matic bridge + 2 cream-ring zebra humbuckers
            c.fill_rounded_rect(4.1, 20.2, 0.65, 2.0, 0.2, chrome);
            c.fill_rounded_rect(5.4, 20.1, 0.6, 2.2, 0.18, silver);
            for px in [7.5_f32, 10.4] {
                c.fill_rounded_rect(px - 0.15, 20.0, 1.4, 2.4, 0.2, cream);
                c.fill_rounded_rect(px + 0.05, 20.25, 0.48, 1.9, 0.12, (28, 28, 32));
                c.fill_rounded_rect(px + 0.56, 20.25, 0.48, 1.9, 0.12, cream);
            }
        }
        // 1 = Fender Telecaster (Slate Blue-Gray + White pickguard + 2 chrome humbuckers + upper chrome control plate)
        1 => {
            let slate = (134, 142, 156);
            let slate_hi = (156, 164, 178);
            let tele_body: &[(f32, f32)] = &[
                (2.0, 21.2),
                (2.1, 19.8),
                (2.7, 18.65),
                (3.6, 18.0),
                (4.8, 17.8),
                (6.2, 18.05),
                (7.2, 18.45),
                (8.0, 18.85),
                (9.3, 18.5),
                (10.6, 18.4),
                (11.6, 18.7),
                (12.2, 19.45),
                (12.3, 20.3),
                (12.3, 22.0),
                (11.9, 22.45),
                (12.2, 22.95),
                (13.0, 23.45),
                (12.6, 23.9),
                (11.5, 24.05),
                (10.3, 24.0),
                (9.1, 23.75),
                (8.0, 23.55),
                (7.2, 23.95),
                (6.2, 24.35),
                (4.8, 24.6),
                (3.6, 24.4),
                (2.7, 23.75),
                (2.1, 22.6),
            ];
            c.stroke_closed_polyline(tele_body, 1.25, coat.ink);
            c.stroke_closed_polyline(tele_body, 0.35, white_guard);
            c.fill_polygon(tele_body, slate);
            c.fill_ellipse(5.5, 21.2, 2.7, 1.8, slate_hi);

            // White Telecaster pickguard sweeping around neck & lower cutaway
            let tele_guard: &[(f32, f32)] = &[
                (8.0, 19.35),
                (9.6, 19.0),
                (11.1, 19.0),
                (11.9, 19.65),
                (12.2, 20.3),
                (12.2, 22.0),
                (11.8, 22.5),
                (12.0, 23.05),
                (12.6, 23.45),
                (11.8, 23.7),
                (10.2, 23.6),
                (8.0, 23.1),
            ];
            c.fill_polygon(tele_guard, white_guard);

            // Chrome bridge plate + 2 chrome humbuckers (bridge with black ring, neck chrome)
            c.fill_rounded_rect(5.0, 20.0, 1.7, 2.4, 0.25, chrome);
            c.fill_rounded_rect(7.2, 20.0, 1.4, 2.4, 0.2, coat.ink);
            c.fill_rounded_rect(7.4, 20.25, 1.0, 1.9, 0.15, silver);
            c.fill_rounded_rect(10.1, 20.1, 1.25, 2.2, 0.2, silver);

            // Chrome control plate along lower edge with 2 silver volume/tone knobs
            c.fill_rounded_rect(3.7, 22.9, 3.8, 0.85, 0.35, chrome);
            c.fill_circle(4.55, 23.32, 0.34, silver);
            c.fill_circle(6.15, 23.32, 0.34, silver);
        }
        // 2 = Fender Stratocaster (Candy Apple RED offset double-cutaway + White pickguard + HSS pickups)
        _ => {
            let red = (198, 16, 26);
            let ruby = (234, 48, 58);
            let strat_body: &[(f32, f32)] = &[
                (1.8, 21.8),
                (2.3, 19.5),
                (4.0, 18.1),
                (6.4, 18.2),
                (8.8, 19.0),
                (11.6, 18.5),
                (14.4, 18.4),
                (15.2, 18.8),
                (14.2, 19.3),
                (12.4, 19.6),
                (12.2, 20.3),
                (12.2, 21.6),
                (12.5, 22.3),
                (13.6, 22.6),
                (14.0, 23.1),
                (13.0, 23.7),
                (9.6, 23.8),
                (6.8, 24.6),
                (4.0, 24.7),
                (2.2, 23.6),
            ];
            c.stroke_closed_polyline(strat_body, 1.25, coat.ink);
            c.fill_polygon(strat_body, red);
            c.fill_ellipse(6.0, 20.8, 2.8, 1.6, ruby);

            // Sweeping white Stratocaster pickguard
            let strat_guard: &[(f32, f32)] = &[
                (6.8, 19.4),
                (11.6, 19.4),
                (12.2, 20.3),
                (12.2, 21.6),
                (12.8, 22.9),
                (10.8, 23.6),
                (7.8, 23.4),
                (6.8, 22.2),
            ];
            c.fill_polygon(strat_guard, white_guard);

            // Chrome tremolo bridge + whammy bar + diagonal chrome output jack
            c.fill_rounded_rect(5.1, 20.1, 1.5, 2.3, 0.25, chrome);
            c.stroke_segment((5.8, 22.0), (9.3, 22.5), 0.36, silver);
            c.fill_ellipse(4.1, 23.5, 0.75, 0.38, chrome);

            // HSS Pickups: bridge humbucker + 2 white single-coil pickups + 3 white knobs
            c.fill_rounded_rect(7.1, 20.0, 1.3, 2.35, 0.2, (28, 28, 32));
            c.fill_rounded_rect(7.25, 20.15, 0.45, 2.05, 0.12, cream);
            c.fill_rounded_rect(7.8, 20.15, 0.45, 2.05, 0.12, cream);
            for px in [9.3_f32, 11.1] {
                c.fill_rounded_rect(px, 20.1, 0.7, 2.05, 0.18, (226, 228, 236));
                c.fill_rounded_rect(px + 0.18, 20.25, 0.34, 1.75, 0.12, chrome_dark);
            }
            for (kx, ky) in [(6.8_f32, 23.1), (8.3, 23.2), (9.8, 22.9)] {
                c.fill_circle(kx, ky, 0.32, (228, 230, 238));
            }
        }
    }

    // 4 crisp steel guitar strings running cleanly from bridge across pickups & fretboard to nut
    let bridge_x = 5.4;
    let nut_x = 26.2;
    for (idx, (by_off, ny_off)) in [
        (-0.78_f32, -0.48_f32),
        (-0.26, -0.16),
        (0.26, 0.16),
        (0.78, 0.48),
    ]
    .iter()
    .enumerate()
    {
        let vib = (beat * 4.2 + idx as f32 * 1.1).sin() * 0.18;
        let p0 = (bridge_x, 21.2 + *by_off);
        let p2 = (nut_x, 20.7 + *ny_off);
        let mid_x = 9.0;
        let t = (mid_x - bridge_x) / (nut_x - bridge_x);
        let p1 = (mid_x, lerp(p0.1, p2.1, t) + vib);
        c.stroke_quad_bezier(p0, p1, p2, 0.28, silver);
    }

    // Right-handed playing posture: right arm curves over upper bout to strum, left arm reaches down to fret neck
    let fret_x = 21.2 + (beat * 0.5).sin() * 1.1;
    let strum_y = 21.2 + (beat * 2.0).sin() * 1.05;
    draw_outlined_limb(
        c,
        (20.6, 18.0),
        (21.4, 19.8),
        (fret_x, 21.5),
        2.3,
        coat,
    );
    draw_outlined_limb(
        c,
        (10.6, 18.0),
        (9.4, 19.4),
        (8.9, strum_y),
        2.3,
        coat,
    );
    c.fill_circle(20.6, 18.0, 1.25, coat.body);
    c.fill_circle(10.6, 18.0, 1.25, coat.body);
    c.fill_ellipse(fret_x, 21.5, 1.55, 1.3, coat.ink);
    c.fill_ellipse(fret_x, 21.5, 0.98, 0.78, coat.body);
    c.fill_ellipse(8.9, strum_y, 1.65, 1.35, coat.ink);
    c.fill_ellipse(8.9, strum_y, 1.05, 0.82, coat.body);
    c.fill_ellipse(8.9, strum_y + 0.18, 0.48, 0.34, coat.blush);
}

fn draw_mochi_dj(c: &mut Canvas, coat: CatCoat, beat: f32) {
    // Console table
    c.fill_rounded_rect(1.4, 21.8, 29.2, 7.2, 1.6, coat.ink);
    c.fill_rounded_rect(2.2, 22.5, 27.6, 5.8, 1.1, (108, 86, 74));
    c.fill_rounded_rect(2.2, 22.5, 27.6, 2.4, 0.8, (176, 168, 160));

    // Dual spinning vinyl platters
    for (idx, vx) in [7.2_f32, 24.8_f32].iter().enumerate() {
        c.fill_ellipse(*vx, 22.4, 3.8, 1.6, (28, 28, 34));
        c.fill_ellipse(*vx, 22.4, 1.3, 0.6, (255, 92, 122));
        let angle = beat * 2.4 + if idx == 0 { 0.0 } else { PI };
        let glint_x = *vx + angle.cos() * 2.1;
        let glint_y = 22.4 + angle.sin() * 0.7;
        c.fill_circle(glint_x, glint_y, 0.45, (240, 246, 255));
    }

    // Glowing EQ mixer meters + smoothly sliding crossfader
    c.fill_rounded_rect(13.0, 22.6, 6.0, 2.0, 0.4, (44, 48, 62));
    let m_h = if beat.sin() >= 0.0 { (111, 158, 255) } else { (255, 225, 105) };
    c.fill_circle(14.2, 23.6, 0.55, (255, 92, 122));
    c.fill_circle(16.0, 23.6, 0.55, m_h);
    c.fill_circle(17.8, 23.6, 0.55, (111, 158, 255));
    let cf_x = 16.0 + (beat * 0.8).sin() * 1.8;
    c.fill_rounded_rect(cf_x - 0.7, 26.0, 1.4, 1.1, 0.3, (250, 248, 244));

    // Cat paws smoothly scratching left vinyl & sliding mixer
    let lx = 7.4 + (beat * 1.6).cos() * 1.4;
    let ly = 21.2 + (beat * 1.6).sin() * 0.5;
    let rx = 20.6 + (beat * 0.8).sin() * 4.0;
    let ry = 21.3 + (beat * 1.6).cos() * 0.4;
    for (px, py) in [(lx, ly), (rx, ry)] {
        c.fill_ellipse(px, py, 1.8, 1.4, coat.ink);
        c.fill_ellipse(px, py, 1.15, 0.85, coat.body);
        c.fill_ellipse(px, py + 0.15, 0.55, 0.35, coat.blush);
    }
}

fn draw_mochi_synth(c: &mut Canvas, coat: CatCoat, beat: f32) {
    // Stand legs
    c.stroke_segment((5.5, 27.5), (5.5, 30.2), 1.4, coat.ink);
    c.stroke_segment((26.5, 27.5), (26.5, 30.2), 1.4, coat.ink);
    // Synth body
    c.fill_rounded_rect(1.6, 21.4, 28.8, 6.6, 1.3, coat.ink);
    c.fill_rounded_rect(2.4, 22.0, 27.2, 5.4, 0.9, (64, 58, 66));

    // White keybed + 2-3 black keys on TOP (closest to the cat's body)
    c.fill_rounded_rect(3.2, 22.3, 25.6, 2.9, 0.5, (252, 250, 246));
    for bx in [4.9_f32, 6.9, 10.2, 12.1, 14.0, 17.5, 19.4, 22.6, 24.5, 26.4] {
        c.fill_rounded_rect(bx, 23.5, 1.1, 1.7, 0.2, coat.ink);
    }

    // Glowing blue LCD + LED knobs on BOTTOM (away from the cat's body)
    c.fill_rounded_rect(13.2, 25.7, 5.6, 1.3, 0.4, (111, 158, 255));
    let pulse = beat.sin() >= 0.0;
    c.fill_circle(5.0, 26.35, 0.55, if pulse { (255, 92, 122) } else { (255, 225, 105) });
    c.fill_circle(27.0, 26.35, 0.55, if pulse { (255, 225, 105) } else { (111, 158, 255) });

    // Smooth alternating bouncy paws playing the upper keys
    let s1 = beat.sin();
    let ly = 22.6 + s1 * 1.1;
    let ry = 22.6 - s1 * 1.1;
    let lx = 9.8 + (beat * 0.5).sin() * 1.5;
    let rx = 22.2 + (beat * 0.5).cos() * 1.5;
    for (px, py) in [(lx, ly), (rx, ry)] {
        c.fill_ellipse(px, py, 1.8, 1.4, coat.ink);
        c.fill_ellipse(px, py, 1.15, 0.85, coat.body);
        c.fill_ellipse(px, py + 0.15, 0.55, 0.35, coat.blush);
    }
}

fn draw_mochi_drum_kit(c: &mut Canvas, coat: CatCoat, beat: f32) {
    // Chrome cymbal stands
    c.stroke_segment((4.2, 19.0), (4.2, 30.0), 1.3, coat.ink);
    c.stroke_segment((4.2, 19.0), (4.2, 30.0), 0.6, (215, 215, 224));
    c.stroke_segment((27.8, 19.0), (27.8, 30.0), 1.3, coat.ink);
    c.stroke_segment((27.8, 19.0), (27.8, 30.0), 0.6, (215, 215, 224));

    // Shining gold cymbals
    let l_hit = (beat.sin() * 0.5 + 0.5).clamp(0.0, 1.0);
    let r_hit = ((-beat.sin()) * 0.5 + 0.5).clamp(0.0, 1.0);
    for (cx, flash) in [(4.2_f32, l_hit > 0.7), (27.8_f32, r_hit > 0.7)] {
        c.fill_ellipse(cx, 18.6, 3.6, 1.15, coat.ink);
        c.fill_ellipse(cx, 18.6, 2.8, 0.65, if flash { (255, 244, 168) } else { (255, 210, 74) });
    }

    // Flanking snare & floor tom
    for sx in [7.8_f32, 24.2_f32] {
        c.fill_rounded_rect(sx - 2.6, 22.0, 5.2, 4.0, 1.0, coat.ink);
        c.fill_rounded_rect(sx - 1.9, 22.7, 3.8, 2.6, 0.6, (255, 92, 122));
        c.fill_ellipse(sx, 22.5, 2.2, 0.85, (248, 246, 242));
    }

    // Centerpiece round red & white Kick / Bass drum
    c.fill_circle(16.0, 26.2, 4.4, coat.ink);
    c.fill_circle(16.0, 26.2, 3.6, (255, 92, 122));
    c.fill_circle(16.0, 26.2, 2.5, (250, 248, 244));

    // Smooth sinusoidal drumstick swings
    let l_u = beat.sin() * 0.5 + 0.5;
    let r_u = 1.0 - l_u;
    let l_tip = (lerp(8.2, 4.6, l_u), lerp(22.2, 18.6, l_u));
    let r_tip = (lerp(23.6, 27.4, r_u), lerp(22.2, 18.6, r_u));
    c.stroke_segment((11.2, 21.0 - l_u * 0.6), l_tip, 1.1, coat.ink);
    c.stroke_segment((11.2, 21.0 - l_u * 0.6), l_tip, 0.55, (219, 186, 138));
    c.stroke_segment((20.8, 21.0 - r_u * 0.6), r_tip, 1.1, coat.ink);
    c.stroke_segment((20.8, 21.0 - r_u * 0.6), r_tip, 0.55, (219, 186, 138));
    for (px, py) in [(11.2_f32, 21.2 - l_u * 0.5), (20.8_f32, 21.2 - r_u * 0.5)] {
        c.fill_ellipse(px, py, 1.6, 1.3, coat.ink);
        c.fill_ellipse(px, py, 1.0, 0.8, coat.body);
    }
}

pub fn draw_mochi_heart(
    buf: &mut [u8],
    bw: usize,
    bh: usize,
    x: f32,
    y: f32,
    s: f32,
) {
    let mut c = Canvas::new(buf, bw, bh, x, y, s, false, 10.0);
    let ink = (24, 20, 22);
    let fill = (255, 92, 122);
    for (cx, cy, r) in [(3.0_f32, 3.0, 2.3), (6.4, 3.0, 2.3)] {
        c.fill_circle(cx, cy, r + 0.6, ink);
    }
    c.fill_triangle((0.5, 3.4), (8.9, 3.4), (4.7, 8.2), ink);
    c.fill_circle(3.0, 3.0, 2.0, fill);
    c.fill_circle(6.4, 3.0, 2.0, fill);
    c.fill_triangle((1.1, 3.4), (8.3, 3.4), (4.7, 7.6), fill);
    c.fill_circle(2.5, 2.4, 0.65, (255, 198, 210));
}

pub fn draw_mochi_zzz(
    buf: &mut [u8],
    bw: usize,
    bh: usize,
    x: f32,
    y: f32,
    s: f32,
) {
    let mut c = Canvas::new(buf, bw, bh, x, y, s, false, 12.0);
    let ink = (24, 26, 36);
    let blue = (111, 158, 255);
    for (ox, oy, w, lw) in [(0.0_f32, 4.0, 4.0, 1.3), (5.5, 0.5, 5.2, 1.6)] {
        let pts = [(ox, oy), (ox + w, oy), (ox, oy + w), (ox + w, oy + w)];
        c.stroke_polyline(&pts, lw + 0.8, ink);
        c.stroke_polyline(&pts, lw, blue);
    }
}

pub fn draw_mochi_dizzy_stars(
    buf: &mut [u8],
    bw: usize,
    bh: usize,
    cx: f32,
    y: f32,
    s: f32,
    t: f32,
) {
    let mut c = Canvas::new(buf, bw, bh, 0.0, 0.0, s, false, 32.0);
    let angle = t * 4.5;
    let ink = (28, 22, 20);
    let gold = (255, 225, 92);
    let cream = (255, 250, 220);

    // Dotted orbit ring above the head
    for step in 0..8 {
        let a = angle * 0.5 + (step as f32) * (PI * 0.25);
        let ox = cx + a.cos() * 7.8;
        let oy = y + a.sin() * 2.1;
        c.fill_circle(ox, oy, 0.35, ink);
    }

    // Three 4-point sparkling cartoon dizzy stars orbiting smoothly
    for idx in 0..3 {
        let off = (idx as f32) * (2.0 * PI / 3.0);
        let sx = cx + (angle + off).cos() * 8.2;
        let sy = y + (angle + off).sin() * 2.2;
        let r = 1.65 + (t * 6.0 + off).sin() * 0.22;
        c.stroke_segment((sx - r, sy), (sx + r, sy), 1.05, ink);
        c.stroke_segment((sx, sy - r), (sx, sy + r), 1.05, ink);
        c.stroke_segment((sx - r * 0.85, sy), (sx + r * 0.85, sy), 0.58, gold);
        c.stroke_segment((sx, sy - r * 0.85), (sx, sy + r * 0.85), 0.58, gold);
        c.fill_circle(sx, sy, 0.85, gold);
        c.fill_circle(sx, sy, 0.4, cream);
    }
}

pub fn draw_mochi_med_cross(
    buf: &mut [u8],
    bw: usize,
    bh: usize,
    x: f32,
    y: f32,
    s: f32,
) {
    let mut c = Canvas::new(buf, bw, bh, x, y, s, false, 8.0);
    let ink = (24, 20, 22);
    let red = (255, 86, 114);
    c.fill_rounded_rect(2.0, 0.0, 3.6, 7.6, 0.8, ink);
    c.fill_rounded_rect(0.0, 2.0, 7.6, 3.6, 0.8, ink);
    c.fill_rounded_rect(2.6, 0.6, 2.4, 6.4, 0.5, red);
    c.fill_rounded_rect(0.6, 2.6, 6.4, 2.4, 0.5, red);
}

pub fn draw_mochi_notes(
    buf: &mut [u8],
    bw: usize,
    bh: usize,
    lx: f32,
    rx: f32,
    y1: f32,
    y2: f32,
    s: f32,
) {
    let mut c = Canvas::new(buf, bw, bh, 0.0, 0.0, s, false, 32.0);
    let ink = (24, 20, 22);
    // Left eighth note (blue)
    let blue = (111, 158, 255);
    c.stroke_polyline(&[(lx + 2.5, y1 + 5.0), (lx + 2.5, y1 + 0.6), (lx + 5.0, y1 + 1.4)], 1.6, ink);
    c.stroke_polyline(&[(lx + 2.5, y1 + 5.0), (lx + 2.5, y1 + 0.6), (lx + 5.0, y1 + 1.4)], 0.85, blue);
    c.fill_ellipse(lx + 1.6, y1 + 5.2, 1.7, 1.3, ink);
    c.fill_ellipse(lx + 1.6, y1 + 5.2, 1.05, 0.75, blue);

    // Right double note (gold)
    let gold = (255, 225, 105);
    let beam = [
        (rx + 2.2, y2 + 5.0),
        (rx + 2.2, y2 + 0.8),
        (rx + 6.4, y2 + 0.4),
        (rx + 6.4, y2 + 4.6),
    ];
    c.stroke_polyline(&beam, 1.6, ink);
    c.stroke_polyline(&beam, 0.85, gold);
    for (hx, hy) in [(rx + 1.4, y2 + 5.2), (rx + 5.6, y2 + 4.8)] {
        c.fill_ellipse(hx, hy, 1.6, 1.2, ink);
        c.fill_ellipse(hx, hy, 1.0, 0.7, gold);
    }
}

/// Export a crisp 64x64 RGBA icon for Start Menu, tray icon, and About dialog.
pub fn render_mochi_icon_rgba(cat_id: &str) -> Vec<u8> {
    let w = 64usize;
    let h = 64usize;
    let mut bgra = vec![0u8; w * h * 4];
    draw_mochi_pet(
        &mut bgra,
        w,
        h,
        2,
        0,
        cat_id,
        PetPose::Sit {
            t: 0.0,
            squish: 0.0,
            blink: false,
            happy: false,
        },
        false,
    );

    // Convert premultiplied BGRA -> straight RGBA for PNG/ksni icons
    let mut rgba = vec![0u8; w * h * 4];
    for i in 0..(w * h) {
        let a = bgra[i * 4 + 3];
        if a == 0 {
            continue;
        }
        let af = a as f32 / 255.0;
        rgba[i * 4] = (bgra[i * 4 + 2] as f32 / af).min(255.0) as u8;
        rgba[i * 4 + 1] = (bgra[i * 4 + 1] as f32 / af).min(255.0) as u8;
        rgba[i * 4 + 2] = (bgra[i * 4] as f32 / af).min(255.0) as u8;
        rgba[i * 4 + 3] = a;
    }
    rgba
}

/// Convert RGBA -> ksni ARGB32 byte order `[a, r, g, b]`.
pub fn render_mochi_tray_argb(cat_id: &str) -> Vec<u8> {
    let rgba = render_mochi_icon_rgba(cat_id);
    let mut argb = vec![0u8; rgba.len()];
    for i in 0..(rgba.len() / 4) {
        argb[i * 4] = rgba[i * 4 + 3];
        argb[i * 4 + 1] = rgba[i * 4];
        argb[i * 4 + 2] = rgba[i * 4 + 1];
        argb[i * 4 + 3] = rgba[i * 4 + 2];
    }
    argb
}

/// Render a 4x4 multi-pose contact sheet PNG onto a bright `#FFFBF5` canvas for inspection.
pub fn export_preview_sheet(path: &std::path::Path) -> std::io::Result<()> {
    let cols = 4usize;
    let rows = 4usize;
    let cell_w = 160usize;
    let cell_h = 160usize;
    let w = cols * cell_w;
    let h = rows * cell_h;
    let mut canvas = vec![0u8; w * h * 4];
    for px in canvas.chunks_exact_mut(4) {
        px[0] = 220;
        px[1] = 214;
        px[2] = 210;
        px[3] = 255;
    }

    let cases: [(&str, Option<(HeadExpr, f32, f32, bool)>, Option<PetPose>); 16] = [
        (
            "white_calico",
            None,
            Some(PetPose::Sit {
                t: 0.4,
                squish: 0.0,
                blink: false,
                happy: false,
            }),
        ),
        ("white_calico", Some((HeadExpr::Sparkle, 1.0, 0.0, false)), None),
        ("black_calico", Some((HeadExpr::Happy, 0.8, 0.8, true)), None),
        ("orange_white", None, Some(PetPose::Walk { phase: 0.9, speed: 1.0 })),
        ("black_white", None, Some(PetPose::Jump { progress: 0.45 })),
        ("white_gray", None, Some(PetPose::BedRest { t: 0.5 })),
        (
            "white_calico",
            None,
            Some(PetPose::WatchPopcorn { cycle: 0.38, t: 1.1 }),
        ),
        (
            "white_calico",
            None,
            Some(PetPose::WatchPopcorn { cycle: 0.68, t: 2.0 }),
        ),
        ("white_calico", None, Some(PetPose::SingDance { beat: 0.9 })),
        ("white_calico", None, Some(PetPose::SingGuitar(0, 1.1))),
        ("orange_white", None, Some(PetPose::SingGuitar(1, 1.1))),
        ("white_gray", None, Some(PetPose::SingGuitar(2, 1.1))),
        ("white_calico", None, Some(PetPose::Fight { t: 0.25 })),
        ("black_white", None, Some(PetPose::Injured { t: 0.7 })),
        ("orange_white", None, Some(PetPose::SingSynth(1.0))),
        ("white_gray", None, Some(PetPose::SingDrum(1.0))),
    ];

    for (idx, (cid, kb, pet)) in cases.iter().enumerate() {
        let cw = if kb.is_some() { 160 } else { 128 };
        let ch = 128usize;
        let mut cell = vec![0u8; cw * ch * 4];
        if let Some((expr, lt, rt, hp)) = kb {
            draw_mochi_keyboard_cat(&mut cell, cw, ch, 4, 8, cid, *expr, 0.5, *lt, *rt, *hp);
        } else if let Some(pose) = pet {
            draw_mochi_pet(&mut cell, cw, ch, 4, 8, cid, *pose, false);
            if matches!(pose, PetPose::Injured { .. }) {
                draw_mochi_dizzy_stars(&mut cell, cw, ch, 16.0, 4.2, 4.0, 0.7);
            }
        }
        let ox = (idx % cols) * cell_w + (cell_w - cw) / 2;
        let oy = (idx / cols) * cell_h + (cell_h - ch) / 2;
        for y in 0..ch {
            for x in 0..cw {
                let src = (y * cw + x) * 4;
                let a = cell[src + 3] as u32;
                if a == 0 {
                    continue;
                }
                let dst = ((oy + y) * w + (ox + x)) * 4;
                let inv = 255 - a;
                canvas[dst] = ((cell[src] as u32 + canvas[dst] as u32 * inv / 255).min(255)) as u8;
                canvas[dst + 1] = ((cell[src + 1] as u32 + canvas[dst + 1] as u32 * inv / 255).min(255)) as u8;
                canvas[dst + 2] = ((cell[src + 2] as u32 + canvas[dst + 2] as u32 * inv / 255).min(255)) as u8;
                canvas[dst + 3] = 255;
            }
        }
    }

    let mut rgba = vec![0u8; w * h * 4];
    for i in 0..(w * h) {
        rgba[i * 4] = canvas[i * 4 + 2];
        rgba[i * 4 + 1] = canvas[i * 4 + 1];
        rgba[i * 4 + 2] = canvas[i * 4];
        rgba[i * 4 + 3] = 255;
    }
    crate::png_icon::write_rgba_png(path, w as u32, h as u32, &rgba)
}

fn save_bgra_png(path: &std::path::Path, w: usize, h: usize, bgra: &[u8]) -> std::io::Result<()> {
    let mut rgba = vec![0u8; w * h * 4];
    for i in 0..(w * h) {
        let b = bgra[i * 4] as u32;
        let g = bgra[i * 4 + 1] as u32;
        let r = bgra[i * 4 + 2] as u32;
        let a = bgra[i * 4 + 3] as u32;
        if a > 0 {
            rgba[i * 4] = ((r * 255 + a / 2) / a).min(255) as u8;
            rgba[i * 4 + 1] = ((g * 255 + a / 2) / a).min(255) as u8;
            rgba[i * 4 + 2] = ((b * 255 + a / 2) / a).min(255) as u8;
            rgba[i * 4 + 3] = a as u8;
        }
    }
    crate::png_icon::write_rgba_png(path, w as u32, h as u32, &rgba)
}

/// Export full sprite-frame animations for all cat coats to a directory for the KDE lockscreen plugin.
pub fn export_lockscreen_assets(out_dir: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(out_dir)?;
    let scale: u16 = 4;
    let overlay_reserve: usize = 24;
    let pet_w: usize = 32 * scale as usize;
    let kb_w: usize = 40 * scale as usize;
    let h: usize = 32 * scale as usize + overlay_reserve;

    let save_pet = |dir: &std::path::Path, name: &str, cid: &str, pose: PetPose, extra: Option<u8>, t: f32| -> std::io::Result<()> {
        let mut buf = vec![0u8; pet_w * h * 4];
        draw_mochi_pet(&mut buf, pet_w, h, scale, overlay_reserve, cid, pose, false);
        match extra {
            Some(1) => {
                draw_mochi_dizzy_stars(
                    &mut buf,
                    pet_w,
                    h,
                    16.0,
                    (overlay_reserve as f32 / scale as f32) + 2.2,
                    scale as f32,
                    t,
                );
            }
            Some(2) => {
                let cross_y = 6.0 + (t * 3.5).sin() * 2.5;
                draw_mochi_med_cross(&mut buf, pet_w, h, (20 * scale) as f32, cross_y, (scale as f32 - 1.0).max(1.5));
            }
            _ => {}
        }
        save_bgra_png(&dir.join(format!("{name}.png")), pet_w, h, &buf)
    };

    for &(cid, _) in CAT_MODELS {
        let dir = out_dir.join(cid);
        std::fs::create_dir_all(&dir)?;

        // Idle Sit (breathing + blink + happy)
        for i in 0..4usize {
            let t = i as f32 * (PI * 2.0 / 4.0) / 2.6;
            save_pet(&dir, &format!("sit_{i}"), cid, PetPose::Sit { t, squish: 0.0, blink: false, happy: false }, None, t)?;
        }
        save_pet(&dir, "sit_blink", cid, PetPose::Sit { t: 0.3, squish: 0.0, blink: true, happy: false }, None, 0.3)?;
        save_pet(&dir, "sit_happy", cid, PetPose::Sit { t: 0.3, squish: 0.0, blink: false, happy: true }, None, 0.3)?;

        // Typing Keyboard Cat (Sparkle face, alternating paw taps)
        let kb_taps: [(f32, f32); 4] = [(0.9, 0.0), (0.0, 0.9), (0.7, 0.6), (0.0, 0.0)];
        for (i, &(lt, rt)) in kb_taps.iter().enumerate() {
            let mut buf = vec![0u8; kb_w * h * 4];
            draw_mochi_keyboard_cat(&mut buf, kb_w, h, scale, overlay_reserve, cid, HeadExpr::Sparkle, i as f32 * 0.45, lt, rt, false);
            save_bgra_png(&dir.join(format!("kb_{i}.png")), kb_w, h, &buf)?;
        }

        // Walk cycle (6 smooth frames)
        for i in 0..6usize {
            let phase = i as f32 * (PI * 2.0 / 6.0);
            save_pet(&dir, &format!("walk_{i}"), cid, PetPose::Walk { phase, speed: 1.0 }, None, phase)?;
        }

        // Jump arc (3 frames)
        for (i, &progress) in [0.15_f32, 0.5, 0.85].iter().enumerate() {
            save_pet(&dir, &format!("jump_{i}"), cid, PetPose::Jump { progress }, None, progress)?;
        }

        // Sleep cycle (4 frames)
        for i in 0..4usize {
            let t = i as f32 * (PI * 2.0 / 4.0) / 2.0;
            save_pet(&dir, &format!("sleep_{i}"), cid, PetPose::Sleep { t }, None, t)?;
        }

        // Video Popcorn cycle (6 frames covering reach, lift, munch, happy chew)
        for (i, &cycle) in [0.08_f32, 0.25, 0.42, 0.58, 0.72, 0.88].iter().enumerate() {
            save_pet(&dir, &format!("popcorn_{i}"), cid, PetPose::WatchPopcorn { cycle, t: i as f32 * 0.45 }, None, cycle)?;
        }

        // Music Dance cycle (4 frames)
        for i in 0..4usize {
            let beat = i as f32 * (PI * 2.0 / 4.0);
            save_pet(&dir, &format!("dance_{i}"), cid, PetPose::SingDance { beat }, None, beat)?;
        }

        // Music Guitars: 0=Gibson Les Paul, 1=Telecaster, 2=Stratocaster
        for model in 0u8..3 {
            for i in 0..4usize {
                let beat = i as f32 * (PI * 2.0 / 4.0);
                save_pet(&dir, &format!("guitar{model}_{i}"), cid, PetPose::SingGuitar(model, beat), None, beat)?;
            }
        }

        // Music DJ, Synth, Drum
        for i in 0..4usize {
            let beat = i as f32 * (PI * 2.0 / 4.0);
            save_pet(&dir, &format!("dj_{i}"), cid, PetPose::SingDj(beat), None, beat)?;
            save_pet(&dir, &format!("synth_{i}"), cid, PetPose::SingSynth(beat), None, beat)?;
            save_pet(&dir, &format!("drum_{i}"), cid, PetPose::SingDrum(beat), None, beat)?;
        }

        // Fight cloud with emerging cat head/tail/paws (6 frames)
        for i in 0..6usize {
            let t = i as f32 * 0.16;
            save_pet(&dir, &format!("fight_{i}"), cid, PetPose::Fight { t }, None, t)?;
        }

        // Injured dizzy @_@ counter-rotating eyes + orbiting stars (8 smooth frames)
        for i in 0..8usize {
            let t = i as f32 * ((PI * 2.0 / 4.5) / 8.0);
            save_pet(&dir, &format!("injured_{i}"), cid, PetPose::Injured { t }, Some(1), t)?;
        }

        // BedRest with floating medical cross (4 frames)
        for i in 0..4usize {
            let t = i as f32 * (PI * 2.0 / 4.0) / 3.5;
            save_pet(&dir, &format!("bed_{i}"), cid, PetPose::BedRest { t }, Some(2), t)?;
        }
    }

    // Shared overlay icons
    let mut heart = vec![0u8; 32 * 32 * 4];
    draw_mochi_heart(&mut heart, 32, 32, 2.0, 2.0, 2.8);
    save_bgra_png(&out_dir.join("heart.png"), 32, 32, &heart)?;

    let mut zzz = vec![0u8; 48 * 40 * 4];
    draw_mochi_zzz(&mut zzz, 48, 40, 2.0, 2.0, 3.2);
    save_bgra_png(&out_dir.join("zzz.png"), 48, 40, &zzz)?;

    let mut note = vec![0u8; 48 * 40 * 4];
    draw_mochi_notes(&mut note, 48, 40, 1.0, 10.0, 2.0, 4.0, 2.6);
    save_bgra_png(&out_dir.join("note.png"), 48, 40, &note)?;

    Ok(())
}

/// Export an opaque PNG lockscreen wallpaper with the requested cats arranged along the bottom row.
/// Ideal for Hyprland (`hyprlock`), Sway (`swaylock`), GNOME, or any static lockscreen background.
pub fn export_lockscreen_wallpaper(
    path: &std::path::Path,
    width: usize,
    height: usize,
    bg_rgb: (u8, u8, u8),
    cat_ids: &[String],
    scale: u16,
) -> std::io::Result<()> {
    let w = width.clamp(320, 7680);
    let h = height.clamp(240, 4320);
    let s = scale.clamp(2, 6);
    let cats: Vec<&str> = if cat_ids.is_empty() {
        vec![DEFAULT_CAT_ID]
    } else {
        cat_ids.iter().map(|c| c.as_str()).collect()
    };

    let mut bgra = vec![0u8; w * h * 4];
    // Smooth subtle vertical gradient around bg_rgb with a soft ambient spotlight
    let cx = w as f32 * 0.5;
    let cy = h as f32 * 0.35;
    let max_dist = ((w as f32 * 0.65).powi(2) + (h as f32 * 0.65).powi(2)).sqrt();
    for y in 0..h {
        let vy = y as f32 / (h.max(1) as f32);
        let shade = 1.12 - vy * 0.28;
        let dy = y as f32 - cy;
        for x in 0..w {
            let dx = x as f32 - cx;
            let glow = (1.0 - ((dx * dx + dy * dy).sqrt() / max_dist)).max(0.0) * 18.0;
            let r = ((bg_rgb.0 as f32) * shade + glow).clamp(0.0, 255.0) as u8;
            let g = ((bg_rgb.1 as f32) * shade + glow).clamp(0.0, 255.0) as u8;
            let b = ((bg_rgb.2 as f32) * shade + glow).clamp(0.0, 255.0) as u8;
            let idx = (y * w + x) * 4;
            bgra[idx] = b;
            bgra[idx + 1] = g;
            bgra[idx + 2] = r;
            bgra[idx + 3] = 255;
        }
    }

    // Subtle floor horizon band near bottom
    let overlay_reserve = 24usize;
    let sprite_h = 32 * s as usize + overlay_reserve;
    let floor_y = h.saturating_sub(sprite_h + (s as usize * 10).max(28));
    let band_y = (floor_y + sprite_h - (s as usize * 4)).min(h);
    for y in band_y..h {
        for x in 0..w {
            let idx = (y * w + x) * 4;
            bgra[idx] = ((bgra[idx] as u16 * 84) / 100) as u8;
            bgra[idx + 1] = ((bgra[idx + 1] as u16 * 84) / 100) as u8;
            bgra[idx + 2] = ((bgra[idx + 2] as u16 * 84) / 100) as u8;
        }
    }

    let count = cats.len();
    let max_sprite_w = 40 * s as usize;
    let step = (max_sprite_w * 92) / 100;
    let total_w = if count <= 1 {
        max_sprite_w
    } else {
        (count - 1) * step + max_sprite_w
    };
    let start_x = w.saturating_sub(total_w) / 2;

    for (i, cid) in cats.iter().enumerate() {
        let is_kb = i % 5 == 0;
        let sw = if is_kb { 40 * s as usize } else { 32 * s as usize };
        let mut cell = vec![0u8; sw * sprite_h * 4];
        match i % 6 {
            0 => draw_mochi_keyboard_cat(&mut cell, sw, sprite_h, s, overlay_reserve, cid, HeadExpr::Sparkle, 0.4, 0.85, 0.0, false),
            1 => {
                draw_mochi_pet(&mut cell, sw, sprite_h, s, overlay_reserve, cid, PetPose::SingGuitar(0, 1.1), false);
                draw_mochi_notes(&mut cell, sw, sprite_h, 2.0, 22.0, 1.5, 0.5, s as f32 * 0.85);
            }
            2 => draw_mochi_pet(&mut cell, sw, sprite_h, s, overlay_reserve, cid, PetPose::WatchPopcorn { cycle: 0.35, t: 1.0 }, false),
            3 => {
                draw_mochi_pet(&mut cell, sw, sprite_h, s, overlay_reserve, cid, PetPose::SingDance { beat: 0.9 }, false);
                draw_mochi_notes(&mut cell, sw, sprite_h, 2.0, 22.0, 0.8, 2.0, s as f32 * 0.85);
            }
            4 => draw_mochi_pet(&mut cell, sw, sprite_h, s, overlay_reserve, cid, PetPose::SingGuitar(1, 1.1), false),
            _ => draw_mochi_pet(&mut cell, sw, sprite_h, s, overlay_reserve, cid, PetPose::Sit { t: 0.4, squish: 0.0, blink: false, happy: false }, false),
        }

        let ox = (start_x + i * step + (max_sprite_w - sw) / 2).min(w.saturating_sub(sw));
        for y in 0..sprite_h {
            let dy = floor_y + y;
            if dy >= h {
                break;
            }
            for x in 0..sw {
                let dx = ox + x;
                if dx >= w {
                    break;
                }
                let src = (y * sw + x) * 4;
                let a = cell[src + 3] as u32;
                if a == 0 {
                    continue;
                }
                let dst = (dy * w + dx) * 4;
                let inv = 255 - a;
                bgra[dst] = (cell[src] as u32 + bgra[dst] as u32 * inv / 255).min(255) as u8;
                bgra[dst + 1] = (cell[src + 1] as u32 + bgra[dst + 1] as u32 * inv / 255).min(255) as u8;
                bgra[dst + 2] = (cell[src + 2] as u32 + bgra[dst + 2] as u32 * inv / 255).min(255) as u8;
                bgra[dst + 3] = 255;
            }
        }
    }

    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    save_bgra_png(path, w, h, &bgra)
}
