//! Tâches : galerie du tableau de bord (`gallery`) et tableau des tâches (cet onglet, ouvert dans
//! sa propre fenêtre par « ⤢ » ou un clic sur une carte) : liste filtrée par état à gauche, fiche
//! de la tâche à droite (état, attente, étapes dont étapes de validation, champs à remplir,
//! éléments rattachés, note liée). Les données sont celles de `crate::tasks` ; seule la navigation
//! est propre à chaque fenêtre (`BoardView`).

pub mod gallery;

use chrono::{Local, TimeZone};
use eframe::egui::{self, Align, CornerRadius, FontId, Layout, Pos2, Rect, RichText, Sense, Stroke, vec2};

use crate::google::Account;
use crate::google::drive::DriveFile;
use crate::google::gmail::Summary;
use crate::liquid::Liquid;
use crate::notes_store::NoteLink;
use crate::tabs::calendar::CalendarState;
use crate::tabs::mail::MailState;
use crate::tabs::messages::ChatState;
use crate::tabs::notes::{self, NotesAction, NotesState, links};
use crate::tasks::{self, Status, Task, Tasks};
use crate::{theme, widgets};

/// Largeur des libellés des champs à remplir.
const LABEL_W: f32 = 150.0;
/// Largeur maximale de la fiche (lisibilité).
const DETAIL_W: f32 = 760.0;

/// Navigation d'une fenêtre du tableau des tâches.
#[derive(Default)]
pub struct BoardView {
    /// Filtre de la liste (`None` : toutes les tâches ouvertes).
    filter: Option<Status>,
    selected: Option<u64>,
    /// Titre à éditer tout de suite (tâche qui vient d'être créée).
    focus_title: bool,
    picker: Option<links::Picker>,
    new_step: String,
    new_step_check: bool,
    new_field: String,
    /// Date de relance en cours de saisie (tâche, texte).
    follow_text: Option<(u64, String)>,
    /// Choix d'une note à lier (texte de recherche) ; `None` : fermé.
    note_pick: Option<String>,
    confirm_delete: Option<u64>,
}

#[derive(Default)]
pub struct TaskBoard {
    view: BoardView,
}

/// Demandes du tableau vers le reste de l'app.
pub enum BoardOut {
    /// Élément rattaché à ouvrir (mail, message, fichier, événement…).
    Link(Box<NotesAction>),
    /// Note liée à ouvrir.
    Note(String),
}

impl TaskBoard {
    /// Vue d'une nouvelle fenêtre : même filtre et même tâche que la fenêtre principale.
    pub fn new_view(&self) -> BoardView {
        BoardView { filter: self.view.filter, selected: self.view.selected, ..Default::default() }
    }

    pub fn swap_view(&mut self, v: &mut BoardView) {
        std::mem::swap(&mut self.view, v);
    }

    /// Affiche une tâche (et un filtre qui la montre).
    pub fn select(&mut self, id: u64, tasks: &Tasks) {
        self.view.selected = Some(id);
        if let (Some(f), Some(t)) = (self.view.filter, tasks.find(id))
            && f != t.status
        {
            self.view.filter = None;
        }
    }

    /// Résultats d'une recherche Gmail lancée par le sélecteur de liens de ce tableau.
    pub fn on_mail(&mut self, query: &str, list: Vec<Summary>) {
        if let Some(p) = &mut self.view.picker {
            p.on_mail(query, list);
        }
    }

    pub fn on_drive(&mut self, query: &str, files: Vec<DriveFile>) {
        if let Some(p) = &mut self.view.picker {
            p.on_drive(query, files);
        }
    }
}

/// Tâches listées pour un filtre (toutes les ouvertes : par état, puis ancienneté).
fn listed(tasks: &Tasks, filter: Option<Status>) -> Vec<Task> {
    match filter {
        Some(s) => tasks.column(s).into_iter().cloned().collect(),
        None => Status::ALL.into_iter().filter(|s| *s != Status::Done).flat_map(|s| tasks.column(s).into_iter().cloned()).collect(),
    }
}

#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut egui::Ui,
    b: &mut TaskBoard,
    tasks: &mut Tasks,
    notes: &mut NotesState,
    cal: &CalendarState,
    mail: &MailState,
    chat: &ChatState,
    acc: &Account,
) -> Option<BoardOut> {
    let mut out = None;
    tasks.roll_over(Local::now().timestamp_millis());
    if b.view.selected.is_some_and(|id| tasks.find(id).is_none()) {
        b.view.selected = None;
    }
    let doing = tasks.column(Status::Doing).len();
    let waiting = tasks.column(Status::Waiting).len();
    widgets::page_header_with(ui, t!("Tâches", "Tasks"), t!("Tableau des tâches", "Task board"), |ui| {
        widgets::header_badge(ui, &tf!("{} en cours", "{} in progress", doing), true);
        if waiting > 0 {
            widgets::header_badge(ui, &tf!("· {} en attente", "· {} waiting", waiting), false);
        }
    });
    widgets::pane_columns(ui, &[widgets::SIDE_W], |i, ui| {
        if i == 0 {
            side(ui, b, tasks);
        } else if let Some(o) = detail(ui, b, tasks, notes) {
            out = Some(o);
        }
    });
    // Rattacher un élément (même fenêtre de choix que les Notes).
    if let Some(p) = &mut b.view.picker {
        let mut close = false;
        if let Some(link) = links::show(ui.ctx(), p, cal, mail, chat, tasks, acc, &mut close) {
            if let Some(id) = b.view.selected {
                tasks.add_link(id, link);
            }
            close = true;
        }
        if close {
            b.view.picker = None;
        }
    }
    note_picker(ui.ctx(), b, tasks, notes);
    tasks.save_if_needed();
    out
}

/// Colonne de gauche : nouvelle tâche, vues par état, liste.
fn side(ui: &mut egui::Ui, b: &mut TaskBoard, tasks: &mut Tasks) {
    if widgets::new_button(ui, t!("Nouvelle tâche", "New task"), None).clicked()
        && let Some(id) = tasks.add_task(t!("Nouvelle tâche", "New task"))
    {
        b.view.selected = Some(id);
        b.view.focus_title = true;
        if b.view.filter.is_some_and(|f| f != Status::Todo) {
            b.view.filter = None;
        }
    }
    ui.add_space(14.0);
    ui.label(RichText::new(t!("VUES", "VIEWS")).small().strong().color(theme::TEXT_MUTED()));
    ui.add_space(4.0);
    let open = tasks.list.iter().filter(|t| t.status != Status::Done).count();
    let mut hl = Liquid::begin(ui, "tasks_nav");
    if nav_row(ui, None, t!("Toutes", "All"), open, b.view.filter.is_none(), &mut hl).clicked() {
        b.view.filter = None;
    }
    for s in Status::ALL {
        let label = if s == Status::Done { t!("Archivées aujourd'hui", "Archived today") } else { s.label() };
        if nav_row(ui, Some(s), label, tasks.column(s).len(), b.view.filter == Some(s), &mut hl).clicked() {
            b.view.filter = Some(s);
        }
    }
    hl.end(ui, crate::theme::gray(0x2A), 8.0);
    ui.add_space(10.0);
    ui.separator();
    ui.add_space(6.0);
    let items = listed(tasks, b.view.filter);
    if items.is_empty() {
        widgets::empty_state(ui, t!("Aucune tâche", "No task"), t!("Rien dans cette vue", "Nothing in this view"));
        return;
    }
    egui::ScrollArea::vertical().id_salt("tasks_board_list").auto_shrink([false, false]).show(ui, |ui| {
        let mut hl = Liquid::begin(ui, "tasks_list");
        for t in &items {
            if list_row(ui, t, b.view.selected == Some(t.id), &mut hl).clicked() {
                b.view.selected = Some(t.id);
                b.view.confirm_delete = None;
            }
        }
        hl.end(ui, crate::theme::gray(0x2A), 8.0);
    });
}

/// Ligne de vue (pastille de l'état, nom, nombre).
fn nav_row(ui: &mut egui::Ui, status: Option<Status>, text: &str, count: usize, active: bool, hl: &mut Liquid) -> egui::Response {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 32.0), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let p = ui.painter();
    if active {
        hl.target(rect, text);
    } else if resp.hovered() {
        p.rect_filled(rect, CornerRadius::same(6), crate::theme::overlay(7));
    }
    let color = if active { theme::TEXT() } else { theme::TEXT_MUTED() };
    let c = Pos2::new(rect.left() + 16.0, rect.center().y);
    match status {
        Some(s) => {
            p.circle_filled(c, 4.5, gallery::status_color(s));
        }
        None => {
            p.circle_stroke(c, 4.5, Stroke::new(1.5, theme::TEXT_MUTED()));
        }
    }
    p.text(Pos2::new(rect.left() + 32.0, rect.center().y), egui::Align2::LEFT_CENTER, text, FontId::proportional(14.0), color);
    p.text(Pos2::new(rect.right() - 10.0, rect.center().y), egui::Align2::RIGHT_CENTER, count.to_string(), FontId::proportional(12.0), theme::TEXT_FAINT());
    resp
}

/// Ligne de la liste : titre et une ligne d'état (attente, étapes).
fn list_row(ui: &mut egui::Ui, t: &Task, active: bool, hl: &mut Liquid) -> egui::Response {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 46.0), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let p = ui.painter();
    if active {
        hl.target(rect, t.id);
    } else if resp.hovered() {
        p.rect_filled(rect, CornerRadius::same(6), crate::theme::overlay(7));
    }
    p.circle_filled(Pos2::new(rect.left() + 12.0, rect.top() + 15.0), 4.0, gallery::status_color(t.status));
    let tw = w - 30.0;
    let title = crate::tabs::mail::view::one_line(p, &t.title, FontId::proportional(14.0), if active { theme::TEXT() } else { theme::TEXT_MUTED() }, tw);
    p.galley(Pos2::new(rect.left() + 24.0, rect.top() + 6.0), title, theme::TEXT());
    let (done, all) = t.progress();
    let sub = match t.status {
        Status::Waiting if !t.waiting_for.is_empty() => tf!("⏳ {}", "⏳ {}", t.waiting_for),
        _ if all > 0 => tf!("{done}/{all} étapes", "{done}/{all} steps"),
        s => s.label().to_string(),
    };
    let late = t.overdue(Local::now().timestamp_millis());
    let sub = crate::tabs::mail::view::one_line(p, &sub, FontId::proportional(11.5), if late { theme::TODAY() } else { theme::TEXT_FAINT() }, tw);
    p.galley(Pos2::new(rect.left() + 24.0, rect.top() + 26.0), sub, theme::TEXT_FAINT());
    resp
}

/// Titre de groupe : filet, puis titre en gras et information discrète.
fn group(ui: &mut egui::Ui, title: &str, info: &str) {
    ui.add_space(16.0);
    let r = ui.available_rect_before_wrap();
    ui.painter().hline(r.left()..=r.right(), r.top(), Stroke::new(1.0, theme::BORDER()));
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        ui.label(widgets::section_title(title));
        if !info.is_empty() {
            ui.label(RichText::new(info).small().color(theme::TEXT_FAINT()));
        }
    });
    ui.add_space(6.0);
}

fn day_time(ms: i64) -> String {
    Local.timestamp_millis_opt(ms).single().map(|d| d.format("%d/%m %H:%M").to_string()).unwrap_or_default()
}

/// Fiche de la tâche choisie.
fn detail(ui: &mut egui::Ui, b: &mut TaskBoard, tasks: &mut Tasks, notes: &mut NotesState) -> Option<BoardOut> {
    let Some(t) = b.view.selected.and_then(|id| tasks.find(id)).cloned() else {
        ui.add_space(ui.available_height() * 0.3);
        widgets::empty_state(ui, t!("Choisis une tâche", "Pick a task"), t!("ou crées-en une avec « Nouvelle tâche »", "or create one with “New task”"));
        return None;
    };
    let id = t.id;
    let mut out = None;
    egui::ScrollArea::vertical().id_salt(("tasks_board_detail", id)).auto_shrink([false, false]).show(ui, |ui| {
        ui.set_max_width(DETAIL_W.min(ui.available_width()));
        // Titre : modifié en direct, nettoyé quand on quitte le champ.
        let mut title = t.title.clone();
        let r = ui.add(
            egui::TextEdit::singleline(&mut title)
                .id(crate::scope::id(("wt_task_title", id)))
                .font(egui::FontSelection::FontId(theme::title_font(24.0)))
                .frame(egui::Frame::NONE)
                .desired_width(f32::INFINITY),
        );
        if std::mem::take(&mut b.view.focus_title) {
            r.request_focus();
        }
        if r.changed() {
            tasks.edit(id, |x| x.title = title.clone());
        }
        if r.lost_focus() && !title.trim().is_empty() {
            tasks.rename(id, &title);
        }
        ui.add_space(8.0);
        // État.
        let mut s = t.status;
        let options = [Status::Todo, Status::Doing, Status::Waiting, Status::Paused, Status::Done].map(|s| (s, s.label()));
        if widgets::segmented(ui, &format!("task_status_{id}"), &options, &mut s) {
            if s == Status::Waiting {
                tasks.set_waiting(id, &t.waiting_for, t.follow_up);
            } else {
                tasks.set_status(id, s);
            }
        }
        ui.add_space(6.0);
        let mut info = tf!("Créée le {}", "Created {}", day_time(t.created));
        if t.status != Status::Done {
            info.push_str(&format!(" · {} {}", t.status.label().to_lowercase(), tasks::ago((Local::now().timestamp_millis() - t.since) / 86_400_000)));
        }
        if let Some(due) = tasks.timers.iter().filter(|x| x.task == id && !x.fired).map(|x| x.due).min() {
            info.push_str(&tf!(" · ⏰ rappel {}", " · ⏰ reminder {}", crate::tabs::dashboard::due_label(due)));
        }
        ui.label(RichText::new(info).small().color(theme::TEXT_FAINT()));

        if t.status == Status::Waiting {
            waiting(ui, b, tasks, &t);
        }
        steps(ui, b, tasks, &t);
        fields(ui, b, tasks, &t);
        if let Some(o) = attached(ui, b, tasks, &t) {
            out = Some(o);
        }
        if let Some(o) = linked_note(ui, b, tasks, notes, &t) {
            out = Some(o);
        }

        // Archiver, supprimer (confirmé).
        ui.add_space(22.0);
        ui.horizontal(|ui| {
            if t.status != Status::Done && ui.button(t!("✓ Archiver", "✓ Archive")).clicked() {
                tasks.set_status(id, Status::Done);
            }
            if b.view.confirm_delete == Some(id) {
                if ui.button(RichText::new(t!("Confirmer la suppression", "Confirm deletion")).color(theme::TODAY())).clicked() {
                    tasks.remove(id);
                    b.view.selected = None;
                    b.view.confirm_delete = None;
                }
                if ui.button(t!("Annuler", "Cancel")).clicked() {
                    b.view.confirm_delete = None;
                }
            } else if ui.button(t!("🗑 Supprimer", "🗑 Delete")).clicked() {
                b.view.confirm_delete = Some(id);
            }
        });
        ui.add_space(24.0);
    });
    out
}

/// En attente de… et date de relance.
fn waiting(ui: &mut egui::Ui, b: &mut TaskBoard, tasks: &mut Tasks, t: &Task) {
    group(ui, t!("En attente", "Waiting"), "");
    gallery::waiting_line(ui, t);
    ui.add_space(4.0);
    let mut who = t.waiting_for.clone();
    if widgets::field(ui, t!("En attente de", "Waiting for"), LABEL_W, egui::TextEdit::singleline(&mut who).hint_text(t!("Personne, réponse…", "Person, answer…"))).changed() {
        tasks.edit(t.id, |x| x.waiting_for = who.clone());
    }
    let mut date = match &b.view.follow_text {
        Some((i, s)) if *i == t.id => s.clone(),
        _ => t.follow_up.and_then(|ms| Local.timestamp_millis_opt(ms).single()).map(|d| d.format("%d/%m/%Y").to_string()).unwrap_or_default(),
    };
    if widgets::field(ui, t!("Relance le", "Follow up on"), LABEL_W, egui::TextEdit::singleline(&mut date).hint_text(t!("jj/mm, facultatif", "dd/mm, optional"))).changed() {
        if let Ok(f) = gallery::parse_follow_up(&date) {
            tasks.edit(t.id, |x| x.follow_up = f);
        }
        b.view.follow_text = Some((t.id, date.clone()));
    }
    if gallery::parse_follow_up(&date).is_err() {
        ui.label(RichText::new(t!("Date invalide (jj/mm)", "Invalid date (dd/mm)")).small().color(theme::TODAY()));
    }
}

/// Étapes : cases à cocher ; étapes de validation confirmées par un bouton, avec leur date.
fn steps(ui: &mut egui::Ui, b: &mut TaskBoard, tasks: &mut Tasks, t: &Task) {
    let (done, all) = t.progress();
    group(ui, t!("Étapes", "Steps"), &if all > 0 { format!("{done}/{all}") } else { String::new() });
    gallery::progress_bar(ui, t);
    let mut toggle = None;
    let mut remove = None;
    for s in &t.steps {
        ui.horizontal(|ui| {
            if s.check {
                if s.done {
                    ui.label(RichText::new("✔").color(theme::LINK()));
                } else if ui
                    .add(egui::Button::new(RichText::new(t!("Valider", "Approve")).small().strong()))
                    .on_hover_text(t!("Étape de validation : confirme qu'elle est validée", "Approval step: confirm it is approved"))
                    .clicked()
                {
                    toggle = Some((s.id, true));
                }
            } else {
                let mut d = s.done;
                if ui.checkbox(&mut d, "").changed() {
                    toggle = Some((s.id, d));
                }
            }
            let text = RichText::new(&s.text);
            let text = if s.done && !s.check { text.strikethrough().color(theme::TEXT_MUTED()) } else { text.color(theme::TEXT()) };
            ui.add(egui::Label::new(text).wrap());
            if s.check {
                let note = match s.validated_at {
                    Some(at) if s.done => tf!("validée le {}", "approved {}", day_time(at)),
                    _ => t!("validation", "approval").to_string(),
                };
                ui.label(RichText::new(note).small().color(theme::TEXT_FAINT()));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.add(egui::Button::new(RichText::new("✕").small()).frame(false)).on_hover_text(t!("Retirer l'étape", "Remove the step")).clicked() {
                    remove = Some(s.id);
                }
                if s.check && s.done && ui.add(egui::Button::new(RichText::new(t!("Annuler", "Undo")).small()).frame(false)).clicked() {
                    toggle = Some((s.id, false));
                }
            });
        });
    }
    if let Some((s, d)) = toggle {
        tasks.set_step_done(t.id, s, d);
    }
    if let Some(s) = remove {
        tasks.remove_step(t.id, s);
    }
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        let r = ui.add(
            egui::TextEdit::singleline(&mut b.view.new_step)
                .hint_text(t!("+ Ajouter une étape (Entrée)", "+ Add a step (Enter)"))
                .desired_width((ui.available_width() - 170.0).max(120.0)),
        );
        ui.checkbox(&mut b.view.new_step_check, t!("Étape de validation", "Approval step"));
        if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !b.view.new_step.trim().is_empty() {
            tasks.add_step(t.id, &b.view.new_step, b.view.new_step_check);
            b.view.new_step.clear();
            b.view.new_step_check = false;
            r.request_focus();
        }
    });
}

/// Champs à remplir (libellé, valeur).
fn fields(ui: &mut egui::Ui, b: &mut TaskBoard, tasks: &mut Tasks, t: &Task) {
    group(ui, t!("À remplir", "To fill in"), "");
    let mut remove = None;
    for f in &t.fields {
        ui.horizontal(|ui| {
            let mut v = f.value.clone();
            let r = widgets::field(ui, &f.label, LABEL_W, egui::TextEdit::singleline(&mut v).desired_width((ui.available_width() - LABEL_W - 30.0).max(80.0)));
            if r.changed() {
                let fid = f.id;
                tasks.edit(t.id, |x| {
                    if let Some(f) = x.fields.iter_mut().find(|f| f.id == fid) {
                        f.value = v.clone();
                    }
                });
            }
            if ui.add(egui::Button::new(RichText::new("✕").small()).frame(false)).on_hover_text(t!("Retirer le champ", "Remove the field")).clicked() {
                remove = Some(f.id);
            }
        });
    }
    if let Some(f) = remove {
        tasks.remove_field(t.id, f);
    }
    let r = ui.add(
        egui::TextEdit::singleline(&mut b.view.new_field)
            .hint_text(t!("+ Ajouter un champ : son libellé (Entrée)", "+ Add a field: its label (Enter)"))
            .desired_width(f32::INFINITY),
    );
    if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !b.view.new_field.trim().is_empty() {
        tasks.add_field(t.id, &b.view.new_field);
        b.view.new_field.clear();
        r.request_focus();
    }
}

/// Icône, libellé et détail d'un élément rattaché.
fn link_label(l: &NoteLink) -> (&'static str, String, String) {
    match l {
        NoteLink::Event { title, start, .. } => ("📅", title.clone(), day_time(*start)),
        NoteLink::Date { date } => ("📆", links::date_label(date), String::new()),
        NoteLink::Mail { subject, from, .. } => ("✉", subject.clone(), from.clone()),
        NoteLink::Drive { name, mime, .. } => (links::file_icon(mime), name.clone(), "Drive".into()),
        NoteLink::Chat { title, text, .. } => ("💬", title.clone(), text.clone()),
        NoteLink::Task { title, .. } => ("✅", title.clone(), String::new()),
    }
}

/// Éléments rattachés : un clic les ouvre (dans leur onglet), ✕ les détache.
fn attached(ui: &mut egui::Ui, b: &mut TaskBoard, tasks: &mut Tasks, t: &Task) -> Option<BoardOut> {
    group(ui, t!("Rattaché", "Attached"), &if t.links.is_empty() { String::new() } else { t.links.len().to_string() });
    let mut out = None;
    let mut remove = None;
    for l in &t.links {
        let (icon, label, sub) = link_label(l);
        let w = ui.available_width();
        let (rect, resp) = ui.allocate_exact_size(vec2(w, 30.0), Sense::click());
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(t!("Ouvrir", "Open"));
        let p = ui.painter();
        if resp.hovered() {
            p.rect_filled(rect, CornerRadius::same(6), crate::theme::overlay(7));
        }
        crate::emoji_img::paint(p, Rect::from_center_size(Pos2::new(rect.left() + 14.0, rect.center().y), vec2(15.0, 15.0)), icon, theme::TEXT());
        let text = if sub.is_empty() { label } else { format!("{label}  —  {sub}") };
        let g = crate::tabs::mail::view::one_line(p, &text, FontId::proportional(13.5), theme::TEXT(), w - 70.0);
        p.galley(Pos2::new(rect.left() + 30.0, rect.center().y - g.size().y / 2.0), g, theme::TEXT());
        let x = Rect::from_center_size(Pos2::new(rect.right() - 14.0, rect.center().y), vec2(20.0, 20.0));
        let xr = ui.interact(x, crate::scope::id(("wt_task_link_x", t.id, l.key())), Sense::click()).on_hover_text(t!("Détacher de la tâche", "Detach from the task"));
        ui.painter().text(x.center(), egui::Align2::CENTER_CENTER, "✕", FontId::proportional(11.0), if xr.hovered() { theme::TEXT() } else { theme::TEXT_FAINT() });
        if xr.clicked() {
            remove = Some(l.key());
        } else if resp.clicked() {
            out = Some(BoardOut::Link(Box::new(notes::link_action(l))));
        }
    }
    if let Some(k) = remove {
        tasks.remove_link(t.id, &k);
    }
    ui.add_space(4.0);
    if ui.button(t!("+ Rattacher (mail, message, fichier, événement…)", "+ Attach (mail, message, file, event…)")).clicked() {
        b.view.picker = Some(links::Picker::for_task(links::Tab::Mail));
    }
    out
}

/// Note liée : aperçu, ouverture ; sinon créer ou choisir une note.
fn linked_note(ui: &mut egui::Ui, b: &mut TaskBoard, tasks: &mut Tasks, notes: &mut NotesState, t: &Task) -> Option<BoardOut> {
    group(ui, t!("Note liée", "Linked note"), "");
    let mut out = None;
    match t.note.as_ref().and_then(|n| notes.preview(n).map(|p| (n.clone(), p))) {
        Some((nid, (title, text, protected))) => {
            egui::Frame::new()
                .fill(theme::SURFACE_HI())
                .stroke(Stroke::new(1.0, theme::BORDER()))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(egui::Margin::symmetric(12, 10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new(format!("📝 {title}")).strong());
                    if protected {
                        ui.label(RichText::new(t!("🔒 Note protégée", "🔒 Protected note")).small().color(theme::TEXT_MUTED()));
                    } else if !text.trim().is_empty() {
                        ui.add(egui::Label::new(RichText::new(text).small().color(theme::TEXT_MUTED())).wrap());
                    }
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        if ui.button(t!("Ouvrir la note", "Open the note")).clicked() {
                            out = Some(BoardOut::Note(nid.clone()));
                        }
                        if ui.button(t!("Délier", "Unlink")).clicked() {
                            tasks.edit(t.id, |x| x.note = None);
                        }
                    });
                });
        }
        None => {
            ui.horizontal(|ui| {
                if ui.button(t!("📝 Créer une note", "📝 Create a note")).clicked() {
                    let nid = notes.create_for_task(t.id, &t.title);
                    tasks.edit(t.id, |x| x.note = Some(nid));
                }
                if ui.button(t!("Choisir une note…", "Pick a note…")).clicked() {
                    b.view.note_pick = Some(String::new());
                }
            });
        }
    }
    out
}

/// Choix d'une note existante à lier à la tâche affichée.
fn note_picker(ctx: &egui::Context, b: &mut TaskBoard, tasks: &mut Tasks, notes: &mut NotesState) {
    let (Some(q), Some(id)) = (b.view.note_pick.as_mut(), b.view.selected) else { return };
    let mut close = false;
    let mut chosen = None;
    let resp = egui::Modal::new(crate::scope::id("wt_task_note_pick")).backdrop_color(egui::Color32::from_black_alpha(140)).show(ctx, |ui| {
        ui.set_width(480.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new(t!("Lier une note", "Link a note")).size(17.0).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.add(egui::Button::new("✕").frame(false)).clicked() {
                    close = true;
                }
            });
        });
        ui.add_space(6.0);
        ui.add(egui::TextEdit::singleline(q).hint_text(t!("Rechercher une note…", "Search a note…")).desired_width(f32::INFINITY)).request_focus();
        ui.add_space(6.0);
        let needle = q.to_lowercase();
        egui::ScrollArea::vertical().max_height(340.0).auto_shrink([false, false]).show(ui, |ui| {
            for (nid, title, excerpt, _, protected) in notes.entries().into_iter().filter(|e| needle.is_empty() || e.1.to_lowercase().contains(&needle)).take(60) {
                let sub = if protected { t!("🔒 protégée", "🔒 protected").to_string() } else { excerpt.chars().take(80).collect() };
                let r = ui.add(egui::Button::new(format!("📝 {title}\n{sub}")).frame(false).wrap()).on_hover_cursor(egui::CursorIcon::PointingHand);
                if r.clicked() {
                    chosen = Some(nid);
                }
            }
        });
    });
    if let Some(nid) = chosen {
        let title = tasks.find(id).map(|t| t.title.clone()).unwrap_or_default();
        notes.link_task(&nid, id, &title);
        tasks.edit(id, |x| x.note = Some(nid));
        close = true;
    }
    if close || resp.should_close() {
        b.view.note_pick = None;
    }
}
