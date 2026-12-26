//! Reproductor nativo de animaciones Lottie (`.json`) sobre GPU en GPUI.
//!
//! Parsea archivos Lottie estándar (composiciones, pre-comps `ty:0`, shape layers `ty:4`,
//! paths Bézier `sh`, elipses `el`, rectángulos `rc`, polystars `sr`, trim paths `tm`,
//! rellenos `fl`, trazos `st`, transforms 2D y keyframes con easing cúbico Bézier)
//! y los dibuja directamente con `gpui::PathBuilder` + `window.paint_path` a >120 FPS
//! dentro de una `Entity<LottiePlayer>` aislada (cero re-render del resto de la app).

use gpui_kit::*;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

// ─── Modelo Lottie en memoria ────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct LottieAnimation {
    pub width: f32,
    pub height: f32,
    pub fps: f32,
    pub in_point: f32,
    pub out_point: f32,
    pub layers: Vec<Layer>,
    pub precomps: HashMap<String, Vec<Layer>>,
}

#[derive(Debug, Clone)]
pub enum LayerKind {
    Precomp { ref_id: String },
    Shape { shapes: Vec<ShapeItem> },
}

#[derive(Debug, Clone)]
pub struct Layer {
    pub in_point: f32,
    pub out_point: f32,
    pub start_time: f32,
    pub stretch: f32,
    pub transform: Transform2D,
    pub kind: LayerKind,
}

#[derive(Debug, Clone)]
pub struct Transform2D {
    pub anchor: AnimProp,
    pub position: AnimProp,
    pub scale: AnimProp,
    pub rotation: AnimProp,
    pub opacity: AnimProp,
}

#[derive(Debug, Clone)]
pub enum ShapeItem {
    Group {
        items: Vec<ShapeItem>,
        transform: Transform2D,
    },
    Path {
        shape: BezierShape,
    },
    Ellipse {
        position: AnimProp,
        size: AnimProp,
    },
    Rect {
        position: AnimProp,
        size: AnimProp,
        roundness: AnimProp,
    },
    PolyStar {
        star_type: i64, // 1 = star, 2 = polygon
        points: AnimProp,
        position: AnimProp,
        rotation: AnimProp,
        outer_radius: AnimProp,
        inner_radius: AnimProp,
    },
    Trim {
        start: AnimProp,
        end: AnimProp,
        offset: AnimProp,
    },
    Fill {
        color: AnimProp,
        opacity: AnimProp,
        fill_rule: i64,
    },
    Stroke {
        color: AnimProp,
        opacity: AnimProp,
        width: AnimProp,
        line_cap: i64,
        line_join: i64,
        miter_limit: f32,
    },
}

#[derive(Debug, Clone)]
pub struct BezierShape {
    pub closed: bool,
    pub vertices: Vec<[f32; 2]>,
    pub in_tangents: Vec<[f32; 2]>,
    pub out_tangents: Vec<[f32; 2]>,
}

#[derive(Debug, Clone)]
pub enum AnimProp {
    Static(Vec<f32>),
    Keyframed(Vec<Keyframe>),
}

#[derive(Debug, Clone)]
pub struct Keyframe {
    pub t: f32,
    pub s: Vec<f32>,
    pub e: Option<Vec<f32>>,
    pub ox: Vec<f32>,
    pub oy: Vec<f32>,
    pub ix: Vec<f32>,
    pub iy: Vec<f32>,
    pub hold: bool,
}

// ─── Parser JSON ─────────────────────────────────────────────────────────────

impl LottieAnimation {
    pub fn from_json(src: &str) -> Result<Self, String> {
        let root: Value =
            serde_json::from_str(src).map_err(|e| format!("JSON Lottie inválido: {e}"))?;

        let width = root.get("w").and_then(Value::as_f64).unwrap_or(512.0) as f32;
        let height = root.get("h").and_then(Value::as_f64).unwrap_or(512.0) as f32;
        let fps = root.get("fr").and_then(Value::as_f64).unwrap_or(30.0) as f32;
        let in_point = root.get("ip").and_then(Value::as_f64).unwrap_or(0.0) as f32;
        let out_point = root.get("op").and_then(Value::as_f64).unwrap_or(60.0) as f32;

        let mut precomps = HashMap::new();
        if let Some(assets) = root.get("assets").and_then(Value::as_array) {
            for asset in assets {
                if let (Some(id), Some(layers_val)) = (
                    asset.get("id").and_then(Value::as_str),
                    asset.get("layers").and_then(Value::as_array),
                ) {
                    let parsed: Vec<Layer> = layers_val.iter().filter_map(parse_layer).collect();
                    precomps.insert(id.to_string(), parsed);
                }
            }
        }

        let layers = root
            .get("layers")
            .and_then(Value::as_array)
            .map(|arr| arr.iter().filter_map(parse_layer).collect())
            .unwrap_or_default();

        Ok(Self {
            width,
            height,
            fps: fps.max(1.0),
            in_point,
            out_point: out_point.max(in_point + 1.0),
            layers,
            precomps,
        })
    }
}

fn parse_layer(v: &Value) -> Option<Layer> {
    if v.get("hd").and_then(Value::as_bool).unwrap_or(false) {
        return None;
    }
    let ty = v.get("ty").and_then(Value::as_i64)?;
    let in_point = v.get("ip").and_then(Value::as_f64).unwrap_or(0.0) as f32;
    let out_point = v.get("op").and_then(Value::as_f64).unwrap_or(9999.0) as f32;
    let start_time = v.get("st").and_then(Value::as_f64).unwrap_or(0.0) as f32;
    let stretch = v.get("sr").and_then(Value::as_f64).unwrap_or(1.0) as f32;
    let transform = parse_transform(v.get("ks"));

    let kind = match ty {
        0 => {
            let ref_id = v.get("refId").and_then(Value::as_str)?.to_string();
            LayerKind::Precomp { ref_id }
        }
        4 => {
            let shapes = v
                .get("shapes")
                .and_then(Value::as_array)
                .map(|arr| arr.iter().filter_map(parse_shape_item).collect())
                .unwrap_or_default();
            LayerKind::Shape { shapes }
        }
        _ => return None,
    };

    Some(Layer {
        in_point,
        out_point,
        start_time,
        stretch: if stretch.abs() < 1e-4 { 1.0 } else { stretch },
        transform,
        kind,
    })
}

fn parse_transform(v: Option<&Value>) -> Transform2D {
    let Some(ks) = v else {
        return Transform2D::identity();
    };
    Transform2D {
        anchor: parse_prop(ks.get("a"), &[0.0, 0.0]),
        position: parse_prop(ks.get("p"), &[0.0, 0.0]),
        scale: parse_prop(ks.get("s"), &[100.0, 100.0]),
        rotation: parse_prop(ks.get("r"), &[0.0]),
        opacity: parse_prop(ks.get("o"), &[100.0]),
    }
}

impl Transform2D {
    fn identity() -> Self {
        Self {
            anchor: AnimProp::Static(vec![0.0, 0.0]),
            position: AnimProp::Static(vec![0.0, 0.0]),
            scale: AnimProp::Static(vec![100.0, 100.0]),
            rotation: AnimProp::Static(vec![0.0]),
            opacity: AnimProp::Static(vec![100.0]),
        }
    }
}

fn parse_shape_item(v: &Value) -> Option<ShapeItem> {
    if v.get("hd").and_then(Value::as_bool).unwrap_or(false) {
        return None;
    }
    let ty = v.get("ty").and_then(Value::as_str)?;
    match ty {
        "gr" => {
            let arr = v.get("it").and_then(Value::as_array)?;
            let mut items = Vec::new();
            let mut transform = Transform2D::identity();
            for child in arr {
                if child.get("ty").and_then(Value::as_str) == Some("tr") {
                    transform = parse_transform(Some(child));
                } else if let Some(item) = parse_shape_item(child) {
                    items.push(item);
                }
            }
            Some(ShapeItem::Group { items, transform })
        }
        "sh" => {
            let k = v.get("ks")?.get("k")?;
            let shape = parse_bezier_shape(k)?;
            Some(ShapeItem::Path { shape })
        }
        "el" => Some(ShapeItem::Ellipse {
            position: parse_prop(v.get("p"), &[0.0, 0.0]),
            size: parse_prop(v.get("s"), &[0.0, 0.0]),
        }),
        "rc" => Some(ShapeItem::Rect {
            position: parse_prop(v.get("p"), &[0.0, 0.0]),
            size: parse_prop(v.get("s"), &[0.0, 0.0]),
            roundness: parse_prop(v.get("r"), &[0.0]),
        }),
        "sr" => Some(ShapeItem::PolyStar {
            star_type: v.get("sy").and_then(Value::as_i64).unwrap_or(1),
            points: parse_prop(v.get("pt"), &[5.0]),
            position: parse_prop(v.get("p"), &[0.0, 0.0]),
            rotation: parse_prop(v.get("r"), &[0.0]),
            outer_radius: parse_prop(v.get("or"), &[20.0]),
            inner_radius: parse_prop(v.get("ir"), &[10.0]),
        }),
        "tm" => Some(ShapeItem::Trim {
            start: parse_prop(v.get("s"), &[0.0]),
            end: parse_prop(v.get("e"), &[100.0]),
            offset: parse_prop(v.get("o"), &[0.0]),
        }),
        "fl" => Some(ShapeItem::Fill {
            color: parse_prop(v.get("c"), &[1.0, 1.0, 1.0, 1.0]),
            opacity: parse_prop(v.get("o"), &[100.0]),
            fill_rule: v.get("r").and_then(Value::as_i64).unwrap_or(1),
        }),
        "st" => Some(ShapeItem::Stroke {
            color: parse_prop(v.get("c"), &[1.0, 1.0, 1.0, 1.0]),
            opacity: parse_prop(v.get("o"), &[100.0]),
            width: parse_prop(v.get("w"), &[1.0]),
            line_cap: v.get("lc").and_then(Value::as_i64).unwrap_or(1),
            line_join: v.get("lj").and_then(Value::as_i64).unwrap_or(1),
            miter_limit: v.get("ml").and_then(Value::as_f64).unwrap_or(4.0) as f32,
        }),
        _ => None,
    }
}

fn parse_bezier_shape(k: &Value) -> Option<BezierShape> {
    let closed = k.get("c").and_then(Value::as_bool).unwrap_or(false);
    let vertices = parse_vec2_array(k.get("v")?)?;
    let in_tangents = k
        .get("i")
        .and_then(parse_vec2_array)
        .unwrap_or_else(|| vec![[0.0, 0.0]; vertices.len()]);
    let out_tangents = k
        .get("o")
        .and_then(parse_vec2_array)
        .unwrap_or_else(|| vec![[0.0, 0.0]; vertices.len()]);
    Some(BezierShape {
        closed,
        vertices,
        in_tangents,
        out_tangents,
    })
}

fn parse_vec2_array(v: &Value) -> Option<Vec<[f32; 2]>> {
    let arr = v.as_array()?;
    let mut out = Vec::with_capacity(arr.len());
    for pt in arr {
        let p = pt.as_array()?;
        let x = p.first().and_then(Value::as_f64).unwrap_or(0.0) as f32;
        let y = p.get(1).and_then(Value::as_f64).unwrap_or(0.0) as f32;
        out.push([x, y]);
    }
    Some(out)
}

fn parse_f32_vec(v: &Value) -> Vec<f32> {
    if let Some(n) = v.as_f64() {
        vec![n as f32]
    } else if let Some(arr) = v.as_array() {
        arr.iter()
            .filter_map(Value::as_f64)
            .map(|x| x as f32)
            .collect()
    } else {
        Vec::new()
    }
}

fn parse_prop(v: Option<&Value>, default: &[f32]) -> AnimProp {
    let Some(prop) = v else {
        return AnimProp::Static(default.to_vec());
    };
    let animated = prop.get("a").and_then(Value::as_i64).unwrap_or(0) == 1;
    let Some(k) = prop.get("k") else {
        return AnimProp::Static(default.to_vec());
    };

    if !animated {
        let vals = parse_f32_vec(k);
        return AnimProp::Static(if vals.is_empty() {
            default.to_vec()
        } else {
            vals
        });
    }

    let Some(arr) = k.as_array() else {
        return AnimProp::Static(default.to_vec());
    };
    let mut kfs = Vec::with_capacity(arr.len());
    for kf in arr {
        let t = kf.get("t").and_then(Value::as_f64).unwrap_or(0.0) as f32;
        let s = kf.get("s").map(parse_f32_vec).unwrap_or_default();
        let e = kf.get("e").map(parse_f32_vec);
        let ox = kf
            .get("o")
            .and_then(|o| o.get("x"))
            .map(parse_f32_vec)
            .unwrap_or_else(|| vec![0.333]);
        let oy = kf
            .get("o")
            .and_then(|o| o.get("y"))
            .map(parse_f32_vec)
            .unwrap_or_else(|| vec![0.0]);
        let ix = kf
            .get("i")
            .and_then(|i| i.get("x"))
            .map(parse_f32_vec)
            .unwrap_or_else(|| vec![0.667]);
        let iy = kf
            .get("i")
            .and_then(|i| i.get("y"))
            .map(parse_f32_vec)
            .unwrap_or_else(|| vec![1.0]);
        let hold = kf.get("h").and_then(Value::as_i64).unwrap_or(0) == 1;
        kfs.push(Keyframe {
            t,
            s,
            e,
            ox,
            oy,
            ix,
            iy,
            hold,
        });
    }
    if kfs.is_empty() {
        AnimProp::Static(default.to_vec())
    } else {
        AnimProp::Keyframed(kfs)
    }
}

// ─── Evaluador de keyframes y Bézier cúbico ──────────────────────────────────

impl AnimProp {
    fn eval(&self, frame: f32) -> Vec<f32> {
        match self {
            AnimProp::Static(v) => v.clone(),
            AnimProp::Keyframed(kfs) => {
                if kfs.is_empty() {
                    return Vec::new();
                }
                if frame <= kfs[0].t {
                    return kfs[0].s.clone();
                }
                for idx in 0..kfs.len() - 1 {
                    let a = &kfs[idx];
                    let b = &kfs[idx + 1];
                    if frame < b.t {
                        if a.hold || (b.t - a.t).abs() < 1e-5 {
                            return a.s.clone();
                        }
                        let end_vals = a.e.as_ref().unwrap_or(&b.s);
                        let raw_t = ((frame - a.t) / (b.t - a.t)).clamp(0.0, 1.0);
                        let len = a.s.len().min(end_vals.len());
                        let mut out = Vec::with_capacity(len);
                        for d in 0..len {
                            let ox = *a.ox.get(d).or_else(|| a.ox.first()).unwrap_or(&0.333);
                            let oy = *a.oy.get(d).or_else(|| a.oy.first()).unwrap_or(&0.0);
                            let ix = *a.ix.get(d).or_else(|| a.ix.first()).unwrap_or(&0.667);
                            let iy = *a.iy.get(d).or_else(|| a.iy.first()).unwrap_or(&1.0);
                            let eased = cubic_bezier_easing(raw_t, ox, oy, ix, iy);
                            out.push(a.s[d] + (end_vals[d] - a.s[d]) * eased);
                        }
                        return out;
                    }
                }
                let last = kfs.last().unwrap();
                last.s.clone()
            }
        }
    }

    fn eval_f32(&self, frame: f32, default: f32) -> f32 {
        self.eval(frame).first().copied().unwrap_or(default)
    }

    fn eval_vec2(&self, frame: f32, default: [f32; 2]) -> [f32; 2] {
        let v = self.eval(frame);
        [
            v.first().copied().unwrap_or(default[0]),
            v.get(1).copied().unwrap_or(default[1]),
        ]
    }
}

/// Resuelve `x(u) = t` por Newton-Raphson + bisección y devuelve `y(u)`.
fn cubic_bezier_easing(t: f32, x1: f32, y1: f32, x2: f32, y2: f32) -> f32 {
    if t <= 0.0 {
        return 0.0;
    }
    if t >= 1.0 {
        return 1.0;
    }
    let cx = 3.0 * x1;
    let bx = 3.0 * (x2 - x1) - cx;
    let ax = 1.0 - cx - bx;

    let cy = 3.0 * y1;
    let by = 3.0 * (y2 - y1) - cy;
    let ay = 1.0 - cy - by;

    let sample_x = |u: f32| ((ax * u + bx) * u + cx) * u;
    let sample_dx = |u: f32| (3.0 * ax * u + 2.0 * bx) * u + cx;
    let sample_y = |u: f32| ((ay * u + by) * u + cy) * u;

    let mut u = t;
    for _ in 0..6 {
        let err = sample_x(u) - t;
        if err.abs() < 1e-5 {
            return sample_y(u);
        }
        let d = sample_dx(u);
        if d.abs() < 1e-6 {
            break;
        }
        u = (u - err / d).clamp(0.0, 1.0);
    }

    let mut lo = 0.0f32;
    let mut hi = 1.0f32;
    for _ in 0..10 {
        let mid = 0.5 * (lo + hi);
        if sample_x(mid) < t {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    sample_y(0.5 * (lo + hi))
}

// ─── Matriz afín 2D ──────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy)]
struct Mat2D {
    a: f32,
    b: f32,
    c: f32,
    d: f32,
    tx: f32,
    ty: f32,
}

impl Mat2D {
    fn from_bounds(origin_x: f32, origin_y: f32, scale: f32) -> Self {
        Self {
            a: scale,
            b: 0.0,
            c: 0.0,
            d: scale,
            tx: origin_x,
            ty: origin_y,
        }
    }

    fn from_transform(tr: &Transform2D, frame: f32) -> (Self, f32) {
        let anchor = tr.anchor.eval_vec2(frame, [0.0, 0.0]);
        let pos = tr.position.eval_vec2(frame, [0.0, 0.0]);
        let scale = tr.scale.eval_vec2(frame, [100.0, 100.0]);
        let rot = tr.rotation.eval_f32(frame, 0.0).to_radians();
        let opacity = (tr.opacity.eval_f32(frame, 100.0) / 100.0).clamp(0.0, 1.0);

        let sx = scale[0] / 100.0;
        let sy = scale[1] / 100.0;
        let cos = rot.cos();
        let sin = rot.sin();

        // M = T(pos) * R(rot) * S(sx, sy) * T(-anchor)
        let a = cos * sx;
        let b = sin * sx;
        let c = -sin * sy;
        let d = cos * sy;
        let tx = pos[0] - (a * anchor[0] + c * anchor[1]);
        let ty = pos[1] - (b * anchor[0] + d * anchor[1]);

        (Self { a, b, c, d, tx, ty }, opacity)
    }

    fn mul(self, rhs: Self) -> Self {
        Self {
            a: self.a * rhs.a + self.c * rhs.b,
            b: self.b * rhs.a + self.d * rhs.b,
            c: self.a * rhs.c + self.c * rhs.d,
            d: self.b * rhs.c + self.d * rhs.d,
            tx: self.a * rhs.tx + self.c * rhs.ty + self.tx,
            ty: self.b * rhs.tx + self.d * rhs.ty + self.ty,
        }
    }

    #[inline]
    fn apply(self, pt: [f32; 2]) -> [f32; 2] {
        [
            self.a * pt[0] + self.c * pt[1] + self.tx,
            self.b * pt[0] + self.d * pt[1] + self.ty,
        ]
    }

    fn avg_scale(self) -> f32 {
        let sx = (self.a * self.a + self.b * self.b).sqrt();
        let sy = (self.c * self.c + self.d * self.d).sqrt();
        0.5 * (sx + sy)
    }
}

// ─── Segmentos vectoriales y Trim Paths ──────────────────────────────────────

#[derive(Debug, Clone, Copy)]
struct CubicSeg {
    p0: [f32; 2],
    c1: [f32; 2],
    c2: [f32; 2],
    p3: [f32; 2],
}

#[derive(Debug, Clone)]
struct SubPath {
    segments: Vec<CubicSeg>,
    closed: bool,
}

impl CubicSeg {
    fn line(p0: [f32; 2], p3: [f32; 2]) -> Self {
        Self {
            p0,
            c1: [
                p0[0] + (p3[0] - p0[0]) / 3.0,
                p0[1] + (p3[1] - p0[1]) / 3.0,
            ],
            c2: [
                p0[0] + 2.0 * (p3[0] - p0[0]) / 3.0,
                p0[1] + 2.0 * (p3[1] - p0[1]) / 3.0,
            ],
            p3,
        }
    }

    fn eval(&self, t: f32) -> [f32; 2] {
        let u = 1.0 - t;
        let u2 = u * u;
        let t2 = t * t;
        [
            u2 * u * self.p0[0]
                + 3.0 * u2 * t * self.c1[0]
                + 3.0 * u * t2 * self.c2[0]
                + t2 * t * self.p3[0],
            u2 * u * self.p0[1]
                + 3.0 * u2 * t * self.c1[1]
                + 3.0 * u * t2 * self.c2[1]
                + t2 * t * self.p3[1],
        ]
    }

    fn approx_len(&self) -> f32 {
        let mut len = 0.0f32;
        let mut prev = self.p0;
        const STEPS: usize = 8;
        for i in 1..=STEPS {
            let p = self.eval(i as f32 / STEPS as f32);
            let dx = p[0] - prev[0];
            let dy = p[1] - prev[1];
            len += (dx * dx + dy * dy).sqrt();
            prev = p;
        }
        len
    }

    /// Sub-curva entre `t0` y `t1` (0..=1) mediante de Casteljau.
    fn sub_segment(&self, t0: f32, t1: f32) -> Self {
        let (_, right) = self.split(t0);
        let local_t = if (1.0 - t0).abs() < 1e-6 {
            1.0
        } else {
            ((t1 - t0) / (1.0 - t0)).clamp(0.0, 1.0)
        };
        let (mid, _) = right.split(local_t);
        mid
    }

    fn split(&self, t: f32) -> (Self, Self) {
        let lerp2 = |a: [f32; 2], b: [f32; 2]| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
        let q0 = lerp2(self.p0, self.c1);
        let q1 = lerp2(self.c1, self.c2);
        let q2 = lerp2(self.c2, self.p3);
        let r0 = lerp2(q0, q1);
        let r1 = lerp2(q1, q2);
        let s = lerp2(r0, r1);
        (
            Self {
                p0: self.p0,
                c1: q0,
                c2: r0,
                p3: s,
            },
            Self {
                p0: s,
                c1: r1,
                c2: q2,
                p3: self.p3,
            },
        )
    }

    fn transform(self, m: Mat2D) -> Self {
        Self {
            p0: m.apply(self.p0),
            c1: m.apply(self.c1),
            c2: m.apply(self.c2),
            p3: m.apply(self.p3),
        }
    }
}

fn bezier_to_subpath(b: &BezierShape) -> Option<SubPath> {
    let n = b.vertices.len();
    if n < 2 {
        return None;
    }
    let seg_count = if b.closed { n } else { n - 1 };
    let mut segments = Vec::with_capacity(seg_count);
    for idx in 0..seg_count {
        let next = (idx + 1) % n;
        let v0 = b.vertices[idx];
        let v1 = b.vertices[next];
        let o0 = b.out_tangents.get(idx).copied().unwrap_or([0.0, 0.0]);
        let i1 = b.in_tangents.get(next).copied().unwrap_or([0.0, 0.0]);
        segments.push(CubicSeg {
            p0: v0,
            c1: [v0[0] + o0[0], v0[1] + o0[1]],
            c2: [v1[0] + i1[0], v1[1] + i1[1]],
            p3: v1,
        });
    }
    Some(SubPath {
        segments,
        closed: b.closed,
    })
}

fn ellipse_to_subpath(pos: [f32; 2], size: [f32; 2]) -> SubPath {
    let rx = size[0] * 0.5;
    let ry = size[1] * 0.5;
    const K: f32 = 0.5522848;
    let kx = rx * K;
    let ky = ry * K;
    let cx = pos[0];
    let cy = pos[1];
    SubPath {
        closed: true,
        segments: vec![
            CubicSeg {
                p0: [cx, cy - ry],
                c1: [cx + kx, cy - ry],
                c2: [cx + rx, cy - ky],
                p3: [cx + rx, cy],
            },
            CubicSeg {
                p0: [cx + rx, cy],
                c1: [cx + rx, cy + ky],
                c2: [cx + kx, cy + ry],
                p3: [cx, cy + ry],
            },
            CubicSeg {
                p0: [cx, cy + ry],
                c1: [cx - kx, cy + ry],
                c2: [cx - rx, cy + ky],
                p3: [cx - rx, cy],
            },
            CubicSeg {
                p0: [cx - rx, cy],
                c1: [cx - rx, cy - ky],
                c2: [cx - kx, cy - ry],
                p3: [cx, cy - ry],
            },
        ],
    }
}

fn rect_to_subpath(pos: [f32; 2], size: [f32; 2], roundness: f32) -> SubPath {
    let hw = size[0] * 0.5;
    let hh = size[1] * 0.5;
    let r = roundness.max(0.0).min(hw).min(hh);
    if r < 0.5 {
        let p0 = [pos[0] - hw, pos[1] - hh];
        let p1 = [pos[0] + hw, pos[1] - hh];
        let p2 = [pos[0] + hw, pos[1] + hh];
        let p3 = [pos[0] - hw, pos[1] + hh];
        return SubPath {
            closed: true,
            segments: vec![
                CubicSeg::line(p0, p1),
                CubicSeg::line(p1, p2),
                CubicSeg::line(p2, p3),
                CubicSeg::line(p3, p0),
            ],
        };
    }

    const K: f32 = 0.5522848;
    let kr = r * K;
    let l = pos[0] - hw;
    let right = pos[0] + hw;
    let t = pos[1] - hh;
    let b = pos[1] + hh;

    SubPath {
        closed: true,
        segments: vec![
            // Top edge
            CubicSeg::line([l + r, t], [right - r, t]),
            // Top-right corner
            CubicSeg {
                p0: [right - r, t],
                c1: [right - r + kr, t],
                c2: [right, t + r - kr],
                p3: [right, t + r],
            },
            // Right edge
            CubicSeg::line([right, t + r], [right, b - r]),
            // Bottom-right corner
            CubicSeg {
                p0: [right, b - r],
                c1: [right, b - r + kr],
                c2: [right - r + kr, b],
                p3: [right - r, b],
            },
            // Bottom edge
            CubicSeg::line([right - r, b], [l + r, b]),
            // Bottom-left corner
            CubicSeg {
                p0: [l + r, b],
                c1: [l + r - kr, b],
                c2: [l, b - r + kr],
                p3: [l, b - r],
            },
            // Left edge
            CubicSeg::line([l, b - r], [l, t + r]),
            // Top-left corner
            CubicSeg {
                p0: [l, t + r],
                c1: [l, t + r - kr],
                c2: [l + r - kr, t],
                p3: [l + r, t],
            },
        ],
    }
}

fn polystar_to_subpath(
    star_type: i64,
    points: f32,
    pos: [f32; 2],
    rot_deg: f32,
    outer_r: f32,
    inner_r: f32,
) -> Option<SubPath> {
    let n = points.round().max(3.0) as usize;
    let base_angle = (rot_deg - 90.0).to_radians();
    let mut verts = Vec::new();
    if star_type == 1 {
        // Estrella alternando radio exterior e interior
        for i in 0..(n * 2) {
            let r = if i % 2 == 0 { outer_r } else { inner_r };
            let ang = base_angle + (i as f32) * std::f32::consts::PI / (n as f32);
            verts.push([pos[0] + r * ang.cos(), pos[1] + r * ang.sin()]);
        }
    } else {
        // Polígono regular (`sy: 2`)
        for i in 0..n {
            let ang = base_angle + (i as f32) * std::f32::consts::TAU / (n as f32);
            verts.push([pos[0] + outer_r * ang.cos(), pos[1] + outer_r * ang.sin()]);
        }
    }
    if verts.len() < 3 {
        return None;
    }
    let mut segments = Vec::with_capacity(verts.len());
    for i in 0..verts.len() {
        let next = (i + 1) % verts.len();
        segments.push(CubicSeg::line(verts[i], verts[next]));
    }
    Some(SubPath {
        segments,
        closed: true,
    })
}

fn trim_subpath(sp: &SubPath, start_pct: f32, end_pct: f32, offset_deg: f32) -> Option<SubPath> {
    let mut s = (start_pct / 100.0).clamp(0.0, 1.0);
    let mut e = (end_pct / 100.0).clamp(0.0, 1.0);
    if s > e {
        std::mem::swap(&mut s, &mut e);
    }
    if (e - s) < 1e-4 {
        return None;
    }
    if s <= 1e-4 && e >= 1.0 - 1e-4 && offset_deg.abs() < 1e-3 {
        return Some(sp.clone());
    }

    let lengths: Vec<f32> = sp.segments.iter().map(CubicSeg::approx_len).collect();
    let total: f32 = lengths.iter().sum();
    if total < 1e-4 {
        return None;
    }

    let offset_frac = (offset_deg / 360.0).rem_euclid(1.0);
    let target_start = ((s + offset_frac) % 1.0) * total;
    let target_len = (e - s) * total;
    let target_end = target_start + target_len;

    let mut out = Vec::new();
    let mut acc = 0.0f32;
    for (seg, &seg_len) in sp.segments.iter().zip(lengths.iter()) {
        if seg_len < 1e-5 {
            continue;
        }
        let seg_start = acc;
        let seg_end = acc + seg_len;
        let lo = target_start.max(seg_start);
        let hi = target_end.min(seg_end);
        if hi > lo + 1e-4 {
            let t0 = ((lo - seg_start) / seg_len).clamp(0.0, 1.0);
            let t1 = ((hi - seg_start) / seg_len).clamp(0.0, 1.0);
            out.push(seg.sub_segment(t0, t1));
        }
        acc = seg_end;
    }

    if out.is_empty() {
        None
    } else {
        Some(SubPath {
            segments: out,
            closed: false,
        })
    }
}

// ─── Renderizado GPU con PathBuilder ─────────────────────────────────────────

impl LottieAnimation {
    pub fn render_frame(&self, frame: f32, bounds: Bounds<Pixels>, window: &mut Window) {
        let bw: f32 = bounds.size.width.into();
        let bh: f32 = bounds.size.height.into();
        if bw <= 1.0 || bh <= 1.0 {
            return;
        }
        let scale = (bw / self.width).min(bh / self.height);
        let ox: f32 = f32::from(bounds.origin.x) + (bw - self.width * scale) * 0.5;
        let oy: f32 = f32::from(bounds.origin.y) + (bh - self.height * scale) * 0.5;
        let root_mat = Mat2D::from_bounds(ox, oy, scale);

        self.render_layers(&self.layers, frame, root_mat, 1.0, window);
    }

    fn render_layers(
        &self,
        layers: &[Layer],
        frame: f32,
        parent_mat: Mat2D,
        parent_opacity: f32,
        window: &mut Window,
    ) {
        // After Effects apila de abajo hacia arriba (layers[0] es el más alto)
        for layer in layers.iter().rev() {
            if frame < layer.in_point || frame >= layer.out_point {
                continue;
            }
            let (local_mat, local_op) = Mat2D::from_transform(&layer.transform, frame);
            let opacity = parent_opacity * local_op;
            if opacity <= 0.005 {
                continue;
            }
            let world_mat = parent_mat.mul(local_mat);
            // Si la escala colapsó a 0, omitir
            if world_mat.avg_scale() < 1e-4 {
                continue;
            }

            match &layer.kind {
                LayerKind::Precomp { ref_id } => {
                    if let Some(sub_layers) = self.precomps.get(ref_id) {
                        let sub_frame = (frame - layer.start_time) / layer.stretch;
                        self.render_layers(sub_layers, sub_frame, world_mat, opacity, window);
                    }
                }
                LayerKind::Shape { shapes } => {
                    render_shape_list(shapes, frame, world_mat, opacity, None, window);
                }
            }
        }
    }
}

fn render_shape_list(
    items: &[ShapeItem],
    frame: f32,
    mat: Mat2D,
    opacity: f32,
    inherited_trim: Option<(f32, f32, f32)>,
    window: &mut Window,
) {
    // Recolectar trim path a este nivel (si existe) para aplicarlo a los grupos/paths hermanos
    let mut local_trim = inherited_trim;
    for item in items {
        if let ShapeItem::Trim { start, end, offset } = item {
            local_trim = Some((
                start.eval_f32(frame, 0.0),
                end.eval_f32(frame, 100.0),
                offset.eval_f32(frame, 0.0),
            ));
        }
    }

    let mut paths: Vec<SubPath> = Vec::new();
    for item in items {
        match item {
            ShapeItem::Group {
                items: group_items,
                transform,
            } => {
                let (gm, gop) = Mat2D::from_transform(transform, frame);
                let combined_op = opacity * gop;
                if combined_op > 0.005 {
                    render_shape_list(
                        group_items,
                        frame,
                        mat.mul(gm),
                        combined_op,
                        local_trim,
                        window,
                    );
                }
            }
            ShapeItem::Path { shape } => {
                if let Some(sp) = bezier_to_subpath(shape) {
                    paths.push(sp);
                }
            }
            ShapeItem::Ellipse { position, size } => {
                let p = position.eval_vec2(frame, [0.0, 0.0]);
                let s = size.eval_vec2(frame, [0.0, 0.0]);
                if s[0].abs() > 0.01 && s[1].abs() > 0.01 {
                    paths.push(ellipse_to_subpath(p, s));
                }
            }
            ShapeItem::Rect {
                position,
                size,
                roundness,
            } => {
                let p = position.eval_vec2(frame, [0.0, 0.0]);
                let s = size.eval_vec2(frame, [0.0, 0.0]);
                let r = roundness.eval_f32(frame, 0.0);
                if s[0].abs() > 0.01 && s[1].abs() > 0.01 {
                    paths.push(rect_to_subpath(p, s, r));
                }
            }
            ShapeItem::PolyStar {
                star_type,
                points,
                position,
                rotation,
                outer_radius,
                inner_radius,
            } => {
                if let Some(sp) = polystar_to_subpath(
                    *star_type,
                    points.eval_f32(frame, 5.0),
                    position.eval_vec2(frame, [0.0, 0.0]),
                    rotation.eval_f32(frame, 0.0),
                    outer_radius.eval_f32(frame, 20.0),
                    inner_radius.eval_f32(frame, 10.0),
                ) {
                    paths.push(sp);
                }
            }
            ShapeItem::Fill {
                color,
                opacity: fop,
                fill_rule,
            } => {
                let alpha = opacity * (fop.eval_f32(frame, 100.0) / 100.0).clamp(0.0, 1.0);
                if alpha <= 0.005 || paths.is_empty() {
                    continue;
                }
                let rgba = eval_lottie_color(color, frame, alpha);
                let rule = if *fill_rule == 2 {
                    FillRule::EvenOdd
                } else {
                    FillRule::NonZero
                };
                paint_subpaths(
                    &paths,
                    local_trim,
                    mat,
                    PathStyle::Fill(FillOptions { fill_rule: rule }),
                    rgba,
                    window,
                );
            }
            ShapeItem::Stroke {
                color,
                opacity: sop,
                width,
                line_cap,
                line_join,
                miter_limit,
            } => {
                let alpha = opacity * (sop.eval_f32(frame, 100.0) / 100.0).clamp(0.0, 1.0);
                let raw_w = width.eval_f32(frame, 1.0);
                let scaled_w = raw_w * mat.avg_scale();
                if alpha <= 0.005 || scaled_w < 0.25 || paths.is_empty() {
                    continue;
                }
                let rgba = eval_lottie_color(color, frame, alpha);
                let cap = match line_cap {
                    2 => LineCap::Round,
                    3 => LineCap::Square,
                    _ => LineCap::Butt,
                };
                let join = match line_join {
                    2 => LineJoin::Round,
                    3 => LineJoin::Bevel,
                    _ => LineJoin::Miter,
                };
                paint_subpaths(
                    &paths,
                    local_trim,
                    mat,
                    PathStyle::Stroke(StrokeOptions {
                        line_width: scaled_w,
                        line_cap: cap,
                        line_join: join,
                        miter_limit: *miter_limit,
                    }),
                    rgba,
                    window,
                );
            }
            ShapeItem::Trim { .. } => {}
        }
    }
}

fn eval_lottie_color(prop: &AnimProp, frame: f32, alpha: f32) -> Rgba {
    let c = prop.eval(frame);
    let r = c.first().copied().unwrap_or(1.0);
    let g = c.get(1).copied().unwrap_or(1.0);
    let b = c.get(2).copied().unwrap_or(1.0);
    // Algunos Lottie exportan RGB 0..255 en lugar de 0..1
    let (r, g, b) = if r > 1.0 || g > 1.0 || b > 1.0 {
        (r / 255.0, g / 255.0, b / 255.0)
    } else {
        (r, g, b)
    };
    Rgba {
        r: r.clamp(0.0, 1.0),
        g: g.clamp(0.0, 1.0),
        b: b.clamp(0.0, 1.0),
        a: alpha.clamp(0.0, 1.0),
    }
}

fn paint_subpaths(
    paths: &[SubPath],
    trim: Option<(f32, f32, f32)>,
    mat: Mat2D,
    style: PathStyle,
    color: Rgba,
    window: &mut Window,
) {
    let mut builder = PathBuilder::fill().with_style(style);
    let mut any = false;

    for sp in paths {
        let effective = match trim {
            Some((s, e, o)) => match trim_subpath(sp, s, e, o) {
                Some(trimmed) => trimmed,
                None => continue,
            },
            None => sp.clone(),
        };
        if effective.segments.is_empty() {
            continue;
        }
        any = true;
        let first = effective.segments[0].transform(mat);
        builder.move_to(point(px(first.p0[0]), px(first.p0[1])));
        for seg in &effective.segments {
            let s = seg.transform(mat);
            builder.cubic_bezier_to(
                point(px(s.p3[0]), px(s.p3[1])),
                point(px(s.c1[0]), px(s.c1[1])),
                point(px(s.c2[0]), px(s.c2[1])),
            );
        }
        if effective.closed {
            builder.close();
        }
    }

    if any {
        if let Ok(path) = builder.build() {
            window.paint_path(path, color);
        }
    }
}

// ─── Entity GPUI aislada para reproducción a >120 FPS ────────────────────────

pub struct LottiePlayer {
    animation: Arc<LottieAnimation>,
    started_at: Instant,
    size: Pixels,
    looping: bool,
    /// Si se define, detiene la animación en ese frame (ideal para animaciones
    /// de éxito que se encogen al final para loopear).
    stop_at_frame: Option<f32>,
    speed: f32,
}

impl LottiePlayer {
    pub fn from_json(json: &str, size: Pixels) -> Result<Self, String> {
        let anim = LottieAnimation::from_json(json)?;
        Ok(Self {
            animation: Arc::new(anim),
            started_at: Instant::now(),
            size,
            looping: false,
            stop_at_frame: None,
            speed: 1.0,
        })
    }

    #[allow(dead_code)]
    pub fn looping(mut self, looping: bool) -> Self {
        self.looping = looping;
        self
    }

    pub fn stop_at_frame(mut self, frame: f32) -> Self {
        self.stop_at_frame = Some(frame);
        self
    }

    pub fn speed(mut self, speed: f32) -> Self {
        self.speed = speed.max(0.1);
        self
    }

    pub fn replay(&mut self, cx: &mut Context<Self>) {
        self.started_at = Instant::now();
        cx.notify();
    }
}

impl Render for LottiePlayer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let anim = self.animation.clone();
        let elapsed = self.started_at.elapsed().as_secs_f32() * self.speed;
        let end_frame = self
            .stop_at_frame
            .unwrap_or(anim.out_point)
            .min(anim.out_point)
            .max(anim.in_point + 1.0);
        let span = end_frame - anim.in_point;
        let raw_frame = anim.in_point + elapsed * anim.fps;

        let (frame, finished) = if self.looping {
            (anim.in_point + (elapsed * anim.fps).rem_euclid(span), false)
        } else if raw_frame >= end_frame {
            (end_frame - 0.01, true)
        } else {
            (raw_frame, false)
        };

        if !finished {
            window.request_animation_frame();
            cx.notify();
        }

        let size = self.size;
        let entity = cx.entity().clone();

        div()
            .id("lottie-player")
            .size(size)
            .cursor_pointer()
            .on_click(move |_, _, cx| {
                entity.update(cx, |p, cx| p.replay(cx));
            })
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, (), window, _| {
                        anim.render_frame(frame, bounds, window);
                    },
                )
                .size_full(),
            )
    }
}
