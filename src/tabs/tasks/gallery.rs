//! Galerie des tâches (panneau Tâches du tableau de bord) : une section par état (En cours, En
//! attente, À faire, En pause, Archivé aujourd'hui), les cartes côte à côte dans chaque section
//! (autant que la largeur le permet). Glisser une carte sur une section change son état ; une
//! carte montre l'avancement des étapes, ce qui y est rattaché, l'attente et le rappel.

use chrono::{Datelike, Local, TimeZone};
use eframe::egui::{self, Align, Color32, CornerRadius, Layout, Rect, RichText, Sense, Stroke, vec2};

use crate::notes_store::NoteLink;
use crate::tasks::{self, Status, Task, Tasks};
use crate::{theme, widgets};

/// Largeur minimale d'une carte (en dessous, une carte de moins par ligne).
const CARD_MIN: f32 = 210.0;
const GAP: f32 = 10.0;
/// Lignes du résumé affichées sur la carte (le reste au survol).
const SUMMARY_LINES: usize = 4;
/// Vert des tâches archivées, orange des attentes.
const DONE_GREEN: Color32 = Color32::from_rgb(0x4C, 0xAF, 0x7A);
pub const WAIT_AMBER: Color32 = Color32::from_rgb(0xE0, 0x9A, 0x2B);

struct TaskDrag(u64);

/// Pastille de couleur d'un état.
pub fn status_color(s: Status) -> Color32 {
    match s {
        Status::Todo => theme::TEXT_MUTED(),
        Status::Doing => theme::LINK(),
        Status::Waiting => WAIT_AMBER,
        Status::Paused => theme::TEXT_FAINT(),
        Status::Done => DONE_GREEN,
    }
}

/// Modifications demandées depuis les cartes (appliquées après l'affichage).
#[derive(Default)]
struct CardEdits {
    moves: Vec<(u64, Status)>,
    deletes: Vec<u64>,
    renames: Vec<(u64, String)>,
    summaries: Vec<(u64, String)>,
    waits: Vec<(u64, String, Option<i64>)>,
    /// Carte cliquée (ouverture de la tâche).
    opened: Option<u64>,
}

/// Galerie complète : champ « Ajouter une tâche », puis les sections. Renvoie la tâche cliquée.
pub fn show(ui: &mut egui::Ui, tasks: &mut Tasks) -> Option<u64> {
    let dragging = egui::DragAndDrop::payload::<TaskDrag>(ui.ctx());
    let mut edits = CardEdits::default();
    new_task_field(ui, tasks);
    ui.add_space(8.0);
    let alarms: Vec<(u64, i64)> = tasks.timers.iter().map(|t| (t.task, t.due)).collect();
    egui::ScrollArea::vertical().id_salt("dash_tasks_gallery").auto_shrink([false, false]).show(ui, |ui| {
        for status in Status::ALL {
            let items: Vec<Task> = tasks.column(status).into_iter().cloned().collect();
            let r = ui
                .scope(|ui| {
                    ui.set_width(ui.available_width());
                    section(ui, status, &items, &alarms, dragging.is_some(), &mut edits);
                })
                .response
                .rect;
            // Dépôt d'une tâche glissée dans cette section.
            if let Some(d) = &dragging
                && ui.ctx().pointer_latest_pos().is_some_and(|p| r.contains(p))
            {
                ui.painter().rect_stroke(r.expand(3.0), CornerRadius::same(10), Stroke::new(1.5, theme::TODAY()), egui::StrokeKind::Inside);
                if ui.input(|i| i.pointer.any_released()) {
                    edits.moves.push((d.0, status));
                    egui::DragAndDrop::clear_payload(ui.ctx());
                }
            }
        }
    });
    if let (Some(d), Some(p)) = (dragging, ui.ctx().pointer_latest_pos())
        && let Some(t) = tasks.list.iter().find(|t| t.id == d.0)
    {
        let title = t.title.clone();
        egui::Area::new(crate::scope::id("wt_task_ghost")).order(egui::Order::Tooltip).fixed_pos(p + vec2(12.0, 8.0)).interactable(false).show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.label(RichText::new(title).strong());
            });
        });
    }
    for (id, s) in edits.moves {
        tasks.set_status(id, s);
        // Mise en attente : on demande aussitôt ce qui est attendu.
        if s == Status::Waiting
            && let Some(t) = tasks.find(id)
        {
            open_wait_editor(ui.ctx(), t);
        }
    }
    for (id, who, follow_up) in edits.waits {
        tasks.set_waiting(id, &who, follow_up);
    }
    for (id, t) in edits.renames {
        tasks.rename(id, &t);
    }
    for (id, t) in edits.summaries {
        tasks.set_summary(id, &t);
    }
    for id in edits.deletes {
        tasks.remove(id);
    }
    edits.opened
}

/// Champ « + Ajouter une tâche » (dans « À faire »).
fn new_task_field(ui: &mut egui::Ui, tasks: &mut Tasks) {
    let id = crate::scope::id("wt_dash_new_task");
    let mut text: String = ui.ctx().data(|d| d.get_temp(id)).unwrap_or_default();
    let edit = egui::TextEdit::singleline(&mut text).hint_text(t!("+ Ajouter une tâche (Entrée)", "+ Add a task (Enter)")).desired_width(f32::INFINITY).show(ui);
    crate::spell::check(ui, &edit, &mut text);
    let r = edit.response.response;
    if r.changed()
        && let Some(t) = crate::tabs::messages::emoji::replace_codes(&text)
    {
        text = t;
    }
    if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !text.trim().is_empty() {
        tasks.add(&text);
        text.clear();
        r.request_focus();
    }
    ui.ctx().data_mut(|d| d.insert_temp(id, text));
}

/// Une section : en-tête repliable (pastille, ÉTAT, nombre), puis les cartes en galerie.
fn section(ui: &mut egui::Ui, status: Status, items: &[Task], alarms: &[(u64, i64)], dragging: bool, edits: &mut CardEdits) {
    let fold_id = crate::scope::id(("wt_tasks_fold", status.label()));
    // « En pause » et « Archivé » repliés par défaut.
    let folded = ui.ctx().data(|d| d.get_temp::<bool>(fold_id)).unwrap_or(matches!(status, Status::Paused | Status::Done));
    let header = ui
        .horizontal(|ui| {
            let (d, _) = ui.allocate_exact_size(vec2(8.0, 8.0), Sense::hover());
            ui.painter().circle_filled(d.center(), 4.0, status_color(status));
            let label = if status == Status::Done { t!("Archivé aujourd'hui", "Archived today") } else { status.label() };
            ui.label(RichText::new(label.to_uppercase()).small().strong().color(theme::TEXT_MUTED()));
            ui.label(RichText::new(items.len().to_string()).small().color(theme::TEXT_FAINT()));
            ui.label(RichText::new(if folded { "▸" } else { "▾" }).small().color(theme::TEXT_FAINT()));
            if status == Status::Done && !folded && ui.available_width() > 120.0 {
                ui.label(RichText::new(t!("· vidé chaque jour", "· cleared every day")).small().color(theme::TEXT_FAINT()));
            }
        })
        .response;
    let header = ui.interact(header.rect, fold_id.with("click"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    if header.clicked() {
        ui.ctx().data_mut(|d| d.insert_temp(fold_id, !folded));
    }
    ui.add_space(4.0);
    if folded {
        ui.add_space(6.0);
        return;
    }
    if items.is_empty() {
        ui.label(RichText::new(if dragging { t!("Déposer ici", "Drop here") } else { "—" }).small().color(theme::TEXT_FAINT()));
        ui.add_space(10.0);
        return;
    }
    let w = ui.available_width();
    let n = (((w + GAP) / (CARD_MIN + GAP)).floor() as usize).max(1);
    let cw = (w - GAP * (n - 1) as f32) / n as f32;
    for row in items.chunks(n) {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            for t in row {
                let alarm = alarms.iter().filter(|(x, _)| *x == t.id).map(|(_, d)| *d).min();
                ui.allocate_ui_with_layout(vec2(cw, 0.0), Layout::top_down(Align::Min), |ui| {
                    ui.set_width(cw);
                    task_card(ui, t, alarm, edits);
                });
            }
        });
    }
    ui.add_space(6.0);
}

/// Ouvre l'éditeur « En attente de… » d'une carte.
fn open_wait_editor(ctx: &egui::Context, t: &Task) {
    let date = t.follow_up.and_then(|ms| Local.timestamp_millis_opt(ms).single()).map(|d| d.format("%d/%m").to_string()).unwrap_or_default();
    ctx.data_mut(|d| d.insert_temp(crate::scope::id(("wt_task_wait", t.id)), (t.waiting_for.clone(), date)));
}

/// Date de relance tapée (« 12/03 » ou « 12/03/2027 », 9 h) ; vide = aucune.
pub fn parse_follow_up(s: &str) -> Result<Option<i64>, ()> {
    let s = s.trim();
    if s.is_empty() {
        return Ok(None);
    }
    let today = Local::now().date_naive();
    let d = match chrono::NaiveDate::parse_from_str(s, "%d/%m/%Y") {
        Ok(d) => d,
        Err(_) => {
            let d = chrono::NaiveDate::parse_from_str(&format!("{s}/{}", today.year()), "%d/%m/%Y").map_err(|_| ())?;
            // Date déjà passée cette année : l'an prochain.
            if d < today { d.with_year(today.year() + 1).ok_or(())? } else { d }
        }
    };
    let at = d.and_hms_opt(9, 0, 0).ok_or(())?;
    Ok(Local.from_local_datetime(&at).earliest().map(|x| x.timestamp_millis()))
}

/// Compte des éléments rattachés, par type : (icône, nombre).
pub fn link_counts(t: &Task) -> Vec<(&'static str, usize)> {
    let mut out: Vec<(&'static str, usize)> = Vec::new();
    for l in &t.links {
        let icon = match l {
            NoteLink::Mail { .. } => "✉",
            NoteLink::Chat { .. } => "💬",
            NoteLink::Drive { .. } => "📄",
            NoteLink::Event { .. } | NoteLink::Date { .. } => "📅",
            NoteLink::Task { .. } => "✅",
        };
        match out.iter_mut().find(|(i, _)| *i == icon) {
            Some((_, n)) => *n += 1,
            None => out.push((icon, 1)),
        }
    }
    out
}

/// Barre d'avancement des étapes (« 3/5 étapes »).
pub fn progress_bar(ui: &mut egui::Ui, t: &Task) {
    let (done, all) = t.progress();
    if all == 0 {
        return;
    }
    ui.horizontal(|ui| {
        let w = (ui.available_width() - 70.0).max(40.0);
        let (r, _) = ui.allocate_exact_size(vec2(w, 5.0), Sense::hover());
        let p = ui.painter();
        p.rect_filled(r, CornerRadius::same(255), theme::BORDER());
        let k = done as f32 / all as f32;
        if k > 0.0 {
            p.rect_filled(Rect::from_min_size(r.min, vec2(r.width() * k, r.height())), CornerRadius::same(255), if done == all { DONE_GREEN } else { theme::LINK() });
        }
        ui.label(RichText::new(tf!("{done}/{all} étapes", "{done}/{all} steps")).small().color(theme::TEXT_MUTED()));
    });
}

/// Ligne « ⏳ attend : Paul · relance 12/03 » d'une tâche en attente.
pub fn waiting_line(ui: &mut egui::Ui, t: &Task) {
    let now = Local::now().timestamp_millis();
    let late = t.overdue(now);
    let color = if late { theme::TODAY() } else { WAIT_AMBER };
    let who = if t.waiting_for.is_empty() { t!("⏳ en attente", "⏳ waiting").to_string() } else { tf!("⏳ attend : {}", "⏳ waiting for: {}", t.waiting_for) };
    let mut text = who;
    if let Some(f) = t.follow_up.and_then(|ms| Local.timestamp_millis_opt(ms).single()) {
        text.push_str(&tf!(" · relance {}", " · follow up {}", f.format("%d/%m")));
    }
    if late {
        text.push_str("  ⚠");
    }
    ui.add(egui::Label::new(RichText::new(text).small().color(color)).wrap());
}

/// Carte d'une tâche : titre, attente, avancement, résumé, ancienneté, rappel (`alarm`),
/// éléments rattachés, boutons. Clic : ouvrir dans le tableau ; clic droit : menu.
fn task_card(ui: &mut egui::Ui, task: &Task, alarm: Option<i64>, out: &mut CardEdits) {
    let (id, title, since, status) = (task.id, task.title.as_str(), task.since, task.status);
    let edit_id = crate::scope::id(("wt_task_edit", id));
    let editing: Option<String> = ui.ctx().data(|d| d.get_temp(edit_id));
    let sum_id = crate::scope::id(("wt_task_summary", id));
    let summary_edit: Option<String> = ui.ctx().data(|d| d.get_temp(sum_id));
    let wait_id = crate::scope::id(("wt_task_wait", id));
    let wait_edit: Option<(String, String)> = ui.ctx().data(|d| d.get_temp(wait_id));
    // Zone de la carte (glisser, double-clic, clic droit) enregistrée AVANT son contenu, à la place
    // qu'elle occupait à l'image précédente : les boutons et le résumé, dessinés ensuite, restent
    // au-dessus et cliquables. Pendant une saisie, la carte ne capte pas la souris.
    let rect_id = crate::scope::id(("wt_task_rect", id));
    let busy = editing.is_some() || summary_edit.is_some() || wait_edit.is_some();
    let card = if busy { None } else { ui.ctx().data(|d| d.get_temp::<Rect>(rect_id)).map(|r| ui.interact(r, crate::scope::id(("wt_task_card", id)), Sense::click_and_drag())) };
    let frame = egui::Frame::new()
        .fill(theme::SURFACE_HI())
        .stroke(Stroke::new(1.0, theme::BORDER()))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(egui::Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            // Textes non sélectionnables : un glisser sur la carte la déplace.
            ui.style_mut().interaction.selectable_labels = false;
            if let Some(mut t) = editing.clone() {
                // Renommage : Entrée ou clic ailleurs pour valider, Échap pour annuler.
                let field_id = edit_id.with("field");
                let mut done = false;
                let mut cancel = false;
                ui.horizontal(|ui| {
                    let edit = egui::TextEdit::singleline(&mut t).id(field_id).desired_width(ui.available_width() - 60.0).show(ui);
                    crate::spell::check(ui, &edit, &mut t);
                    let r = edit.response.response;
                    if r.changed()
                        && let Some(x) = crate::tabs::messages::emoji::replace_codes(&t)
                    {
                        t = x;
                    }
                    // Focus donné une seule fois, à l'ouverture (sinon le champ ne peut jamais être quitté).
                    let started = edit_id.with("started");
                    if !ui.ctx().data(|d| d.get_temp::<bool>(started)).unwrap_or(false) {
                        r.request_focus();
                        ui.ctx().data_mut(|d| d.insert_temp(started, true));
                    }
                    if r.lost_focus() {
                        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                            cancel = true;
                        } else {
                            done = true;
                        }
                    }
                    if ui.small_button("✓").on_hover_text(t!("Valider (Entrée)", "Confirm (Enter)")).clicked() {
                        done = true;
                    }
                    if ui.small_button("✕").on_hover_text(t!("Annuler (Échap)", "Cancel (Esc)")).clicked() {
                        cancel = true;
                    }
                });
                if done || cancel {
                    if done && !t.trim().is_empty() {
                        out.renames.push((id, t.trim().to_string()));
                    }
                    ui.ctx().data_mut(|d| {
                        d.remove::<String>(edit_id);
                        d.remove::<bool>(edit_id.with("started"));
                    });
                } else {
                    ui.ctx().data_mut(|d| d.insert_temp(edit_id, t));
                }
                return;
            }
            ui.add(egui::Label::new(RichText::new(title).color(if status == Status::Done { theme::TEXT_MUTED() } else { theme::TEXT() })).wrap());
            if let Some((mut who, mut date)) = wait_edit.clone() {
                // En attente de… : qui ou quoi, et date de relance facultative.
                ui.add_space(4.0);
                let r = ui.add(
                    egui::TextEdit::singleline(&mut who)
                        .id(wait_id.with("who"))
                        .hint_text(t!("En attente de… (personne, réponse)", "Waiting for… (person, answer)"))
                        .desired_width(f32::INFINITY),
                );
                let started = wait_id.with("started");
                if !ui.ctx().data(|d| d.get_temp::<bool>(started)).unwrap_or(false) {
                    r.request_focus();
                    ui.ctx().data_mut(|d| d.insert_temp(started, true));
                }
                let r2 = ui.add(
                    egui::TextEdit::singleline(&mut date)
                        .id(wait_id.with("date"))
                        .hint_text(t!("Relance le (jj/mm), facultatif", "Follow up on (dd/mm), optional"))
                        .desired_width(f32::INFINITY),
                );
                let parsed = parse_follow_up(&date);
                if parsed.is_err() {
                    ui.label(RichText::new(t!("Date invalide (jj/mm)", "Invalid date (dd/mm)")).small().color(theme::TODAY()));
                }
                let enter = (r.lost_focus() || r2.lost_focus()) && ui.input(|i| i.key_pressed(egui::Key::Enter));
                let mut done = enter && parsed.is_ok();
                let mut cancel = ui.input(|i| i.key_pressed(egui::Key::Escape));
                ui.horizontal(|ui| {
                    if ui.add_enabled(parsed.is_ok(), egui::Button::new(RichText::new(t!("✓ Enregistrer", "✓ Save")).small())).clicked() {
                        done = true;
                    }
                    if ui.small_button(t!("Annuler", "Cancel")).clicked() {
                        cancel = true;
                    }
                });
                if done || cancel {
                    if done && let Ok(f) = parsed {
                        out.waits.push((id, who, f));
                    }
                    ui.ctx().data_mut(|d| {
                        d.remove::<(String, String)>(wait_id);
                        d.remove::<bool>(started);
                    });
                } else {
                    ui.ctx().data_mut(|d| d.insert_temp(wait_id, (who, date)));
                }
                return;
            }
            if status == Status::Waiting {
                waiting_line(ui, task);
            }
            if !task.steps.is_empty() {
                ui.add_space(2.0);
                progress_bar(ui, task);
            }
            if let Some(mut s) = summary_edit.clone() {
                // Résumé : champ sur plusieurs lignes (Entrée = nouvelle ligne).
                ui.add_space(4.0);
                let field_id = sum_id.with("field");
                let edit = egui::TextEdit::multiline(&mut s)
                    .id(field_id)
                    .desired_rows(4)
                    .desired_width(f32::INFINITY)
                    .hint_text(t!("Résumé, notes, étapes… (plusieurs lignes)", "Summary, notes, steps… (several lines)"))
                    .show(ui);
                crate::spell::check(ui, &edit, &mut s);
                let r = edit.response.response;
                if r.changed()
                    && let Some(x) = crate::tabs::messages::emoji::replace_codes(&s)
                {
                    s = x;
                }
                let started = sum_id.with("started");
                if !ui.ctx().data(|d| d.get_temp::<bool>(started)).unwrap_or(false) {
                    r.request_focus();
                    ui.ctx().data_mut(|d| d.insert_temp(started, true));
                }
                let mut done = r.has_focus() && ui.input(|i| i.modifiers.command && i.key_pressed(egui::Key::Enter));
                let mut cancel = ui.input(|i| i.key_pressed(egui::Key::Escape));
                ui.horizontal(|ui| {
                    if ui.small_button(t!("✓ Enregistrer", "✓ Save")).on_hover_text(t!("Ctrl + Entrée", "Ctrl + Enter")).clicked() {
                        done = true;
                    }
                    if ui.small_button(t!("Annuler", "Cancel")).on_hover_text(t!("Échap", "Esc")).clicked() {
                        cancel = true;
                    }
                });
                if done || cancel {
                    if done {
                        out.summaries.push((id, s));
                    }
                    ui.ctx().data_mut(|d| {
                        d.remove::<String>(sum_id);
                        d.remove::<bool>(sum_id.with("started"));
                    });
                } else {
                    ui.ctx().data_mut(|d| d.insert_temp(sum_id, s));
                }
                return;
            }
            // Résumé : premières lignes, le texte complet au survol ; clic = le modifier.
            if !task.summary.trim().is_empty() {
                let lines: Vec<&str> = task.summary.lines().collect();
                let mut shown = lines.iter().take(SUMMARY_LINES).copied().collect::<Vec<_>>().join("\n");
                if lines.len() > SUMMARY_LINES {
                    shown.push_str("\n…");
                }
                ui.add_space(2.0);
                let r = ui.add(egui::Label::new(RichText::new(shown).small().color(theme::TEXT_MUTED())).wrap().sense(Sense::click())).on_hover_cursor(egui::CursorIcon::Text);
                let r = if lines.len() > SUMMARY_LINES { r.on_hover_text(&task.summary) } else { r.on_hover_text(t!("Clic : modifier le résumé", "Click: edit the summary")) };
                if r.clicked() {
                    ui.ctx().data_mut(|d| d.insert_temp(sum_id, task.summary.clone()));
                }
                ui.add_space(2.0);
            }
            // Éléments rattachés et note liée.
            let counts = link_counts(task);
            if !counts.is_empty() || task.note.is_some() {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    for (icon, n) in counts {
                        ui.label(RichText::new(format!("{icon} {n}")).small().color(theme::TEXT_MUTED()));
                    }
                    if task.note.is_some() {
                        ui.label(RichText::new("📝").small()).on_hover_text(t!("Note liée", "Linked note"));
                    }
                });
            }
            let days = (Local::now().timestamp_millis() - since) / 86_400_000;
            ui.horizontal(|ui| {
                let when = match status {
                    Status::Done => tf!("archivée à {}", "archived at {}", Local.timestamp_millis_opt(since).single().map(|d| d.format("%H:%M").to_string()).unwrap_or_default()),
                    _ => tasks::ago(days),
                };
                ui.label(RichText::new(when).small().color(theme::TEXT_FAINT()));
                if let Some(due) = alarm {
                    let late = due <= Local::now().timestamp_millis();
                    let color = if late { theme::TODAY() } else { theme::TEXT_MUTED() };
                    let (r, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
                    widgets::alarm_icon(ui.painter(), r.center(), 12.0, color, 1.0);
                    let hm = Local.timestamp_millis_opt(due).single().map(|d| d.format("%H:%M").to_string()).unwrap_or_default();
                    ui.label(RichText::new(hm).small().color(color)).on_hover_text(tf!("Rappel {}", "Reminder {}", crate::tabs::dashboard::due_label(due)));
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    let small = |ui: &mut egui::Ui, t: &str, tip: &str| ui.add(egui::Button::new(RichText::new(t).small()).frame(false)).on_hover_text(tip).clicked();
                    if small(ui, "✕", t!("Supprimer", "Delete")) {
                        out.deletes.push(id);
                    }
                    match status {
                        Status::Todo | Status::Paused => {
                            if small(ui, "▶", t!("Passer en cours", "Move to in progress")) {
                                out.moves.push((id, Status::Doing));
                            }
                        }
                        Status::Doing => {
                            if small(ui, "✓", t!("Archiver", "Archive")) {
                                out.moves.push((id, Status::Done));
                            }
                            if small(ui, "⏳", t!("Mettre en attente de…", "Set as waiting for…")) {
                                ui.ctx().data_mut(|d| d.insert_temp(wait_id, (task.waiting_for.clone(), String::new())));
                            }
                            if small(ui, "◀", t!("Remettre à faire", "Move back to to-do")) {
                                out.moves.push((id, Status::Todo));
                            }
                        }
                        Status::Waiting => {
                            if small(ui, "▶", t!("Reprendre (en cours)", "Resume (in progress)")) {
                                out.moves.push((id, Status::Doing));
                            }
                            if small(ui, "⏳", t!("Modifier l'attente", "Edit the wait")) {
                                open_wait_editor(ui.ctx(), task);
                            }
                        }
                        Status::Done => {
                            if small(ui, "◀", t!("Reprendre", "Resume")) {
                                out.moves.push((id, Status::Doing));
                            }
                        }
                    }
                    let tip = if task.summary.is_empty() { t!("Ajouter un résumé", "Add a summary") } else { t!("Modifier le résumé", "Edit the summary") };
                    if small(ui, "≡", tip) {
                        ui.ctx().data_mut(|d| d.insert_temp(sum_id, task.summary.clone()));
                    }
                });
            });
        });
    ui.ctx().data_mut(|d| d.insert_temp(rect_id, frame.response.rect));
    // Glisser la carte d'une section à l'autre ; clic pour l'ouvrir.
    let Some(resp) = card else {
        ui.add_space(GAP);
        return;
    };
    resp.dnd_set_drag_payload(TaskDrag(id));
    if resp.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
    } else if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    // Clic : ouvrir la tâche dans le tableau (renommer : clic droit, ou dans le tableau).
    if resp.clicked() {
        out.opened = Some(id);
    }
    // Clic droit : petit menu (renommer, résumé, attente, pause, effacer).
    resp.context_menu(|ui| {
        if ui.button(t!("✏  Renommer", "✏  Rename")).clicked() {
            ui.ctx().data_mut(|d| d.insert_temp(edit_id, title.to_string()));
            ui.close();
        }
        let label = if task.summary.is_empty() { t!("≡  Ajouter un résumé", "≡  Add a summary") } else { t!("≡  Modifier le résumé", "≡  Edit the summary") };
        if ui.button(label).clicked() {
            ui.ctx().data_mut(|d| d.insert_temp(sum_id, task.summary.clone()));
            ui.close();
        }
        if status != Status::Done && ui.button(t!("⏳  En attente de…", "⏳  Waiting for…")).clicked() {
            open_wait_editor(ui.ctx(), task);
            ui.close();
        }
        if !matches!(status, Status::Paused | Status::Done) && ui.button(t!("⏸  Mettre en pause", "⏸  Put on hold")).clicked() {
            out.moves.push((id, Status::Paused));
            ui.close();
        }
        if ui.button(RichText::new(t!("🗑  Effacer la tâche", "🗑  Delete the task")).color(theme::TODAY())).clicked() {
            out.deletes.push(id);
            ui.close();
        }
    });
    ui.add_space(GAP);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follow_up_dates() {
        assert_eq!(parse_follow_up("  "), Ok(None));
        assert!(parse_follow_up("12/03/2030").unwrap().is_some());
        assert!(parse_follow_up("01/01").unwrap().is_some(), "jour et mois seuls : cette année ou la suivante");
        assert!(parse_follow_up("32/13").is_err());
    }
}
