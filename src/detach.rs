//! Onglets détachés : chaque grand onglet peut s'ouvrir dans sa propre fenêtre Windows (même
//! barre de titre maison, épingle « toujours au premier plan »), et plusieurs fois : plusieurs
//! fenêtres du même onglet, chacune avec son défilement et ses tailles. Les données de l'onglet
//! (mail ouvert, date, conversation…) restent communes à toutes ses fenêtres. Fermer la dernière
//! fenêtre d'un onglet le ramène dans WorkTable. Le dessin se fait dans `app.rs`
//! (`WorkTableApp::tab_ui`, la même fonction que pour la fenêtre principale) ; ici : la liste des
//! fenêtres et leur mémoire.
//!
//! Mémoire propre à ce PC (`cache\windows.json`, jamais synchronisée : les positions dépendent
//! de l'écran) : fenêtres rouvertes au lancement, à la même place.

use serde::{Deserialize, Serialize};

use crate::app::Tab;

/// Fenêtre d'un onglet détaché.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Detached {
    /// Identifiant de la fenêtre (unique, même pour deux fenêtres du même onglet).
    #[serde(default)]
    pub id: u64,
    pub tab: Tab,
    /// Position et taille (x, y, largeur, hauteur), écran.
    pub rect: [f32; 4],
    /// Épingle « toujours au premier plan ».
    pub on_top: bool,
}

impl Detached {
    /// Fenêtre Windows de cette fenêtre détachée.
    pub fn viewport(&self) -> egui::ViewportId {
        egui::ViewportId::from_hash_of(("wt_tab_window", self.id))
    }
}

use eframe::egui;

/// Taille d'une nouvelle fenêtre.
const NEW_SIZE: [f32; 2] = [1200.0, 800.0];
/// Plus petite taille.
pub const MIN_SIZE: [f32; 2] = [720.0, 480.0];

fn path() -> std::path::PathBuf {
    crate::paths::cache().join("windows.json")
}

/// Fenêtres de la dernière session (identifiants donnés à celles d'une version précédente).
pub fn load() -> Vec<Detached> {
    let mut list: Vec<Detached> =
        std::fs::read_to_string(path()).ok().and_then(|s| serde_json::from_str::<Vec<Detached>>(&s).ok()).unwrap_or_default().into_iter().filter(|d| d.tab.detachable()).collect();
    let mut next = list.iter().map(|d| d.id).max().unwrap_or(0);
    for d in list.iter_mut().filter(|d| d.id == 0) {
        next += 1;
        d.id = next;
    }
    list
}

pub fn save(list: &[Detached]) {
    crate::paths::save_json(&path(), list);
}

/// Nouvelle fenêtre pour `tab`. `at` : point de l'écran où placer le haut de la fenêtre (icône
/// d'onglet relâchée là : la barre de titre arrive sous la souris) ; sinon décalée selon le nombre
/// de fenêtres déjà ouvertes.
pub fn new(tab: Tab, list: &[Detached], at: Option<[f32; 2]>) -> Detached {
    let id = list.iter().map(|d| d.id).max().unwrap_or(0) + 1;
    let (x, y) = match at {
        Some([x, y]) => (x - NEW_SIZE[0] / 2.0, y - 16.0),
        None => {
            let shift = 32.0 * (list.len() % 8) as f32;
            (160.0 + shift, 120.0 + shift)
        }
    };
    Detached { id, tab, rect: [x, y, NEW_SIZE[0], NEW_SIZE[1]], on_top: false }
}
