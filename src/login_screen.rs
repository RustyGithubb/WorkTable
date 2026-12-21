//! Écran de connexion, à chaque lancement, avant que rien ne soit chargé (fond uni).
//!
//! - Compte retenu : image et nom du compte, un clic sur « Se connecter ».
//! - Compte non retenu : le mot de passe est redemandé, vérifié sur ce poste (empreinte Argon2id,
//!   jamais le mot de passe), même hors ligne.
//! - Pas de compte : formulaire de connexion du NAS (premier login avec code d'invitation), ou
//!   « Continuer sans compte ».
//!
//! Ensuite seulement : synchronisation de démarrage, compte Google, chargement de l'app. Le tableau
//! de bord apparaît par un fondu flou (capture floutée de la première image, qui s'efface).
//!
//! C'est un verrou d'interface : les fichiers de ce poste ne sont pas chiffrés par le mot de passe.

use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::App;
use eframe::egui::{self, Color32, ColorImage, CornerRadius, Key, Pos2, Rect, RichText, Sense, Stroke, TextureHandle, vec2};

use crate::app::WorkTableApp;
use crate::theme;

/// Rayon de l'image du compte.
const AVATAR_R: f32 = 52.0;
/// Durée du fondu flou qui révèle l'app.
const REVEAL_S: f32 = 0.7;
/// Passage de l'écran de connexion net à sa version floutée.
const BLUR_IN_S: f32 = 0.3;
/// Images de l'app dessinées sous le voile avant le fondu (mise en page, textures) : les premières
/// sont lentes et incomplètes, elles ne doivent pas se voir ni manger la durée du fondu.
const WARMUP_FRAMES: u32 = 3;
/// Apparition du bloc de connexion (fondu + glissement).
const APPEAR_S: f32 = 0.25;

fn smoothstep(p: f32) -> f32 {
    let p = p.clamp(0.0, 1.0);
    p * p * (3.0 - 2.0 * p)
}

enum Stage {
    Login,
    /// Synchronisation de démarrage et compte Google, dans un fil à part.
    Opening(Receiver<()>),
    /// L'app est chargée : fondu flou par-dessus.
    Reveal,
    Done,
}

pub struct Gate {
    app: Option<WorkTableApp>,
    stage: Stage,
    remember: bool,
    password: String,
    error: Option<String>,
    /// Vérification locale du mot de passe en cours (Argon2id, quelques dixièmes de seconde).
    checking: Option<Receiver<Option<bool>>>,
    /// Connexion au serveur en cours (pas d'empreinte locale, ou session à refaire).
    online: bool,
    /// « Autre compte » : formulaire de connexion complet ; connexion lancée depuis ce formulaire.
    other: bool,
    form_watch: bool,
    avatar: Option<TextureHandle>,
    /// Début de l'apparition du bloc de connexion.
    shown_at: Option<Instant>,
    // Transition vers l'app : l'écran de connexion est capturé et flouté (voile), l'app se dessine
    // dessous, puis le voile s'efface.
    /// L'ouverture part de l'écran de connexion (sinon : redémarrage, écran « Ouverture… » uni).
    leaving: bool,
    /// Données prêtes (synchro de démarrage terminée), l'app peut être créée.
    data_ready: bool,
    shot: Arc<Mutex<Option<ColorImage>>>,
    shot_asked: Option<Instant>,
    /// Capture abandonnée (rien au bout d'une seconde) : voile uni, une capture tardive est ignorée.
    capture_given_up: bool,
    /// Capture floutée de l'écran de connexion, et début de son apparition.
    cover: Option<(TextureHandle, Instant)>,
    /// Images de l'app déjà dessinées sous le voile, puis début du fondu.
    reveal_frames: u32,
    reveal_start: Option<Instant>,
    /// Matière de la fenêtre avant la connexion (règle 13) ; ensuite, celle de l'app.
    matiere: crate::matiere::Matiere,
    matiere_prefs: crate::matiere::MatierePrefs,
}

impl Gate {
    pub fn new(ctx: &egui::Context) -> Self {
        // Apparence choisie (thème, langue, polices) dès l'écran de connexion.
        let mut prefs = crate::prefs::Prefs::load();
        if prefs.theme == theme::ThemeId::Retired {
            prefs.theme = theme::ThemeId::Monochrome;
        }
        crate::i18n::set(prefs.language);
        theme::set_fonts(ctx, &prefs.fonts);
        theme::set_theme(ctx, prefs.theme);
        crate::titlebar::apply_system_frame(ctx, prefs.system_frame);
        crate::titlebar::set_mac_style(prefs.window_style == crate::prefs::WindowStyle::MacCustom);
        crate::sync::set_ctx(ctx);
        let account = crate::sync::Account::load();
        let mut gate = Gate {
            app: None,
            stage: Stage::Login,
            remember: account.as_ref().is_none_or(|a| !a.forget),
            password: String::new(),
            error: None,
            checking: None,
            online: false,
            other: false,
            form_watch: false,
            avatar: load_avatar(ctx),
            shown_at: None,
            leaving: false,
            data_ready: false,
            shot: Default::default(),
            shot_asked: None,
            capture_given_up: false,
            cover: None,
            reveal_frames: 0,
            reveal_start: None,
            matiere: Default::default(),
            matiere_prefs: prefs.matiere.clone(),
        };
        // Redémarrage juste après une connexion réussie (autre compte, sans compte) : on ouvre.
        if crate::sync::take_unlock_marker() {
            gate.open(true);
            gate.leaving = false;
        }
        gate
    }

    /// Connexion acceptée : synchronisation de démarrage (sauf si la connexion au serveur vient de
    /// la faire) et compte Google, puis chargement.
    fn open(&mut self, startup: bool) {
        // Le mot de passe reste affiché (masqué) dans l'écran figé, puis est effacé à l'ouverture.
        self.leaving = true;
        self.data_ready = false;
        self.shot_asked = None;
        self.capture_given_up = false;
        self.cover = None;
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            // Changements des autres postes appliqués avant le chargement des données.
            if startup {
                crate::sync::startup();
            }
            // Compte Google rattaché au compte NAS : repris d'un autre poste s'il manque ici.
            crate::google::account_sync::import_then_export();
            let _ = tx.send(());
        });
        self.stage = Stage::Opening(rx);
    }

    fn login_ui(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let account = crate::sync::Account::load();
        let configured = crate::sync::configured();
        let st = crate::sync::status();
        // Choix « retenir » repris par toute connexion faite depuis cet écran (formulaire compris).
        crate::sync::set_remember_new(self.remember);

        // Résultat de la vérification locale (choix « retenir » déjà enregistré par le fil).
        if let Some(rx) = &self.checking
            && let Ok(ok) = rx.try_recv()
        {
            self.checking = None;
            match ok {
                Some(true) => {
                    self.open(true);
                    return;
                }
                Some(false) => self.error = Some(t!("Mot de passe incorrect.", "Wrong password.").into()),
                // Pas d'empreinte sur ce poste : vérification par le serveur.
                None => self.connect_online(account.as_ref()),
            }
        }
        // Connexion au serveur terminée.
        if self.online && !st.connecting {
            self.online = false;
            match &st.connect_error {
                Some(e) => self.error = Some(e.clone()),
                // La connexion a déjà fait la synchronisation : pas de seconde en parallèle.
                None if crate::sync::configured() => {
                    crate::sync::set_remember(self.remember, None);
                    self.open(false);
                    return;
                }
                None => {}
            }
        }
        // Formulaire « Autre compte » avec le compte déjà ouvert : reconnexion sans redémarrage.
        if self.other && st.connecting {
            self.form_watch = true;
        }
        if self.form_watch && !st.connecting {
            self.form_watch = false;
            if st.connect_error.is_none() && st.switch_to.is_none() && st.recovery.is_none() && crate::sync::configured() {
                self.open(false);
                return;
            }
        }

        let busy = self.checking.is_some() || self.online || st.connecting;
        self.login_area(ctx, ui.max_rect().width(), account.as_ref(), configured, busy, false);
    }

    /// Bloc centré dans la fenêtre (même cadre que les panneaux superposés), qui apparaît par un
    /// fondu avec un glissement de 12 px. `frozen` : affiché pendant l'ouverture, sans interaction.
    fn login_area(&mut self, ctx: &egui::Context, avail: f32, account: Option<&crate::sync::Account>, configured: bool, busy: bool, frozen: bool) {
        let w = 380.0_f32.min(avail - 96.0).max(200.0);
        let shown = *self.shown_at.get_or_insert_with(Instant::now);
        let p = (shown.elapsed().as_secs_f32() / APPEAR_S).min(1.0);
        let k = smoothstep(p);
        if p < 1.0 {
            ctx.request_repaint();
        }
        egui::Area::new(egui::Id::unique("wt_login_box")).interactable(!frozen).anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 12.0 * (1.0 - k))).show(ctx, |ui| {
            ui.multiply_opacity(k);
            crate::search::overlay_frame().inner_margin(egui::Margin::same(28)).show(ui, |ui| {
                ui.set_width(w);
                ui.vertical_centered(|ui| self.login_box(ctx, ui, w, account, configured, busy));
            });
        });
    }

    /// Contenu du bloc de connexion : tout est centré, champs et boutons à la largeur `w`.
    fn login_box(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, w: f32, account: Option<&crate::sync::Account>, configured: bool, busy: bool) {
        {
            match (account, self.other) {
                // Compte de ce poste : image, nom, mot de passe si besoin, un bouton.
                (Some(a), false) => {
                    let (rect, _) = ui.allocate_exact_size(vec2(2.0 * AVATAR_R, 2.0 * AVATAR_R), Sense::hover());
                    match &self.avatar {
                        Some(t) => {
                            let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
                            ui.painter().add(egui::epaint::RectShape::filled(rect, CornerRadius::same(AVATAR_R as u8), Color32::WHITE).with_texture(t.id(), uv));
                        }
                        None => crate::tabs::messages::initials_avatar(ui.painter(), rect.center(), AVATAR_R, &a.login, false),
                    }
                    ui.add_space(12.0);
                    ui.label(RichText::new(&a.login).font(theme::title_font(28.0)).color(theme::TEXT()));
                    ui.add_space(18.0);
                    // Session à refaire (déconnecté) : le serveur doit vérifier le mot de passe.
                    let need_password = !configured || a.forget || !self.remember;
                    if !configured {
                        ui.label(RichText::new(t!("Session terminée : reconnecte-toi.", "Session ended: sign in again.")).color(theme::TEXT_MUTED()));
                        ui.add_space(8.0);
                    }
                    let mut submit = false;
                    if need_password {
                        let resp = ui.add_enabled(
                            !busy,
                            egui::TextEdit::singleline(&mut self.password)
                                .password(true)
                                .hint_text(t!("Mot de passe", "Password"))
                                .desired_width(w)
                                .margin(egui::Margin::symmetric(10, 8))
                                .font(egui::TextStyle::Body),
                        );
                        if !busy && !resp.has_focus() && self.password.is_empty() && self.error.is_none() {
                            resp.request_focus();
                        }
                        submit |= resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                        ui.add_space(8.0);
                    }
                    ui.add_enabled(!busy, egui::Checkbox::new(&mut self.remember, RichText::new(t!("Retenir mon compte", "Remember my account")).size(15.0)));
                    ui.add_space(16.0);
                    let ready = !busy && (!need_password || !self.password.is_empty());
                    // Bouton principal : fond plein, contrasté.
                    let sign_in = egui::Button::new(RichText::new(t!("Se connecter", "Sign in")).size(16.0).strong().color(theme::BG()))
                        .fill(theme::TEXT())
                        .stroke(Stroke::NONE)
                        .corner_radius(CornerRadius::same(10))
                        .min_size(vec2(w, 40.0));
                    submit |= ui.add_enabled(ready, sign_in).on_hover_cursor(egui::CursorIcon::PointingHand).clicked();
                    if !need_password && !busy && ui.input(|i| i.key_pressed(Key::Enter)) {
                        submit = true;
                    }
                    if submit && ready {
                        self.error = None;
                        if !need_password {
                            crate::sync::set_remember(true, None);
                            self.open(true);
                            return;
                        }
                        if configured {
                            // Vérifié sur ce poste (même hors ligne), hors de l'interface ; bon mot
                            // de passe : choix « retenir » et empreinte renouvelée au passage.
                            let (tx, rx) = channel();
                            let pw = self.password.clone();
                            let remember = self.remember;
                            let c = ctx.clone();
                            std::thread::spawn(move || {
                                let ok = crate::sync::verify_password(&pw);
                                if ok == Some(true) {
                                    crate::sync::set_remember(remember, Some(&pw));
                                }
                                let _ = tx.send(ok);
                                c.request_repaint();
                            });
                            self.checking = Some(rx);
                        } else {
                            self.connect_online(Some(a));
                        }
                    }
                    if busy {
                        ui.add_space(10.0);
                        ui.add(egui::Spinner::new().size(16.0));
                    }
                }
                // Pas encore de compte, ou « Autre compte » : formulaire complet du NAS.
                _ => {
                    ui.label(RichText::new(t!("Bienvenue", "Welcome")).font(theme::title_font(28.0)).color(theme::TEXT()));
                    ui.add_space(6.0);
                    ui.label(RichText::new(t!("Connecte-toi à ton compte NAS.", "Sign in to your NAS account.")).color(theme::TEXT_MUTED()));
                    ui.add_space(16.0);
                    ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                        crate::sync::ui::add_account(ui);
                        ui.add_space(8.0);
                        ui.checkbox(&mut self.remember, t!("Retenir mon compte", "Remember my account"));
                    });
                }
            }
            if let Some(e) = &self.error {
                ui.add_space(10.0);
                ui.add(egui::Label::new(RichText::new(e.as_str()).color(theme::TODAY())).wrap());
            }

            // Actions secondaires : filet, puis boutons de même largeur sur fond distinct.
            ui.add_space(20.0);
            let (line, _) = ui.allocate_exact_size(vec2(w, 1.0), Sense::hover());
            ui.painter().hline(line.x_range(), line.center().y, Stroke::new(1.0, theme::BORDER()));
            ui.add_space(16.0);
            // Données sans compte : ouvertes ici, ou après redémarrage si un compte est ouvert.
            // (Données sans compte qui portent un compte, reprise interrompue : pas de passe-droit.)
            let local = crate::paths::profile() == crate::paths::LOCAL_PROFILE;
            let other_label = account.is_some().then(|| if self.other { t!("← Mon compte", "← My account") } else { t!("Autre compte", "Another account") });
            let without = !(local && account.is_some());
            let n = other_label.is_some() as usize + without as usize;
            let gap = 8.0;
            let bw = if n > 1 { (w - gap) / 2.0 } else { w };
            let secondary = |text: &str| {
                egui::Button::new(RichText::new(text).size(14.0).color(theme::TEXT()))
                    .fill(theme::SURFACE_HI())
                    .stroke(Stroke::new(1.0, theme::BORDER()))
                    .corner_radius(CornerRadius::same(10))
                    .min_size(vec2(bw, 34.0))
            };
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                if let Some(label) = other_label
                    && ui.add_enabled(!busy, secondary(label)).on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
                {
                    self.other = !self.other;
                    self.error = None;
                }
                if without && ui.add_enabled(!busy, secondary(t!("Continuer sans compte", "Continue without an account"))).on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
                {
                    if local {
                        self.open(true);
                    } else {
                        crate::sync::open_without_account(ctx);
                    }
                }
            });
        }
    }

    fn connect_online(&mut self, account: Option<&crate::sync::Account>) {
        let Some(a) = account else { return };
        self.online = true;
        crate::sync::connect(a.server.clone(), a.login.clone(), self.password.clone(), None);
    }

    /// Pendant l'ouverture : capture de l'écran de connexion figé (celui de cette image), floutée
    /// hors de l'interface ; puis création de l'app quand les données et le voile sont prêts.
    fn opening(&mut self, ctx: &egui::Context) {
        if let Stage::Opening(rx) = &self.stage
            && !matches!(rx.try_recv(), Err(std::sync::mpsc::TryRecvError::Empty))
        {
            self.data_ready = true;
        }
        if self.leaving && self.shot_asked.is_none() {
            self.shot_asked = Some(Instant::now());
            let slot = self.shot.clone();
            let c = ctx.clone();
            ctx.request_screenshot(move |img| {
                std::thread::spawn(move || {
                    let blurred = crate::search::blur(&img, 6, 4);
                    if let Ok(mut s) = slot.lock() {
                        *s = Some(blurred);
                    }
                    c.request_repaint();
                });
            });
        }
        if self.cover.is_none() && self.shot_asked.is_some_and(|t| t.elapsed() > Duration::from_secs(1)) {
            self.capture_given_up = true;
        }
        if let Some(img) = self.shot.lock().ok().and_then(|mut s| s.take())
            && !self.capture_given_up
        {
            self.cover = Some((ctx.load_texture("wt_login_cover", img, egui::TextureOptions::LINEAR), Instant::now()));
        }
        // L'app n'est créée qu'une fois le voile complètement posé : sa création (lourde) et ses
        // premières images restent cachées, sans à-coup visible.
        let covered = !self.leaving || self.capture_failed() || self.cover.as_ref().is_some_and(|(_, t)| t.elapsed().as_secs_f32() >= BLUR_IN_S);
        if self.data_ready && covered {
            self.password.clear();
            self.app = Some(WorkTableApp::new(ctx));
            self.stage = Stage::Reveal;
            self.reveal_frames = 0;
            self.reveal_start = None;
        }
    }

    /// Capture impossible (rien au bout d'une seconde) : voile uni à la place.
    fn capture_failed(&self) -> bool {
        self.capture_given_up
    }

    /// Voile de transition, par-dessus tout : capture floutée de l'écran de connexion (ou fond uni)
    /// d'opacité `alpha`, avec la roue et « Ouverture… » d'opacité `label`.
    fn paint_cover(&self, ctx: &egui::Context, screen: Rect, alpha: f32, label: f32) {
        egui::Area::new(egui::Id::unique("wt_login_cover")).order(egui::Order::Tooltip).fixed_pos(screen.min).interactable(false).show(ctx, |ui| {
            match &self.cover {
                Some((t, _)) => {
                    ui.painter().image(t.id(), screen, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE.gamma_multiply(alpha));
                }
                None => {
                    ui.painter().rect_filled(screen, crate::titlebar::window_corner(ctx), theme::BG().gamma_multiply(alpha));
                }
            }
            if label > 0.0 {
                ui.multiply_opacity(label);
                let c = screen.center();
                egui::Spinner::new().size(22.0).paint_at(ui, Rect::from_center_size(c, vec2(22.0, 22.0)));
                ui.painter().text(c + vec2(0.0, 22.0), egui::Align2::CENTER_TOP, t!("Ouverture…", "Opening…"), egui::FontId::proportional(14.0), theme::TEXT_MUTED());
            }
        });
    }

    /// L'app est dessinée sous le voile : quelques images d'attente (mise en page), puis le voile
    /// s'efface sur toute sa durée ; « Ouverture… » disparaît dans la première moitié.
    fn reveal(&mut self, ctx: &egui::Context, screen: Rect) {
        self.reveal_frames += 1;
        let alpha = if self.reveal_frames <= WARMUP_FRAMES {
            1.0
        } else {
            let start = *self.reveal_start.get_or_insert_with(Instant::now);
            1.0 - smoothstep(start.elapsed().as_secs_f32() / REVEAL_S)
        };
        self.paint_cover(ctx, screen, alpha, ((alpha - 0.5) * 2.0).clamp(0.0, 1.0));
        if alpha <= 0.0 {
            self.stage = Stage::Done;
            self.cover = None;
        } else {
            ctx.request_repaint();
        }
    }
}

/// Image importée du compte ouvert (si c'est elle qu'il affiche) ; sinon ses initiales.
fn load_avatar(ctx: &egui::Context) -> Option<TextureHandle> {
    let config = crate::paths::config();
    let image = std::fs::read_to_string(config.join("avatar.json")).ok().and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok()).is_some_and(|v| v["source"] == "image");
    let img = image.then(|| image::open(config.join("avatar.png")).ok()).flatten()?.to_rgba8();
    let ci = ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
    Some(ctx.load_texture("wt_login_avatar", ci, egui::TextureOptions::LINEAR))
}

impl App for Gate {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0; 4]
    }

    fn on_exit(&mut self, gl: Option<&eframe::glow::Context>) {
        if let Some(app) = &mut self.app {
            app.on_exit(gl);
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let screen = ui.max_rect();
        // Données chargées et voile posé : l'app est créée (dans le fil de l'interface).
        if matches!(self.stage, Stage::Opening(_)) {
            self.opening(&ctx);
        }
        if let Some(app) = &mut self.app {
            app.ui(ui, frame);
            if matches!(self.stage, Stage::Reveal) {
                self.reveal(&ctx, screen);
            }
            return;
        }
        // Avant la connexion : fond dans la matière de l'app, rien de chargé.
        self.matiere.update(&ctx, frame, &self.matiere_prefs);
        self.matiere.peindre(&ctx, ui.painter(), screen, crate::titlebar::window_corner(&ctx), &self.matiere_prefs);
        ui.painter().rect_stroke(screen, crate::titlebar::window_corner(&ctx), crate::titlebar::window_stroke(&ctx), egui::StrokeKind::Inside);
        crate::titlebar::show(&ctx, screen);
        match self.stage {
            Stage::Login => self.login_ui(&ctx, ui),
            _ => {
                // Écran de connexion figé (roue dans le bloc), qui passe en douceur à sa version
                // floutée dès qu'elle est prête ; sans capture (redémarrage) : fond uni.
                let blur_in = self.cover.as_ref().map_or(0.0, |(_, t)| smoothstep(t.elapsed().as_secs_f32() / BLUR_IN_S));
                let frozen = self.leaving && blur_in < 1.0 && !self.capture_failed();
                if frozen {
                    let account = crate::sync::Account::load();
                    self.login_area(&ctx, screen.width(), account.as_ref(), crate::sync::configured(), true, true);
                }
                let k = if frozen { blur_in } else { 1.0 };
                self.paint_cover(&ctx, screen, k, k);
                ctx.request_repaint();
            }
        }
    }
}
