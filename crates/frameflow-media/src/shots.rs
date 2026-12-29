//! Prepare a single visual argument per shot. Layout and label parsing never
//! run in the frame loop; only positions, ink and visibility change on a beat.
use super::*;
use std::f32::consts::{PI, TAU};
use tiny_skia::PathBuilder;

pub(super) struct StagePoint {
    pub(super) raw: String,
    block: TextBlock,
}

pub(super) struct FocusStage {
    pub(super) kind: StageKind,
    pub(super) points: Vec<StagePoint>,
    correction: bool,
    context_first: bool,
    camera: Option<CameraAngle>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum CameraAngle {
    Front,
    Oblique,
    Side,
}

// A constrained two-clause grammar: never diagram negated, hypothetical,
// conflicting or quoted directions by matching a substring of the narration.
fn camera_angle(text: &str) -> Option<CameraAngle> {
    let (subject, shot) = text.trim().trim_end_matches('。').split_once(['，', ','])?;
    let subject = subject.trim().trim_start_matches('先');
    let subject = subject.strip_prefix('让').unwrap_or(subject);
    let (person, window) = subject.split_once("面向")?;
    if !matches!(person, "人物" | "模特" | "被摄者" | "人")
        || !matches!(window, "窗户" | "窗外" | "窗口" | "窗光")
    {
        return None;
    }
    let shot = shot.trim().trim_start_matches('再');
    let (_, direction) = ["手机", "相机", "镜头"]
        .iter()
        .find_map(|device| shot.strip_prefix(device).map(|tail| (device, tail)))?;
    let direction = direction.strip_prefix('从')?;
    match direction
        .strip_suffix("拍摄")
        .or_else(|| direction.strip_suffix('拍'))?
    {
        "正前方" | "正面" => Some(CameraAngle::Front),
        "侧前方" => Some(CameraAngle::Oblique),
        "侧面" | "正侧方" => Some(CameraAngle::Side),
        _ => None,
    }
}

// Only remove a complete tag from a matching pair. In particular, 正常、
// 改革、答案 and 问题 can be the actual first words of the comparison.
fn comparison<'a>(a: &'a str, b: &'a str) -> Option<(&'a str, &'a str)> {
    fn tagged<'a>(s: &'a str, tags: &[&str]) -> Option<&'a str> {
        let (tag, value) = s.split_once([':', '：'])?;
        (tags.contains(&tag.trim()) && !value.trim().is_empty()).then_some(value.trim())
    }
    Some((
        tagged(a, &["误", "错", "问题", "原误", "错误"])?,
        tagged(b, &["正", "改", "答案", "答", "正确", "改正"])?,
    ))
}

fn key(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_whitespace() && !"，。！？、,.!?".contains(*c))
        .collect()
}

pub(super) fn prepare_focus_stage(
    engine: &TextEngine,
    mut kind: StageKind,
    scene: &TimedScene,
    geom: &Geometry,
) -> Result<FocusStage> {
    let photo = scene
        .visual_asset
        .as_deref()
        .is_some_and(|id| !id.trim().is_empty())
        && kind != StageKind::Demo;
    let mut raw = Vec::<String>::new();
    let mut add = |s: &str| {
        let k = key(s);
        if !k.is_empty() && !raw.iter().any(|v| key(v) == k) {
            raw.push(s.trim().to_owned())
        }
    };
    // Never transcribe the narration into a second, permanent subtitle.
    if photo || matches!(kind, StageKind::Hook | StageKind::Quote) {
        add(&scene.headline);
    }
    if !photo && kind != StageKind::Demo {
        for v in &scene.visual_points {
            add(v);
        }
        if !scene.visual_points.iter().any(|s| !s.trim().is_empty()) {
            for part in clause_parts(scene.subheadline.as_deref().unwrap_or_default()) {
                add(&part);
            }
        }
    }
    if matches!(kind, StageKind::Hook | StageKind::Quote) && !raw.is_empty() {
        let title = key(&raw[0]);
        raw.retain(|s| key(s) == title || !title.contains(&key(s)) && !key(s).contains(&title));
    }
    if raw.is_empty() && kind != StageKind::Demo {
        raw.push(scene.headline.trim().to_owned());
    }
    if raw.len() < 2
        && matches!(
            kind,
            StageKind::Compare
                | StageKind::Steps
                | StageKind::StepFollow
                | StageKind::Diagram
                | StageKind::Checklist
        )
    {
        kind = StageKind::Spotlight;
    }
    let mut correction = false;
    if kind == StageKind::Compare {
        if let Some((a, b)) = comparison(&raw[0], &raw[1]) {
            raw = vec![a.to_owned(), b.to_owned()];
            correction = true;
        }
    }
    let limit = match kind {
        StageKind::Hook if scene.duration_sec >= 6.0 && !photo => 3,
        StageKind::Spotlight if scene.duration_sec >= 4.5 && !photo => 3,
        StageKind::Steps | StageKind::Diagram | StageKind::Checklist => 3,
        _ => 2,
    };
    raw.truncate(limit);
    let mut points = Vec::new();
    for (i, text) in raw.into_iter().enumerate() {
        let (size, fraction, lines) = if photo {
            (58., 0.96, 2)
        } else {
            match kind {
                StageKind::Hook if i > 0 && scene.duration_sec >= 6.0 && text.chars().count() <= 12 => (88., 0.92, 1),
                StageKind::Hook if i == 0 => (134., 0.94, 2),
                StageKind::Quote if i == 0 => (98., 0.91, 3),
                StageKind::Number if i == 0 => (180., 0.9, 2),
                StageKind::Spotlight => (110., 0.91, 3),
                StageKind::Steps => (102., 0.92, 3),
                StageKind::StepFollow if i == 0 => (46., 0.85, 1),
                StageKind::StepFollow => (96., 0.85, 3),
                StageKind::Diagram => (59., 0.71, 2),
                StageKind::Compare => (82., 0.84, 2),
                StageKind::Checklist => (60., 0.80, 2),
                _ => (48., 0.9, 2),
            }
        };
        let width = geom.content_w * fraction;
        let block = fitted_block(
            engine,
            &text,
            Weight::Bold,
            size * geom.u,
            22. * geom.u,
            width,
            1.18,
            lines,
        );
        if block.lines.len() > lines || block.max_width() > width + 0.01 {
            return Err(FrameError::Validation(format!(
                "分镜 {} 的画面文字过长，请精简或减少手动换行：{}",
                scene.id, text
            )));
        }
        points.push(StagePoint { raw: text, block });
    }
    let context_first = kind == StageKind::Quote && points.len() == 2
        && scene.narration.split_once(&points[1].raw)
            .is_some_and(|(_, rest)| rest.contains(&points[0].raw));
    Ok(FocusStage {
        context_first,
        kind,
        points,
        correction,
        camera: if scene.visual_asset.is_none()
            && matches!(kind, StageKind::Steps | StageKind::StepFollow)
        {
            camera_angle(&scene.narration)
        } else {
            None
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use frameflow_core::config::VideoConfig;

    #[test]
    fn camera_diagram_requires_unambiguous_spatial_instructions() {
        assert_eq!(
            camera_angle("先让人物面向窗户，手机从侧前方拍。"),
            Some(CameraAngle::Oblique)
        );
        assert_eq!(
            camera_angle("模特面向窗光，相机从正面拍摄。"),
            Some(CameraAngle::Front)
        );
        assert_eq!(camera_angle("让被摄者面向窗口，再从侧面拍。"), None);
        assert_eq!(
            camera_angle("人物面向窗外，镜头从侧面拍。"),
            Some(CameraAngle::Side)
        );
        for text in [
            "不要让人物面向窗户，手机从侧前方拍。",
            "人物面向窗户，手机不要从侧前方拍。",
            "人物面向窗户，手机从背后拍。",
            "人物面向窗户，手机从正面拍，或换个角度。",
            "人物面向窗户，手机从侧面拍？",
        ] {
            assert_eq!(camera_angle(text), None, "{text}");
        }
    }

    #[test]
    fn comparison_only_strips_paired_exact_tags() {
        assert_eq!(
            comparison("错误：问题本身", "正确:正常改进"),
            Some(("问题本身", "正常改进"))
        );
        assert_eq!(comparison("误:误区", "改：改革"), Some(("误区", "改革")));
        assert_eq!(comparison("问题:设备", "正式方案"), None);
        assert_eq!(comparison("错: ", "答案:正常"), None);
        assert_eq!(comparison("问题清单：甲", "改进方案：乙"), None);
    }

    #[test]
    fn each_direction_changes_its_subject_without_brand_or_caption_motion() {
        let mut engine = TextEngine::load(&VideoConfig::default()).unwrap();
        let g = Geometry::new(360, 640).unwrap();
        let timed = TimedScene {
            id: "shot".into(),
            index: 0,
            headline: "沿接缝折好".into(),
            subheadline: None,
            narration: "口播不会自动复制到画面".into(),
            visual_asset: None,
            accent: None,
            visual_kind: None,
            visual_points: vec![
                "沿接缝折好！".into(),
                "放到滤杯里".into(),
                "冲洗滤纸".into(),
            ],
            b_roll_query: None,
            directing: None,
            start_sec: 0.,
            end_sec: 4.,
            speech_end_sec: 4.,
            duration_sec: 4.,
        };
        let mut signatures = std::collections::HashSet::new();
        for kind in [
            StageKind::Hook,
            StageKind::Quote,
            StageKind::Steps,
            StageKind::StepFollow,
            StageKind::Spotlight,
            StageKind::Compare,
            StageKind::Checklist,
            StageKind::Diagram,
            StageKind::Number,
            StageKind::Demo,
        ] {
            let stage = prepare_focus_stage(&engine, kind, &timed, &g).unwrap();
            if kind == StageKind::Hook {
                assert_eq!(stage.points[1].raw, "放到滤杯里");
            }
            let demo = (kind == StageKind::Demo).then(|| {
                let mut image = Pixmap::new(210, 100).unwrap();
                image.fill(tiny_skia::Color::WHITE);
                DemoShot(image)
            });
            let scene = SceneRender {
                spoken: false,
                mascot: None,
                directing: None,
                headline: "沿接缝折好".into(),
                chapters: Vec::new(),
                index: 0,
                start: 0,
                end: 100,
                stage_top: g.headline_top,
                stage_bottom: g.hf * 0.56,
                palette: Palette::resolve("midnight", None, false).unwrap(),
                stage,
                backdrop: Backdrop::Plate(Pixmap::new(g.w, g.h).unwrap()),
                orbs: None,
                demo,
                credit: None,
                beat_times: Vec::new(),
            };
            let mut capture = |t| {
                let mut canvas = Pixmap::new(g.w, g.h).unwrap();
                draw_focus_stage(&mut engine, &g, &scene, t, &mut canvas);
                let start = (g.rule_y.ceil() as usize + 2) * g.w as usize * 4;
                let end = (g.hf * 0.6) as usize * g.w as usize * 4;
                canvas.data()[start..end].to_vec()
            };
            let early = capture(0.06);
            let late = capture(0.84);
            assert!(early != late, "static subject: {kind:?}");
            assert!(signatures.insert(late), "duplicate composition: {kind:?}");
        }
    }
}

fn stroke(canvas: &mut Pixmap, vertices: &[(f32, f32)], ink: Rgba, width: f32) {
    let mut path = PathBuilder::new();
    path.move_to(vertices[0].0, vertices[0].1);
    for &(x, y) in &vertices[1..] {
        path.line_to(x, y);
    }
    if let Some(path) = path.finish() {
        stroke_path_aa(canvas, &path, ink, width, true);
    }
}

fn arc(
    canvas: &mut Pixmap,
    center: (f32, f32),
    radius: f32,
    start: f32,
    length: f32,
    ink: Rgba,
    width: f32,
) {
    let mut path = PathBuilder::new();
    arc_into(
        &mut path,
        center.0,
        center.1,
        radius,
        start,
        start + length,
        80,
    );
    if let Some(path) = path.finish() {
        stroke_path_aa(canvas, &path, ink, width, true);
    }
}

// Top view. Positions are illustrative, not measured lighting angles.
fn camera_plan(
    engine: &mut TextEngine,
    canvas: &mut Pixmap,
    p: &Palette,
    center: (f32, f32),
    scale: f32,
    angle: CameraAngle,
    t: f32,
) {
    let u = scale;
    let at = |x: f32, y: f32| (center.0 + x * u, center.1 + y * u);
    let ink = p.accent_text;
    let line = |c: &mut Pixmap, a: (f32, f32), b: (f32, f32), color, weight| {
        stroke(c, &[at(a.0, a.1), at(b.0, b.1)], color, weight * u);
    };
    let mut label = |c: &mut Pixmap, text: &str, x, y, px| {
        let (x, y) = at(x, y);
        engine.draw_line(c, text, Weight::Bold, px * u, x, y, p.fg, 0., 1.);
    };
    label(canvas, "俯视示意", -364., -228., 31.);
    line(canvas, (-364., -204.), (364., -204.), p.fg.rgba(52), 2.);
    // Window and incoming light.
    for x in [-324., -306.] {
        line(canvas, (x, -105.), (x, 145.), ink.rgba(240), 6.);
    }
    for y in [-105., 20., 145.] {
        line(canvas, (-334., y), (-296., y), ink.rgba(255), 6.);
    }
    label(canvas, "窗光", -355., 208., 37.);
    for y in [-42., 20., 82.] {
        let x = -126. + 65. * (t * TAU).sin();
        line(canvas, (-269., y), (x, y), ink.rgba(144), 4.);
        for dy in [-10., 10.] {
            line(canvas, (x - 15., y + dy), (x, y), ink.rgba(190), 4.);
        }
    }
    // Subject faces left, toward the window.
    let (x, y) = at(219., 26.);
    line(canvas, (219., -64.), (219., 116.), p.fg.rgba(80), 54.);
    fill_circle(canvas, x, y, 58. * u, p.fg.rgba(255));
    line(canvas, (168., 15.), (153., 26.), p.fg.rgba(255), 10.);
    line(canvas, (168., 37.), (153., 26.), p.fg.rgba(255), 10.);
    label(canvas, "人物", 184., 201., 37.);
    // The standard two-beat shot establishes the subject before the camera.
    // A follow-up cut already starts at the second clause.
    if t < 0.5 {
        return;
    }
    let (cx, cy, caption) = match angle {
        CameraAngle::Front => (-25., 26., "正面"),
        CameraAngle::Oblique => (18., -127., "侧前方"),
        CameraAngle::Side => (219., -143., "侧面"),
    };
    let theta = (26_f32 - cy).atan2(219. - cx);
    let local = |a: f32, b: f32| {
        (
            cx + a * theta.cos() - b * theta.sin(),
            cy + a * theta.sin() + b * theta.cos(),
        )
    };
    let reach = (219. - cx).hypot(26. - cy) - 76.;
    for sign in [-1., 1.] {
        line(
            canvas,
            local(30., sign * 9.),
            local(reach, sign * 39.),
            ink.rgba(150),
            3.,
        );
    }
    line(canvas, local(0., -25.), local(0., 25.), ink.rgba(255), 35.);
    line(
        canvas,
        local(23., -11.),
        local(23., 11.),
        ink.rgba(255),
        12.,
    );
    let (lx, ly) = if angle == CameraAngle::Front {
        (cx - 30., cy + 112.)
    } else {
        (cx - 139., cy + 12.)
    };
    label(canvas, caption, lx, ly, 32.);
    label(canvas, "机位", lx, ly + 41., 31.);
}

pub(super) fn draw_focus_stage(
    engine: &mut TextEngine,
    g: &Geometry,
    s: &SceneRender,
    t: f32,
    canvas: &mut Pixmap,
) {
    let p = &s.palette;
    let u = g.u;
    let x = g.margin;
    let w = g.content_w;
    let y = s.stage_top;
    let h = s.stage_bottom - y;
    let cx = x + w * 0.5;
    let cy = y + h * 0.5;
    let points = &s.stage.points;
    if let Some(angle) = s.stage.camera {
        camera_plan(
            engine,
            canvas,
            p,
            (cx, cy),
            (w / 780.).min(h / 580.),
            angle,
            if s.stage.kind == StageKind::StepFollow { 0.5 + 0.5 * t } else { t },
        );
        return;
    }
    if let Some(shot) = &s.demo {
        shot.draw(canvas, cx, (s.stage_bottom + g.rule_y + 36. * u) * 0.5, t);
        return;
    }
    let Some(first) = points.first() else {
        return;
    };
    let main = &first.block;
    let count = points.len();
    let clock = t * count as f32;
    let active = (clock as usize).min(count - 1);
    let beat = clock - active as f32;
    let enter = ease_out_cubic(beat * 4.);
    let ink = p.accent_text;
    if matches!(s.backdrop, Backdrop::Image(_)) {
        // Lower third recedes to leave an unobstructed photo, never a text panel.
        let a = 1. - ease_out_cubic((t - 0.68) * 4.);
        let top = s.stage_bottom - main.height() - 24. * u * t;
        engine.draw_block(canvas, main, x, top, p.fg, a, None);
        return;
    }
    match s.stage.kind {
        StageKind::Hook if count == 3 => {
            // Each beat replaces the last one; never stack three subtitle-like lines.
            let block = &points[active].block;
            let left = x + (1. - enter) * 0.045 * w;
            let top = cy - block.height() * 0.5;
            let rule = top + block.height() + 22. * u;
            let segment = w * 0.14;
            for i in 0..3 {
                let at = x + i as f32 * (segment + 12. * u);
                fill_rect_rgba(canvas, at, rule, segment, 8. * u, p.fg.rgba(44));
                if i <= active {
                    let length = if i == active { beat } else { 1. };
                    fill_rect_rgba(canvas, at, rule, segment * length, 8. * u, ink.rgba(224));
                }
            }
            engine.draw_block(canvas, block, left, top, p.fg, 1., None);
        }
        StageKind::Quote if s.stage.context_first => {
            let context = &points[1].block;
            let reveal = ease_out_cubic((t - 0.38) * 6.);
            let top = cy - (context.height() + main.height() + 38. * u) * 0.5;
            let inset = x + 0.06 * w;
            let context_top = (cy - context.height() * 0.5) * (1. - reveal) + top * reveal;
            engine.draw_block(canvas, context, inset, context_top, ink, 1., None);
            fill_rect_rgba(canvas, x, context_top, 7. * u, context.height() + reveal * (main.height() + 38. * u), ink.rgba(220));
            engine.draw_block(canvas, main, inset, top + context.height() + 38. * u, p.fg, reveal, None);
        }
        StageKind::Hook | StageKind::Quote => {
            let quote = s.stage.kind == StageKind::Quote;
            let dx = if quote {
                0.055 * w
            } else {
                (1. - ease_out_cubic(t * 6.)) * 0.05 * w
            };
            let extra = points.get(1).map_or(0., |v| v.block.height() + 42. * u);
            let top = cy - (main.height() + extra) * 0.5 + 18. * u * (1. - t);
            if quote {
                engine.draw_line(
                    canvas,
                    "“",
                    Weight::Bold,
                    225. * u,
                    x,
                    top + 58. * u,
                    ink,
                    0.,
                    0.26,
                );
                engine.draw_line(
                    canvas,
                    "”",
                    Weight::Bold,
                    225. * u,
                    x + w - 196. * u,
                    top + main.height() + 140. * u,
                    ink,
                    0.,
                    0.18,
                );
            } else {
                // A broad ink stroke tracks the last line, not a card border.
                let length = main.lines.last().map_or(0., |l| l.width);
                let bottom = top + main.height() - main.px * 0.28;
                fill_round_rect(
                    canvas,
                    x + dx,
                    bottom,
                    length * (0.10 + 0.90 * ease_out_cubic(1.6 * t)),
                    main.px * 0.15,
                    4. * u,
                    p.accent.rgba(120),
                );
            }
            engine.draw_block(canvas, main, x + dx, top, p.fg, 1., None);
            if let Some(second) = points.get(1) {
                let show = ease_out_cubic((t - 0.46) * 6.);
                engine.draw_block(
                    canvas,
                    &second.block,
                    x + dx,
                    top + main.height() + 36. * u + (1. - show) * 16. * u,
                    ink,
                    show,
                    None,
                );
            }
        }
        StageKind::StepFollow => {
            let current = &points[1].block;
            let gap = 74. * u;
            let top = cy - (main.height() + gap + current.height()) * 0.5;
            let left = x + 0.11 * w;
            let rail = x + 0.04 * w;
            let a = top + main.height() * 0.5;
            let b = top + main.height() + gap + current.height() * 0.5;
            let reveal = ease_out_cubic(t * 4.);
            stroke(canvas, &[(rail, a), (rail, b)], p.fg.rgba(54), 4. * u);
            stroke(
                canvas,
                &[(rail, a), (rail, a + (b - a) * reveal)],
                ink.rgba(210),
                4. * u,
            );
            stroke_circle(canvas, rail, a, 8. * u, ink.rgba(210), 5. * u);
            stroke_circle(
                canvas,
                rail,
                b,
                (10. + 5. * reveal) * u,
                ink.rgba(255),
                7. * u,
            );
            engine.draw_block(canvas, main, left, top, p.fg, 0.62, None);
            engine.draw_block(
                canvas,
                current,
                left + (1. - reveal) * 0.03 * w,
                top + main.height() + gap,
                p.fg,
                1.,
                None,
            );
        }
        StageKind::Steps | StageKind::Spotlight => {
            let steps = s.stage.kind == StageKind::Steps;
            if steps {
                // One full-size action at a time, not three miniature columns.
                for i in 0..count {
                    let start = x + i as f32 * w / count as f32;
                    let span = w / count as f32 - 14. * u;
                    fill_rect_rgba(canvas, start, y, span, 8. * u, p.fg.rgba(42));
                    fill_rect_rgba(
                        canvas,
                        start,
                        y,
                        span * clamp01(clock - i as f32),
                        8. * u,
                        ink.rgba(240),
                    );
                }
                engine.draw_line(
                    canvas,
                    ["01", "02", "03"][active],
                    Weight::Bold,
                    246. * u,
                    x,
                    y + 259. * u,
                    ink,
                    0.,
                    0.30,
                );
            } else {
                for i in 0..3 {
                    let phase = (t + i as f32 / 3.).fract();
                    stroke_circle(
                        canvas,
                        cx,
                        cy,
                        (160. + phase * 470.) * u,
                        ink.alpha(0.21 * (1. - phase)),
                        3. * u,
                    );
                }
            }
            let block = &points[active].block;
            let shift = (1. - enter) * 0.038 * w;
            let center = if steps { None } else { Some(cx + shift) };
            let top = cy - block.height() * 0.5 + if steps { 75. * u } else { 0. };
            engine.draw_block(canvas, block, x + shift, top, p.fg, 1., center);
        }
        StageKind::Number => {
            // These are moving brackets, not a progress gauge: never infer a
            // denominator, trend or intermediate numeric value from a label.
            let center = (cx, cy - 48. * u);
            for side in [0., PI] {
                arc(
                    canvas,
                    center,
                    262. * u,
                    side + 0.34 + t * 1.6,
                    1.7,
                    ink.rgba(110),
                    5. * u,
                );
                arc(
                    canvas,
                    center,
                    284. * u,
                    side - t,
                    0.8,
                    p.fg.rgba(58),
                    2. * u,
                );
            }
            engine.draw_block(
                canvas,
                main,
                0.,
                center.1 - main.height() * 0.5,
                ink,
                1.,
                Some(cx),
            );
            if let Some(label) = points.get(1) {
                engine.draw_block(
                    canvas,
                    &label.block,
                    0.,
                    s.stage_bottom - label.block.height(),
                    p.fg,
                    ease_out_cubic(t * 3.),
                    Some(cx),
                );
            }
        }
        StageKind::Compare => {
            let reveal = ease_out_cubic((t - 0.46) * 6.);
            let split = cy + (0.5 - reveal) * 36. * u;
            stroke(
                canvas,
                &[(x, split + 18. * u), (x + w, split - 18. * u)],
                ink.rgba(178),
                4. * u,
            );
            for (i, point) in points.iter().enumerate() {
                let a = if i == 0 { 1. } else { reveal };
                let mid = if i == 0 { y + h * 0.23 } else { y + h * 0.77 };
                let bx = x + 42. * u;
                if s.stage.correction {
                    let d = 17. * u;
                    if i == 0 {
                        stroke(
                            canvas,
                            &[(bx - d, mid - d), (bx + d, mid + d)],
                            p.fg.rgba(210),
                            6. * u,
                        );
                        stroke(
                            canvas,
                            &[(bx - d, mid + d), (bx + d, mid - d)],
                            p.fg.rgba(210),
                            6. * u,
                        );
                    } else {
                        stroke(
                            canvas,
                            &[(bx - d, mid), (bx, mid + d), (bx + 1.5 * d, mid - d)],
                            ink.alpha(a),
                            6. * u,
                        );
                    }
                } else {
                    engine.draw_line(
                        canvas,
                        ["A", "B"][i],
                        Weight::Bold,
                        58. * u,
                        x + 12. * u,
                        mid + 20. * u,
                        ink,
                        0.,
                        a,
                    );
                }
                engine.draw_block(
                    canvas,
                    &point.block,
                    x + 0.135 * w + (1. - a) * 0.02 * w,
                    mid - point.block.height() * 0.5,
                    p.fg,
                    a,
                    None,
                );
            }
        }
        StageKind::Checklist | StageKind::Diagram => {
            let flow = s.stage.kind == StageKind::Diagram;
            let row = h / count as f32;
            let node = |i: usize| {
                (
                    x + w * if flow && i % 2 == 1 { 0.225 } else { 0.055 },
                    y + (i as f32 + 0.5) * row,
                )
            };
            if flow {
                for i in 0..count - 1 {
                    let (ax, ay) = node(i);
                    let (bx, by) = node(i + 1);
                    let f = clamp01(clock - i as f32);
                    let end = (ax + (bx - ax) * f, ay + (by - ay) * f);
                    stroke(canvas, &[(ax, ay), (bx, by)], p.fg.rgba(55), 3. * u);
                    stroke(canvas, &[(ax, ay), end], ink.rgba(218), 5. * u);
                    fill_circle(canvas, end.0, end.1, 9. * u, ink.rgba(255));
                }
            }
            for (i, point) in points.iter().enumerate() {
                let (nx, ny) = node(i);
                let f = clamp01(clock - i as f32);
                let color = if i <= active { ink } else { p.fg };
                if flow {
                    fill_circle(canvas, nx, ny, 18. * u, color.rgba(255));
                    stroke_circle(canvas, nx, ny, (28. + f * 10.) * u, color.rgba(125), 3. * u);
                } else {
                    stroke_circle(canvas, nx, ny, 31. * u, p.fg.rgba(72), 3. * u);
                    arc(
                        canvas,
                        (nx, ny),
                        31. * u,
                        -PI * 0.5,
                        TAU * ease_out_cubic(f),
                        ink.rgba(236),
                        5. * u,
                    );
                    let d = 16. * u * ease_out_cubic((f - 0.32) * 3.);
                    if d > 0. {
                        stroke(
                            canvas,
                            &[
                                (nx - d, ny),
                                (nx - 3. * u, ny + d * 0.75),
                                (nx + d, ny - d * 0.65),
                            ],
                            ink.rgba(255),
                            6. * u,
                        );
                    }
                }
                let tx = if flow && i % 2 == 1 {
                    x + 0.29 * w
                } else if flow {
                    x + 0.19 * w
                } else {
                    x + 0.14 * w
                };
                engine.draw_block(
                    canvas,
                    &point.block,
                    tx,
                    ny - point.block.height() * 0.5,
                    if i == active { ink } else { p.fg },
                    if i <= active { 1. } else { 0.42 },
                    None,
                );
            }
        }
        StageKind::Demo => {}
    }
}
