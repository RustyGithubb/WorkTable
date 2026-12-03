//! Identifiants d'état d'interface propres à la fenêtre en cours de dessin.
//!
//! Un onglet peut être ouvert dans plusieurs fenêtres (voir `detach.rs`) : chaque fenêtre doit
//! garder son propre état d'interface (sections repliées, sélection liquide, tailles, saisies en
//! cours…). Les onglets et les widgets communs rangent donc cet état sous [`id`], jamais sous un
//! `egui::Id::unique` fixe : dans la fenêtre principale, `id` donne exactement le même identifiant
//! qu'avant ; dans une fenêtre détachée, il y ajoute le numéro de la fenêtre.

use std::sync::atomic::{AtomicU64, Ordering};

use eframe::egui;

/// Fenêtre en cours de dessin : 0 = fenêtre principale, sinon numéro de la fenêtre détachée.
static WINDOW: AtomicU64 = AtomicU64::new(0);

/// Identifiant d'état d'interface, propre à la fenêtre en cours de dessin.
pub fn id(source: impl std::hash::Hash + std::fmt::Debug) -> egui::Id {
    match WINDOW.load(Ordering::Relaxed) {
        0 => egui::Id::unique(source),
        w => egui::Id::unique((source, "wt_window", w)),
    }
}

/// Dessine `f` comme dans la fenêtre détachée `window` (ses identifiants d'interface lui sont
/// propres), puis revient à la fenêtre principale.
pub fn within<R>(window: u64, f: impl FnOnce() -> R) -> R {
    let before = WINDOW.swap(window, Ordering::Relaxed);
    let r = f();
    WINDOW.store(before, Ordering::Relaxed);
    r
}
