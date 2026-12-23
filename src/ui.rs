//! La fenêtre : un petit panneau de verre sombre, posé au premier plan. Il se réduit à un seul bouton.
use crate::etat::{self, Phase, State};
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontFamily, FontId, Painter, Pos2, Rect, Response, Sense, Stroke, Ui, Vec2, ViewportCommand};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Marge laissée à l'ombre autour du verre.
const AIR: f32 = 16.0;
const FULL: Vec2 = vec2(316.0, 210.0);
const SMALL: Vec2 = vec2(252.0, 82.0);
const TEXT: Color32 = Color32::from_rgb(244, 245, 247);
const INK: Color32 = Color32::from_rgb(10, 11, 14);

fn white(a: f32) -> Color32 {
    Color32::from_white_alpha((a.clamp(0.0, 1.0) * 255.0) as u8)
}

enum Setup {
    Needed,
    Working(Receiver<Result<(), String>>),
    Done,
}

struct App {
    setup: Setup,
    small: bool,
    state: State,
    /// Coupure demandée d'ici, pas encore vue par la tâche.
    asked: Option<Instant>,
    /// Résultat affiché un moment.
    shown: Option<Instant>,
    note: String,
    game: (bool, bool),
    #[cfg_attr(not(windows), allow(dead_code))]
    looked: Option<Instant>,
    keys: Receiver<()>,
    /// Images dessinées depuis l'ouverture.
    drawn: u32,
    #[cfg(windows)]
    grab: Option<crate::win::Grab>,
}

pub fn run() {
    // Machines d'essai sans carte graphique : tout se déroule, sauf l'affichage.
    #[cfg(feature = "essai")]
    if std::env::var_os("MHUR_SANS_FENETRE").is_some() {
        return std::thread::sleep(Duration::from_secs(60));
    }
    let viewport = egui::ViewportBuilder::default().with_title("MHUR Live").with_inner_size(FULL).with_resizable(false).with_decorations(false).with_transparent(true).with_always_on_top().with_icon(icon());
    let options = eframe::NativeOptions {
        viewport,
        centered: true,
        #[cfg(feature = "essai")]
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };
    let (tx, keys) = channel();
    let r = eframe::run_native("MHUR Live", options, Box::new(move |cc| {
        fonts(&cc.egui_ctx);
        listen(cc.egui_ctx.clone(), tx);
        Ok(Box::new(App::new(keys)))
    }));
    if let Err(e) = r {
        let t = format!("La fenêtre n'a pas pu s'ouvrir : la carte graphique ne répond pas comme prévu.\n\n{e}");
        #[cfg(windows)]
        crate::win::say(&t);
        #[cfg(not(windows))]
        eprintln!("{t}");
    }
}

#[cfg(windows)]
fn listen(ctx: egui::Context, tx: Sender<()>) {
    crate::win::hotkey(move || {
        let _ = tx.send(());
        ctx.request_repaint();
    });
}
#[cfg(not(windows))]
fn listen(_: egui::Context, _: Sender<()>) {}

fn icon() -> egui::IconData {
    eframe::icon_data::from_png_bytes(include_bytes!("../icone.png")).unwrap_or_default()
}

fn fonts(ctx: &egui::Context) {
    let mut f = egui::FontDefinitions::default();
    for (name, file, family) in [("segoe", "segoeui.ttf", FontFamily::Proportional), ("segoe-gras", "seguisb.ttf", FontFamily::Name("gras".into()))] {
        let base = f.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
        let list = f.families.entry(family).or_insert(base);
        if let Ok(b) = std::fs::read(format!("C:\\Windows\\Fonts\\{file}")) {
            f.font_data.insert(name.into(), Arc::new(egui::FontData::from_owned(b)));
            list.insert(0, name.into());
        }
    }
    ctx.set_fonts(f);
    ctx.set_theme(egui::Theme::Dark);
}
fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("gras".into()))
}

// ---------------- Verre ----------------

/// Contour d'un rectangle arrondi, avec la direction vers l'extérieur en chaque point.
fn outline(r: Rect, radius: f32) -> Vec<(Pos2, Vec2)> {
    let k = radius.min(r.width() / 2.0).min(r.height() / 2.0);
    let mut v = vec![];
    let corners = [(pos2(r.left() + k, r.top() + k), 180.0f32), (pos2(r.right() - k, r.top() + k), 270.0), (pos2(r.right() - k, r.bottom() - k), 0.0), (pos2(r.left() + k, r.bottom() - k), 90.0)];
    for (i, (c, from)) in corners.iter().enumerate() {
        for s in 0..=14 {
            let a = (from + 90.0 * s as f32 / 14.0).to_radians();
            let n = vec2(a.cos(), a.sin());
            v.push((*c + n * k, n));
        }
        // Les bords droits sont découpés, pour que la lumière y glisse.
        let (a, n) = v[v.len() - 1];
        let next = corners[(i + 1) % 4];
        let b = next.0 + vec2(next.1.to_radians().cos(), next.1.to_radians().sin()) * k;
        v.extend((1..10).map(|j| (a.lerp(b, j as f32 / 10.0), n)));
    }
    v
}

/// Bande qui suit le contour, d'un écart à l'autre, avec une couleur de chaque côté. D'un seul tenant : aucun point ne ressort.
fn band(m: &mut egui::Mesh, edge: &[(Pos2, Vec2)], from: f32, to: f32, color: impl Fn(usize) -> (Color32, Color32)) {
    let start = m.vertices.len() as u32;
    for (i, (q, n)) in edge.iter().enumerate() {
        let (a, b) = color(i);
        m.colored_vertex(*q + *n * from, a);
        m.colored_vertex(*q + *n * to, b);
    }
    let n = edge.len() as u32;
    for i in 0..n {
        let (a, b) = (start + 2 * i, start + 2 * ((i + 1) % n));
        m.add_triangle(a, a + 1, b);
        m.add_triangle(a + 1, b + 1, b);
    }
}

/// Remplit la forme avec une couleur qui dépend de l'endroit, et un bord adouci.
fn fill(p: &Painter, edge: &[(Pos2, Vec2)], center: Pos2, color: impl Fn(Pos2) -> Color32) {
    let mut m = egui::Mesh::default();
    m.colored_vertex(center, color(center));
    for (q, n) in edge {
        m.colored_vertex(*q - *n * 0.5, color(*q));
    }
    let n = edge.len() as u32;
    (0..n).for_each(|i| m.add_triangle(0, 1 + i, 1 + (i + 1) % n));
    band(&mut m, edge, -0.5, 0.5, |i| (color(edge[i].0), Color32::TRANSPARENT));
    p.add(egui::Shape::mesh(m));
}

/// Liseré : la lumière vient d'en haut à gauche et ressort en face, comme dans du verre épais.
fn rim(p: &Painter, r: Rect, radius: f32, strength: f32) {
    let edge = outline(r.shrink(0.6), radius);
    let light = vec2(-0.55, -0.83);
    let shine = |i: usize| {
        let (a, n) = edge[i];
        let across = ((a.x - r.left()) / r.width()).clamp(0.0, 1.0);
        let d = n.dot(light);
        let glow = if d > 0.0 { d * d * (0.62 - 0.40 * across) } else { d * d * 0.26 * across };
        white((0.075 + glow) * strength)
    };
    let mut m = egui::Mesh::default();
    band(&mut m, &edge, 0.9, 0.35, |i| (Color32::TRANSPARENT, shine(i)));
    band(&mut m, &edge, 0.35, -0.35, |i| (shine(i), shine(i)));
    band(&mut m, &edge, -0.35, -1.0, |i| (shine(i), Color32::TRANSPARENT));
    p.add(egui::Shape::mesh(m));
}

/// Panneau de verre sombre : ombre, matière, reflet, liseré.
fn glass(p: &Painter, r: Rect, radius: f32) {
    for i in 0..9 {
        let g = i as f32 * 1.5;
        p.rect_filled(r.expand(g).translate(vec2(0.0, 2.5)), radius + g, Color32::from_black_alpha(13));
    }
    let edge = outline(r, radius);
    fill(p, &edge, r.center(), |q| {
        let t = ((q.y - r.top()) / r.height()).clamp(0.0, 1.0);
        let v = |a: f32, b: f32| (a + (b - a) * t) as u8;
        Color32::from_rgba_unmultiplied(v(30.0, 10.0), v(31.0, 11.0), v(36.0, 14.0), 232)
    });
    // Reflet : une nappe de lumière en haut à gauche, qui s'éteint.
    let sheen = r.shrink(1.0);
    let s = outline(sheen, radius - 1.0);
    fill(p, &s, sheen.left_top() + vec2(sheen.width() * 0.30, sheen.height() * 0.32), |q| {
        let d = ((q - r.left_top()) / r.size()).length();
        white((0.105 - 0.12 * d).max(0.0))
    });
    rim(p, r, radius, 1.0);
}

/// Bouton : verre blanc (l'action), ou verre sombre.
fn button(ui: &mut Ui, r: Rect, text: &str, bright: bool, on: bool) -> bool {
    let resp = ui.interact(r, ui.scope_id().with((text.len(), r.min.x as i32, r.min.y as i32)), if on { Sense::click() } else { Sense::hover() });
    let how = ui.ctx().animate_bool(resp.id, on && resp.hovered());
    let r = if resp.is_pointer_button_down_on() { r.shrink(1.2) } else { r };
    let p = ui.painter();
    let (radius, edge) = (r.height() / 2.0, outline(r, r.height() / 2.0));
    let dim = if on { 1.0 } else { 0.45 };
    if bright {
        for i in 1..=6 {
            let g = i as f32 * 1.1;
            p.rect_filled(r.expand(g), radius + g, white((0.010 + 0.014 * how) * dim));
        }
        fill(p, &edge, r.center(), |q| {
            let t = (q.y - r.top()) / r.height();
            white((0.97 - 0.20 * t + 0.10 * how).min(1.0) * dim)
        });
        rim(p, r, radius, 1.3);
    } else {
        fill(p, &edge, r.center(), |q| white(0.115 - 0.055 * (q.y - r.top()) / r.height() + 0.06 * how));
        rim(p, r, radius, 0.9);
    }
    p.text(r.center(), Align2::CENTER_CENTER, text, bold(15.0), if bright { INK } else { TEXT });
    if on { resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() } else { false }
}

/// Petit bouton rond de la barre du haut, dessiné par `draw`.
fn small(ui: &mut Ui, at: Pos2, id: &str, draw: impl Fn(&Painter, Pos2, Stroke)) -> Response {
    let r = Rect::from_center_size(at, vec2(26.0, 26.0));
    let resp = ui.interact(r, ui.scope_id().with(id), Sense::click());
    let how = ui.ctx().animate_bool(resp.id, resp.hovered());
    ui.painter().circle_filled(at, 12.0, white(0.10 * how));
    draw(ui.painter(), at, Stroke::new(1.6, white(0.5 + 0.45 * how)));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

// ---------------- Application ----------------

impl App {
    fn new(keys: Receiver<()>) -> App {
        #[cfg(windows)]
        let ready = crate::win::is_ready();
        #[cfg(not(windows))]
        let ready = std::env::var("MHUR_DEMO").as_deref() != Ok("neuf");
        let mut a = App { setup: if ready { Setup::Done } else { Setup::Needed }, small: false, state: State::default(), asked: None, shown: None, note: String::new(), game: (true, false), looked: None, keys, drawn: 0, #[cfg(windows)] grab: None };
        a.demo();
        a
    }

    /// Développement : montre chaque vue sans Windows (MHUR_DEMO=neuf, pret, coupe, fini, petit).
    fn demo(&mut self) {
        #[cfg(not(windows))]
        match std::env::var("MHUR_DEMO").as_deref() {
            Ok("coupe") => (self.game.1, self.state) = (true, State { phase: Phase::Cut, at: etat::now() - 900, closed: 3, ..Default::default() }),
            Ok("fini") => (self.game.1, self.shown, self.state) = (true, Some(Instant::now()), State { phase: Phase::Done, closed: 4, ..Default::default() }),
            Ok("petit") => (self.game.1, self.small) = (true, true),
            Ok("absent") => {}
            _ => self.game.1 = true,
        }
    }

    fn cut(&mut self) {
        if self.state.phase == Phase::Cut || self.asked.is_some() || !matches!(self.setup, Setup::Done) {
            return;
        }
        self.note.clear();
        self.shown = None;
        #[cfg(windows)]
        match crate::win::start_cut() {
            Ok(()) => self.asked = Some(Instant::now()),
            Err(e) => self.note = format!("{e:#}"),
        }
        #[cfg(not(windows))]
        {
            self.asked = Some(Instant::now());
        }
    }

    fn follow(&mut self) {
        #[cfg(windows)]
        {
            if self.looked.map(|t| t.elapsed() > Duration::from_secs(2)).unwrap_or(true) {
                self.looked = Some(Instant::now());
                self.game = crate::win::seen();
            }
            let (now, s) = (etat::now(), etat::load());
            // Une coupure finie depuis longtemps, ou interrompue net, n'est plus d'actualité.
            let fresh = now.saturating_sub(s.at) < 10_000;
            if fresh && s != self.state {
                if s.phase != Phase::Cut && (self.asked.is_some() || self.state.phase == Phase::Cut) {
                    self.shown = Some(Instant::now());
                }
                if self.asked.map(|t| now.saturating_sub(s.at) <= t.elapsed().as_millis() as u64 + 1500).unwrap_or(false) {
                    self.asked = None;
                }
                self.state = s;
            } else if !fresh && self.state.phase == Phase::Cut {
                self.state = State::default();
            }
            if self.asked.map(|t| t.elapsed() > Duration::from_secs(8)).unwrap_or(false) {
                self.asked = None;
                self.note = "La tâche de Windows ne répond pas".into();
            }
        }
        if let Setup::Working(r) = &self.setup {
            if let Ok(r) = r.try_recv() {
                self.setup = if r.is_ok() { Setup::Done } else { Setup::Needed };
                self.note = r.err().unwrap_or_default();
            }
        }
        if self.shown.map(|t| t.elapsed() > Duration::from_secs(10)).unwrap_or(false) {
            self.shown = None;
        }
        if self.keys.try_recv().is_ok() {
            self.cut();
        }
    }

    fn allow(&mut self, ctx: &egui::Context) {
        let (tx, rx) = channel();
        self.note.clear();
        self.setup = Setup::Working(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            #[cfg(windows)]
            let r = crate::win::as_admin("--installer").map_err(|e| format!("{e:#}"));
            #[cfg(not(windows))]
            let r = Ok(());
            let _ = tx.send(r);
            ctx.request_repaint();
        });
    }

    /// Une ligne sous le bouton : ce qui se passe, en clair.
    fn line(&self) -> String {
        if !self.note.is_empty() {
            return self.note.clone();
        }
        let s = &self.state;
        match (&self.setup, s.phase) {
            (Setup::Needed, _) => "Windows demandera votre accord, une seule fois.".into(),
            (Setup::Working(_), _) => "Répondez à la question de Windows…".into(),
            (_, Phase::Cut) => "Pour le jeu seulement.".into(),
            _ if self.shown.is_some() => match s.phase {
                Phase::Absent => "Le jeu n'est pas ouvert.".into(),
                Phase::Failed => s.error.clone(),
                _ if s.closed == 0 => "Aucune connexion du jeu à fermer.".into(),
                _ => format!("{} fermée{}. Vous pouvez revenir.", conn(s.closed), if s.closed > 1 { "s" } else { "" }),
            },
            _ => "Ctrl + Alt + F9 marche aussi pendant le jeu.".into(),
        }
    }
}

fn conn(n: u32) -> String {
    format!("{n} connexion{}", if n > 1 { "s" } else { "" })
}

impl eframe::App for App {
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        [0.0; 4]
    }

    #[cfg_attr(not(windows), allow(unused_variables))]
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        #[cfg(windows)]
        let window = frame.winit_window().cloned();
        #[cfg(windows)]
        if let Some(w) = &window {
            // La fenêtre se montre après la première image, ce qui défait une partie de ces réglages.
            crate::win::dress(w, self.drawn < 4);
        }
        if self.drawn == 0 && self.small {
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(SMALL));
        }
        self.drawn = self.drawn.saturating_add(1);
        if self.drawn < 5 {
            ctx.request_repaint();
        }
        self.follow();
        let busy = self.state.phase == Phase::Cut || self.asked.is_some();
        ctx.request_repaint_after(Duration::from_millis(if busy { 100 } else { 700 }));

        let r = Rect::from_min_size(Pos2::ZERO, if self.small { SMALL } else { FULL }).shrink(AIR);
        glass(ui.painter(), r, if self.small { r.height() / 2.0 } else { 24.0 });
        // Tout le verre sert à déplacer la fenêtre.
        let held = ui.interact(r, ui.scope_id().with("verre"), Sense::drag());
        #[cfg(windows)]
        if let Some(w) = &window {
            if held.drag_started() {
                self.grab = crate::win::grab(w);
            } else if let (true, Some(g)) = (held.dragged(), self.grab) {
                crate::win::follow(w, g);
            }
            if held.dragged() {
                ctx.request_repaint();
            }
        }
        #[cfg(not(windows))]
        if held.drag_started() {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }

        let (label, bright, on) = match (&self.setup, busy) {
            (Setup::Needed, _) => ("Autoriser".to_string(), true, true),
            (Setup::Working(_), _) => ("Un instant…".into(), false, false),
            (_, true) if self.state.phase == Phase::Cut => ("Déconnexion…".into(), false, false),
            (_, true) => ("Un instant…".into(), false, false),
            _ => ("Quitter le groupe".into(), true, true),
        };
        let resize = |s: Vec2| ctx.send_viewport_cmd(ViewportCommand::InnerSize(s));
        let hit = if self.small {
            let hit = button(ui, Rect::from_min_max(r.min + vec2(7.0, 7.0), pos2(r.right() - 38.0, r.bottom() - 7.0)), &label, bright, on);
            if small(ui, pos2(r.right() - 20.0, r.center().y), "agrandir", |p, c, s| {
                p.line_segment([c + vec2(-4.5, 2.2), c + vec2(0.0, -2.3)], s);
                p.line_segment([c + vec2(0.0, -2.3), c + vec2(4.5, 2.2)], s);
            }).clicked() {
                self.small = false;
                resize(FULL);
            }
            hit
        } else {
            let p = ui.painter().clone();
            let x = r.left() + 20.0;
            p.text(pos2(x, r.top() + 25.0), Align2::LEFT_CENTER, "MHUR Live", bold(16.5), TEXT);
            if small(ui, pos2(r.right() - 24.0, r.top() + 25.0), "fermer", |p, c, s| {
                p.line_segment([c - vec2(4.0, 4.0), c + vec2(4.0, 4.0)], s);
                p.line_segment([c + vec2(-4.0, 4.0), c + vec2(4.0, -4.0)], s);
            }).clicked() {
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            if small(ui, pos2(r.right() - 52.0, r.top() + 25.0), "réduire", |p, c, s| {
                p.line_segment([c - vec2(4.5, 0.0), c + vec2(4.5, 0.0)], s);
            }).clicked() {
                self.small = true;
                resize(SMALL);
            }
            let (dot, said) = match self.game {
                (false, _) => (Color32::from_rgb(255, 210, 122), "Jeu introuvable dans Steam"),
                (_, true) => (Color32::from_rgb(126, 226, 184), "Jeu ouvert"),
                _ => (white(0.35), "Jeu fermé"),
            };
            p.circle_filled(pos2(x + 4.0, r.top() + 55.0), 6.5, dot.gamma_multiply(0.18));
            p.circle_filled(pos2(x + 4.0, r.top() + 55.0), 3.4, dot);
            p.text(pos2(x + 17.0, r.top() + 55.0), Align2::LEFT_CENTER, said, FontId::proportional(13.0), white(0.66));
            let hit = button(ui, Rect::from_min_size(pos2(r.left() + 16.0, r.top() + 78.0), vec2(r.width() - 32.0, 46.0)), &label, bright, on);
            let mut job = egui::text::LayoutJob::simple(self.line(), FontId::proportional(12.0), white(0.55), r.width() - 32.0);
            job.halign = egui::Align::Center;
            let g = p.layout_job(job);
            p.galley(pos2(r.center().x, r.bottom() - 11.0 - g.size().y), g, TEXT);
            hit
        };
        if hit {
            match &self.setup {
                Setup::Needed => self.allow(&ctx),
                _ => self.cut(),
            }
        }
    }
}
