//! Matière de l'app (règle 13 du gardien-da) : fond de toute la fenêtre en opaque, transparent, verre
//! ou aquarelle, comme la matière du thème Entraille (pilule, dock, Spotlight), mais autonome : rien
//! d'extérieur à l'app n'est requis. Fichier fait pour être copié tel quel dans les autres apps egui
//! (il n'utilise que les couleurs `theme::` communes aux apps, `titlebar::window_corner` et `t!`).
//!
//! - opaque : teinte pleine ;
//! - transparent : teinte à l'opacité choisie ;
//! - verre : teinte translucide + flou du système derrière la fenêtre (KWin en X11 / XWayland,
//!   acrylique de DWM sous Windows 11) ; indisponible : teinte translucide seule ;
//! - aquarelle : fond d'écran flouté et saturé (lu, flouté et chargé par l'app dans un fil), calé sur la
//!   position de la fenêtre à l'écran, sous la teinte ; image illisible : repli verre.
//!
//! Synchro (option « Suivre la matière Entraille ») : matière, opacité, flou et saturation lus dans
//! `~/.config/entraille/theme.json` (lecture seule), relus quand le fichier change. La teinte reste
//! celle de l'app ; les valeurs de l'app ne sont jamais écrasées.

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant, SystemTime};

use eframe::egui::{self, Color32, CornerRadius, Rect};
use serde::{Deserialize, Serialize};

/// Les quatre matières (mêmes noms que la section `matiere` d'Entraille).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    #[default]
    Opaque,
    Transparent,
    Verre,
    Aquarelle,
}

impl Kind {
    pub const ALL: [Kind; 4] = [Kind::Opaque, Kind::Transparent, Kind::Verre, Kind::Aquarelle];

    pub fn label(self) -> &'static str {
        match self {
            Kind::Opaque => t!("Opaque", "Opaque"),
            Kind::Transparent => t!("Transparent", "Transparent"),
            Kind::Verre => t!("Verre", "Glass"),
            Kind::Aquarelle => t!("Aquarelle", "Watercolour"),
        }
    }

    fn from_name(s: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| serde_json::to_value(k).ok().and_then(|v| v.as_str().map(|n| n == s)).unwrap_or(false))
    }
}

/// Réglages enregistrés dans les préférences de l'app. Défauts = référence Entraille.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MatierePrefs {
    pub matiere: Kind,
    /// Teinte RVB ; `None` : fond du thème (`theme::BG()`).
    pub teinte: Option<[u8; 3]>,
    /// Opacité de la teinte (sauf en opaque), 0 à 1.
    pub opacite: f32,
    /// Intensité du flou de l'aquarelle, 1 à 15 (rayon = flou × 8 px).
    pub flou: u8,
    /// Saturation ajoutée au fond d'écran (aquarelle), 0 à 1.
    pub saturation: f32,
    /// « Suivre la matière Entraille ».
    pub suivre_entraille: bool,
}

impl Default for MatierePrefs {
    fn default() -> Self {
        MatierePrefs { matiere: Kind::Opaque, teinte: None, opacite: 0.6, flou: 3, saturation: 0.3, suivre_entraille: false }
    }
}

/// Valeurs en vigueur : celles de l'app, ou celles d'Entraille si la synchro est cochée.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Valeurs {
    pub matiere: Kind,
    pub opacite: f32,
    pub flou: u8,
    pub saturation: f32,
}

impl From<&MatierePrefs> for Valeurs {
    fn from(p: &MatierePrefs) -> Self {
        Valeurs { matiere: p.matiere, opacite: p.opacite, flou: p.flou, saturation: p.saturation }
    }
}

/// État de la matière pendant que l'app tourne (un par fenêtre principale).
pub struct Matiere {
    sync: Synchro,
    flou: FlouSysteme,
    aquarelle: Aquarelle,
}

impl Default for Matiere {
    fn default() -> Self {
        Matiere { sync: Synchro::default(), flou: FlouSysteme::default(), aquarelle: Aquarelle::default() }
    }
}

impl Matiere {
    /// À chaque image, avant de peindre : synchro, flou du système, fond d'écran.
    pub fn update(&mut self, ctx: &egui::Context, frame: &eframe::Frame, prefs: &MatierePrefs) {
        self.sync.update(ctx);
        let v = self.valeurs(prefs);
        let verre = v.matiere == Kind::Verre || (v.matiere == Kind::Aquarelle && self.aquarelle.echec);
        self.flou.update(ctx, frame, verre);
        self.aquarelle.update(ctx, v.matiere == Kind::Aquarelle, v.flou, v.saturation);
    }

    /// Valeurs en vigueur (synchro comprise).
    pub fn valeurs(&self, prefs: &MatierePrefs) -> Valeurs {
        match (prefs.suivre_entraille, self.sync.valeurs) {
            (true, Some(e)) => e,
            _ => prefs.into(),
        }
    }

    /// Le fichier d'Entraille existe (sinon la case de synchro est grisée).
    pub fn entraille_present(&self) -> bool {
        self.sync.valeurs.is_some()
    }

    /// Flou du système : `Some(false)` s'il a été demandé sans succès.
    pub fn verre_disponible(&self) -> Option<bool> {
        self.flou.disponible
    }

    /// Fond d'écran de l'aquarelle illisible (repli verre).
    pub fn aquarelle_en_echec(&self) -> bool {
        self.aquarelle.echec
    }

    /// Peint le fond de la fenêtre dans `rect` (sous tout le reste : à appeler avant le contenu).
    pub fn peindre(&self, ctx: &egui::Context, painter: &egui::Painter, rect: Rect, corner: CornerRadius, prefs: &MatierePrefs) {
        let v = self.valeurs(prefs);
        if v.matiere == Kind::Aquarelle {
            if let Some(tex) = &self.aquarelle.texture {
                let uv = self.aquarelle.uv(ctx, rect);
                painter.add(egui::epaint::RectShape::filled(rect, corner, Color32::WHITE).with_texture(tex.id(), uv));
            }
        }
        painter.rect_filled(rect, corner, teinte(prefs, v));
    }
}

/// Couleur de la teinte avec son opacité.
pub fn teinte(prefs: &MatierePrefs, v: Valeurs) -> Color32 {
    let base = prefs.teinte.map(|[r, g, b]| Color32::from_rgb(r, g, b)).unwrap_or_else(crate::theme::BG);
    let a = if v.matiere == Kind::Opaque { 1.0 } else { v.opacite.clamp(0.0, 1.0) };
    Color32::from_rgba_unmultiplied(base.r(), base.g(), base.b(), (a * 255.0).round() as u8)
}

// --- Synchro avec Entraille ------------------------------------------------------------

#[derive(Default)]
struct Synchro {
    /// Date du fichier lors de la dernière lecture ; `None` : absent.
    date: Option<SystemTime>,
    verifie: Option<Instant>,
    /// Valeurs d'Entraille ; `None` : fichier absent ou illisible.
    valeurs: Option<Valeurs>,
}

fn fichier_entraille() -> Option<PathBuf> {
    let config = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).or_else(|| directories::BaseDirs::new().map(|d| d.config_dir().to_path_buf()))?;
    Some(config.join("entraille/theme.json"))
}

impl Synchro {
    fn update(&mut self, ctx: &egui::Context) {
        if self.verifie.is_some_and(|t| t.elapsed() < Duration::from_secs(2)) {
            return;
        }
        self.verifie = Some(Instant::now());
        ctx.request_repaint_after(Duration::from_secs(2));
        let Some(chemin) = fichier_entraille() else { return };
        let date = std::fs::metadata(&chemin).and_then(|m| m.modified()).ok();
        if date == self.date && (date.is_none() || self.valeurs.is_some()) {
            return;
        }
        self.date = date;
        self.valeurs = date.and_then(|_| lire_entraille(&chemin));
        ctx.request_repaint();
    }
}

/// Section `matiere` du fichier d'Entraille ; clé absente : défaut de l'app (= référence Entraille).
fn lire_entraille(chemin: &Path) -> Option<Valeurs> {
    let json: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(chemin).ok()?).ok()?;
    let d = MatierePrefs::default();
    let m = json.get("matiere");
    let f = |k: &str| m.and_then(|m| m.get(k)).and_then(|v| v.as_f64());
    Some(Valeurs {
        matiere: m.and_then(|m| m.get("matiere")).and_then(|v| v.as_str()).and_then(Kind::from_name).unwrap_or(d.matiere),
        opacite: f("matiere_opacite").map(|v| v as f32).unwrap_or(d.opacite),
        flou: f("matiere_flou").map(|v| v.clamp(1.0, 15.0) as u8).unwrap_or(d.flou),
        saturation: f("matiere_saturation").map(|v| v as f32).unwrap_or(d.saturation),
    })
}

// --- Flou du système derrière la fenêtre (verre) --------------------------------------------

#[derive(Default)]
struct FlouSysteme {
    /// Dernière demande : (largeur, hauteur, rayon) en pixels physiques ; `None` : retiré.
    pose: Option<(u32, u32, u32)>,
    /// Flou refusé (effet de KWin pas encore actif…) : nouvel essai 5 s après.
    refus: Option<std::time::Instant>,
    disponible: Option<bool>,
    #[cfg(target_os = "linux")]
    x11: Option<Option<x11::Flou>>,
}

impl FlouSysteme {
    fn update(&mut self, ctx: &egui::Context, frame: &eframe::Frame, actif: bool) {
        let ppp = ctx.pixels_per_point();
        let taille = ctx.content_rect().size() * ppp;
        let rayon = (crate::titlebar::window_corner(ctx).nw as f32 * ppp).round() as u32;
        let voulu = actif.then(|| (taille.x.round() as u32, taille.y.round() as u32, rayon));
        let reessai = self.refus.is_some_and(|t| t.elapsed() >= std::time::Duration::from_secs(5));
        if voulu == self.pose && !reessai {
            return;
        }
        let Some(fenetre) = fenetre(frame) else { return };
        let accepte = self.appliquer(fenetre, voulu);
        self.disponible = Some(accepte);
        self.refus = (!accepte && voulu.is_some()).then(std::time::Instant::now);
        self.pose = voulu;
    }

    /// Pose (ou retire, `None`) le flou ; vrai si le système l'a accepté.
    #[allow(unused_variables)]
    fn appliquer(&mut self, fenetre: Fenetre, voulu: Option<(u32, u32, u32)>) -> bool {
        match fenetre {
            #[cfg(target_os = "linux")]
            Fenetre::X11(id) => {
                let Some(flou) = self.x11.get_or_insert_with(x11::Flou::new) else { return false };
                match voulu {
                    Some((w, h, r)) => flou.poser(id, &region_arrondie(w, h, r)),
                    None => flou.retirer(id),
                }
            }
            #[cfg(windows)]
            Fenetre::Windows(hwnd) => windows::acrylique(hwnd, voulu.is_some()),
            Fenetre::Autre => voulu.is_none(),
        }
    }
}

enum Fenetre {
    #[cfg(target_os = "linux")]
    X11(u32),
    #[cfg(windows)]
    Windows(isize),
    /// Wayland natif, autre système : pas de flou (repli transparent).
    Autre,
}

fn fenetre(frame: &eframe::Frame) -> Option<Fenetre> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    Some(match frame.window_handle().ok()?.as_raw() {
        #[cfg(target_os = "linux")]
        RawWindowHandle::Xlib(h) => Fenetre::X11(h.window as u32),
        #[cfg(target_os = "linux")]
        RawWindowHandle::Xcb(h) => Fenetre::X11(h.window.get()),
        #[cfg(windows)]
        RawWindowHandle::Win32(h) => Fenetre::Windows(h.hwnd.get()),
        _ => Fenetre::Autre,
    })
}

/// Rectangle aux coins arrondis en bandes horizontales (x, y, largeur, hauteur), pour la région du flou.
fn region_arrondie(w: u32, h: u32, r: u32) -> Vec<u32> {
    let r = r.min(w / 2).min(h / 2);
    let mut v = Vec::new();
    for y in 0..r {
        let dy = r as f32 - y as f32 - 0.5;
        let retrait = (r as f32 - (r as f32 * r as f32 - dy * dy).max(0.0).sqrt()).round() as u32;
        v.extend([retrait, y, w - 2 * retrait, 1]);
        v.extend([retrait, h - 1 - y, w - 2 * retrait, 1]);
    }
    v.extend([0, r, w, h - 2 * r]);
    v
}

#[cfg(target_os = "linux")]
mod x11 {
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{AtomEnum, ConnectionExt, PropMode};
    use x11rb::rust_connection::RustConnection;
    use x11rb::wrapper::ConnectionExt as _;

    /// Flou de KWin derrière une fenêtre X11 : propriété `_KDE_NET_WM_BLUR_BEHIND_REGION`.
    pub struct Flou {
        conn: RustConnection,
        racine: u32,
        atome: u32,
    }

    impl Flou {
        pub fn new() -> Option<Flou> {
            let (conn, ecran) = x11rb::connect(None).ok()?;
            let racine = conn.setup().roots.get(ecran)?.root;
            let atome = conn.intern_atom(false, b"_KDE_NET_WM_BLUR_BEHIND_REGION").ok()?.reply().ok()?.atom;
            Some(Flou { conn, racine, atome })
        }

        /// KWin annonce l'effet de flou par une propriété du même nom sur la fenêtre racine.
        fn disponible(&self) -> bool {
            self.conn.list_properties(self.racine).ok().and_then(|c| c.reply().ok()).is_some_and(|r| r.atoms.contains(&self.atome))
        }

        pub fn poser(&self, fenetre: u32, region: &[u32]) -> bool {
            if !self.disponible() {
                return false;
            }
            let ok = self.conn.change_property32(PropMode::REPLACE, fenetre, self.atome, AtomEnum::CARDINAL, region).is_ok();
            ok && self.conn.flush().is_ok()
        }

        pub fn retirer(&self, fenetre: u32) -> bool {
            let ok = self.conn.delete_property(fenetre, self.atome).is_ok();
            ok && self.conn.flush().is_ok()
        }
    }
}

#[cfg(windows)]
mod windows {
    use windows_sys::Win32::Graphics::Dwm::{DWMWA_SYSTEMBACKDROP_TYPE, DwmExtendFrameIntoClientArea, DwmSetWindowAttribute};
    use windows_sys::Win32::UI::Controls::MARGINS;

    /// Acrylique de DWM (Windows 11 22H2 et suivants) derrière toute la fenêtre ; faux si refusé.
    pub fn acrylique(hwnd: isize, actif: bool) -> bool {
        // DWMSBT_TRANSIENTWINDOW (3) : acrylique ; DWMSBT_NONE (1) : rien.
        let type_fond: i32 = if actif { 3 } else { 1 };
        let m = if actif { -1 } else { 0 };
        let marges = MARGINS { cxLeftWidth: m, cxRightWidth: m, cyTopHeight: m, cyBottomHeight: m };
        let hwnd = hwnd as _;
        unsafe {
            DwmExtendFrameIntoClientArea(hwnd, &marges);
            DwmSetWindowAttribute(hwnd, DWMWA_SYSTEMBACKDROP_TYPE as u32, (&type_fond as *const i32).cast(), 4) == 0
        }
    }
}

// --- Aquarelle : fond d'écran flouté ----------------------------------------------------------

/// Largeur de l'image réduite avant le flou (px).
const LARGEUR_REDUITE: u32 = 960;

#[derive(Default)]
struct Aquarelle {
    texture: Option<egui::TextureHandle>,
    /// Image chargée : (chemin, flou, saturation).
    charge: Option<(PathBuf, u8, u32)>,
    lu: Option<Instant>,
    attente: Option<mpsc::Receiver<Option<(PathBuf, u8, u32, egui::ColorImage)>>>,
    /// Image introuvable ou illisible : repli verre.
    echec: bool,
}

impl Aquarelle {
    fn update(&mut self, ctx: &egui::Context, actif: bool, flou: u8, saturation: f32) {
        if !actif {
            self.texture = None;
            self.charge = None;
            self.lu = None;
            self.echec = false;
            return;
        }
        if let Some(rx) = &self.attente {
            match rx.try_recv() {
                Ok(Some((chemin, f, s, image))) => {
                    self.texture = Some(ctx.load_texture("matiere_aquarelle", image, egui::TextureOptions::LINEAR));
                    self.charge = Some((chemin, f, s));
                    self.echec = false;
                    self.attente = None;
                }
                Ok(None) | Err(mpsc::TryRecvError::Disconnected) => {
                    self.echec = self.texture.is_none();
                    self.attente = None;
                }
                Err(mpsc::TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(100)),
            }
            return;
        }
        // Relu à l'ouverture, toutes les 30 s et quand le flou ou la saturation changent.
        let s = (saturation * 1000.0).round() as u32;
        let reglages_changes = self.charge.as_ref().is_some_and(|(_, f, sa)| *f != flou || *sa != s);
        if !reglages_changes && self.lu.is_some_and(|t| t.elapsed() < Duration::from_secs(30)) {
            ctx.request_repaint_after(Duration::from_secs(30));
            return;
        }
        self.lu = Some(Instant::now());
        let ecran = ctx.input(|i| i.viewport().monitor_size).map(|m| m.x).filter(|w| *w > 0.0).unwrap_or(1920.0);
        let deja = self.charge.clone();
        let (tx, rx) = mpsc::channel();
        self.attente = Some(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let res = chemin_fond_ecran().and_then(|chemin| {
                if deja.as_ref().is_some_and(|(c, f, sa)| *c == chemin && *f == flou && *sa == s) {
                    return None;
                }
                let image = preparer(&chemin, flou, saturation, ecran)?;
                Some((chemin, flou, s, image))
            });
            let _ = tx.send(res);
            ctx.request_repaint();
        });
    }

    /// Partie de l'image sous la fenêtre : image couvrant l'écran (recadrée au centre), fenêtre placée
    /// à sa position quand elle est connue (X11, Windows), sinon image couvrant la fenêtre.
    fn uv(&self, ctx: &egui::Context, rect: Rect) -> Rect {
        let Some(tex) = &self.texture else { return Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)) };
        let [iw, ih] = tex.size();
        let (pos, ecran) = ctx.input(|i| (i.viewport().inner_rect.map(|r| r.min), i.viewport().monitor_size));
        let (zone, ecran) = match (pos, ecran) {
            (Some(p), Some(e)) if e.x > 0.0 && e.y > 0.0 => (Rect::from_min_size(egui::pos2(p.x.rem_euclid(e.x), p.y.rem_euclid(e.y)), rect.size()), e),
            _ => (Rect::from_min_size(egui::Pos2::ZERO, rect.size()), rect.size()),
        };
        // Recadrage « couvrir » de l'image sur l'écran.
        let (ri, re) = (iw as f32 / ih as f32, ecran.x / ecran.y);
        let (lu, lv) = if ri > re { (re / ri, 1.0) } else { (1.0, ri / re) };
        let (u0, v0) = ((1.0 - lu) / 2.0, (1.0 - lv) / 2.0);
        let u = |x: f32| u0 + x / ecran.x * lu;
        let v = |y: f32| v0 + y / ecran.y * lv;
        Rect::from_min_max(egui::pos2(u(zone.min.x), v(zone.min.y)), egui::pos2(u(zone.max.x), v(zone.max.y)))
    }
}

/// Image réduite, floutée (rayon flou × 8 px à l'échelle de l'écran) et saturée.
fn preparer(chemin: &Path, flou: u8, saturation: f32, largeur_ecran: f32) -> Option<egui::ColorImage> {
    let image = image::open(chemin).ok()?.to_rgba8();
    let h = (LARGEUR_REDUITE as f32 * image.height() as f32 / image.width().max(1) as f32).round().max(1.0) as u32;
    let petite = image::imageops::resize(&image, LARGEUR_REDUITE, h, image::imageops::FilterType::Triangle);
    // Rayon à l'écran (px) ramené à l'image réduite ; sigma ≈ rayon / 2.
    let rayon = flou.clamp(1, 15) as f32 * 8.0 * LARGEUR_REDUITE as f32 / largeur_ecran.max(1.0);
    let mut floue = image::imageops::fast_blur(&petite, (rayon / 2.0).max(0.5));
    let k = 1.0 + saturation.clamp(0.0, 1.0);
    for p in floue.pixels_mut() {
        let [r, g, b, a] = p.0;
        let l = 0.2126 * r as f32 + 0.7152 * g as f32 + 0.0722 * b as f32;
        let s = |c: u8| (l + (c as f32 - l) * k).clamp(0.0, 255.0) as u8;
        p.0 = [s(r), s(g), s(b), a];
    }
    Some(egui::ColorImage::from_rgba_unmultiplied([floue.width() as usize, floue.height() as usize], floue.as_raw()))
}

/// Chemin de l'image du fond d'écran.
#[cfg(target_os = "linux")]
fn chemin_fond_ecran() -> Option<PathBuf> {
    // KDE Plasma : fond choisi (premier `Image=` du bureau), sinon celui du thème global ; un paquet de
    // fond d'écran (dossier) donne sa plus grande image.
    let config = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).or_else(|| directories::BaseDirs::new().map(|d| d.config_dir().to_path_buf()))?;
    let maison = directories::BaseDirs::new()?.home_dir().to_path_buf();
    let image = std::fs::read_to_string(config.join("plasma-org.kde.plasma.desktop-appletsrc"))
        .ok()
        .and_then(|t| t.lines().find_map(|l| l.strip_prefix("Image=").map(str::to_string)))
        .or_else(|| {
            let paquet = ini(&std::fs::read_to_string(config.join("kdeglobals")).ok()?, "KDE", "LookAndFeelPackage")?;
            [maison.join(".local/share/plasma/look-and-feel"), PathBuf::from("/usr/share/plasma/look-and-feel")]
                .iter()
                .find_map(|d| ini(&std::fs::read_to_string(d.join(&paquet).join("contents/defaults")).ok()?, "Wallpaper", "Image"))
        })?;
    let image = image.strip_prefix("file://").unwrap_or(&image).to_string();
    let mut chemin = PathBuf::from(&image);
    if chemin.is_relative() {
        chemin = [maison.join(".local/share/wallpapers"), PathBuf::from("/usr/share/wallpapers")].iter().map(|d| d.join(&image)).find(|p| p.exists())?;
    }
    if chemin.is_dir() {
        // Paquet : plus grande image de contents/images (noms « 1920x1080.png »…).
        let largeur = |p: &Path| p.file_stem().and_then(|s| s.to_str()).and_then(|s| s.split('x').next()).and_then(|w| w.parse::<u32>().ok()).unwrap_or(0);
        chemin = std::fs::read_dir(chemin.join("contents/images")).ok()?.filter_map(|e| e.ok().map(|e| e.path())).max_by_key(|p| largeur(p))?;
    }
    chemin.is_file().then_some(chemin)
}

#[cfg(windows)]
fn chemin_fond_ecran() -> Option<PathBuf> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SPI_GETDESKWALLPAPER, SystemParametersInfoW};
    let mut tampon = [0u16; 260];
    let ok = unsafe { SystemParametersInfoW(SPI_GETDESKWALLPAPER, tampon.len() as u32, tampon.as_mut_ptr().cast(), 0) } != 0;
    let n = tampon.iter().position(|&c| c == 0).unwrap_or(tampon.len());
    let chemin = PathBuf::from(String::from_utf16_lossy(&tampon[..n]));
    (ok && chemin.is_file()).then_some(chemin)
}

#[cfg(not(any(target_os = "linux", windows)))]
fn chemin_fond_ecran() -> Option<PathBuf> {
    None
}

/// Valeur d'une clé dans un fichier INI de KDE (`[groupe]`, `cle=valeur`).
#[cfg(target_os = "linux")]
fn ini(texte: &str, groupe: &str, cle: &str) -> Option<String> {
    let entete = format!("[{groupe}]");
    let mut dedans = false;
    for l in texte.lines().map(str::trim) {
        if l.starts_with('[') {
            dedans = l == entete;
        } else if dedans {
            if let Some(v) = l.strip_prefix(cle).and_then(|r| r.strip_prefix('=')) {
                return Some(v.to_string());
            }
        }
    }
    None
}

// --- Réglages › Apparence ------------------------------------------------------------------------

/// Hauteur d'une tuile de matière (même hauteur que les aperçus de thème).
const TUILE_H: f32 = 74.0;

/// Section « Matière » des Réglages, sous « Fusionner avec le système » : quatre tuiles comme le choix
/// du thème (aperçu en direct de chaque matière avec la teinte et l'opacité choisies), puis les seuls
/// réglages utiles à la matière choisie, puis l'interrupteur de synchro. `accent` : accent du thème.
pub fn reglages(ui: &mut egui::Ui, prefs: &mut MatierePrefs, etat: &Matiere, accent: Color32) {
    let synchro = prefs.suivre_entraille && etat.entraille_present();
    let v = etat.valeurs(prefs);

    ui.add_space(14.0);
    ui.label(egui::RichText::new(t!("Matière", "Material")).strong().color(crate::theme::TEXT()));
    indice(ui, t!("Fond de toute la fenêtre, derrière les cartes et les panneaux.", "Background of the whole window, behind cards and panels."));
    ui.add_space(8.0);

    // Tuiles.
    let mut choix = v.matiere;
    let options: Vec<(Kind, &str)> = Kind::ALL.iter().map(|k| (*k, k.label())).collect();
    tuiles(
        ui,
        &options,
        &mut choix,
        accent,
        !synchro,
        t!("Suit Entraille : désactive « Suivre la matière Entraille » pour choisir.", "Follows Entraille: turn off “Follow the Entraille material” to choose."),
        &|p, encart, k| apercu_matiere(p, encart, k, prefs, v, accent),
    );
    if !synchro {
        prefs.matiere = choix;
    }

    // État du système (verre indisponible, fond d'écran illisible).
    if v.matiere == Kind::Verre && etat.verre_disponible() == Some(false) {
        ui.add_space(4.0);
        indice(ui, t!("Verre indisponible ici : teinte translucide seule.", "Glass unavailable here: translucent tint only."));
    }
    if v.matiere == Kind::Aquarelle && etat.aquarelle_en_echec() {
        ui.add_space(4.0);
        indice(ui, t!("Fond d'écran illisible : verre à la place.", "Wallpaper unreadable: glass instead."));
    }
    ui.add_space(10.0);

    // Réglages de la matière choisie : la teinte toujours (synchro comprise), le reste selon la matière.
    ligne(ui, t!("Teinte", "Tint"), t!("Couleur posée sur le fond", "Colour laid over the background"), &mut |ui| {
        if ui.add_enabled(prefs.teinte.is_some(), egui::Button::new(t!("Par défaut", "Default"))).clicked() {
            prefs.teinte = None;
        }
        let base = prefs.teinte.map(|[r, g, b]| Color32::from_rgb(r, g, b)).unwrap_or_else(crate::theme::BG);
        let mut c = [base.r(), base.g(), base.b()];
        if ui.color_edit_button_srgb(&mut c).changed() {
            prefs.teinte = Some(c);
        }
    });
    let (mut opacite, mut flou, mut saturation) = (v.opacite, v.flou, v.saturation);
    let fige = if synchro { t!("Suit Entraille", "Follows Entraille") } else { "" };
    if v.matiere != Kind::Opaque {
        ligne(ui, t!("Opacité de la teinte", "Tint opacity"), if synchro { fige } else { t!("0 : rien que la matière", "0: material only") }, &mut |ui| {
            ui.add_enabled(!synchro, egui::Slider::new(&mut opacite, 0.0..=1.0).fixed_decimals(2));
        });
    }
    if v.matiere == Kind::Aquarelle {
        ligne(ui, t!("Flou", "Blur"), if synchro { fige } else { t!("Douceur du fond d'écran", "Softness of the wallpaper") }, &mut |ui| {
            ui.add_enabled(!synchro, egui::Slider::new(&mut flou, 1..=15));
        });
        ligne(ui, t!("Saturation", "Saturation"), if synchro { fige } else { t!("Couleurs du fond d'écran", "Wallpaper colours") }, &mut |ui| {
            ui.add_enabled(!synchro, egui::Slider::new(&mut saturation, 0.0..=1.0).fixed_decimals(2));
        });
    }
    if !synchro {
        prefs.opacite = opacite;
        prefs.flou = flou;
        prefs.saturation = saturation;
    }

    // Synchro.
    ui.add_space(4.0);
    let present = etat.entraille_present();
    let r = interrupteur(
        ui,
        &mut prefs.suivre_entraille,
        t!("Suivre la matière Entraille", "Follow the Entraille material"),
        if present {
            t!(
                "Matière, opacité, flou et saturation du thème Entraille ; la teinte reste celle de l'app.",
                "Material, opacity, blur and saturation of the Entraille theme; the tint stays the app's."
            )
        } else {
            t!("Entraille non installé", "Entraille not installed")
        },
        accent,
        present,
    );
    if !present {
        r.on_hover_text(t!("Entraille non installé", "Entraille not installed"));
    }
}

/// Petit texte d'explication.
fn indice(ui: &mut egui::Ui, texte: &str) {
    ui.label(egui::RichText::new(texte).small().color(crate::theme::TEXT_FAINT()));
}

/// Ligne de réglage : titre et explication à gauche, contrôle calé à droite.
fn ligne(ui: &mut egui::Ui, titre: &str, aide: &str, add: &mut dyn FnMut(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.set_width(200.0);
            ui.label(titre);
            if !aide.is_empty() {
                indice(ui, aide);
            }
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| add(ui));
    });
    ui.add_space(6.0);
}

/// Choix en tuiles, même dessin que les aperçus de thème : fond `BG`, encart d'aperçu (dessiné par
/// `apercu`), nom en bas, liseré d'accent 2 px si choisie, `TEXT_MUTED` au survol. Largeur d'une tuile :
/// celle d'une grille de 3 (comme les thèmes), ou plus étroite au-delà de 3 choix. Inactif : estompé, sans
/// effet, `aide_inactif` au survol.
pub fn tuiles<T: PartialEq + Copy>(
    ui: &mut egui::Ui,
    options: &[(T, &str)],
    valeur: &mut T,
    accent: Color32,
    actif: bool,
    aide_inactif: &str,
    apercu: &dyn Fn(&egui::Painter, Rect, T),
) {
    use crate::theme;
    let gap = 10.0;
    let cols = options.len().max(3) as f32;
    let w = ((ui.available_width() - gap * (cols - 1.0)) / cols).floor();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for &(t, nom) in options {
            let (r, resp) = ui.allocate_exact_size(egui::vec2(w, TUILE_H), if actif { egui::Sense::click() } else { egui::Sense::hover() });
            let resp = if actif { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp.on_hover_text(aide_inactif) };
            let choisie = *valeur == t;
            let estompe = |c: Color32| if actif || choisie { c } else { c.gamma_multiply(0.45) };
            let p = ui.painter();
            p.rect_filled(r, CornerRadius::same(10), theme::BG());
            let encart = Rect::from_min_size(r.min + egui::vec2(10.0, 10.0), egui::vec2(r.width() - 20.0, 34.0));
            p.rect_filled(encart, CornerRadius::same(6), theme::SURFACE());
            apercu(&p.with_clip_rect(encart.shrink(1.0)), encart, t);
            p.rect_stroke(encart, CornerRadius::same(6), egui::Stroke::new(1.0, theme::BORDER()), egui::StrokeKind::Inside);
            p.text(egui::pos2(r.left() + 10.0, r.bottom() - 15.0), egui::Align2::LEFT_CENTER, nom, egui::FontId::proportional(12.5), estompe(theme::TEXT()));
            let trait_ = if choisie {
                egui::Stroke::new(2.0, estompe(accent))
            } else if resp.hovered() && actif {
                egui::Stroke::new(1.0, theme::TEXT_MUTED())
            } else {
                egui::Stroke::new(1.0, theme::BORDER())
            };
            p.rect_stroke(r, CornerRadius::same(10), trait_, egui::StrokeKind::Inside);
            if !actif {
                p.rect_filled(encart, CornerRadius::same(6), theme::BG().gamma_multiply(if choisie { 0.0 } else { 0.5 }));
            }
            if actif && resp.clicked() {
                *valeur = t;
            }
        }
    });
}

/// Aperçu d'une matière : petite scène « derrière la fenêtre » (trois formes colorées, nettes en
/// transparent, adoucies en verre, étalées en taches en aquarelle, cachées en opaque) sous la teinte et
/// l'opacité en vigueur.
fn apercu_matiere(p: &egui::Painter, encart: Rect, k: Kind, prefs: &MatierePrefs, v: Valeurs, accent: Color32) {
    use crate::theme;
    let formes = [(0.22, 0.45, 9.0, accent), (0.52, 0.6, 11.0, theme::LINK()), (0.8, 0.35, 8.0, theme::TODAY())];
    for (fx, fy, rayon, c) in formes {
        let centre = egui::pos2(encart.left() + encart.width() * fx, encart.top() + encart.height() * fy);
        match k {
            Kind::Opaque => {}
            Kind::Transparent => {
                p.circle_filled(centre, rayon, c);
            }
            Kind::Verre | Kind::Aquarelle => {
                // Flou simulé : disques concentriques très transparents.
                let (etale, pas) = if k == Kind::Aquarelle { (2.2, 9) } else { (1.4, 7) };
                for i in 0..pas {
                    let t = i as f32 / (pas - 1) as f32;
                    p.circle_filled(centre, rayon * (etale - (etale - 0.6) * t), c.gamma_multiply(0.16));
                }
            }
        }
    }
    let alpha = if k == Kind::Opaque { 1.0 } else { v.opacite.clamp(0.0, 1.0) };
    p.rect_filled(encart, CornerRadius::same(6), teinte(prefs, Valeurs { matiere: k, opacite: alpha, ..v }));
    // Reflet du verre : fin trait clair en haut de l'encart.
    if k == Kind::Verre {
        p.hline(encart.x_range().shrink(6.0), encart.top() + 2.0, egui::Stroke::new(1.0, theme::TEXT().gamma_multiply(0.25)));
    }
}

/// Aperçu d'un style de fenêtre (règle 12) : mini-fenêtre avec sa barre de titre. Windows : coins carrés,
/// trois boutons rectangulaires à droite (fermer rouge). Façon Entraille (macOS Custom) : coins arrondis,
/// trois pastilles à droite (réduire orange, agrandir vert, fermer rouge, couleurs de la décoration).
#[allow(dead_code)] // apps sans choix de style de fenêtre (ProdTools)
pub fn apercu_fenetre(p: &egui::Painter, encart: Rect, mac: bool) {
    use crate::theme;
    let f = encart.shrink2(egui::vec2(12.0, 6.0));
    let coins = if mac { CornerRadius::same(5) } else { CornerRadius::ZERO };
    p.rect(f, coins, theme::BG(), egui::Stroke::new(1.0, theme::BORDER()), egui::StrokeKind::Inside);
    let barre = Rect::from_min_size(f.min, egui::vec2(f.width(), 9.0));
    p.hline(f.x_range(), barre.bottom(), egui::Stroke::new(1.0, theme::BORDER()));
    // Lignes de contenu.
    for (i, l) in [0.55, 0.35].iter().enumerate() {
        let y = barre.bottom() + 6.0 + i as f32 * 5.0;
        p.hline(egui::Rangef::new(f.left() + 6.0, f.left() + 6.0 + (f.width() - 12.0) * l), y, egui::Stroke::new(2.0, theme::TEXT_FAINT()));
    }
    if mac {
        let couleurs = [Color32::from_rgb(236, 170, 60), Color32::from_rgb(88, 190, 90), Color32::from_rgb(236, 95, 88)];
        for (i, c) in couleurs.iter().enumerate() {
            p.circle_filled(egui::pos2(f.right() - 22.0 + i as f32 * 7.0, barre.center().y), 2.3, *c);
        }
    } else {
        for i in 0..3 {
            let b = Rect::from_min_size(egui::pos2(f.right() - 3.0 * 9.0 + i as f32 * 9.0, f.top()), egui::vec2(9.0, 9.0));
            if i == 2 {
                p.rect_filled(b, CornerRadius::ZERO, Color32::from_rgb(196, 43, 28));
            }
            p.hline(b.x_range().shrink(2.5), b.center().y, egui::Stroke::new(1.0, theme::TEXT_MUTED()));
        }
    }
}

/// Réglage oui / non encadré : bloc de couleur `SURFACE_HI` avec liseré, titre et explication à gauche,
/// interrupteur à droite (accent quand il est activé). Tout le bloc est cliquable. Inactif (`actif`
/// faux) : estompé, sans effet.
pub fn interrupteur(ui: &mut egui::Ui, on: &mut bool, titre: &str, aide: &str, accent: Color32, actif: bool) -> egui::Response {
    use crate::theme;
    let cadre = egui::Frame::new()
        .fill(theme::SURFACE_HI())
        .stroke(egui::Stroke::new(1.0, theme::BORDER()))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(egui::Margin::symmetric(14, 10))
        .show(ui, |ui| {
            if !actif {
                ui.multiply_opacity(0.5);
            }
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                // Texte à gauche ; place de l'interrupteur (40 px + écart) gardée à droite.
                ui.vertical(|ui| {
                    ui.set_max_width((ui.available_width() - 60.0).max(80.0));
                    ui.label(egui::RichText::new(titre).color(theme::TEXT()));
                    if !aide.is_empty() {
                        ui.label(egui::RichText::new(aide).small().color(theme::TEXT_FAINT()));
                    }
                });
            });
        });
    let zone = cadre.response.rect;
    let resp = ui.interact(zone, ui.scope_id().with(("interrupteur", titre)), if actif { egui::Sense::click() } else { egui::Sense::hover() });
    if actif && resp.clicked() {
        *on = !*on;
    }
    let resp = if actif { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp };

    // Interrupteur, calé à droite et centré verticalement dans le bloc.
    let t = ui.ctx().animate_bool_responsive(resp.id, *on);
    let bouton = Rect::from_center_size(egui::pos2(zone.right() - 14.0 - 20.0, zone.center().y), egui::vec2(40.0, 22.0));
    let p = ui.painter();
    let estompe = |c: Color32| if actif { c } else { c.gamma_multiply(0.5) };
    let melange = |a: Color32, b: Color32| Color32::from_rgb(lerp_u8(a.r(), b.r(), t), lerp_u8(a.g(), b.g(), t), lerp_u8(a.b(), b.b(), t));
    p.rect_filled(bouton, CornerRadius::same(11), estompe(melange(theme::BORDER(), accent)));
    let x = bouton.left() + 11.0 + (bouton.width() - 22.0) * t;
    p.circle_filled(egui::pos2(x, bouton.center().y), 8.0, estompe(melange(theme::TEXT_MUTED(), theme::BG())));
    if resp.hovered() && actif {
        p.rect_stroke(zone, CornerRadius::same(10), egui::Stroke::new(1.0, theme::TEXT_MUTED()), egui::StrokeKind::Inside);
    }
    ui.add_space(6.0);
    resp
}

fn lerp_u8(a: u8, b: u8, t: f32) -> u8 {
    (a as f32 + (b as f32 - a as f32) * t).round() as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Bandes de la région : dans la fenêtre, coins rognés, milieu plein.
    #[test]
    fn region() {
        let v = region_arrondie(100, 50, 10);
        assert_eq!(v.len() % 4, 0);
        for b in v.chunks(4) {
            assert!(b[0] + b[2] <= 100 && b[1] + b[3] <= 50);
        }
        assert_eq!(&v[v.len() - 4..], &[0, 10, 100, 30]);
        assert!(v[0] > 0, "premier rang rogné");
        assert_eq!(region_arrondie(100, 50, 0), vec![0, 0, 100, 50]);
    }

    /// Fichier d'Entraille partiel : clés absentes → défauts de l'app.
    #[test]
    fn entraille_partiel() {
        let f = std::env::temp_dir().join(format!("matiere-{}.json", std::process::id()));
        std::fs::write(&f, r#"{"_note": "x", "matiere": {"matiere": "aquarelle", "matiere_opacite": 0.59}}"#).unwrap();
        let v = lire_entraille(&f).unwrap();
        assert_eq!(v, Valeurs { matiere: Kind::Aquarelle, opacite: 0.59, flou: 3, saturation: 0.3 });
        std::fs::write(&f, r#"{"_note": "x"}"#).unwrap();
        assert_eq!(lire_entraille(&f).unwrap().matiere, Kind::Opaque);
        let _ = std::fs::remove_file(f);
    }

    /// Opaque : teinte pleine quelle que soit l'opacité ; sinon opacité de la matière.
    #[test]
    fn alpha() {
        let p = MatierePrefs { teinte: Some([10, 20, 30]), ..Default::default() };
        assert_eq!(teinte(&p, Valeurs::from(&p)).a(), 255);
        let p = MatierePrefs { matiere: Kind::Verre, ..p };
        assert_eq!(teinte(&p, Valeurs::from(&p)).a(), 153);
    }
}
