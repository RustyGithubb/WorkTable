use eframe::egui::{self, Margin};

use crate::google::{Account, Event};
use crate::prefs::Prefs;
use crate::tabs::mail::MailState;
use crate::{sidebar, tabs, theme};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, serde::Serialize, serde::Deserialize)]
pub enum Tab {
    Dashboard,
    Calendar,
    Mail,
    Messages,
    Notes,
    Files,
    /// Plannings HyperPlanning.
    Plannings,
    Blueprint,
    Settings,
    /// Onglet personnalisé (galerie du logo), par identifiant.
    Custom(u64),
    /// Tableau des tâches (pas dans la pilule : ouvert dans sa fenêtre depuis le panneau Tâches).
    Tasks,
}

impl Tab {
    /// Onglets de la barre principale (Blueprint et Réglages ont leur pilule en bas à gauche).
    pub const ALL: [Tab; 7] = [Tab::Dashboard, Tab::Calendar, Tab::Mail, Tab::Messages, Tab::Notes, Tab::Files, Tab::Plannings];

    pub fn label(self) -> &'static str {
        match self {
            Tab::Dashboard => t!("Tableau de bord", "Dashboard"),
            Tab::Calendar => t!("Calendrier", "Calendar"),
            Tab::Mail => "Mail",
            Tab::Messages => "Messages",
            Tab::Notes => t!("Prise de notes", "Notes"),
            Tab::Files => t!("Fichiers", "Files"),
            Tab::Plannings => "HyperPlanning",
            Tab::Blueprint => "Blueprint",
            Tab::Settings => t!("Réglages", "Settings"),
            Tab::Custom(_) => t!("Onglet personnalisé", "Custom tab"),
            Tab::Tasks => t!("Tâches", "Tasks"),
        }
    }

    /// Peut s'ouvrir dans sa propre fenêtre (voir `detach.rs`) : tous les grands onglets, pas les
    /// Réglages (panneau superposé).
    pub fn detachable(self) -> bool {
        !matches!(self, Tab::Settings)
    }
}

/// Ce qu'un onglet demande à l'app pendant son dessin (ouvrir un mail, un jour, un lien…),
/// traité après coup par `WorkTableApp::apply_tab_out`, qu'il soit dans la fenêtre principale ou
/// dans une fenêtre détachée.
/// Navigation propre à une fenêtre détachée (onglet ouvert plusieurs fois) : le mail, la date,
/// la conversation… de cette fenêtre. Échangée avec celle de l'état de l'onglet le temps de
/// dessiner la fenêtre (`swap_view`), les données restant communes. Tableau de bord et onglets
/// personnalisés n'ont pas de navigation propre.
enum TabView {
    Calendar(tabs::calendar::CalView),
    Mail(tabs::mail::MailView),
    Messages(tabs::messages::ChatView),
    Notes(tabs::notes::NotesView),
    Files(tabs::files::FilesView),
    Plannings(tabs::plannings::PlanningsView),
    Blueprint(tabs::blueprint::BlueprintView),
    Tasks(tabs::tasks::BoardView),
}

impl TabView {
    fn tab(&self) -> Tab {
        match self {
            TabView::Calendar(_) => Tab::Calendar,
            TabView::Mail(_) => Tab::Mail,
            TabView::Messages(_) => Tab::Messages,
            TabView::Notes(_) => Tab::Notes,
            TabView::Files(_) => Tab::Files,
            TabView::Plannings(_) => Tab::Plannings,
            TabView::Blueprint(_) => Tab::Blueprint,
            TabView::Tasks(_) => Tab::Tasks,
        }
    }
}

/// Réglages d'affichage rangés dans les préférences (panneau caché, liste masquée, sections
/// repliées, nombre de jours) : chaque fenêtre a les siens, copiés de la fenêtre principale à son
/// ouverture et échangés avec les préférences le temps de son dessin. Seule la fenêtre
/// principale les enregistre.
#[derive(Clone)]
struct ViewPrefs {
    mail_list_hidden: bool,
    categories_collapsed: bool,
    groups_collapsed: bool,
    calendar_side_hidden: bool,
    calendar_days: u8,
    chat_side_hidden: bool,
    chat_people_hidden: bool,
    files_side_hidden: bool,
    blueprint_side_hidden: bool,
}

impl ViewPrefs {
    fn of(p: &Prefs) -> Self {
        ViewPrefs {
            mail_list_hidden: p.mail_list_hidden,
            categories_collapsed: p.categories_collapsed,
            groups_collapsed: p.groups_collapsed,
            calendar_side_hidden: p.calendar_side_hidden,
            calendar_days: p.calendar_days,
            chat_side_hidden: p.chat_side_hidden,
            chat_people_hidden: p.chat_people_hidden,
            files_side_hidden: p.files_side_hidden,
            blueprint_side_hidden: p.blueprint_side_hidden,
        }
    }

    fn swap(&mut self, p: &mut Prefs) {
        std::mem::swap(&mut self.mail_list_hidden, &mut p.mail_list_hidden);
        std::mem::swap(&mut self.categories_collapsed, &mut p.categories_collapsed);
        std::mem::swap(&mut self.groups_collapsed, &mut p.groups_collapsed);
        std::mem::swap(&mut self.calendar_side_hidden, &mut p.calendar_side_hidden);
        std::mem::swap(&mut self.calendar_days, &mut p.calendar_days);
        std::mem::swap(&mut self.chat_side_hidden, &mut p.chat_side_hidden);
        std::mem::swap(&mut self.chat_people_hidden, &mut p.chat_people_hidden);
        std::mem::swap(&mut self.files_side_hidden, &mut p.files_side_hidden);
        std::mem::swap(&mut self.blueprint_side_hidden, &mut p.blueprint_side_hidden);
    }
}

/// Tout ce qui est propre à une fenêtre détachée : sa navigation et ses réglages d'affichage.
struct WindowState {
    view: Option<TabView>,
    prefs: ViewPrefs,
}

#[derive(Default)]
struct TabOut {
    dash: Option<tabs::dashboard::DashAction>,
    note: Option<tabs::notes::NotesAction>,
    board: Option<tabs::tasks::BoardOut>,
}

pub struct WorkTableApp {
    /// Réglages modifiés, pas encore enregistrés : enregistrés quand l'édition est finie (pas à
    /// chaque image pendant le glisser d'un curseur).
    prefs_dirty: Option<std::time::Instant>,
    /// Empreinte des réglages au dernier contrôle et date de ce contrôle : les réglages ne sont
    /// plus copiés ni comparés en entier à chaque image (voir la fin de `ui`).
    prefs_print: u64,
    prefs_checked: std::time::Instant,
    /// Langue, thème et polices appliqués (comparés à chaque image, c'est peu coûteux).
    applied: (crate::i18n::Language, theme::ThemeId, theme::FontPrefs),
    /// Copies des événements mis en évidence : à remettre à jour (nouvelles données Google).
    timeline_due: bool,
    timeline_checked: std::time::Instant,
    current: Tab,
    /// Onglets ouverts dans leur propre fenêtre (voir `detach.rs`).
    detached: Vec<crate::detach::Detached>,
    /// Position ou épingle d'une fenêtre changée, pas encore enregistrée.
    windows_dirty: Option<std::time::Instant>,
    /// Position et taille données à chaque fenêtre détachée à sa création (pas renvoyées ensuite).
    window_init: std::collections::HashMap<u64, [f32; 4]>,
    /// Fenêtre où la recherche Ctrl+Espace est affichée (principale ou détachée).
    search_host: egui::ViewportId,
    /// Navigation propre à chaque fenêtre détachée, par identifiant de fenêtre.
    views: std::collections::HashMap<u64, WindowState>,
    /// Fenêtre détachée où vient de s'appliquer une navigation (à mettre au premier plan).
    nav_window: Option<u64>,
    account: Account,
    /// Service web HyperPlanning (identifiants, test de connexion).
    hyperplanning: crate::hyperplanning::HyperPlanning,
    plannings: tabs::plannings::PlanningsState,
    mail: MailState,
    calendar: tabs::calendar::CalendarState,
    chat: tabs::messages::ChatState,
    tasks: crate::tasks::Tasks,
    search: crate::search::Palette,
    drive: tabs::files::DriveState,
    notes: tabs::notes::NotesState,
    blueprint: tabs::blueprint::BlueprintState,
    /// Tableau des tâches (navigation ; les tâches elles-mêmes sont dans `tasks`).
    task_board: tabs::tasks::TaskBoard,
    links: crate::links::Links,
    notify: crate::notify::Notifier,
    /// Fiches contact (annuaire caché, chiffré) et leur overlay.
    people: crate::people::People,
    card: crate::people::CardView,
    prefs: Prefs,
    /// Mises à jour publiées sur GitHub (vérifiées au lancement).
    update: crate::update::Updater,
    /// Image du compte (pastille Compte) et panneau Compte ouvert.
    avatar: crate::avatar::Avatar,
    account_panel: crate::account_panel::AccountPanel,
    settings_panel: tabs::settings::SettingsPanel,
    /// Matière de la fenêtre principale pendant que l'app tourne (synchro, flou du système, fond d'écran).
    matiere: crate::matiere::Matiere,
}

impl WorkTableApp {
    /// Mails non lus de la boîte de réception (aperçu au survol de l'icône Mail).
    fn mail_peek(&self) -> Vec<sidebar::PeekItem> {
        let mut seen = std::collections::HashSet::new();
        let mut v: Vec<&crate::google::gmail::Summary> =
            self.mail.messages.iter().filter(|m| m.unread() && m.labels.iter().any(|l| l == "INBOX") && seen.insert(m.thread_id.clone())).collect();
        v.sort_by_key(|m| -m.date);
        v.into_iter()
            .map(|m| sidebar::PeekItem {
                icon: "✉️",
                title: m.sender_name().to_string(),
                text: if m.subject.trim().is_empty() { t!("(sans objet)", "(no subject)").into() } else { m.subject.clone() },
                when: m.date,
                target: crate::search::Target::Mail(m.id.clone()),
            })
            .collect()
    }

    /// Conversations Chat non lues (aperçu au survol de l'icône Messages).
    fn chat_peek(&self) -> Vec<sidebar::PeekItem> {
        let mut v: Vec<_> = self.chat.spaces.iter().filter(|s| self.chat.unread(s) && !self.chat.is_muted(&s.name)).collect();
        v.sort_by_key(|s| -s.last_active);
        v.into_iter()
            .map(|sp| {
                let last = self.chat.msgs.get(&sp.name).and_then(|l| l.iter().rev().find(|m| !m.text.trim().is_empty()));
                let text = match last {
                    Some(m) => tf!("{} : {}", "{}: {}", self.chat.name_of(&m.sender), m.text.replace(['\n', '\r'], " ")),
                    None => t!("Nouveaux messages", "New messages").into(),
                };
                sidebar::PeekItem { icon: "💬", title: self.chat.title(sp), text, when: sp.last_active, target: crate::search::Target::Space(sp.name.clone()) }
            })
            .collect()
    }

    pub fn new(ctx: &egui::Context) -> Self {
        let mut prefs = Prefs::load();
        crate::i18n::set(prefs.language);
        if prefs.theme == theme::ThemeId::Retired {
            prefs.theme = theme::ThemeId::Monochrome;
        }
        theme::set_fonts(ctx, &prefs.fonts);
        theme::set_theme(ctx, prefs.theme);
        tabs::messages::emoji::set_recent(prefs.chat_recent_emojis.clone());
        tabs::messages::emoji::set_tone(prefs.emoji_tone);
        // Raccourci global (rouvre l'app en arrière-plan) et demandes d'une autre instance.
        crate::background::start(ctx, &prefs.show_hotkey, &prefs.quit_key());
        // Nouvelle version sur GitHub ? (en arrière-plan ; pastille sur le bouton Réglages)
        let update = crate::update::Updater::default();
        update.check(ctx);
        let now = std::time::Instant::now();
        Self {
            prefs_dirty: None,
            prefs_print: prefs_fingerprint(&prefs),
            prefs_checked: now,
            applied: (prefs.language, prefs.theme, prefs.fonts),
            timeline_due: true,
            timeline_checked: now,
            current: Tab::Dashboard,
            detached: crate::detach::load(),
            windows_dirty: None,
            window_init: Default::default(),
            search_host: egui::ViewportId::ROOT,
            views: Default::default(),
            nav_window: None,
            account: Account::new(ctx.clone()),
            hyperplanning: crate::hyperplanning::HyperPlanning::new(ctx.clone()),
            plannings: Default::default(),
            mail: MailState::default(),
            calendar: Default::default(),
            chat: Default::default(),
            tasks: crate::tasks::Tasks::load(),
            search: Default::default(),
            drive: Default::default(),
            notes: Default::default(),
            blueprint: Default::default(),
            task_board: Default::default(),
            links: crate::links::Links::load(),
            notify: Default::default(),
            people: Default::default(),
            card: Default::default(),
            prefs,
            update,
            avatar: Default::default(),
            account_panel: Default::default(),
            settings_panel: Default::default(),
            matiere: Default::default(),
        }
    }
}

/// Empreinte des réglages, calculée sans les copier : sert à repérer une modification.
fn prefs_fingerprint(p: &Prefs) -> u64 {
    use std::hash::Hasher;
    struct W(std::collections::hash_map::DefaultHasher);
    impl std::io::Write for W {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            self.0.write(b);
            Ok(b.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let mut w = W(Default::default());
    let _ = serde_json::to_writer(&mut w, p);
    w.0.finish()
}

impl WorkTableApp {
    /// Fiche « Auteur » d'un fichier Drive : ouvre l'élément demandé dans son onglet.
    fn drive_action(&mut self, a: tabs::files::author::DriveAction) {
        use tabs::files::author::DriveAction as A;
        match a {
            A::OpenMail(id) => self.go_to(crate::search::Target::Mail(id)),
            A::MailsFrom(email) => self.act_in(Tab::Mail, None, |s| {
                s.mail.show_from(&s.account, &email);
                s.current = Tab::Mail;
            }),
            A::WriteMail(email) => self.act_in(Tab::Mail, None, |s| {
                let mailbox = s.mail.contacts.get(&email).map(|c| c.mailbox()).unwrap_or(email);
                s.mail.write_to(mailbox);
                s.current = Tab::Mail;
            }),
            A::ChatWith(email) => self.act_in(Tab::Messages, None, |s| {
                s.chat.request_dm(email);
                s.current = Tab::Messages;
            }),
            A::OpenSpace(space) => self.go_to(crate::search::Target::Space(space)),
            A::OpenEvent(e) => self.act_in(Tab::Calendar, None, |s| {
                s.calendar.show_event(&e);
                s.current = Tab::Calendar;
            }),
        }
    }
}

impl WorkTableApp {
    /// Applique pour de vrai une action d'un graph actif du Blueprint.
    fn apply_blueprint(&mut self, a: tabs::blueprint::runtime::Applied) {
        use crate::notify::Target as N;
        use tabs::blueprint::runtime::Origin;
        use tabs::blueprint::sim::{Effect, Item};
        // Mail reçu (par son identifiant) : celui qui a déclenché le graph, sinon dans la boîte.
        let summary = |app: &Self, id: &str| -> Option<crate::google::gmail::Summary> {
            if let Origin::Mail(m) = &a.origin
                && m.id == id
            {
                return Some((**m).clone());
            }
            app.mail.messages.iter().find(|m| m.id == id).cloned()
        };
        let message = |app: &Self, name: &str| -> Option<crate::google::chat::ChatMessage> {
            if let Origin::Chat(m) = &a.origin
                && m.name == name
            {
                return Some((**m).clone());
            }
            app.chat.msgs.values().flatten().find(|m| m.name == name).cloned()
        };
        match a.effect.clone() {
            Effect::Notify { icon, title, body, dnd } => {
                let then = match &a.origin {
                    Origin::Mail(m) => N::Mail(m.id.clone()),
                    Origin::Chat(m) => N::Space(m.space.clone()),
                    Origin::Event(e) => N::Event((**e).clone()),
                    Origin::Reminder(t) => N::Reminder(t.id),
                };
                self.notify.on_blueprint(&self.prefs, &title, &body, tabs::blueprint::icon_tab(&icon), Some(then), dnd);
            }
            Effect::Task { title, doing } => {
                if let Some(id) = self.tasks.add_task(&title)
                    && doing
                {
                    self.tasks.set_status(id, crate::tasks::Status::Doing);
                }
            }
            Effect::Event { title, in_minutes, duration } => {
                // Début à la minute près.
                let start = (chrono::Local::now().timestamp_millis() + in_minutes * 60_000) / 60_000 * 60_000;
                let ev = crate::google::calendar::CalEvent { calendar: "primary".into(), title, start, end: start + duration * 60_000, ..Default::default() };
                self.account.run(move |s| {
                    Ok(match crate::google::calendar::create(s, &ev, false) {
                        Ok(event) => Event::CalSaved { event, previous: None },
                        Err(e) => Event::CalError(e),
                    })
                });
            }
            Effect::Pin(Item::Mail(id)) => {
                if !self.mail.pinned.contains(&id)
                    && let Some(m) = summary(self, &id)
                {
                    self.mail.toggle_pin(&m);
                }
            }
            Effect::Pin(Item::Message(name)) => {
                if !self.chat.pins.contains(&name)
                    && let Some(m) = message(self, &name)
                {
                    let sender = self.chat.name_of(&m.sender);
                    let title = self.chat.space(&m.space).map(|s| self.chat.title(s)).unwrap_or_default();
                    self.chat.pins.toggle(&m, sender, title);
                }
            }
            Effect::Star(Item::Mail(id)) => {
                if let Some(m) = summary(self, &id)
                    && !m.starred()
                {
                    self.mail.toggle_star(&self.account, &m);
                }
            }
            // Message : sa conversation passe en favoris.
            Effect::Star(Item::Message(name)) => {
                let space = name.split("/messages/").next().unwrap_or_default().to_string();
                if !space.is_empty() && !self.prefs.chat_favorites.contains(&space) {
                    self.prefs.chat_favorites.push(space);
                }
            }
            Effect::Trash(id) => self.mail.trash(&self.account, &id, true),
            Effect::Group { mail, group, hide_inbox } => match self.mail.labels.iter().find(|l| l.user && l.name.eq_ignore_ascii_case(&group)).cloned() {
                Some(label) => self.mail.file_in_group(&self.account, &mail, &label, hide_inbox),
                // Groupe inconnu : créé dans Gmail, puis le mail y est rangé.
                None => self.account.run(move |s| {
                    let label = crate::google::gmail::create_label(s, &group)?;
                    let remove = if hide_inbox { vec!["INBOX".to_string()] } else { Vec::new() };
                    let labels = crate::google::gmail::modify(s, &mail, &[label.id], &remove)?;
                    Ok(Event::Modified { id: mail, labels })
                }),
            },
            // Catégorie Gmail : on ajoute la nouvelle, on retire les autres.
            Effect::Category { mail, label } => {
                let remove: Vec<String> = tabs::blueprint::CATEGORIES.iter().map(|c| c.0.to_string()).filter(|c| *c != label).collect();
                self.account.run(move |s| {
                    let labels = crate::google::gmail::modify(s, &mail, &[label], &remove)?;
                    Ok(Event::Modified { id: mail, labels })
                });
            }
            Effect::Note { title, body } => self.notes.create(&title, &body),
            // Rappel : une tâche « À faire » avec son rappel minuté (comme le panneau Rappels).
            Effect::Reminder { title, in_minutes, at } => {
                let now = chrono::Local::now();
                let due = match (in_minutes, at) {
                    (Some(m), _) => Some(now.timestamp_millis() + m * 60_000),
                    (None, Some(at)) => tabs::blueprint::next_time(&at, now),
                    _ => None,
                };
                if let Some(due) = due
                    && let Some(task) = self.tasks.add_task(&title)
                {
                    self.tasks.add_timer(task, due);
                }
            }
            Effect::Snooze { reminder, minutes } => self.tasks.snooze(reminder, minutes),
            Effect::Unremind(id) => self.tasks.remove_timer(id),
        }
    }

    /// Clic sur une notification : y aller.
    fn open_notification(&mut self, ctx: &egui::Context, t: crate::notify::Target) {
        use crate::notify::Target as N;
        use crate::search::Target;
        match t {
            N::Mail(id) => self.go_to(Target::Mail(id)),
            N::Space(s) => self.go_to(Target::Space(s)),
            N::Drive(f) => self.go_to(Target::Drive(f)),
            N::Event(e) => self.go_to(Target::Event(e)),
            N::Reminder(id) => self.show_timer(ctx, id),
            // Notification d'un graph : ce qui l'a déclenchée, sinon l'onglet Blueprint.
            N::Blueprint { then: Some(t), .. } => self.open_notification(ctx, *t),
            N::Blueprint { then: None, .. } => self.current = Tab::Blueprint,
        }
    }

    /// Rappel minuté : panneau Rappels du tableau de bord, carte mise en évidence.
    fn show_timer(&mut self, ctx: &egui::Context, id: u64) {
        self.current = Tab::Dashboard;
        tabs::dashboard::flash_timer(ctx, id);
    }

    /// Élément ouvert depuis une fiche contact.
    fn card_action(&mut self, a: crate::people::Action) {
        use crate::people::Action as A;
        use crate::search::Target;
        use tabs::files::author::DriveAction as D;
        match a {
            A::Mail(id) => self.go_to(Target::Mail(id)),
            A::Space(s) => self.go_to(Target::Space(s)),
            A::Drive(f) => self.go_to(Target::Drive(f)),
            A::File(f) => self.go_to(Target::File(f)),
            A::Event(cal, id, start) => match crate::people::live_event(&self.calendar, &cal, &id, start) {
                Some(e) => self.go_to(Target::Event(e)),
                None => self.go_to(Target::Date(tabs::calendar::date_of(start))),
            },
            A::WriteMail(email) => self.drive_action(D::WriteMail(email)),
            A::ChatWith(email) => self.drive_action(D::ChatWith(email)),
            A::Directory(email) => self.go_to(Target::Contact(email)),
        }
    }
}

impl eframe::App for WorkTableApp {
    /// Fond transparent : la fenêtre du bandeau de notification ne montre que la capsule
    /// (la fenêtre principale est entièrement recouverte par l'interface).
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0; 4]
    }

    /// Fermeture : dernier enregistrement de la copie locale des conversations.
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        // Fenêtres détachées : position retrouvée au prochain lancement.
        if self.windows_dirty.take().is_some() {
            crate::detach::save(&self.detached);
        }
        // Aussi une modification pas encore repérée (faite sans action de l'utilisateur).
        if self.prefs_dirty.take().is_some() || prefs_fingerprint(&self.prefs) != self.prefs_print {
            self.prefs.save();
        }
        self.chat.flush_store();
        self.people.flush();
        // Brouillon en cours d'écriture : gardé pour le prochain lancement.
        let current = self.mail.draft.clone();
        self.mail.drafts.persist(current.as_ref());
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let window_rect = ui.max_rect();
        // Fermeture → arrière-plan ; raccourci global modifié dans les réglages.
        crate::background::on_frame(ui.ctx(), &self.prefs.show_hotkey, &self.prefs.quit_key());
        crate::spell::configure(!self.prefs.spell_off, !self.prefs.spell_no_fr, !self.prefs.spell_no_en);
        crate::liquid::set_settings(ui.ctx(), self.prefs.animation);
        crate::titlebar::apply_system_frame(ui.ctx(), self.prefs.system_frame);
        crate::titlebar::set_mac_style(self.prefs.window_style == crate::prefs::WindowStyle::MacCustom);
        // Visionneuse d'images (avant les onglets : elle prend Échap pour elle).
        crate::lightbox::show(ui.ctx());

        // HyperPlanning : copie locale et synchronisation en arrière-plan.
        self.hyperplanning.tick();
        // Résultats des requêtes Google arrivés depuis la dernière frame.
        for ev in self.account.poll() {
            self.timeline_due = true;
            match ev {
                Event::Ready => {
                    self.calendar.on_ready(&self.account);
                    self.chat.on_ready();
                    self.drive.on_ready();
                    self.mail_event(Event::Ready);
                }
                e @ (Event::Calendars(_) | Event::CalEvents { .. } | Event::CalSaved { .. } | Event::CalDeleted { .. } | Event::CalError(_)) => self.calendar_event(e),
                Event::Chat(e) => {
                    if let crate::google::chat::ChatEvent::Messages { space, list, .. } = &e {
                        self.notify.on_chat_messages(space, list, &self.chat, &self.prefs);
                        self.blueprint.on_chat_messages(space, list, &self.chat, self.prefs.do_not_disturb);
                    }
                    let spaces = matches!(e, crate::google::chat::ChatEvent::Spaces(_));
                    self.chat_event(e);
                    if spaces {
                        self.notify.on_chat_spaces(&self.chat, &self.account, &self.prefs);
                        self.blueprint.on_chat_spaces(&self.chat, &self.account);
                    }
                }
                // Mails : chargement complet (référence) ou relève (nouveaux mails à notifier, et
                // à donner aux graphs actifs du Blueprint).
                Event::Messages { label, mut list } => {
                    // Adresses en spam : leurs mails quittent la boîte de réception (et Gmail).
                    let diverted = tabs::mail::divert_spam(&self.account, &mut list, &self.prefs.spam_senders);
                    // Retirés de la liste affichée (boîte, catégorie, groupe), sauf dans les spams.
                    if label != "SPAM" {
                        list.retain(|m| !diverted.contains(&m.id));
                    }
                    self.notify.on_mails(&list, &self.prefs, true);
                    self.blueprint.on_mails(&list, true, &self.account);
                    self.mail_event(Event::Messages { label, list });
                }
                Event::Delta { mut changed, deleted } => {
                    tabs::mail::divert_spam(&self.account, &mut changed, &self.prefs.spam_senders);
                    self.notify.on_mails(&changed, &self.prefs, false);
                    self.blueprint.on_mails(&changed, false, &self.account);
                    self.mail_event(Event::Delta { changed, deleted });
                }
                Event::BlueprintMail(full) => {
                    // Nom de la fiche contact de l'expéditeur (mots-clés du Blueprint).
                    let email = crate::tabs::mail::contacts::parse_mailbox(&full.summary.from).map(|(_, e)| e).unwrap_or_default();
                    let contact = match self.people.find(&email) {
                        Some(card) => crate::people::display_name(card, &self.mail.contacts),
                        None => self.mail.contacts.get(&email).map(|k| k.name.clone()).unwrap_or_default(),
                    };
                    self.blueprint.on_full_mail(&full, &self.mail.labels, &contact, self.prefs.do_not_disturb);
                }
                // Recherches du sélecteur de liens du tableau des tâches : à sa fenêtre.
                Event::MailSearch { query, list } if query.starts_with(tabs::notes::links::TASK_PREFIX) => {
                    self.task_board.on_mail(&query, list.clone());
                    self.broadcast(Tab::Tasks, |s| s.task_board.on_mail(&query, list.clone()));
                }
                Event::Drive(crate::google::drive::DriveEvent::Found { query, files }) if query.starts_with(tabs::notes::links::TASK_PREFIX) => {
                    self.task_board.on_drive(&query, files.clone());
                    self.broadcast(Tab::Tasks, |s| s.task_board.on_drive(&query, files.clone()));
                }
                Event::MailSearch { query, list } => {
                    if let Some(list) = self.notes.on_mail(&query, list) {
                        self.search.on_remote(query, list);
                    }
                }
                Event::Drive(crate::google::drive::DriveEvent::Found { query, files }) => {
                    if let Some(files) = self.notes.on_drive(&query, files) {
                        self.search.on_drive(query, files);
                    }
                }
                Event::PersonMails { email, list } => {
                    let own = self.account.session().map(|s| s.email.to_lowercase()).unwrap_or_default();
                    self.people.on_mails(email, list, &own);
                }
                Event::Drive(e) => {
                    if let crate::google::drive::DriveEvent::Listing { source: crate::google::drive::Source::Shared, files, .. } = &e {
                        self.notify.on_shared(files, &self.prefs);
                    }
                    self.drive.handle(e, &self.account)
                }
                e => self.mail_event(e),
            }
        }
        // Événements mis en évidence dans le quadrillage : copies tenues à jour (enregistrées),
        // dès l'arrivée de données Google, sinon toutes les 2 s (pas à chaque image).
        if self.timeline_due || self.timeline_checked.elapsed() >= std::time::Duration::from_secs(2) {
            self.timeline_due = false;
            self.timeline_checked = std::time::Instant::now();
            tabs::timeline::sync_all(&self.calendar, &mut self.prefs);
        }
        self.mail.tick(&self.account, ui.ctx());
        self.calendar.background(&self.account, &self.prefs);
        self.chat.muted.clone_from(&self.prefs.chat_muted);
        self.chat.recent_emojis = tabs::messages::emoji::recent();
        self.chat.background(&self.account, self.current == Tab::Messages, ui.ctx());
        self.notes.background(ui.ctx());
        self.people.background(ui.ctx(), &self.account, &self.mail, &self.chat, &self.calendar, &self.drive);
        self.notify.background(ui.ctx(), &self.account, &self.calendar, &self.prefs);
        // Graphs actifs du Blueprint : rendez-vous qui commencent, puis effets de toutes les
        // exécutions de cette image (notification, tâche, corbeille…).
        for fx in self.blueprint.background(&self.calendar, &self.prefs) {
            self.apply_blueprint(fx);
        }
        // Rappels minutés : notification à l'échéance, pastilles dans le calendrier.
        let now = chrono::Local::now().timestamp_millis();
        for t in self.tasks.fire_due(now) {
            let late = t.due < now - 60_000;
            self.notify.on_timer(&self.prefs, &t, late);
            self.blueprint.on_timer(&t, late, self.prefs.do_not_disturb);
        }
        self.tasks.save_if_needed();
        if let Some(next) = self.tasks.timers.iter().filter(|t| !t.fired).map(|t| t.due).min() {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis((next - now).clamp(200, 60_000) as u64));
        }
        self.calendar.timers.clone_from(&self.tasks.timers);
        if let Some(id) = self.calendar.open_timer.take() {
            self.show_timer(ui.ctx(), id);
        }
        // Onglet affiché au début de l'image : si une action mène à un onglet détaché, c'est sa
        // fenêtre qui passe au premier plan, la fenêtre principale garde son onglet.
        let shown = self.current;

        // 1. L'onglet ouvert occupe toute la fenêtre.
        //    La marge gauche réserve la place de la barre flottante pour garder le contenu lisible.
        let mut out = TabOut::default();
        // Fond : matière de la fenêtre (règle 13), peinte sous le contenu. Coins arrondis et contour en style
        // de fenêtre macOS Custom.
        self.matiere.update(ui.ctx(), frame, &self.prefs.matiere);
        self.matiere.peindre(ui.ctx(), ui.painter(), window_rect, crate::titlebar::window_corner(ui.ctx()), &self.prefs.matiere);
        let bg = egui::Frame::new().corner_radius(crate::titlebar::window_corner(ui.ctx())).stroke(crate::titlebar::window_stroke(ui.ctx()));
        egui::CentralPanel::no_frame().frame(bg.inner_margin(Margin { left: theme::CONTENT_LEFT_INSET, right: 32, top: 36, bottom: 32 })).show(ui, |ui| {
            if self.is_detached(self.current) {
                self.detached_placeholder(ui, self.current);
            } else {
                out = self.tab_ui(ui, self.current);
            }
        });
        self.apply_tab_out(out);

        // Liens entre onglets : écrire sur Chat depuis l'annuaire, un mail depuis Chat.
        if let Some(email) = self.mail.chat_to.take() {
            self.drive_action(tabs::files::author::DriveAction::ChatWith(email));
        }
        if let Some(email) = self.chat.mail_to.take() {
            self.drive_action(tabs::files::author::DriveAction::WriteMail(email));
        }

        // Heure en haut à droite : un clic la masque ou la réaffiche (animation élastique).
        if crate::widgets::clock(ui.ctx(), window_rect, self.prefs.clock_hidden) {
            self.prefs.clock_hidden = !self.prefs.clock_hidden;
        }
        // « Ne pas déranger », à gauche de l'heure, seulement dans le tableau de bord : la bascule
        // fait vibrer les panneaux en vague à partir du bouton.
        if self.current == Tab::Dashboard
            && let Some(origin) = crate::widgets::do_not_disturb(ui.ctx(), window_rect, self.prefs.do_not_disturb)
        {
            self.prefs.do_not_disturb = !self.prefs.do_not_disturb;
            if self.prefs.do_not_disturb {
                self.notify.silence();
            }
            crate::widgets::start_wave(ui.ctx(), origin);
        }

        // 2. Barre de navigation verticale en pilule, dessinée par-dessus (pastilles « non lus »).
        let badges = [(Tab::Mail, self.mail.inbox_unread), (Tab::Messages, self.chat.unread_count())];
        // Aperçus calculés seulement au survol de l'icône (pas à chaque image).
        let peeks = |t: Tab| match t {
            Tab::Mail => self.mail_peek(),
            Tab::Messages => self.chat_peek(),
            _ => Vec::new(),
        };
        match sidebar::show(ui.ctx(), window_rect, self.current, &badges, &peeks) {
            Some(sidebar::Nav::Tab(tab)) => self.open_tab(ui.ctx(), tab),
            Some(sidebar::Nav::Go(t)) => self.go_to(*t),
            Some(sidebar::Nav::Detach(tab, at)) => self.detach_at(ui.ctx(), tab, Some(at)),
            None => {}
        }

        // Galerie des onglets personnalisés (clic droit sur le logo).
        if let Some(id) = crate::gallery::show(ui.ctx(), &mut self.prefs) {
            self.current = Tab::Custom(id);
        }
        // Onglet personnalisé supprimé pendant qu'il était ouvert : retour au tableau de bord.
        if let Tab::Custom(id) = self.current
            && crate::gallery::tab(&self.prefs, id).is_none()
        {
            self.current = Tab::Dashboard;
        }

        // Notifications (mail, message, document partagé, rendez-vous proche) : clic = y aller.
        if let Some(t) = self.notify.show(ui.ctx(), window_rect) {
            self.open_notification(ui.ctx(), t);
        }

        // 3. Pilule Blueprint + Réglages, ancrée en bas à gauche, toujours visible.
        // ⚙️ ouvre ou ferme le panneau Réglages (pas un onglet).
        match sidebar::bottom_buttons(ui.ctx(), window_rect, self.current, self.update.badge()) {
            Some(Tab::Settings) => self.settings_panel.toggle(ui.ctx()),
            Some(tab) => self.open_tab(ui.ctx(), tab),
            None => {}
        }

        // Pilule Compte, en haut à gauche : image du compte.
        self.avatar.tick(ui.ctx(), &mut self.chat, &self.account);
        let (avatar, chat) = (&self.avatar, &self.chat);
        if sidebar::account_button(ui.ctx(), window_rect, self.account_panel.is_open(), |p, c, r| avatar.paint(p, chat, c, r)) {
            self.account_panel.toggle(ui.ctx());
        }
        // Panneau Compte (fond flouté, par-dessus tout le reste).
        self.account_panel.show(ui.ctx(), &mut self.avatar, &self.chat, &mut self.account, &mut self.hyperplanning);
        // Panneau Réglages (fond flouté, par-dessus tout le reste).
        self.settings_panel.show(ui.ctx(), &mut self.prefs, &self.update, &self.matiere);

        // Barre de titre intégrée : déplacement, réduire / agrandir / fermer, redimensionnement ;
        // plus « Ouvrir dans une fenêtre » pour l'onglet affiché.
        if self.current.detachable() && !self.is_detached(self.current) {
            if crate::titlebar::show_with_detach(ui.ctx(), window_rect) {
                self.detach(ui.ctx(), self.current);
            }
        } else {
            crate::titlebar::show(ui.ctx(), window_rect);
        }

        // 4. Recherche globale (Ctrl+Espace), par-dessus tout le reste (aussi dans les fenêtres
        //    détachées : elle s'ouvre dans la fenêtre où on l'a demandée).
        if let Some(t) = self.search_ui(ui.ctx(), egui::ViewportId::ROOT) {
            self.go_to(t);
        }
        // Fiche contact (clic droit sur une trace d'une personne, ou depuis la recherche).
        if let Some(a) = self.card.show(ui.ctx(), &mut self.people, &self.mail, &self.chat, &self.account) {
            self.card_action(a);
        }

        let recent = tabs::messages::emoji::recent();
        let tone = tabs::messages::emoji::tone();
        if tone != self.prefs.emoji_tone {
            self.prefs.emoji_tone = tone;
        }
        if recent != self.prefs.chat_recent_emojis {
            self.prefs.chat_recent_emojis = recent;
        }

        // 5. Émojis en couleur (même rendu que dans Google Chat) dans tous les onglets.
        crate::emoji_img::colorize_frame(ui.ctx());

        if self.prefs.language != self.applied.0 {
            self.applied.0 = self.prefs.language;
            crate::i18n::set(self.prefs.language);
        }
        if self.prefs.theme != self.applied.1 {
            self.applied.1 = self.prefs.theme;
            theme::set_theme(ui.ctx(), self.prefs.theme);
        }
        if self.prefs.fonts != self.applied.2 {
            self.applied.2 = self.prefs.fonts;
            theme::set_fonts(ui.ctx(), &self.prefs.fonts);
        }
        // Réglages modifiés ? Contrôlé après une action (clic, glisser, touche, molette…), sinon
        // toutes les 0,5 s : le simple survol de la souris ne déclenche rien.
        let acted = ui.input(|i| i.pointer.any_down() || i.events.iter().any(|e| !matches!(e, egui::Event::PointerMoved(_) | egui::Event::MouseMoved(_))));
        if acted || self.prefs_checked.elapsed() >= std::time::Duration::from_millis(500) {
            self.prefs_checked = std::time::Instant::now();
            let print = prefs_fingerprint(&self.prefs);
            if print != self.prefs_print {
                self.prefs_print = print;
                self.prefs_dirty = Some(std::time::Instant::now());
            }
        }
        // Enregistrement une demi-seconde après la dernière modification, souris relâchée.
        if let Some(t) = self.prefs_dirty {
            let wait = std::time::Duration::from_millis(500);
            if t.elapsed() >= wait && !ui.input(|i| i.pointer.any_down()) {
                self.prefs_dirty = None;
                self.prefs.save();
            } else {
                ui.ctx().request_repaint_after(wait.saturating_sub(t.elapsed()).max(std::time::Duration::from_millis(50)));
            }
        }

        // 2. Onglets détachés, chacun dans sa fenêtre (même dessin que ci-dessus).
        self.detached_windows(ui.ctx());
        if self.current != shown
            && let Some(v) = self.nav_target(self.current)
        {
            ui.ctx().send_viewport_cmd_to(v, egui::ViewportCommand::Focus);
            self.current = shown;
        }

        // Animation d'ouverture / fermeture (arrière-plan), sur tout ce qui vient d'être dessiné.
        crate::background::paint(ui.ctx());
    }
}

impl WorkTableApp {
    /// Onglet affiché dans une ou plusieurs fenêtres détachées : on le signale, avec de quoi le
    /// ramener ou en ouvrir une autre.
    fn detached_placeholder(&mut self, ui: &mut egui::Ui, tab: Tab) {
        let n = self.detached.iter().filter(|d| d.tab == tab).count();
        ui.add_space(ui.available_height() * 0.3);
        let title = if n > 1 {
            tf!("Onglet ouvert dans {} fenêtres séparées", "Tab open in {} separate windows", n)
        } else {
            t!("Onglet ouvert dans une fenêtre séparée", "Tab open in a separate window").to_string()
        };
        crate::widgets::empty_state(ui, &title, tab.label());
        ui.add_space(12.0);
        ui.vertical_centered(|ui| {
            if ui.button(t!("Ramener ici", "Bring back here")).clicked() {
                self.reattach(tab);
            }
            if ui.button(t!("Afficher la fenêtre", "Show the window")).clicked()
                && let Some(v) = self.tab_window(tab)
            {
                ui.ctx().send_viewport_cmd_to(v, egui::ViewportCommand::Focus);
            }
            if ui.button(t!("Ouvrir une autre fenêtre", "Open another window")).clicked() {
                self.detach(ui.ctx(), tab);
            }
        });
    }

    /// Fenêtre détachée de `tab` à mettre au premier plan (la plus récente), s'il y en a une.
    fn tab_window(&self, tab: Tab) -> Option<egui::ViewportId> {
        self.detached.iter().rev().find(|d| d.tab == tab).map(|d| d.viewport())
    }

    /// Clic sur un onglet (barre latérale, pilule du bas) : détaché, sa fenêtre passe devant ;
    /// sinon il s'affiche dans la fenêtre principale.
    fn open_tab(&mut self, ctx: &egui::Context, tab: Tab) {
        match self.tab_window(tab) {
            Some(v) => ctx.send_viewport_cmd_to(v, egui::ViewportCommand::Focus),
            None => self.current = tab,
        }
    }

    /// Recherche globale dans la fenêtre `host` (principale ou détachée) : Ctrl+Espace l'ouvre ou
    /// la ferme dans la fenêtre où on l'a tapé ; ouverte ailleurs, elle y est fermée et rouverte ici.
    /// Rend le résultat choisi (à ouvrir avec `go_to`, dans la vue de la bonne fenêtre).
    fn search_ui(&mut self, ctx: &egui::Context, host: egui::ViewportId) -> Option<crate::search::Target> {
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Space)) {
            if self.search.open && self.search_host != host {
                self.search.toggle(ctx);
            }
            self.search_host = host;
            self.search.toggle(ctx);
        }
        if self.search_host != host {
            return None;
        }
        // Photos de profil des personnes proposées (copie locale chiffrée, sinon Google Chat).
        if self.search.open {
            self.chat.request_photos(&self.account);
            tabs::messages::prepare_photos(&mut self.chat, ctx);
        }
        self.search.show(ctx, &self.account, &self.mail, &self.calendar, &self.chat, &self.tasks, &self.notes, &self.people, &self.prefs, self.hyperplanning.data())
    }

    /// Navigation vers `tab` : si l'onglet est détaché, `f` s'applique à la vue d'une de ses
    /// fenêtres (celle d'où vient la demande, `from`, sinon la plus récente), qui passera au
    /// premier plan ; sinon à la fenêtre principale.
    fn act_in(&mut self, tab: Tab, from: Option<u64>, f: impl FnOnce(&mut Self)) {
        let window = self.detached.iter().find(|d| Some(d.id) == from && d.tab == tab).or_else(|| self.detached.iter().rev().find(|d| d.tab == tab)).map(|d| d.id);
        let Some(id) = window else {
            f(self);
            return;
        };
        let mut ws = self.views.remove(&id).unwrap_or_else(|| WindowState { view: self.new_view(tab), prefs: ViewPrefs::of(&self.prefs) });
        self.enter_window(&mut ws);
        f(self);
        self.enter_window(&mut ws);
        self.views.insert(id, ws);
        self.nav_window = Some(id);
    }

    /// Fenêtre détachée à mettre au premier plan après une navigation vers `tab`.
    fn nav_target(&mut self, tab: Tab) -> Option<egui::ViewportId> {
        let chosen = self.nav_window.take().and_then(|id| self.detached.iter().find(|d| d.id == id && d.tab == tab)).map(|d| d.viewport());
        chosen.or_else(|| self.tab_window(tab))
    }

    /// Navigation de départ d'une nouvelle fenêtre de `tab` (copiée sur la fenêtre principale).
    fn new_view(&self, tab: Tab) -> Option<TabView> {
        Some(match tab {
            Tab::Calendar => TabView::Calendar(self.calendar.new_view()),
            Tab::Mail => TabView::Mail(self.mail.new_view()),
            Tab::Messages => TabView::Messages(self.chat.new_view()),
            Tab::Notes => TabView::Notes(self.notes.new_view()),
            Tab::Files => TabView::Files(self.drive.new_view()),
            Tab::Plannings => TabView::Plannings(self.plannings.new_view()),
            Tab::Blueprint => TabView::Blueprint(self.blueprint.new_view()),
            Tab::Tasks => TabView::Tasks(self.task_board.new_view()),
            Tab::Dashboard | Tab::Settings | Tab::Custom(_) => return None,
        })
    }
    /// Entre dans une fenêtre détachée (ou en ressort : même appel) : sa navigation et ses réglages
    /// d'affichage prennent la place de ceux de la fenêtre principale.
    fn enter_window(&mut self, ws: &mut WindowState) {
        if let Some(v) = ws.view.as_mut() {
            self.swap_view(v);
        }
        ws.prefs.swap(&mut self.prefs);
    }

    /// Donne un événement à chaque fenêtre détachée de `tab`, avec sa propre vue : chacune y
    /// réagit comme la fenêtre principale (liste de son dossier, mail qu'elle ouvre, rédaction
    /// qu'elle envoie…). À appeler après le traitement par la fenêtre principale.
    fn broadcast(&mut self, tab: Tab, mut f: impl FnMut(&mut Self)) {
        let mut views = std::mem::take(&mut self.views);
        for ws in views.values_mut() {
            if let Some(v) = ws.view.as_mut().filter(|v| v.tab() == tab) {
                self.swap_view(v);
                f(self);
                self.swap_view(v);
            }
        }
        self.views = views;
    }

    fn mail_event(&mut self, e: Event) {
        self.mail.handle(e.clone(), &self.account);
        self.broadcast(Tab::Mail, |s| s.mail.handle(e.clone(), &s.account));
    }

    fn calendar_event(&mut self, e: Event) {
        self.calendar.handle(e.clone(), &self.account);
        self.broadcast(Tab::Calendar, |s| s.calendar.handle(e.clone(), &s.account));
    }

    fn chat_event(&mut self, e: crate::google::chat::ChatEvent) {
        self.chat.handle(e.clone(), &self.account);
        self.broadcast(Tab::Messages, |s| s.chat.handle(e.clone(), &s.account));
    }

    /// Échange la navigation d'une fenêtre avec celle de l'état de son onglet (avant et après
    /// son dessin).
    fn swap_view(&mut self, v: &mut TabView) {
        match v {
            TabView::Calendar(v) => self.calendar.swap_view(v),
            TabView::Mail(v) => self.mail.swap_view(v),
            TabView::Messages(v) => self.chat.swap_view(v),
            TabView::Notes(v) => self.notes.swap_view(v),
            TabView::Files(v) => self.drive.swap_view(v),
            TabView::Plannings(v) => self.plannings.swap_view(v),
            TabView::Blueprint(v) => self.blueprint.swap_view(v),
            TabView::Tasks(v) => self.task_board.swap_view(v),
        }
    }

    fn is_detached(&self, tab: Tab) -> bool {
        self.detached.iter().any(|d| d.tab == tab)
    }

    /// Ouvre `tab` dans une nouvelle fenêtre (plusieurs fenêtres du même onglet possibles).
    fn detach(&mut self, ctx: &egui::Context, tab: Tab) {
        self.detach_at(ctx, tab, None);
    }

    /// Même chose, la fenêtre placée sous `at` (point de la fenêtre principale où l'icône de
    /// l'onglet a été relâchée, voir `sidebar::tear_off`).
    fn detach_at(&mut self, ctx: &egui::Context, tab: Tab, at: Option<egui::Pos2>) {
        if !tab.detachable() {
            return;
        }
        // Point de l'écran : position de la fenêtre principale + point relâché.
        let screen = at.and_then(|p| ctx.input(|i| i.viewport().inner_rect).map(|r| [r.min.x + p.x, r.min.y + p.y]));
        let w = crate::detach::new(tab, &self.detached, screen);
        let v = w.viewport();
        self.detached.push(w);
        crate::detach::save(&self.detached);
        ctx.send_viewport_cmd_to(v, egui::ViewportCommand::Focus);
    }

    /// Ramène `tab` dans la fenêtre principale (toutes ses fenêtres se ferment).
    fn reattach(&mut self, tab: Tab) {
        for d in self.detached.iter().filter(|d| d.tab == tab) {
            self.views.remove(&d.id);
            self.window_init.remove(&d.id);
        }
        self.detached.retain(|d| d.tab != tab);
        crate::detach::save(&self.detached);
        self.current = tab;
    }

    /// Titre de la fenêtre d'un onglet détaché (numérotée quand l'onglet en a plusieurs).
    fn window_title(&self, w: &crate::detach::Detached) -> String {
        let tab = w.tab;
        let name = match tab {
            Tab::Custom(id) => crate::gallery::tab(&self.prefs, id).map(|t| t.name.clone()).unwrap_or_else(|| tab.label().to_string()),
            _ => tab.label().to_string(),
        };
        let same: Vec<u64> = self.detached.iter().filter(|d| d.tab == tab).map(|d| d.id).collect();
        match same.iter().position(|id| *id == w.id) {
            Some(i) if same.len() > 1 => format!("{name} ({}) — WorkTable", i + 1),
            _ => format!("{name} — WorkTable"),
        }
    }

    /// Fenêtres des onglets détachés (vraies fenêtres Windows, même barre de titre maison) ;
    /// fermer la dernière fenêtre d'un onglet le ramène dans la fenêtre principale.
    fn detached_windows(&mut self, ctx: &egui::Context) {
        // WorkTable caché (✕ ou Ctrl+Maj+Espace) : ses fenêtres détachées se cachent aussi (non
        // dessinées, elles se ferment) et reviennent à leur place quand il réapparaît.
        if crate::background::hidden() || crate::background::closing() {
            self.window_init.clear();
            return;
        }
        // Onglet personnalisé supprimé : ses fenêtres disparaissent.
        let before = self.detached.len();
        let prefs = &self.prefs;
        self.detached.retain(|d| !matches!(d.tab, Tab::Custom(id) if crate::gallery::tab(prefs, id).is_none()));
        let mut changed = self.detached.len() != before;
        let mut closed = Vec::new();
        // Conversations ouvertes dans les fenêtres Messages : relues et marquées lues aussi.
        self.chat.extra_open =
            self.views.values().filter_map(|w| if let Some(TabView::Messages(c)) = &w.view { tabs::messages::ChatState::view_open(c).map(str::to_string) } else { None }).collect();
        for i in 0..self.detached.len() {
            let d = self.detached[i].clone();
            let title = self.window_title(&d);
            let level = if d.on_top { egui::WindowLevel::AlwaysOnTop } else { egui::WindowLevel::Normal };
            // Position et taille données à la création seulement : les renvoyer à chaque image
            // lutterait contre le déplacement en cours (saccades).
            let init = *self.window_init.entry(d.id).or_insert(d.rect);
            let builder = egui::ViewportBuilder::default()
                .with_title(&title)
                .with_position([init[0], init[1]])
                .with_inner_size([init[2], init[3]])
                .with_min_inner_size(crate::detach::MIN_SIZE)
                .with_decorations(crate::titlebar::system_frame())
                .with_transparent(true)
                .with_window_level(level);
            let mut on_top = d.on_top;
            let mut rect = d.rect;
            let mut close = false;
            let mut out = TabOut::default();
            // Vue propre à cette fenêtre (créée à sa première image).
            let mut ws = self.views.remove(&d.id).unwrap_or_else(|| WindowState { view: self.new_view(d.tab), prefs: ViewPrefs::of(&self.prefs) });
            // Onglet de la fenêtre principale avant cette fenêtre (recherche, actions de l'onglet).
            let before = self.current;
            let mut found = None;
            ctx.show_viewport_immediate(d.viewport(), builder, |ui, _class| {
                let ctx = ui.ctx().clone();
                let window = ui.max_rect();
                crate::titlebar::sync_system_frame(&ctx);
                // Image ouverte depuis cette fenêtre : la visionneuse s'affiche ici.
                crate::lightbox::show(&ctx);
                let margin = Margin { left: 32, right: 32, top: (crate::titlebar::HEIGHT + 6.0) as i8, bottom: 32 };
                // Matière de l'app : teinte et aquarelle ; pas de flou du système (fenêtre native des fenêtres
                // détachées non accessible), le verre y est une teinte translucide.
                self.matiere.peindre(&ctx, ui.painter(), window, crate::titlebar::window_corner(&ctx), &self.prefs.matiere);
                let bg = egui::Frame::new().corner_radius(crate::titlebar::window_corner(&ctx)).stroke(crate::titlebar::window_stroke(&ctx));
                egui::CentralPanel::no_frame().frame(bg.inner_margin(margin)).show(ui, |ui| {
                    // Espace propre à cette fenêtre : défilement, tailles et replis séparés des
                    // autres fenêtres du même onglet.
                    // Règle d'or : la fenêtre dessine l'onglet avec SA vue (navigation, réglages
                    // d'affichage, identifiants d'interface), échangée puis rendue ; seules les
                    // données sont communes.
                    ui.push_id(("wt_window", d.id), |ui| {
                        self.enter_window(&mut ws);
                        out = crate::scope::within(d.id, || self.tab_ui(ui, d.tab));
                        // Brouillon de cette fenêtre enregistré automatiquement, comme celui de la principale.
                        if d.tab == Tab::Mail {
                            self.mail.track_draft(&self.account);
                        }
                        self.enter_window(&mut ws);
                    });
                });
                crate::titlebar::show_float(&ctx, window, &title, &mut on_top);
                // Ctrl+Espace : la recherche s'ouvre dans cette fenêtre.
                found = self.search_ui(&ctx, d.viewport());
                // Émojis en couleur, comme dans la fenêtre principale.
                crate::emoji_img::colorize_frame(&ctx);
                // Position et taille retenues (fenêtre non agrandie).
                if let Some(r) = ctx.input(|i| i.viewport().outer_rect)
                    && !ctx.input(|i| i.viewport().maximized.unwrap_or(false))
                {
                    rect = [r.left(), r.top(), r.width(), r.height()];
                }
                close = ctx.input(|i| i.viewport().close_requested());
            });
            // Action faite dans la fenêtre détachée qui change l'onglet de la fenêtre principale
            // (ouvrir un mail depuis un tableau de bord détaché…) : la fenêtre principale passe devant.
            self.views.insert(d.id, ws);
            self.apply_tab_out(out);
            // Résultat de la recherche : ouvert dans cette fenêtre si elle affiche l'onglet visé.
            if let Some(t) = found {
                self.go_to_from(t, Some(d.id));
            }
            if self.current != before {
                match self.nav_target(self.current) {
                    // Onglet visé lui-même détaché : sa fenêtre passe devant, la principale garde le sien.
                    Some(v) => {
                        ctx.send_viewport_cmd_to(v, egui::ViewportCommand::Focus);
                        self.current = before;
                    }
                    None => {
                        ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Focus);
                        ctx.request_repaint_of(egui::ViewportId::ROOT);
                    }
                }
            }
            if let Some(w) = self.detached.get_mut(i)
                && (w.on_top != on_top || w.rect != rect)
            {
                w.on_top = on_top;
                w.rect = rect;
                changed = true;
            }
            if close {
                closed.push((d.id, d.tab));
            }
        }
        for (id, tab) in closed {
            self.detached.retain(|d| d.id != id);
            self.window_init.remove(&id);
            self.views.remove(&id);
            // Dernière fenêtre de l'onglet fermée : la fenêtre principale l'affiche (sauf le tableau des
            // tâches, qui n'est qu'une page flottante).
            if !self.is_detached(tab) && tab != Tab::Tasks {
                self.current = tab;
            }
            changed = true;
        }
        // Enregistré 1 s après le dernier changement (pas à chaque image pendant un déplacement).
        if changed {
            self.windows_dirty = Some(std::time::Instant::now());
        }
        if let Some(t) = self.windows_dirty
            && t.elapsed() >= std::time::Duration::from_secs(1)
        {
            self.windows_dirty = None;
            crate::detach::save(&self.detached);
        } else if self.windows_dirty.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        }
    }

    /// Dessine un onglet : une seule fonction pour la fenêtre principale et les fenêtres
    /// détachées (aucun onglet n'a de code propre à l'une ou l'autre).
    fn tab_ui(&mut self, ui: &mut egui::Ui, tab: Tab) -> TabOut {
        let mut out = TabOut::default();
        match tab {
            Tab::Dashboard => {
                out.dash = tabs::dashboard::show(ui, &self.calendar, &mut self.mail, &mut self.chat.pins, &self.account, &mut self.prefs, &mut self.tasks, &mut self.links);
            }
            Tab::Calendar => tabs::calendar::show(ui, &mut self.calendar, &mut self.account, &mut self.prefs, &self.mail.contacts),
            Tab::Mail => tabs::mail::show(ui, &mut self.mail, &mut self.account, &mut self.prefs),
            Tab::Messages => tabs::messages::show(ui, &mut self.chat, &mut self.account, &mut self.prefs, &self.mail.contacts),
            Tab::Notes => out.note = tabs::notes::show(ui, &mut self.notes, &self.calendar, &self.mail, &self.chat, &self.tasks, &self.account),
            Tab::Files => {
                let links = tabs::files::author::Links { mail: &self.mail, chat: &self.chat, cal: &self.calendar };
                let action = tabs::files::show(ui, &mut self.drive, &mut self.account, &mut self.prefs, &links);
                if let Some(a) = action {
                    self.drive_action(a);
                }
            }
            Tab::Plannings => tabs::plannings::show(ui, &mut self.plannings, &mut self.hyperplanning, &mut self.prefs.hp_favorites),
            Tab::Blueprint => tabs::blueprint::show(ui, &mut self.blueprint, &mut self.prefs),
            Tab::Tasks => {
                out.board = tabs::tasks::show(ui, &mut self.task_board, &mut self.tasks, &mut self.notes, &self.calendar, &self.mail, &self.chat, &self.account);
            }
            // Les Réglages sont un panneau superposé (pilule ⚙️), jamais l'onglet affiché.
            Tab::Settings => {}
            Tab::Custom(id) => {
                let mut d = tabs::dashboard::Deps {
                    cal: &self.calendar,
                    mail: &mut self.mail,
                    pins: &mut self.chat.pins,
                    acc: &self.account,
                    tasks: &mut self.tasks,
                    links: &mut self.links,
                };
                out.dash = tabs::custom::show(ui, &mut self.prefs, id, &mut d);
            }
        }
        out
    }

    /// Demandes faites par un onglet pendant son dessin.
    fn apply_tab_out(&mut self, out: TabOut) {
        let TabOut { dash: dash_action, note: mut note_action, board } = out;
        // Tableau des tâches : élément rattaché (comme un lien de note) ou note liée.
        match board {
            Some(tabs::tasks::BoardOut::Link(a)) => note_action = Some(*a),
            Some(tabs::tasks::BoardOut::Note(id)) => self.go_to(crate::search::Target::Note(id)),
            None => {}
        }
        // Panneaux (tableau de bord, onglets personnalisés) : ouverture d'un mail, d'un jour…
        match dash_action {
            Some(tabs::dashboard::DashAction::Mail(id)) => self.go_to(crate::search::Target::Mail(id)),
            Some(tabs::dashboard::DashAction::Event(e)) => self.go_to(crate::search::Target::Event(e)),
            Some(tabs::dashboard::DashAction::Day(d)) => self.act_in(Tab::Calendar, None, |s| {
                s.calendar.reveal_date(&s.prefs, d);
                s.current = Tab::Calendar;
            }),
            Some(tabs::dashboard::DashAction::GridEvent(e)) => self.act_in(Tab::Calendar, None, |s| {
                s.calendar.reveal_event(&s.prefs, &e);
                s.current = Tab::Calendar;
            }),
            Some(tabs::dashboard::DashAction::Chat(space)) => self.go_to(crate::search::Target::Space(space)),
            Some(tabs::dashboard::DashAction::TaskBoard(task)) => self.open_task_board(task),
            None => {}
        }

        // Liens d'une note vers le calendrier, un mail ou un fichier Drive.
        match note_action {
            Some(tabs::notes::NotesAction::Event(e)) => self.go_to(crate::search::Target::Event(e)),
            Some(tabs::notes::NotesAction::Date(d)) => self.go_to(crate::search::Target::Date(d)),
            Some(tabs::notes::NotesAction::Mail(id)) => self.go_to(crate::search::Target::Mail(id)),
            Some(tabs::notes::NotesAction::Drive(f)) => self.go_to(crate::search::Target::Drive(f)),
            Some(tabs::notes::NotesAction::Chat(s)) => self.go_to(crate::search::Target::Space(s)),
            Some(tabs::notes::NotesAction::Task(id)) => self.open_task_board(Some(id)),
            None => {}
        }
    }

    /// Tableau des tâches, sur la tâche `task` : dans sa fenêtre (ouverte au besoin, puis mise au
    /// premier plan), ou dans la fenêtre principale si on l'y a ramené et qu'il y est affiché.
    fn open_task_board(&mut self, task: Option<u64>) {
        if !self.is_detached(Tab::Tasks) && self.current != Tab::Tasks {
            let w = crate::detach::new(Tab::Tasks, &self.detached, None);
            self.detached.push(w);
            crate::detach::save(&self.detached);
        }
        self.act_in(Tab::Tasks, None, |s| {
            if let Some(id) = task {
                s.task_board.select(id, &s.tasks);
            }
            s.current = Tab::Tasks;
        });
    }

    /// Se rend sur un résultat de la recherche globale.
    fn go_to(&mut self, t: crate::search::Target) {
        self.go_to_from(t, None);
    }

    /// Même chose, demandé depuis la fenêtre détachée `from` : si l'onglet visé est détaché, la
    /// navigation se fait dans la vue d'une de ses fenêtres (`from` si elle l'affiche).
    fn go_to_from(&mut self, t: crate::search::Target, from: Option<u64>) {
        use crate::search::Target;
        let tab = match &t {
            Target::Mail(_) | Target::Contact(_) | Target::Compose => Tab::Mail,
            Target::Event(_) | Target::Date(_) | Target::NewEvent => Tab::Calendar,
            Target::Space(_) => Tab::Messages,
            Target::Drive(_) => Tab::Files,
            Target::Planning(..) | Target::Plannings(_) | Target::Seance { .. } => Tab::Plannings,
            Target::Note(_) | Target::NewNote => Tab::Notes,
            Target::Tab(t) => *t,
            _ => Tab::Dashboard,
        };
        self.act_in(tab, from, |s| s.go_to_here(t));
    }

    fn go_to_here(&mut self, t: crate::search::Target) {
        use crate::search::Target;
        match t {
            Target::Mail(id) => {
                self.mail.open_from_elsewhere(&self.account, &id);
                self.current = Tab::Mail;
            }
            // Ouverte par la recherche elle-même (overlay de la fiche contact).
            Target::Person(_) => {}
            Target::Contact(email) => {
                self.mail.directory = true;
                self.mail.select_contact(&self.account, &email);
                self.current = Tab::Mail;
            }
            Target::Event(e) => {
                self.calendar.show_event(&e);
                self.current = Tab::Calendar;
            }
            Target::Date(d) => {
                self.calendar.show_date(d);
                self.current = Tab::Calendar;
            }
            Target::Space(s) => {
                self.chat.select(&self.account, &s);
                self.current = Tab::Messages;
            }
            Target::Task => self.current = Tab::Dashboard,
            Target::Drive(f) => {
                self.drive.reveal(&self.account, f);
                self.current = Tab::Files;
            }
            Target::Tab(Tab::Settings) => self.settings_panel.open_soon(),
            Target::Tab(t) => self.current = t,
            Target::Planning(kind, key) => {
                self.plannings.open(kind, key);
                self.current = Tab::Plannings;
            }
            Target::Plannings(list) => {
                self.plannings.open_many(list);
                self.current = Tab::Plannings;
            }
            Target::Seance { sel, cours, start } => {
                self.plannings.open_seance(sel, cours, start);
                self.current = Tab::Plannings;
            }
            Target::Note(id) => {
                self.notes.select(&id);
                self.current = Tab::Notes;
            }
            Target::NewNote => {
                self.notes.new_note();
                self.current = Tab::Notes;
            }
            Target::Compose => {
                self.mail.write_to(String::new());
                if let Some(d) = &mut self.mail.draft {
                    d.to.clear();
                }
                self.current = Tab::Mail;
            }
            Target::NewEvent => {
                let now = chrono::Local::now().timestamp_millis();
                let start = (now / 1_800_000 + 1) * 1_800_000;
                self.calendar.show_date(chrono::Local::now().date_naive());
                self.calendar.new_event(&self.prefs, start, start + 3_600_000, false);
                self.current = Tab::Calendar;
            }
            Target::File(f) => match (&f.url, &f.attachment) {
                (Some(u), _) => {
                    let _ = webbrowser::open(u);
                }
                (None, Some(a)) => self.mail.open_attachment_external(&self.account, a),
                _ => {}
            },
        }
    }
}
