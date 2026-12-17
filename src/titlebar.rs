//! Barre de titre intégrée à l'app (la fenêtre n'a plus de cadre Windows) : bande invisible en
//! haut pour déplacer la fenêtre (double-clic : agrandir / restaurer), boutons réduire,
//! agrandir et fermer en haut à droite, bords pour redimensionner.
//!
//! Option « Fusionner avec le système » (Réglages › Apparence) : la fenêtre reprend le cadre du
//! système (coins arrondis, boutons, déplacement, redimensionnement) ; la bande ne garde alors que
//! les boutons propres à l'app (détacher, épingle), calés à droite.
//!
//! Trois variantes, même dessin :
//! - [`show`] : fenêtre principale ;
//! - [`show_with_detach`] : fenêtre principale + bouton « Ouvrir dans une fenêtre » (onglet ouvert) ;
//! - [`show_float`] : fenêtre d'un onglet détaché (titre, épingle « toujours au premier plan »).

use eframe::egui::viewport::ResizeDirection;
use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Sense, Stroke, ViewportCommand, vec2};

use std::sync::atomic::{AtomicBool, Ordering};

use crate::theme;

/// Cadre du système actif (option « Fusionner avec le système »).
static SYSTEM_FRAME: AtomicBool = AtomicBool::new(false);

/// Cadre du système demandé pour les fenêtres de l'app.
pub fn system_frame() -> bool {
    SYSTEM_FRAME.load(Ordering::Relaxed)
}

/// Applique l'option « Fusionner avec le système » à la fenêtre principale (sans effet si rien
/// ne change). Les fenêtres détachées suivent via [`sync_system_frame`].
pub fn apply_system_frame(ctx: &egui::Context, on: bool) {
    if SYSTEM_FRAME.swap(on, Ordering::Relaxed) != on {
        ctx.send_viewport_cmd(ViewportCommand::Decorations(on));
    }
}

/// Fenêtre détachée (dans sa propre image) : reprend le cadre demandé quand l'option change
/// alors qu'elle est ouverte (son cadre n'est sinon donné qu'à sa création).
pub fn sync_system_frame(ctx: &egui::Context) {
    let on = system_frame();
    let id = egui::Id::unique(("wt_system_frame", ctx.viewport_id()));
    if ctx.data(|d| d.get_temp::<bool>(id)) != Some(on) {
        ctx.data_mut(|d| d.insert_temp(id, on));
        ctx.send_viewport_cmd(ViewportCommand::Decorations(on));
    }
}

/// Hauteur de la bande de déplacement.
pub const HEIGHT: f32 = 32.0;
const BUTTON_W: f32 = 46.0;
/// Épaisseur des bords de redimensionnement.
const EDGE: f32 = 5.0;

#[derive(Clone, Copy)]
enum Button {
    Minimize,
    Maximize,
    Close,
}

/// Bouton en plus, à gauche de « Réduire ».
enum Extra<'a> {
    None,
    /// Détacher l'onglet ouvert ; mis à `true` au clic.
    Detach(&'a mut bool),
    /// Fenêtre détachée : titre affiché, épingle « toujours au premier plan ».
    Float {
        title: &'a str,
        on_top: &'a mut bool,
    },
}

/// Fenêtre principale.
pub fn show(ctx: &egui::Context, window: Rect) {
    show_inner(ctx, window, Extra::None);
}

/// Fenêtre principale, avec le bouton qui ouvre l'onglet affiché dans sa propre fenêtre.
/// Renvoie `true` au clic.
pub fn show_with_detach(ctx: &egui::Context, window: Rect) -> bool {
    let mut clicked = false;
    show_inner(ctx, window, Extra::Detach(&mut clicked));
    clicked
}

/// Fenêtre d'un onglet détaché (la fermer ramène l'onglet dans WorkTable).
pub fn show_float(ctx: &egui::Context, window: Rect, title: &str, on_top: &mut bool) {
    show_inner(ctx, window, Extra::Float { title, on_top });
}

fn show_inner(ctx: &egui::Context, window: Rect, mut extra: Extra) {
    let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
    let floating = matches!(extra, Extra::Float { .. });
    let system = system_frame();
    egui::Area::new(egui::Id::unique("wt_titlebar")).order(egui::Order::Foreground).fixed_pos(window.min).show(ctx, |ui| {
        let bar = Rect::from_min_size(window.min, vec2(window.width(), HEIGHT));
        // Cadre du système : ses boutons remplacent les nôtres, les boutons de l'app passent à droite.
        let own = if system { 0.0 } else { 3.0 * BUTTON_W };
        let buttons = Rect::from_min_max(Pos2::new(bar.right() - own, bar.top()), bar.max);
        let extra_w = if matches!(extra, Extra::None) { 0.0 } else { BUTTON_W };
        let extra_rect = Rect::from_min_size(Pos2::new(buttons.left() - BUTTON_W, bar.top()), vec2(BUTTON_W, HEIGHT));
        match &mut extra {
            Extra::None => {}
            Extra::Detach(clicked) => {
                let resp = ui
                    .interact(extra_rect, egui::Id::unique("wt_titlebar_detach"), Sense::click())
                    .on_hover_text(t!("Ouvrir cet onglet dans une nouvelle fenêtre", "Open this tab in a new window"));
                if resp.hovered() {
                    ui.painter().rect_filled(extra_rect, CornerRadius::ZERO, theme::overlay(22));
                }
                detach_icon(ui.painter(), extra_rect.center(), if resp.hovered() { theme::TEXT() } else { theme::TEXT_MUTED() });
                if resp.clicked() {
                    **clicked = true;
                }
            }
            Extra::Float { title, on_top } => {
                // Cadre du système : le titre y est déjà.
                if !system {
                    ui.painter().text(Pos2::new(bar.left() + 14.0, bar.center().y), egui::Align2::LEFT_CENTER, *title, egui::FontId::proportional(12.5), theme::TEXT_MUTED());
                }
                // Épingle : garde la fenêtre au-dessus des autres (allumée quand c'est le cas).
                let tip = if **on_top { t!("Ne plus garder au premier plan", "Stop keeping on top") } else { t!("Toujours au premier plan", "Always on top") };
                let resp = ui.interact(extra_rect, egui::Id::unique("wt_titlebar_pin"), Sense::click()).on_hover_text(tip);
                let p = ui.painter();
                if **on_top {
                    p.rect_filled(extra_rect, CornerRadius::ZERO, theme::overlay(16));
                } else if resp.hovered() {
                    p.rect_filled(extra_rect, CornerRadius::ZERO, theme::overlay(22));
                }
                pin_icon(p, extra_rect.center(), if **on_top { theme::TEXT() } else { theme::TEXT_MUTED() }, **on_top);
                if resp.clicked() {
                    **on_top = !**on_top;
                }
            }
        }
        // Cadre du système : déplacement, boutons et bords sont les siens.
        if system {
            return;
        }
        // Déplacement : toute la bande sauf les boutons.
        let drag = Rect::from_min_max(bar.min, Pos2::new(buttons.left() - extra_w, bar.bottom()));
        let resp = ui.interact(drag, egui::Id::unique("wt_titlebar_drag"), Sense::click_and_drag());
        if resp.double_clicked() {
            ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
        } else if resp.drag_started_by(egui::PointerButton::Primary) {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }
        for (i, b) in [Button::Minimize, Button::Maximize, Button::Close].into_iter().enumerate() {
            let r = Rect::from_min_size(Pos2::new(buttons.left() + i as f32 * BUTTON_W, bar.top()), vec2(BUTTON_W, HEIGHT));
            let resp = ui.interact(r, egui::Id::unique(("wt_titlebar_btn", i)), Sense::click());
            let tip = match b {
                Button::Minimize => t!("Réduire", "Minimise"),
                Button::Maximize if maximized => t!("Restaurer", "Restore"),
                Button::Maximize => t!("Agrandir", "Maximise"),
                Button::Close if floating => t!("Fermer (l'onglet revient dans WorkTable)", "Close (the tab goes back into WorkTable)"),
                Button::Close if cfg!(windows) => t!("Fermer (WorkTable reste en arrière-plan)", "Close (WorkTable keeps running in the background)"),
                Button::Close => t!("Fermer", "Close"),
            };
            let resp = resp.on_hover_text(tip);
            let p = ui.painter();
            let mut ink = theme::TEXT_MUTED();
            if resp.hovered() {
                let fill = if matches!(b, Button::Close) { Color32::from_rgb(196, 43, 28) } else { theme::overlay(22) };
                p.rect_filled(r, CornerRadius::ZERO, fill);
                ink = if matches!(b, Button::Close) { Color32::WHITE } else { theme::TEXT() };
            }
            let c = r.center();
            let s = Stroke::new(1.0, ink);
            match b {
                Button::Minimize => {
                    p.line_segment([c + vec2(-5.0, 0.5), c + vec2(5.0, 0.5)], s);
                }
                Button::Maximize if maximized => {
                    p.rect_stroke(Rect::from_center_size(c + vec2(-1.0, 1.0), vec2(8.0, 8.0)), CornerRadius::same(1), s, egui::StrokeKind::Middle);
                    p.line_segment([c + vec2(-2.0, -4.0), c + vec2(5.0, -4.0)], s);
                    p.line_segment([c + vec2(5.0, -4.0), c + vec2(5.0, 3.0)], s);
                }
                Button::Maximize => {
                    p.rect_stroke(Rect::from_center_size(c, vec2(10.0, 10.0)), CornerRadius::same(1), s, egui::StrokeKind::Middle);
                }
                Button::Close => {
                    p.line_segment([c + vec2(-5.0, -5.0), c + vec2(5.0, 5.0)], s);
                    p.line_segment([c + vec2(-5.0, 5.0), c + vec2(5.0, -5.0)], s);
                }
            }
            if resp.clicked() {
                ctx.send_viewport_cmd(match b {
                    Button::Minimize => ViewportCommand::Minimized(true),
                    Button::Maximize => ViewportCommand::Maximized(!maximized),
                    Button::Close => ViewportCommand::Close,
                });
            }
        }

        // Redimensionnement par les bords et les coins (fenêtre non agrandie).
        if !maximized {
            let w = window;
            let edges = [
                (Rect::from_min_max(w.min, Pos2::new(w.min.x + EDGE * 2.0, w.min.y + EDGE * 2.0)), ResizeDirection::NorthWest, egui::CursorIcon::ResizeNorthWest),
                (
                    Rect::from_min_max(Pos2::new(w.max.x - EDGE * 2.0, w.min.y), Pos2::new(w.max.x, w.min.y + EDGE * 2.0)),
                    ResizeDirection::NorthEast,
                    egui::CursorIcon::ResizeNorthEast,
                ),
                (
                    Rect::from_min_max(Pos2::new(w.min.x, w.max.y - EDGE * 2.0), Pos2::new(w.min.x + EDGE * 2.0, w.max.y)),
                    ResizeDirection::SouthWest,
                    egui::CursorIcon::ResizeSouthWest,
                ),
                (Rect::from_min_max(w.max - vec2(EDGE * 2.0, EDGE * 2.0), w.max), ResizeDirection::SouthEast, egui::CursorIcon::ResizeSouthEast),
                (Rect::from_min_max(w.min, Pos2::new(w.max.x, w.min.y + EDGE)), ResizeDirection::North, egui::CursorIcon::ResizeNorth),
                (Rect::from_min_max(Pos2::new(w.min.x, w.max.y - EDGE), w.max), ResizeDirection::South, egui::CursorIcon::ResizeSouth),
                (Rect::from_min_max(w.min, Pos2::new(w.min.x + EDGE, w.max.y)), ResizeDirection::West, egui::CursorIcon::ResizeWest),
                (Rect::from_min_max(Pos2::new(w.max.x - EDGE, w.min.y), w.max), ResizeDirection::East, egui::CursorIcon::ResizeEast),
            ];
            for (i, (r, dir, cursor)) in edges.into_iter().enumerate() {
                let resp = ui.interact(r, egui::Id::unique(("wt_resize", i)), Sense::drag()).on_hover_cursor(cursor);
                if resp.drag_started() {
                    ctx.send_viewport_cmd(ViewportCommand::BeginResize(dir));
                }
            }
        }
    });
}

/// Punaise dessinée : tête, aiguille ; pleine quand l'option est active (repris de NAS).
fn pin_icon(p: &egui::Painter, c: Pos2, color: Color32, on: bool) {
    let s = Stroke::new(1.2, color);
    let head = Rect::from_center_size(c + vec2(0.0, -3.0), vec2(8.0, 6.0));
    if on {
        p.rect_filled(head, CornerRadius::same(1), color);
    } else {
        p.rect_stroke(head, CornerRadius::same(1), s, egui::StrokeKind::Middle);
    }
    p.line_segment([c + vec2(-6.0, 0.5), c + vec2(6.0, 0.5)], s);
    p.line_segment([c + vec2(0.0, 0.5), c + vec2(0.0, 7.0)], s);
}

/// « Ouvrir dans une fenêtre » : fenêtre en arrière, flèche qui en sort vers le haut à droite.
fn detach_icon(p: &egui::Painter, c: Pos2, color: Color32) {
    let s = Stroke::new(1.0, color);
    p.rect_stroke(Rect::from_center_size(c + vec2(-1.5, 1.5), vec2(9.0, 9.0)), CornerRadius::same(1), s, egui::StrokeKind::Middle);
    p.line_segment([c + vec2(0.5, -0.5), c + vec2(5.0, -5.0)], s);
    p.line_segment([c + vec2(1.5, -5.0), c + vec2(5.0, -5.0)], s);
    p.line_segment([c + vec2(5.0, -5.0), c + vec2(5.0, -1.5)], s);
}
