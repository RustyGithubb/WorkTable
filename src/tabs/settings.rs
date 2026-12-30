//! Réglages de l'application. Seul le compte Google est fonctionnel pour l'instant.

use eframe::egui::{self, RichText};

use crate::google::{Account, Status};
use crate::liquid::Liquid;
use crate::prefs::{Animation, Curve, Prefs};
use crate::search::{Backdrop, overlay_frame};
use crate::{theme, widgets};

/// Panneau Réglages (clic sur la pilule ⚙️) : même boîte que la recherche Ctrl+Espace, sur fond
/// flouté ; fermé par Échap ou un clic à côté (la pilule comprise).
#[derive(Default)]
pub struct SettingsPanel {
    open: bool,
    bg: Backdrop,
    /// Remettre le défilement en haut (ouverture).
    scroll_top: bool,
    /// Ouverture demandée sans `Context` sous la main (depuis la recherche).
    pending: bool,
    /// Faire passer le fond devant les pilules (ouverture).
    raise: bool,
}

impl SettingsPanel {
    /// Ouvre le panneau à la prochaine image.
    pub fn open_soon(&mut self) {
        self.pending = true;
    }

    pub fn toggle(&mut self, ctx: &egui::Context) {
        if self.open {
            self.close();
        } else {
            self.open = true;
            self.scroll_top = true;
            self.raise = true;
            self.bg.start(ctx);
        }
    }

    fn close(&mut self) {
        self.open = false;
        self.bg.clear();
    }

    pub fn show(&mut self, ctx: &egui::Context, prefs: &mut Prefs, update: &crate::update::Updater, matiere: &crate::matiere::Matiere) {
        if std::mem::take(&mut self.pending) && !self.open {
            self.toggle(ctx);
        }
        if !self.open {
            return;
        }
        // Niveau Foreground (comme la fenêtre de rédaction) : les listes déroulantes (Langue,
        // Polices…) s'ouvrent au-dessus du panneau, pas dessous.
        let (k, mut close) = self.bg.show_in(ctx, "settings_backdrop", egui::Order::Foreground);
        // Liste ouverte ou raccourci en cours de saisie : Échap et le clic à côté sont pour eux.
        let busy = egui::Popup::is_any_open(ctx) || ctx.data(|d| d.get_temp::<Option<usize>>(crate::scope::id("wt_hotkey_recording"))).flatten().is_some();
        if busy {
            close = false;
        } else if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            close = true;
        }

        let screen = ctx.content_rect();
        // Même écart à gauche et à droite : 16 % de la largeur de la fenêtre (comme le haut et le
        // bas, 16 % de la hauteur). Même haut que la recherche Ctrl+Espace.
        let w = screen.width() * (1.0 - 2.0 * 0.16);
        let top = screen.top() + screen.height() * 0.16 - (1.0 - k) * 12.0;
        egui::Area::new(crate::scope::id("settings_box")).order(egui::Order::Foreground).fixed_pos(egui::pos2(screen.center().x - w / 2.0, top)).show(ctx, |ui| {
            ui.multiply_opacity(k);
            overlay_frame().show(ui, |ui| {
                ui.set_width(w - 28.0);
                // En-tête fixe : titre et « Quitter WorkTable ».
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(RichText::new(t!("Application", "Application")).small().color(theme::TEXT_FAINT()));
                        ui.label(RichText::new(t!("Réglages", "Settings")).font(theme::title_font(18.0)).color(theme::TEXT()));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), quit_button);
                });
                // Étiré vers le bas : même écart sous le panneau qu'au-dessus (comme Ctrl+Espace),
                // quelle que soit la hauteur de la fenêtre (14 px : marge du cadre).
                let bottom = screen.bottom() - screen.height() * 0.16;
                let h = (bottom - 14.0 - ui.cursor().top()).max(120.0);
                let mut scroll = egui::ScrollArea::vertical().min_scrolled_height(h).max_height(h).auto_shrink([false, false]);
                // Réouverture : de nouveau en haut.
                if std::mem::take(&mut self.scroll_top) {
                    scroll = scroll.vertical_scroll_offset(0.0);
                }
                scroll.show(ui, |ui| {
                    general(ui, prefs, update);
                    background_card(ui, prefs);
                    spelling_card(ui, prefs);
                    data_card(ui);
                    themes(ui, prefs, matiere);
                    fonts(ui, prefs);
                    animations(ui, prefs);
                    blueprint(ui, prefs);
                    dashboard_card(ui, prefs);
                    crate::tabs::timeline::settings(ui, prefs);
                    group_colors(ui, prefs);
                    spam_senders(ui, prefs);
                    notifications(ui, prefs);
                    section(ui, t!("À propos", "About"), &[("Version", "WorkTable", Value::Text(env!("CARGO_PKG_VERSION")))]);
                });
            });
        });
        let backdrop = egui::LayerId::new(egui::Order::Foreground, crate::scope::id("settings_backdrop"));
        // À l'ouverture, le fond passe devant les pilules (même niveau) ; ensuite les listes
        // déroulantes ouvertes plus tard restent devant lui.
        if std::mem::take(&mut self.raise) {
            ctx.move_to_top(backdrop);
        }
        // La boîte reste juste au-dessus de son fond, même après un clic sur le fond.
        ctx.set_sublayer(backdrop, egui::LayerId::new(egui::Order::Foreground, crate::scope::id("settings_box")));
        if close {
            self.close();
        }
    }
}

/// « Quitter WorkTable ». Icône « marche / arrêt » dessinée (le caractère ⏻ manque dans les
/// polices de Windows).
fn quit_button(ui: &mut egui::Ui) {
    let quit = egui::Button::new(RichText::new(t!("       Quitter WorkTable", "       Quit WorkTable")).strong().color(egui::Color32::WHITE))
        .fill(theme::TODAY())
        .corner_radius(egui::CornerRadius::same(10))
        .min_size(egui::vec2(0.0, 32.0));
    let resp = ui.add(quit).on_hover_text(t!(
        "Arrête vraiment l'application (fermer la fenêtre la laisse tourner en arrière-plan)",
        "Really stops the app (closing the window keeps it running in the background)"
    ));
    power_icon(ui.painter(), egui::pos2(resp.rect.left() + 20.0, resp.rect.center().y), 6.0, egui::Color32::WHITE);
    if resp.clicked() {
        crate::background::quit(ui.ctx());
    }
}

/// Section des Réglages : filet `BORDER` (8 px avant et après), titre en gras, contenu.
pub fn group<R>(ui: &mut egui::Ui, title: &str, body: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.add_space(8.0);
    ui.painter().hline(ui.max_rect().x_range(), ui.cursor().top(), egui::Stroke::new(1.0, theme::BORDER()));
    ui.add_space(8.0);
    ui.label(RichText::new(title).strong().color(theme::TEXT()));
    ui.add_space(4.0);
    body(ui)
}

/// Orthographe : activation, langues, dictionnaire personnel.
fn spelling_card(ui: &mut egui::Ui, prefs: &mut Prefs) {
    group(ui, t!("Orthographe", "Spelling"), |ui| {
        ui.label(
            RichText::new(t!(
                "Les mots inconnus sont soulignés en rouge pendant la saisie (mails, notes, messages, tâches, événements). Clic droit sur un mot souligné : corrections, ajout au dictionnaire.",
                "Unknown words are underlined in red as you type (mail, notes, messages, tasks, events). Right-click an underlined word: corrections, add to dictionary."
            ))
            .small()
            .color(theme::TEXT_FAINT()),
        );
        ui.add_space(8.0);
        let accent = theme::rgb(prefs.theme.palette().accent);
        let mut on = !prefs.spell_off;
        crate::matiere::interrupteur(
            ui,
            &mut on,
            t!("Vérifier l'orthographe", "Check spelling"),
            t!("Souligne les mots inconnus pendant la saisie", "Underlines unknown words as you type"),
            accent,
            true,
        );
        prefs.spell_off = !on;
        let mut fr = !prefs.spell_no_fr;
        let mut en = !prefs.spell_no_en;
        crate::matiere::interrupteur(ui, &mut fr, "Français", t!("Dictionnaire français", "French dictionary"), accent, on);
        crate::matiere::interrupteur(ui, &mut en, "English", t!("Dictionnaire anglais", "English dictionary"), accent, on);
        prefs.spell_no_fr = !fr;
        prefs.spell_no_en = !en;
        ui.add_enabled_ui(on, |ui| {
            let words = crate::spell::personal_words();
            ui.add_space(6.0);
            ui.label(RichText::new(tf!("Dictionnaire personnel ({})", "Personal dictionary ({})", words.len())).color(theme::TEXT_MUTED()));
            if words.is_empty() {
                ui.label(
                    RichText::new(t!(
                        "Vide : « Ajouter au dictionnaire » depuis le clic droit sur un mot souligné.",
                        "Empty: “Add to dictionary” from the right-click on an underlined word."
                    ))
                    .small()
                    .color(theme::TEXT_FAINT()),
                );
            }
            ui.horizontal_wrapped(|ui| {
                for w in words {
                    if ui.small_button(format!("{w}  ✕")).on_hover_text(t!("Retirer du dictionnaire", "Remove from the dictionary")).clicked() {
                        crate::spell::set_personal(&w, false);
                    }
                }
            });
        });
    });
}

/// Icône « marche / arrêt » : cercle ouvert en haut, trait vertical au centre.
fn power_icon(p: &egui::Painter, c: egui::Pos2, r: f32, color: egui::Color32) {
    let stroke = egui::Stroke::new(1.8, color);
    let (from, to) = (35f32.to_radians(), 325f32.to_radians());
    let pts: Vec<egui::Pos2> = (0..=24)
        .map(|k| {
            // Angle 0 en haut, sens horaire.
            let a = from + (to - from) * k as f32 / 24.0;
            c + egui::vec2(a.sin(), -a.cos()) * r
        })
        .collect();
    p.add(egui::Shape::line(pts, stroke));
    p.line_segment([c + egui::vec2(0.0, -r - 1.5), c + egui::vec2(0.0, -1.0)], stroke);
}

/// Arrière-plan : raccourci global qui rouvre l'app.
fn background_card(ui: &mut egui::Ui, prefs: &mut Prefs) {
    group(ui, t!("Arrière-plan", "Background"), |ui| {
        ui.label(
            RichText::new(t!(
                "Fermer la fenêtre laisse WorkTable tourner (mails, notifications, rappels, Blueprint). Pour la rouvrir : le raccourci ci-dessous, une notification, ou relancer l'app. « Quitter WorkTable » (en haut) l'arrête pour de bon.",
                "Closing the window keeps WorkTable running (mail, notifications, reminders, Blueprint). To bring it back: the shortcut below, a notification, or launching the app again. “Quit WorkTable” (at the top) really stops it."
            ))
            .small()
            .color(theme::TEXT_FAINT()),
        );
        ui.add_space(8.0);
        // Raccourci en cours de saisie : 0 = ouvrir / cacher, 1 = quitter.
        let id = crate::scope::id("wt_hotkey_recording");
        let mut recording: Option<usize> = ui.data(|d| d.get_temp(id)).flatten();
        let mut quit = prefs.quit_key();
        hotkey_row(
            ui,
            0,
            t!("Raccourci pour ouvrir WorkTable", "Shortcut to open WorkTable"),
            t!("Fonctionne partout, même quand l'app est cachée", "Works everywhere, even when the app is hidden"),
            &mut prefs.show_hotkey,
            &crate::prefs::Hotkey::default(),
            &mut recording,
        );
        ui.add_space(4.0);
        ui.separator();
        ui.add_space(4.0);
        hotkey_row(
            ui,
            1,
            t!("Raccourci pour quitter WorkTable", "Shortcut to quit WorkTable"),
            t!("Arrête vraiment l'app, de partout, même cachée", "Really stops the app, from anywhere, even hidden"),
            &mut quit,
            &crate::background::default_quit_key(),
            &mut recording,
        );
        prefs.quit_hotkey = (quit != crate::background::default_quit_key()).then_some(quit);
        crate::background::set_recording(recording.is_some());
        ui.data_mut(|d| d.insert_temp(id, recording));
    });
}

/// Ligne d'un raccourci global : nom, état, bouton « taper le raccourci », « Par défaut ».
#[allow(clippy::too_many_arguments)]
fn hotkey_row(ui: &mut egui::Ui, index: usize, title: &str, hint: &str, value: &mut crate::prefs::Hotkey, default: &crate::prefs::Hotkey, recording: &mut Option<usize>) {
    let mine = *recording == Some(index);
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(title);
            let status = match crate::background::hotkey_ok(index) {
                Some(false) if !mine => {
                    Some((t!("Déjà utilisé par une autre application : choisis-en un autre.", "Already used by another application: pick another one."), theme::TODAY()))
                }
                _ if mine => Some((t!("Tape la combinaison (avec Ctrl ou Alt) · Échap : annuler", "Press the combination (with Ctrl or Alt) · Esc: cancel"), theme::TEXT_MUTED())),
                _ => None,
            };
            let (text, color) = status.unwrap_or((hint, theme::TEXT_FAINT()));
            ui.label(RichText::new(text).small().color(color));
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if value != default && ui.button(t!("Par défaut", "Default")).clicked() {
                *value = default.clone();
                *recording = None;
            }
            let label = if mine { t!("Tape le raccourci…", "Press the shortcut…").to_string() } else { crate::background::label(value) };
            let b = egui::Button::new(RichText::new(label).strong()).selected(mine).min_size(egui::vec2(170.0, 30.0));
            if ui.add(b).on_hover_text(t!("Cliquer puis taper le nouveau raccourci", "Click, then press the new shortcut")).clicked() {
                *recording = if mine { None } else { Some(index) };
            }
        });
    });
    if *recording == Some(index) {
        let typed = ui.input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::Key { key: egui::Key::Escape, pressed: true, .. } => Some(None),
                egui::Event::Key { key, pressed: true, modifiers, .. } => crate::background::from_event(*key, *modifiers).map(Some),
                _ => None,
            })
        });
        // Lecture directe du clavier en plus (Windows) : redessin continu pendant la saisie.
        let typed = typed.or_else(|| crate::background::poll_typed(!mine));
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(30));
        match typed {
            Some(Some(h)) => {
                *value = h;
                *recording = None;
            }
            Some(None) => *recording = None,
            None => {}
        }
    }
}

/// Langue de l'interface, onglet au démarrage et mises à jour.
fn general(ui: &mut egui::Ui, prefs: &mut Prefs, update: &crate::update::Updater) {
    use crate::i18n::Language;
    group(ui, t!("Général", "General"), |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(t!("Langue", "Language"));
                ui.label(RichText::new(t!("Langue de l'interface et des notifications", "Language of the interface and notifications")).small().color(theme::TEXT_FAINT()));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                egui::ComboBox::from_id_salt("wt_language").width(180.0).selected_text(prefs.language.label()).show_ui(ui, |ui| {
                    for l in Language::ALL {
                        ui.selectable_value(&mut prefs.language, l, l.label());
                    }
                });
            });
        });
        ui.add_space(4.0);
        ui.separator();
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(t!("Onglet au démarrage", "Startup tab"));
                ui.label(RichText::new(t!("Onglet ouvert au lancement", "Tab opened at launch")).small().color(theme::TEXT_FAINT()));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(crate::app::Tab::Dashboard.label()).color(theme::TEXT_MUTED()));
            });
        });
        ui.add_space(4.0);
        ui.separator();
        ui.add_space(4.0);
        updates(ui, update);
    });
}

/// Mises à jour : vérifier sur GitHub, installer, redémarrer.
fn updates(ui: &mut egui::Ui, update: &crate::update::Updater) {
    use crate::update::{self, State};
    let current = env!("CARGO_PKG_VERSION");
    let state = update.state();
    let checked = update.checked_at().map(|t| tf!(" (vérifié à {})", " (checked at {})", t.format("%H:%M"))).unwrap_or_default();
    let (status, accent) = match &state {
        State::Idle => (tf!("Version {current}", "Version {current}"), false),
        State::Checking => (t!("Recherche d'une nouvelle version…", "Looking for a new version…").to_string(), false),
        State::UpToDate => (tf!("Version {current} — à jour{checked}", "Version {current} — up to date{checked}"), false),
        State::Available(r) => (tf!("Version {} disponible (actuelle : {current})", "Version {} available (current: {current})", r.version), true),
        State::Downloading(r) => (tf!("Téléchargement de la version {}…", "Downloading version {}…", r.version), false),
        State::Ready(v) => (tf!("Version {v} installée — redémarrez pour l'utiliser.", "Version {v} installed — restart to use it."), true),
        State::Failed(e) => (e.clone(), false),
    };
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(t!("Mises à jour", "Updates"));
            let color = if accent { theme::TODAY() } else { theme::TEXT_FAINT() };
            ui.horizontal(|ui| {
                if matches!(state, State::Checking | State::Downloading(_)) {
                    ui.add(egui::Spinner::new().size(11.0));
                }
                ui.add(egui::Label::new(RichText::new(status).small().color(color)).wrap());
            });
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| match &state {
            State::Idle | State::UpToDate | State::Failed(_) => {
                if ui.button(t!("Vérifier", "Check")).on_hover_text(t!("Chercher une nouvelle version sur GitHub", "Look for a new version on GitHub")).clicked() {
                    update.check(ui.ctx());
                }
            }
            State::Available(r) => {
                match update::install_blocker() {
                    None => {
                        if ui.button(tf!("Installer la {}", "Install {}", r.version)).clicked() {
                            update.install(ui.ctx());
                        }
                    }
                    Some(why) => {
                        ui.add_enabled(false, egui::Button::new(t!("Installer", "Install"))).on_disabled_hover_text(why);
                    }
                }
                if !r.page.is_empty() && ui.button(t!("Notes de version", "Release notes")).clicked() {
                    let _ = open::that_detached(&r.page);
                }
            }
            State::Ready(_) => {
                if ui.button(t!("Redémarrer", "Restart")).clicked() {
                    update::restart_after_update(ui.ctx());
                }
            }
            State::Checking | State::Downloading(_) => {}
        });
    });
}

enum Value {
    Text(&'static str),
    #[allow(dead_code)]
    Button(&'static str),
}

/// Formulaire de connexion / état du compte Google (utilisé ici et dans l'onglet Mail).
pub fn google_account_form(ui: &mut egui::Ui, acc: &mut Account) {
    match acc.status.clone() {
        Status::Connected(email) => {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(t!("Connecté", "Connected"));
                    ui.label(RichText::new(email).small().color(theme::TEXT_MUTED()));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button(t!("Déconnecter", "Sign out")).clicked() {
                        acc.disconnect();
                        // Les conversations gardées sur cet ordinateur appartiennent à ce compte.
                        crate::tabs::messages::store::clear();
                    }
                });
            });
        }
        Status::Connecting => {
            ui.horizontal(|ui| {
                ui.add(egui::Spinner::new().size(14.0));
                ui.label(t!("Connexion en cours…", "Signing in…"));
            });
            ui.label(
                RichText::new(t!(
                    "Termine l'autorisation dans la fenêtre du navigateur qui vient de s'ouvrir.",
                    "Finish the authorization in the browser window that just opened."
                ))
                .small()
                .color(theme::TEXT_MUTED()),
            );
        }
        Status::Disconnected | Status::Failed(_) => {
            widgets::field(ui, "Client ID", 96.0, egui::TextEdit::singleline(&mut acc.config.client_id).hint_text("xxxx.apps.googleusercontent.com"));
            widgets::field(ui, "Client secret", 96.0, egui::TextEdit::singleline(&mut acc.config.client_secret).password(true));
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                let ready = acc.config.is_complete();
                if ui.add_enabled(ready, egui::Button::new(t!("Connecter Gmail", "Connect Gmail"))).clicked() {
                    acc.connect();
                }
                ui.label(
                    RichText::new(t!("Identifiants OAuth : voir README › Configurer Google", "OAuth credentials: see README › Configure Google"))
                        .small()
                        .color(theme::TEXT_FAINT()),
                );
            });
            if let Status::Failed(e) = &acc.status {
                ui.add_space(6.0);
                ui.add(egui::Label::new(RichText::new(e).small().color(theme::TEXT())).wrap());
            }
        }
    }
}

/// Espace web HyperPlanning.net (espace Enseignants) : demandes de réservation de salle.
fn web_space(ui: &mut egui::Ui, hp: &mut crate::hyperplanning::HyperPlanning) {
    use crate::hyperplanning::Status;
    ui.add_space(8.0);
    ui.separator();
    ui.add_space(8.0);
    ui.label(RichText::new(t!("Espace web (demandes de réservation de salle)", "Web space (room booking requests)")).strong());
    ui.label(
        RichText::new(t!(
            "Identifiant et mot de passe de l'espace Enseignants. Laisser vide : ceux du service web ci-dessus.",
            "Teachers space login and password. Leave empty: those of the web service above."
        ))
        .small()
        .color(theme::TEXT_FAINT()),
    );
    ui.add_space(6.0);
    let testing = hp.web_status == Status::Testing;
    ui.add_enabled_ui(!testing, |ui| {
        if widgets::locked_field(ui, "hp_web_url", t!("Adresse", "Address"), 96.0, &mut hp.config.web_url, crate::hyperplanning::config::DEFAULT_WEB_URL) {
            let _ = hp.config.save();
        }
        let same = hp.config.login.clone();
        widgets::field(ui, t!("Identifiant", "Login"), 96.0, egui::TextEdit::singleline(&mut hp.config.web_login).hint_text(same));
        let hint = if hp.config.has_web_password() {
            t!("enregistré — laisser vide pour le garder", "saved — leave empty to keep it")
        } else {
            t!("celui du service web", "the web service one")
        };
        widgets::field(ui, t!("Mot de passe", "Password"), 96.0, egui::TextEdit::singleline(&mut hp.web_password_input).password(true).hint_text(hint));
    });
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        let ready = !testing && !hp.config.web_url.trim().is_empty() && (hp.config.web_credentials().is_some() || !hp.web_password_input.is_empty());
        if ui.add_enabled(ready, egui::Button::new(t!("Tester l'espace web", "Test web space"))).clicked() {
            hp.save_and_test_web();
        }
        match &hp.web_status {
            Status::Testing => {
                ui.add(egui::Spinner::new().size(14.0));
                ui.label(t!("Connexion…", "Connecting…"));
            }
            Status::Connected(user) => {
                ui.label(RichText::new(tf!("Connecté — {user}", "Connected — {user}")).color(theme::TEXT_MUTED()));
            }
            _ => {}
        }
    });
    if let Status::Failed(e) = &hp.web_status {
        ui.add_space(6.0);
        ui.add(egui::Label::new(RichText::new(e).small().color(theme::TEXT())).wrap());
    }
}

/// Compte HyperPlanning (service web de l'école) : identifiants et test de connexion (panneau Compte).
pub(crate) fn hyperplanning_form(ui: &mut egui::Ui, hp: &mut crate::hyperplanning::HyperPlanning) {
    use crate::hyperplanning::{Status, SyncStatus};
    {
        ui.label(
            RichText::new(t!(
                "HPP de l'école (lecture seule). Connexion en HTTP : identifiants non chiffrés sur le réseau.",
                "School timetables (read-only). HTTP connection: credentials are not encrypted on the network."
            ))
            .small()
            .color(theme::TEXT_FAINT()),
        );
        ui.add_space(10.0);
        let testing = hp.status == Status::Testing;
        ui.add_enabled_ui(!testing, |ui| {
            if widgets::locked_field(ui, "hp_url", t!("Adresse", "Address"), 96.0, &mut hp.config.url, crate::hyperplanning::config::DEFAULT_URL) {
                let _ = hp.config.save();
            }
            widgets::field(ui, t!("Identifiant", "Login"), 96.0, egui::TextEdit::singleline(&mut hp.config.login));
            let hint = if hp.config.has_password() { t!("enregistré — laisser vide pour le garder", "saved — leave empty to keep it") } else { "" };
            widgets::field(ui, t!("Mot de passe", "Password"), 96.0, egui::TextEdit::singleline(&mut hp.password_input).password(true).hint_text(hint));
        });
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            let ready = !testing && !hp.config.url.trim().is_empty() && !hp.config.login.trim().is_empty() && (hp.config.has_password() || !hp.password_input.is_empty());
            if ui.add_enabled(ready, egui::Button::new(t!("Tester la connexion", "Test connection"))).clicked() {
                hp.save_and_test();
            }
            match &hp.status {
                Status::Testing => {
                    ui.add(egui::Spinner::new().size(14.0));
                    ui.label(t!("Connexion…", "Connecting…"));
                }
                Status::Connected(v) => {
                    ui.label(RichText::new(tf!("Connecté — {v}", "Connected — {v}")).color(theme::TEXT_MUTED()));
                }
                Status::Unknown if hp.is_configured() => {
                    ui.label(RichText::new(t!("Identifiants enregistrés", "Credentials saved")).small().color(theme::TEXT_FAINT()));
                }
                _ => {}
            }
            if hp.config.has_password() {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add_enabled(!testing, egui::Button::new(t!("Oublier", "Forget"))).clicked() {
                        hp.forget();
                    }
                });
            }
        });
        if let Status::Failed(e) = &hp.status {
            ui.add_space(6.0);
            ui.add(egui::Label::new(RichText::new(e).small().color(theme::TEXT())).wrap());
        }
        web_space(ui, hp);
        if !hp.is_configured() {
            return;
        }
        // Copie locale : contenu, dernière synchronisation.
        ui.add_space(8.0);
        ui.separator();
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                match hp.data() {
                    Some(d) if d.synced_at > 0 => {
                        let when = chrono::DateTime::from_timestamp(d.synced_at, 0).map(|t| t.with_timezone(&chrono::Local).format("%d/%m %H:%M").to_string()).unwrap_or_default();
                        ui.label(tf!("{} séances, {} salles, {} enseignants", "{} sessions, {} rooms, {} teachers", d.seance_count(), d.salles.len(), d.enseignants.len()));
                        ui.label(
                            RichText::new(tf!("Copie chiffrée sur cet ordinateur — synchronisée le {when}", "Encrypted copy on this computer — synced on {when}"))
                                .small()
                                .color(theme::TEXT_FAINT()),
                        );
                    }
                    _ => {
                        ui.label(RichText::new(t!("Pas encore de copie locale", "No local copy yet")).color(theme::TEXT_MUTED()));
                    }
                }
                match &hp.sync_status {
                    SyncStatus::Done(n) => {
                        ui.label(RichText::new(tf!("Dernière synchronisation : {n} requête(s)", "Last sync: {n} request(s)")).small().color(theme::TEXT_FAINT()));
                    }
                    SyncStatus::Failed(e) => {
                        ui.add(egui::Label::new(RichText::new(e).small().color(theme::TEXT())).wrap());
                    }
                    _ => {}
                }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let running = hp.sync_status == SyncStatus::Running;
                if ui.add_enabled(!running, egui::Button::new(t!("Synchroniser", "Sync"))).clicked() {
                    hp.sync_now();
                }
                if running {
                    ui.add(egui::Spinner::new().size(14.0));
                }
            });
        });
    }
}

fn section(ui: &mut egui::Ui, title: &str, rows: &[(&str, &str, Value)]) {
    group(ui, title, |ui| {
        for (i, (label, hint, value)) in rows.iter().enumerate() {
            if i > 0 {
                ui.add_space(4.0);
                ui.separator();
                ui.add_space(4.0);
            }
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(*label);
                    ui.label(RichText::new(*hint).small().color(theme::TEXT_FAINT()));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| match value {
                    Value::Text(t) => {
                        ui.label(RichText::new(*t).color(theme::TEXT_MUTED()));
                    }
                    Value::Button(t) => {
                        ui.add_enabled(false, egui::Button::new(*t));
                    }
                });
            });
        }
    });
}

/// Où sont enregistrées les données de l'utilisateur (selon le mode de lancement).
fn data_card(ui: &mut egui::Ui) {
    use crate::paths::{self, Mode};
    group(ui, t!("Données", "Data"), |ui| {
        let mode = match paths::mode() {
            Mode::Installed => t!("Application installée : données dans votre profil Windows.", "Installed app: data stored in your Windows profile."),
            Mode::Portable => {
                t!("Version portable : données dans le dossier « data » à côté du programme.", "Portable version: data stored in the “data” folder next to the program.")
            }
            Mode::Development => t!("Développement : données dans le dossier « data » du projet.", "Development: data stored in the project's “data” folder."),
            Mode::Forced => t!("Dossier choisi par la variable WORKTABLE_DATA.", "Folder set by the WORKTABLE_DATA variable."),
        };
        ui.label(RichText::new(mode).small().color(theme::TEXT_FAINT()));
        if let Some(n) = ui.ctx().data(|d| d.get_temp::<usize>(crate::scope::id("wt_import_result"))) {
            ui.label(
                RichText::new(tf!("{n} fichier(s) importé(s) — redémarrez l'app pour les prendre en compte.", "{n} file(s) imported — restart the app to use them."))
                    .small()
                    .color(theme::TODAY()),
            );
        }
        ui.add_space(6.0);
        // Boutons calés à droite d'abord, puis le chemin tronqué dans la place restante (sinon il
        // prend toute la largeur et les boutons élargissent le panneau).
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .button(t!("Importer…", "Import…"))
                .on_hover_text(t!(
                    "Reprendre les données d'un autre dossier « data » (version portable, autre poste…). Redémarrez ensuite l'app.",
                    "Bring in data from another “data” folder (portable version, other computer…). Then restart the app."
                ))
                .clicked()
                && let Some(dir) = rfd::FileDialog::new().set_title(t!("Dossier « data » à importer", "“data” folder to import")).pick_folder()
            {
                let n = paths::import_from(&dir);
                let id = crate::scope::id("wt_import_result");
                ui.ctx().data_mut(|d| d.insert_temp(id, n));
            }
            if ui.button(t!("Ouvrir le dossier", "Open folder")).clicked() {
                let _ = std::fs::create_dir_all(paths::root());
                let _ = open::that_detached(paths::root());
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.add(egui::Label::new(RichText::new(paths::root().display().to_string()).monospace().color(theme::TEXT_MUTED())).truncate());
            });
        });
        // Copie locale chiffrée des conversations Google Chat récentes.
        ui.add_space(8.0);
        ui.separator();
        ui.add_space(4.0);
        use crate::tabs::messages::store;
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(t!("Conversations hors ligne", "Offline conversations"));
                let size = store::size().map(|b| crate::tabs::mail::attachments::human_size(b.max(1)));
                let text = match size {
                    Some(s) => tf!(
                        "Les {} conversations Google Chat les plus récentes, chiffrées sur cet ordinateur ({s}).",
                        "The {} most recent Google Chat conversations, encrypted on this computer ({s}).",
                        store::KEEP_SPACES
                    ),
                    None => tf!(
                        "Les {} conversations Google Chat les plus récentes seront gardées ici, chiffrées.",
                        "The {} most recent Google Chat conversations will be kept here, encrypted.",
                        store::KEEP_SPACES
                    ),
                };
                ui.label(RichText::new(text).small().color(theme::TEXT_FAINT()));
                if let Some(b) = crate::people::size() {
                    let s = crate::tabs::mail::attachments::human_size(b.max(1));
                    ui.label(
                        RichText::new(tf!(
                            "Fiches contact (personnes et ce qui les relie à toi), chiffrées elles aussi ({s}).",
                            "Contact cards (people and what links them to you), encrypted too ({s})."
                        ))
                        .small()
                        .color(theme::TEXT_FAINT()),
                    );
                }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add_enabled(store::size().is_some() || crate::people::size().is_some(), egui::Button::new(t!("Vider", "Clear")))
                    .on_hover_text(t!("Supprime la copie locale (elle se reconstitue au prochain lancement)", "Deletes the local copy (rebuilt at the next launch)"))
                    .clicked()
                {
                    store::clear();
                }
            });
        });
    });
}

/// Notifications : types actifs, avance des rappels, son.
fn notifications(ui: &mut egui::Ui, prefs: &mut Prefs) {
    group(ui, "Notifications", |ui| {
        ui.label(
            RichText::new(t!(
                "Bandeau en haut au centre de l'écran, par-dessus les autres fenêtres (un clic y mène).",
                "Banner at the top centre of the screen, above other windows (click it to go there)."
            ))
            .small()
            .color(theme::TEXT_FAINT()),
        );
        ui.add_space(8.0);
        // Réglages oui / non : interrupteurs encadrés (règle 13 du gardien-da).
        let accent = theme::rgb(prefs.theme.palette().accent);
        let toggle = |ui: &mut egui::Ui, off: &mut bool, label: &str, aide: &str| {
            let mut on = !*off;
            crate::matiere::interrupteur(ui, &mut on, label, aide, accent, true);
            *off = !on;
        };
        toggle(ui, &mut prefs.notif_no_mail, t!("✉️  Nouveau mail reçu", "✉️  New mail received"), "");
        toggle(ui, &mut prefs.notif_no_chat, t!("💬  Nouveau message Google Chat", "💬  New Google Chat message"), t!("Conversations non muettes", "Unmuted conversations"));
        toggle(ui, &mut prefs.notif_no_share, t!("📄  Document partagé avec moi", "📄  Document shared with me"), "Google Drive");
        toggle(
            ui,
            &mut prefs.notif_no_event,
            t!("📅  Rendez-vous qui commence", "📅  Event starting"),
            t!("Rappel avant le début, avance réglable ci-dessous", "Reminder before it starts, lead time below"),
        );
        ui.horizontal(|ui| {
            ui.label(RichText::new(t!("Avance du rappel", "Reminder lead time")).color(theme::TEXT_MUTED()));
            let mut m = if prefs.notif_event_minutes == 0 { 10 } else { prefs.notif_event_minutes };
            if ui.add_enabled(!prefs.notif_no_event, egui::DragValue::new(&mut m).range(1..=120).suffix(" min")).changed() {
                prefs.notif_event_minutes = m;
            }
        });
        ui.add_space(6.0);
        toggle(ui, &mut prefs.notif_no_sound, t!("Petit son", "Short sound"), t!("À l'arrivée d'un mail ou d'un message", "When a mail or message arrives"));
    });
}

/// Choix du thème (9 thèmes), chacun montré par un aperçu de ses couleurs.
fn themes(ui: &mut egui::Ui, prefs: &mut Prefs, matiere: &crate::matiere::Matiere) {
    use crate::theme::{ThemeId, rgb};
    group(ui, t!("Apparence", "Appearance"), |ui| {
        ui.label(
            RichText::new(t!("Thème de couleurs, appliqué immédiatement à toute l'application.", "Colour theme, applied immediately to the whole app."))
                .small()
                .color(theme::TEXT_FAINT()),
        );
        ui.add_space(6.0);
        let mut clock = !prefs.clock_hidden;
        crate::matiere::interrupteur(
            ui,
            &mut clock,
            t!("Heure en haut à droite", "Clock at the top right"),
            t!("Un clic dessus la masque", "Click it to hide it"),
            rgb(prefs.theme.palette().accent),
            true,
        );
        prefs.clock_hidden = !clock;
        crate::matiere::interrupteur(
            ui,
            &mut prefs.system_frame,
            t!("Fusionner avec le système", "Blend in with the system"),
            t!("Cadre, coins arrondis et boutons de fenêtre du système", "System window frame, rounded corners and buttons"),
            rgb(prefs.theme.palette().accent),
            true,
        );
        // Style de la barre de titre de l'app : tuiles comme le choix du thème (sans effet avec le cadre du
        // système).
        {
            use crate::prefs::WindowStyle;
            ui.add_space(14.0);
            ui.label(RichText::new(t!("Style de fenêtre", "Window style")).strong().color(theme::TEXT()));
            ui.label(RichText::new(t!("Barre de titre et coins de la fenêtre de l'app.", "Title bar and corners of the app window.")).small().color(theme::TEXT_FAINT()));
            ui.add_space(8.0);
            let accent = rgb(prefs.theme.palette().accent);
            crate::matiere::tuiles(
                ui,
                &[(WindowStyle::Windows, "Windows"), (WindowStyle::MacCustom, "macOS Custom")],
                &mut prefs.window_style,
                accent,
                !prefs.system_frame,
                t!("Cadre du système : désactive « Fusionner avec le système » pour choisir.", "System frame: turn off “Blend in with the system” to choose."),
                &|p, r, s| crate::matiere::apercu_fenetre(p, r, s == WindowStyle::MacCustom),
            );
        }
        // Matière de la fenêtre (règle 13).
        crate::matiere::reglages(ui, &mut prefs.matiere, matiere, rgb(prefs.theme.palette().accent));
        ui.add_space(10.0);
        let gap = 10.0;
        let cols = 3;
        let w = ((ui.available_width() - gap * (cols - 1) as f32) / cols as f32).floor();
        for line in ThemeId::ALL.chunks(cols) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for &t in line {
                    let p = t.palette();
                    let (r, resp) = ui.allocate_exact_size(egui::vec2(w, 74.0), egui::Sense::click());
                    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                    let sel = prefs.theme == t;
                    let painter = ui.painter();
                    // Aperçu : fond, carte, texte, accent.
                    painter.rect_filled(r, egui::CornerRadius::same(10), rgb(p.bg));
                    let card = egui::Rect::from_min_size(r.min + egui::vec2(10.0, 10.0), egui::vec2(r.width() - 20.0, 30.0));
                    painter.rect(card, egui::CornerRadius::same(6), rgb(p.surface), egui::Stroke::new(1.0, rgb(p.border)), egui::StrokeKind::Inside);
                    painter.rect_filled(egui::Rect::from_min_size(card.min + egui::vec2(8.0, 8.0), egui::vec2(card.width() * 0.45, 5.0)), egui::CornerRadius::same(3), rgb(p.text));
                    painter.rect_filled(
                        egui::Rect::from_min_size(card.min + egui::vec2(8.0, 18.0), egui::vec2(card.width() * 0.3, 4.0)),
                        egui::CornerRadius::same(2),
                        rgb(p.muted),
                    );
                    painter.circle_filled(egui::pos2(card.right() - 12.0, card.center().y), 5.0, rgb(p.accent));
                    painter.circle_filled(egui::pos2(card.right() - 26.0, card.center().y), 5.0, rgb(p.link));
                    painter.text(egui::pos2(r.left() + 10.0, r.bottom() - 15.0), egui::Align2::LEFT_CENTER, t.label(), egui::FontId::proportional(12.5), rgb(p.text));
                    let stroke = if sel {
                        egui::Stroke::new(2.0, rgb(p.accent))
                    } else if resp.hovered() {
                        egui::Stroke::new(1.0, rgb(p.muted))
                    } else {
                        egui::Stroke::new(1.0, rgb(p.border))
                    };
                    painter.rect_stroke(r, egui::CornerRadius::same(10), stroke, egui::StrokeKind::Inside);
                    if resp.clicked() {
                        prefs.theme = t;
                    }
                }
            });
            ui.add_space(gap);
        }
    });
}

/// Police et taille de chaque groupe de textes, avec aperçu.
fn fonts(ui: &mut egui::Ui, prefs: &mut Prefs) {
    use crate::theme::{FontChoice, FontGroup, FontPrefs};
    group(ui, t!("Polices", "Fonts"), |ui| {
        ui.label(
            RichText::new(t!(
                "Chaque groupe de textes a sa police et sa taille, appliquées dans tous les onglets.",
                "Each group of text has its own font and size, applied in every tab."
            ))
            .small()
            .color(theme::TEXT_FAINT()),
        );
        ui.add_space(8.0);
        let f = &mut prefs.fonts;
        let groups: [(&str, &str, &mut FontGroup, egui::FontId, &str); 4] = [
            (t!("Titres", "Titles"), t!("Titres d'onglets, de sections, de notes", "Tab, section and note titles"), &mut f.titles, theme::title_font(20.0), "Google Drive"),
            (
                t!("Interface", "Interface"),
                t!("Menus, listes, boutons, étiquettes", "Menus, lists, buttons, labels"),
                &mut f.interface,
                egui::FontId::proportional(14.0),
                t!("Boîte de réception · 12 non lus", "Inbox · 12 unread"),
            ),
            (
                t!("Texte", "Text"),
                t!("Mails, notes, messages", "Mails, notes, messages"),
                &mut f.content,
                theme::editor_font(14.5, false),
                t!("Bonjour, voici le compte rendu 🙂", "Hi, here are the meeting notes 🙂"),
            ),
            ("Code", t!("Blocs de code, chasse fixe", "Code blocks, monospace"), &mut f.code, egui::FontId::monospace(13.0), "cargo run --release"),
        ];
        for (i, (label, hint, g, preview, sample)) in groups.into_iter().enumerate() {
            if i > 0 {
                ui.add_space(4.0);
                ui.separator();
                ui.add_space(4.0);
            }
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(200.0);
                    ui.label(label);
                    ui.label(RichText::new(hint).small().color(theme::TEXT_FAINT()));
                });
                egui::ComboBox::from_id_salt(("wt_font_group", i)).width(200.0).selected_text(g.font.label()).show_ui(ui, |ui| {
                    for c in FontChoice::ALL {
                        ui.selectable_value(&mut g.font, c, c.label());
                    }
                });
                let mut pct = (g.scale * 100.0).round();
                if ui.add(egui::Slider::new(&mut pct, 80.0..=140.0).suffix(" %").step_by(5.0).fixed_decimals(0)).changed() {
                    g.scale = pct / 100.0;
                }
            });
            ui.horizontal(|ui| {
                ui.add_space(208.0);
                ui.label(RichText::new(sample).font(preview).color(theme::TEXT_MUTED()));
            });
        }
        ui.add_space(6.0);
        if ui.button(t!("Réinitialiser", "Reset")).clicked() {
            *f = FontPrefs::default();
        }
    });
}

/// Réglages de l'animation liquide (sélection d'onglets, de dossiers, de mails…).
fn animations(ui: &mut egui::Ui, prefs: &mut Prefs) {
    group(ui, "Animations", |ui| {
        let a = &mut prefs.animation;
        let row = |ui: &mut egui::Ui, label: &str, hint: &str, add: &mut dyn FnMut(&mut egui::Ui)| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(200.0);
                    ui.label(label);
                    ui.label(RichText::new(hint).small().color(theme::TEXT_FAINT()));
                });
                add(ui);
            });
            ui.add_space(6.0);
        };

        row(ui, t!("Vitesse", "Speed"), t!("Durée d'un déplacement", "Duration of one movement"), &mut |ui| {
            ui.add(egui::Slider::new(&mut a.duration_ms, 100.0..=1500.0).suffix(" ms").step_by(10.0).fixed_decimals(0));
        });
        row(ui, t!("Opacité", "Opacity"), t!("Intensité de la forme liquide", "Strength of the liquid shape"), &mut |ui| {
            let mut pct = a.opacity * 100.0;
            if ui.add(egui::Slider::new(&mut pct, 10.0..=100.0).suffix(" %").step_by(1.0).fixed_decimals(0)).changed() {
                a.opacity = pct / 100.0;
            }
        });
        row(ui, t!("Courbe de mouvement", "Motion curve"), t!("Accélération du déplacement", "Acceleration of the movement"), &mut |ui| {
            let opts: Vec<(Curve, &str)> = Curve::ALL.iter().map(|c| (*c, c.label())).collect();
            widgets::segmented(ui, "curve", &opts, &mut a.curve);
        });

        // Aperçu : la forme passe d'une case à l'autre en continu.
        row(ui, t!("Aperçu", "Preview"), t!("Avec les réglages ci-dessus", "With the settings above"), &mut |ui| preview(ui));

        if ui.button(t!("Réinitialiser", "Reset")).clicked() {
            *a = Animation::default();
        }
    });
}

fn preview(ui: &mut egui::Ui) {
    let anim = crate::liquid::settings(ui.ctx());
    let period = (anim.duration_ms / 1000.0) as f64 + 0.7;
    let step = (ui.input(|i| i.time) / period) as usize % 4;
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(50));
    egui::Frame::new().fill(theme::BG()).stroke(egui::Stroke::new(1.0, theme::BORDER())).corner_radius(egui::CornerRadius::same(255)).inner_margin(egui::Margin::same(4)).show(
        ui,
        |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let mut hl = Liquid::begin(ui, "anim_preview");
                for i in 0..4 {
                    let (r, _) = ui.allocate_exact_size(egui::vec2(36.0, 26.0), egui::Sense::hover());
                    if i == step {
                        hl.target(r, i);
                    }
                    let c = crate::sidebar::lerp_color(theme::TEXT_FAINT(), theme::BG(), hl.coverage(r));
                    ui.painter().circle_filled(r.center(), 3.0, c);
                }
                hl.end(ui, theme::TEXT(), 13.0);
            });
        },
    );
}

/// Disposition du tableau de bord.
fn dashboard_card(ui: &mut egui::Ui, prefs: &mut Prefs) {
    group(ui, t!("Tableau de bord", "Dashboard"), |ui| {
        ui.label(
            RichText::new(t!(
                "Glisse un panneau par sa barre de titre pour le déplacer ; tire son coin en bas à droite pour l'agrandir ou le rétrécir.",
                "Drag a panel by its title bar to move it; pull its bottom-right corner to make it bigger or smaller."
            ))
            .small()
            .color(theme::TEXT_FAINT()),
        );
        ui.add_space(6.0);
        if ui.button(t!("Disposition par défaut", "Default layout")).clicked() {
            prefs.dashboard_rows.clear();
        }
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.set_width(200.0);
                ui.label(t!("Fichiers reçus", "Received files"));
                ui.label(RichText::new(t!("Nombre de fichiers affichés dans le panneau", "Number of files shown in the panel")).small().color(theme::TEXT_FAINT()));
            });
            let mut n = crate::tabs::mail::shared_files_count(prefs) as u32;
            if ui.add(egui::Slider::new(&mut n, 1..=crate::tabs::mail::SHARED_FILES_MAX as u32)).changed() {
                prefs.shared_files = n as u8;
            }
        });
    });
}

/// Réglages de l'onglet Blueprint.
fn blueprint(ui: &mut egui::Ui, prefs: &mut Prefs) {
    group(ui, "Blueprint", |ui| {
        let b = &mut prefs.blueprint;
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.set_width(200.0);
                ui.label(t!("Opacité de la grille", "Grid opacity"));
                ui.label(RichText::new(t!("Lignes du quadrillage en arrière-plan des graphs", "Background grid lines of the graphs")).small().color(theme::TEXT_FAINT()));
            });
            let mut pct = (b.grid_opacity * 100.0).round();
            if ui.add(egui::Slider::new(&mut pct, 0.0..=100.0).suffix(" %").step_by(5.0).fixed_decimals(0)).changed() {
                b.grid_opacity = pct / 100.0;
            }
        });
        ui.add_space(6.0);
        if ui.button(t!("Réinitialiser", "Reset")).clicked() {
            *b = crate::prefs::BlueprintPrefs::default();
        }
    });
}

/// Couleurs des mails reçus via une adresse de groupe (liste de diffusion, alias).
/// Adresses en spam : liste, retrait.
fn spam_senders(ui: &mut egui::Ui, prefs: &mut Prefs) {
    group(ui, t!("Adresses en spam", "Spam addresses"), |ui| {
        ui.label(
            RichText::new(t!(
                "Les mails de ces adresses vont directement dans les spams (aussi dans Gmail). Ajout avec « Spam » dans l'onglet Mail ; retirer une adresse ne sort pas ses mails déjà en spam.",
                "Mails from these addresses go straight to spam (in Gmail too). Add them with “Spam” in the Mail tab; removing an address doesn't move its mails already in spam."
            ))
            .small()
            .color(theme::TEXT_FAINT()),
        );
        ui.add_space(8.0);
        if prefs.spam_senders.is_empty() {
            ui.label(RichText::new(t!("Aucune adresse", "No address")).color(theme::TEXT_MUTED()));
        }
        let mut remove = None;
        for (i, address) in prefs.spam_senders.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(address);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button(t!("Retirer", "Remove")).clicked() {
                        remove = Some(i);
                    }
                });
            });
            ui.add_space(4.0);
        }
        if let Some(i) = remove {
            prefs.spam_senders.remove(i);
        }
    });
}

fn group_colors(ui: &mut egui::Ui, prefs: &mut Prefs) {
    use crate::tabs::mail::groups;
    group(ui, t!("Couleurs des groupes", "Group colours"), |ui| {
        ui.label(
            RichText::new(t!(
                "Les mails reçus via ces adresses sont colorés dans la boîte de réception. Ajout depuis l'onglet Mail (section Groupes ou « Reçu via »).",
                "Mails received through these addresses are coloured in the inbox. Add them from the Mail tab (Groups section or “Received via”)."
            ))
            .small()
            .color(theme::TEXT_FAINT()),
        );
        ui.add_space(8.0);
        if prefs.groups.is_empty() {
            ui.label(RichText::new(t!("Aucun groupe coloré", "No coloured group")).color(theme::TEXT_MUTED()));
        }
        let mut edits = Vec::new();
        for g in &prefs.groups {
            ui.horizontal(|ui| {
                if let Some(e) = groups::swatch(ui, g, 16.0) {
                    edits.push(e);
                }
                ui.add_space(6.0);
                ui.label(RichText::new(&g.address).color(groups::color32(g.color)));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button(t!("Retirer", "Remove")).clicked() {
                        edits.push(groups::GroupEdit::Remove(g.address.clone()));
                    }
                });
            });
            ui.add_space(4.0);
        }
        for e in edits {
            groups::apply(&mut prefs.groups, e);
        }
    });
}
