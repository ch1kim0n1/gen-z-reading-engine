use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde_json::json;

use crate::inference::hardware_json;

pub type BenchResult<T> = Result<T, Box<dyn std::error::Error>>;

pub fn write_hardware_report(output: &Path) -> BenchResult<()> {
    write_report(
        output,
        &json!({
            "schema_version": 1,
            "benchmark": "hardware-detection",
            "hardware": hardware_json(),
            "captured_at": gzre_domain::utc_now_iso(),
        }),
    )
}

fn write_report(path: &Path, value: &serde_json::Value) -> BenchResult<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, serde_json::to_string_pretty(value)?)?;
    Ok(())
}

fn frame_stats(frames: &[f64]) -> serde_json::Value {
    let mut values = frames.to_vec();
    values.sort_by(f64::total_cmp);
    let mean = values.iter().sum::<f64>() / values.len().max(1) as f64;
    let percentile = |fraction: f64| {
        if values.is_empty() {
            0.0
        } else {
            values[(((values.len() - 1) as f64) * fraction).round() as usize]
        }
    };
    json!({
        "frames": values.len(),
        "mean_frame_ms": mean,
        "p50_frame_ms": percentile(0.50),
        "p95_frame_ms": percentile(0.95),
        "max_frame_ms": values.last().copied().unwrap_or_default(),
        "approx_fps": if mean > 0.0 { 1000.0 / mean } else { 0.0 },
    })
}

fn memory_bytes() -> u64 {
    let pid = sysinfo::Pid::from_u32(std::process::id());
    sysinfo::System::new_all()
        .ok()
        .and_then(|system| system.process(pid).map(|process| process.memory()))
        .unwrap_or(0)
}

fn report(
    framework: &str,
    seconds: f32,
    reduced_motion: bool,
    frames: &[f64],
) -> serde_json::Value {
    json!({
        "schema_version": 1,
        "benchmark": "ui-animation-graph",
        "framework": framework,
        "duration_seconds_requested": seconds,
        "reduced_motion": reduced_motion,
        "scene": "72-star animated cosmic field, 32-node knowledge graph, vector cover illustration, semantic theme palette switching",
        "hardware": hardware_json(),
        "process_memory_bytes_end": memory_bytes(),
        "frame_stats": frame_stats(frames),
        "accessibility_notes": accessibility_notes(framework),
        "limitations": [
            "short synthetic spike, not production workload",
            "window compositor and foreground state affect timings",
            "iced tick timing approximates update cadence rather than exact vsync frame completion",
            "accessibility notes are implementation inspection, not a passed screen-reader audit",
            "not a final framework selection"
        ],
        "captured_at": gzre_domain::utc_now_iso(),
    })
}

fn accessibility_notes(framework: &str) -> serde_json::Value {
    match framework {
        framework if framework.starts_with("egui") => json!({
            "accesskit_integration": "present in eframe dependency tree",
            "keyboard_navigation": "basic focus traversal available in widgets; not manually audited",
            "reduced_motion": "benchmark supports static mode"
        }),
        "iced" => json!({
            "accesskit_integration": "not established by this spike",
            "keyboard_navigation": "not manually audited",
            "reduced_motion": "benchmark supports static mode"
        }),
        _ => json!({}),
    }
}

pub fn run_egui(seconds: f32, reduced_motion: bool, output: PathBuf) -> BenchResult<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("gzre egui benchmark")
            .with_inner_size([900.0, 620.0]),
        ..Default::default()
    };
    eframe::run_native(
        "gzre-egui-benchmark",
        options,
        Box::new(move |_cc| {
            Ok(Box::new(EguiBenchmark::new(
                seconds,
                reduced_motion,
                output.clone(),
            )))
        }),
    )?;
    Ok(())
}

struct EguiBenchmark {
    start: Instant,
    last_frame: Option<Instant>,
    seconds: f32,
    reduced_motion: bool,
    output: PathBuf,
    frames: Vec<f64>,
    finished: bool,
}

impl EguiBenchmark {
    fn new(seconds: f32, reduced_motion: bool, output: PathBuf) -> Self {
        let now = Instant::now();
        Self {
            start: now,
            last_frame: None,
            seconds,
            reduced_motion,
            output,
            frames: Vec::new(),
            finished: false,
        }
    }

    fn finish(&mut self, ui: &egui::Ui) {
        if self.finished {
            return;
        }
        self.finished = true;
        let value = report(
            "egui/eframe",
            self.seconds,
            self.reduced_motion,
            &self.frames,
        );
        if let Err(error) = write_report(&self.output, &value) {
            eprintln!("failed to write benchmark report: {error}");
        }
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
    }
}

impl eframe::App for EguiBenchmark {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let now = Instant::now();
        if let Some(last_frame) = self.last_frame.replace(now) {
            let delta = now.duration_since(last_frame).as_secs_f64() * 1000.0;
            self.frames.push(delta);
        }
        let elapsed = now.duration_since(self.start).as_secs_f32();
        let phase = if self.reduced_motion { 0.0 } else { elapsed };

        egui::CentralPanel::default().show(ui, |ui| {
            let rect = ui.available_rect_before_wrap();
            let painter = ui.painter_at(rect);
            let palette_shift = ((elapsed as usize) % 3) as u8;
            let accent = [
                egui::Color32::from_rgb(119, 167, 255),
                egui::Color32::from_rgb(151, 214, 157),
                egui::Color32::from_rgb(230, 180, 120),
            ][usize::from(palette_shift)];
            painter.rect_filled(rect, 0.0, egui::Color32::from_rgb(7, 11, 24));
            paint_egui_scene(&painter, rect, phase, accent);
        });

        if elapsed >= self.seconds {
            self.finish(ui);
        } else if !self.reduced_motion {
            ui.ctx().request_repaint_after(Duration::from_millis(8));
        } else {
            ui.ctx().request_repaint_after(Duration::from_millis(250));
        }
    }
}

fn paint_egui_scene(painter: &egui::Painter, rect: egui::Rect, phase: f32, accent: egui::Color32) {
    for index in 0..72 {
        let x_seed = ((index * 37) % 101) as f32 / 101.0;
        let y_seed = ((index * 61) % 89) as f32 / 89.0;
        let drift = (phase * (0.006 + index as f32 * 0.00008)) % 1.0;
        let x = rect.left() + ((x_seed + drift) % 1.0) * rect.width();
        let y = rect.top() + y_seed * rect.height();
        painter.circle_filled(
            egui::pos2(x, y),
            0.8 + (index % 3) as f32 * 0.4,
            egui::Color32::from_rgba_unmultiplied(180, 202, 255, 130),
        );
    }

    let center = rect.center();
    let radius = rect.width().min(rect.height()) * 0.28;
    let mut points = Vec::new();
    for index in 0..32 {
        let angle = index as f32 / 32.0 * std::f32::consts::TAU + phase * 0.18;
        let ring = if index % 3 == 0 { 0.55 } else { 1.0 };
        points.push(egui::pos2(
            center.x + angle.cos() * radius * ring,
            center.y + angle.sin() * radius * ring,
        ));
    }
    for index in 0..points.len() {
        let next = (index + 5) % points.len();
        painter.line_segment(
            [points[index], points[next]],
            egui::Stroke::new(
                0.8,
                egui::Color32::from_rgba_unmultiplied(105, 132, 190, 90),
            ),
        );
    }
    for (index, point) in points.iter().enumerate() {
        painter.circle_filled(
            *point,
            4.0 + (index % 4) as f32,
            if index % 5 == 0 {
                accent
            } else {
                egui::Color32::from_rgb(220, 229, 255)
            },
        );
    }

    // Vector cover illustration proxy: cover card, celestial disc and terrain strokes.
    let cover = egui::Rect::from_min_size(
        egui::pos2(rect.right() - 190.0, rect.bottom() - 245.0),
        egui::vec2(135.0, 190.0),
    );
    painter.rect_filled(cover, 10.0, egui::Color32::from_rgb(24, 35, 61));
    painter.rect_stroke(
        cover,
        10.0,
        egui::Stroke::new(1.5, accent),
        egui::StrokeKind::Inside,
    );
    painter.circle_filled(
        egui::pos2(cover.center().x, cover.top() + 52.0),
        22.0,
        egui::Color32::from_rgb(232, 194, 116),
    );
    let terrain_a = [
        egui::pos2(cover.left() + 18.0, cover.bottom() - 48.0),
        egui::pos2(cover.center().x - 8.0, cover.bottom() - 112.0),
        egui::pos2(cover.center().x + 26.0, cover.bottom() - 48.0),
    ];
    for pair in terrain_a.windows(2) {
        painter.line_segment(
            [pair[0], pair[1]],
            egui::Stroke::new(3.0, egui::Color32::from_rgb(133, 190, 159)),
        );
    }
    let terrain_b = [
        egui::pos2(cover.center().x + 5.0, cover.bottom() - 48.0),
        egui::pos2(cover.center().x + 34.0, cover.bottom() - 88.0),
        egui::pos2(cover.right() - 18.0, cover.bottom() - 48.0),
    ];
    for pair in terrain_b.windows(2) {
        painter.line_segment(
            [pair[0], pair[1]],
            egui::Stroke::new(3.0, egui::Color32::from_rgb(104, 150, 199)),
        );
    }
}

pub fn run_iced(seconds: f32, reduced_motion: bool, output: PathBuf) -> BenchResult<()> {
    iced::application(
        move || IcedBenchmark::new(seconds, reduced_motion, output.clone()),
        IcedBenchmark::update,
        IcedBenchmark::view,
    )
    .theme(iced::Theme::Dark)
    .subscription(IcedBenchmark::subscription)
    .run()?;
    Ok(())
}

#[derive(Debug, Clone, Copy)]
enum IcedMessage {
    Tick,
}

struct IcedBenchmark {
    start: Instant,
    last_frame: Option<Instant>,
    seconds: f32,
    reduced_motion: bool,
    output: PathBuf,
    frames: Vec<f64>,
    phase: f32,
}

impl IcedBenchmark {
    fn new(seconds: f32, reduced_motion: bool, output: PathBuf) -> Self {
        let now = Instant::now();
        Self {
            start: now,
            last_frame: None,
            seconds,
            reduced_motion,
            output,
            frames: Vec::new(),
            phase: 0.0,
        }
    }

    fn update(&mut self, message: IcedMessage) -> iced::Task<IcedMessage> {
        match message {
            IcedMessage::Tick => {
                let now = Instant::now();
                if let Some(last_frame) = self.last_frame.replace(now) {
                    let delta = now.duration_since(last_frame).as_secs_f64() * 1000.0;
                    self.frames.push(delta);
                }
                if !self.reduced_motion {
                    self.phase = now.duration_since(self.start).as_secs_f32();
                }
                if now.duration_since(self.start).as_secs_f32() >= self.seconds {
                    let value = report("iced", self.seconds, self.reduced_motion, &self.frames);
                    if let Err(error) = write_report(&self.output, &value) {
                        eprintln!("failed to write benchmark report: {error}");
                    }
                    std::process::exit(0);
                }
            }
        }
        iced::Task::none()
    }

    fn view(&self) -> iced::Element<'_, IcedMessage> {
        use iced::widget::{canvas, container};
        container(canvas(self).width(iced::Fill).height(iced::Fill))
            .padding(0)
            .into()
    }

    fn subscription(&self) -> iced::Subscription<IcedMessage> {
        iced::time::every(Duration::from_millis(if self.reduced_motion {
            250
        } else {
            8
        }))
        .map(|_| IcedMessage::Tick)
    }
}

impl iced::widget::canvas::Program<IcedMessage> for IcedBenchmark {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &iced::Renderer,
        _theme: &iced::Theme,
        bounds: iced::Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<iced::widget::canvas::Geometry> {
        use iced::widget::canvas::{Frame, Path, Stroke};
        use iced::{Color, Point};

        let mut frame = Frame::new(renderer, bounds.size());
        frame.fill_rectangle(
            Point::ORIGIN,
            bounds.size(),
            Color::from_rgb(7.0 / 255.0, 11.0 / 255.0, 24.0 / 255.0),
        );
        for index in 0..72 {
            let x_seed = ((index * 37) % 101) as f32 / 101.0;
            let y_seed = ((index * 61) % 89) as f32 / 89.0;
            let drift = (self.phase * (0.006 + index as f32 * 0.00008)) % 1.0;
            let x = ((x_seed + drift) % 1.0) * bounds.width;
            let y = y_seed * bounds.height;
            frame.fill(
                &Path::circle(Point::new(x, y), 0.8 + (index % 3) as f32 * 0.4),
                Color::from_rgba(180.0 / 255.0, 202.0 / 255.0, 1.0, 0.5),
            );
        }

        let center = Point::new(bounds.width / 2.0, bounds.height / 2.0);
        let radius = bounds.width.min(bounds.height) * 0.28;
        let mut points = Vec::new();
        for index in 0..32 {
            let angle = index as f32 / 32.0 * std::f32::consts::TAU + self.phase * 0.18;
            let ring = if index % 3 == 0 { 0.55 } else { 1.0 };
            points.push(Point::new(
                center.x + angle.cos() * radius * ring,
                center.y + angle.sin() * radius * ring,
            ));
        }
        for index in 0..points.len() {
            let next = (index + 5) % points.len();
            frame.stroke(
                &Path::line(points[index], points[next]),
                Stroke::default()
                    .with_color(Color::from_rgba(
                        105.0 / 255.0,
                        132.0 / 255.0,
                        190.0 / 255.0,
                        0.35,
                    ))
                    .with_width(0.8),
            );
        }
        let accent = [
            Color::from_rgb(119.0 / 255.0, 167.0 / 255.0, 1.0),
            Color::from_rgb(151.0 / 255.0, 214.0 / 255.0, 157.0 / 255.0),
            Color::from_rgb(230.0 / 255.0, 180.0 / 255.0, 120.0 / 255.0),
        ][(self.phase as usize) % 3];
        for (index, point) in points.iter().enumerate() {
            frame.fill(
                &Path::circle(*point, 4.0 + (index % 4) as f32),
                if index % 5 == 0 {
                    accent
                } else {
                    Color::from_rgb(220.0 / 255.0, 229.0 / 255.0, 1.0)
                },
            );
        }

        // Vector cover illustration proxy: cover card, celestial disc and terrain strokes.
        let left = bounds.width - 190.0;
        let top = bounds.height - 245.0;
        frame.fill_rectangle(
            Point::new(left, top),
            iced::Size::new(135.0, 190.0),
            Color::from_rgb(24.0 / 255.0, 35.0 / 255.0, 61.0 / 255.0),
        );
        frame.fill(
            &Path::circle(Point::new(left + 67.5, top + 52.0), 22.0),
            Color::from_rgb(232.0 / 255.0, 194.0 / 255.0, 116.0 / 255.0),
        );
        frame.stroke(
            &Path::line(
                Point::new(left + 18.0, top + 142.0),
                Point::new(left + 59.5, top + 78.0),
            ),
            Stroke::default()
                .with_color(Color::from_rgb(133.0 / 255.0, 190.0 / 255.0, 159.0 / 255.0))
                .with_width(3.0),
        );
        frame.stroke(
            &Path::line(
                Point::new(left + 59.5, top + 78.0),
                Point::new(left + 93.5, top + 142.0),
            ),
            Stroke::default()
                .with_color(Color::from_rgb(133.0 / 255.0, 190.0 / 255.0, 159.0 / 255.0))
                .with_width(3.0),
        );
        frame.stroke(
            &Path::line(
                Point::new(left + 72.5, top + 142.0),
                Point::new(left + 101.5, top + 102.0),
            ),
            Stroke::default()
                .with_color(Color::from_rgb(104.0 / 255.0, 150.0 / 255.0, 199.0 / 255.0))
                .with_width(3.0),
        );
        frame.stroke(
            &Path::line(
                Point::new(left + 101.5, top + 102.0),
                Point::new(left + 117.0, top + 142.0),
            ),
            Stroke::default()
                .with_color(Color::from_rgb(104.0 / 255.0, 150.0 / 255.0, 199.0 / 255.0))
                .with_width(3.0),
        );
        vec![frame.into_geometry()]
    }
}
