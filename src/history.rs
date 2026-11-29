//! Bibliothèque — configurations QR sauvegardées, rechargeables et modifiables.

use serde::{Deserialize, Serialize};
use crate::card::CardConfig;
use crate::qr::types::QrForm;

// ─── Template state ───────────────────────────────────────────────────────────

#[derive(Clone, Serialize, Deserialize, Default)]
pub struct SavedField {
    pub var:     String,
    pub value:   String,
    #[serde(default = "bool_true")]
    pub visible: bool,
}
fn bool_true() -> bool { true }

#[derive(Clone, Serialize, Deserialize)]
pub struct SavedColor {
    pub var:   String,
    pub value: [u8; 3],
}

/// État complet du concepteur de cartes, persisté avec chaque entrée de bibliothèque.
#[derive(Clone, Serialize, Deserialize, Default)]
pub struct SavedTemplateState {
    /// Identifiant du thème intégré ("classic", "dark", …) ou `None`
    pub builtin_id: Option<String>,
    /// Contenu SVG si thème personnalisé ou distant (non-intégré)
    pub custom_svg: Option<String>,
    /// Valeurs des champs texte {{F0}}…{{F4}}
    pub fields: Vec<SavedField>,
    /// Valeurs des couleurs {{C0}}…{{C4}}
    pub colors: Vec<SavedColor>,
    /// Configuration de la carte (gabarit, couleurs, champs de texte)
    pub card: Option<CardConfig>,
}

// ─── Library entry ────────────────────────────────────────────────────────────

#[derive(Clone, Serialize, Deserialize)]
pub struct LibraryEntry {
    pub id:   u64,
    pub name: String,
    pub date: String,   // "YYYY-MM-DD HH:MM"
    pub form: QrForm,
    #[serde(default)]
    pub template: SavedTemplateState,
}

// ─── Persistence ─────────────────────────────────────────────────────────────

fn library_path() -> std::path::PathBuf {
    crate::workdir::work_dir().join("library.json")
}

fn now_string() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let min  = (secs / 60) % 60;
    let hour = (secs / 3600) % 24;
    let days = secs / 86400;
    let (y, mo, d) = days_to_ymd(days);
    format!("{y:04}-{mo:02}-{d:02}  {hour:02}:{min:02}")
}

fn days_to_ymd(mut d: u64) -> (u64, u64, u64) {
    let mut y = 1970u64;
    loop {
        let dy = if is_leap(y) { 366 } else { 365 };
        if d < dy { break; }
        d -= dy; y += 1;
    }
    let months = if is_leap(y) {
        [31u64,29,31,30,31,30,31,31,30,31,30,31]
    } else {
        [31u64,28,31,30,31,30,31,31,30,31,30,31]
    };
    let mut mo = 1u64;
    for &dm in &months {
        if d < dm { break; }
        d -= dm; mo += 1;
    }
    (y, mo, d + 1)
}

fn is_leap(y: u64) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

fn next_id(entries: &[LibraryEntry]) -> u64 {
    entries.iter().map(|e| e.id).max().unwrap_or(0) + 1
}

/// Charge la bibliothèque ; renvoie aussi les copies `.bak-<date>` créées si le fichier
/// (ou une entrée) est illisible, pour prévenir l'utilisateur.
pub fn load_library() -> (Vec<LibraryEntry>, Vec<std::path::PathBuf>) {
    read_library(&library_path())
}

/// Lit la bibliothèque entrée par entrée : une entrée invalide n'enlève pas les autres, et le
/// fichier d'origine est copié avant qu'une sauvegarde ne le remplace.
pub fn read_library(path: &std::path::Path) -> (Vec<LibraryEntry>, Vec<std::path::PathBuf>) {
    let Ok(text) = std::fs::read_to_string(path) else { return (Vec::new(), Vec::new()) };
    let items = match serde_json::from_str::<Vec<serde_json::Value>>(&text) {
        Ok(v) => v,
        Err(_) => return (Vec::new(), crate::safe_io::backup_unreadable(path).into_iter().collect()),
    };
    let total = items.len();
    let entries: Vec<LibraryEntry> = items
        .into_iter()
        .filter_map(|v| serde_json::from_value(v).ok())
        .collect();
    let backups = if entries.len() < total {
        crate::safe_io::backup_unreadable(path).into_iter().collect()
    } else {
        Vec::new()
    };
    (entries, backups)
}

pub fn save_library(entries: &[LibraryEntry]) {
    if let Ok(json) = serde_json::to_string_pretty(entries) {
        let _ = crate::safe_io::write_atomic(&library_path(), json.as_bytes());
    }
}

pub fn add_entry(
    entries:  &mut Vec<LibraryEntry>,
    name:     String,
    form:     QrForm,
    template: SavedTemplateState,
) {
    entries.insert(0, LibraryEntry {
        id: next_id(entries),
        name,
        date: now_string(),
        form,
        template,
    });
    save_library(entries);
}

pub fn remove_entry(entries: &mut Vec<LibraryEntry>, id: u64) {
    entries.retain(|e| e.id != id);
    save_library(entries);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bibliotheque_d_une_version_precedente_se_relit() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("library.json");
        // Entrée sans le champ `template` (ajouté plus tard) : défaut attendu.
        let e = LibraryEntry { id: 7, name: "Mon QR".into(), date: "2024-01-01  10:00".into(),
            form: QrForm::default(), template: SavedTemplateState::default() };
        let mut v = serde_json::to_value(vec![e]).unwrap();
        v[0].as_object_mut().unwrap().remove("template");
        std::fs::write(&p, serde_json::to_string_pretty(&v).unwrap()).unwrap();
        let (entries, backups) = read_library(&p);
        assert!(backups.is_empty());
        assert_eq!(entries.len(), 1);
        assert_eq!((entries[0].id, entries[0].name.as_str()), (7, "Mon QR"));
    }

    #[test]
    fn bibliotheque_illisible_est_copiee_avant_ecrasement() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("library.json");
        std::fs::write(&p, "[{ corrompu").unwrap();
        let (entries, backups) = read_library(&p);
        assert!(entries.is_empty());
        assert_eq!(backups.len(), 1);
        assert_eq!(std::fs::read_to_string(&backups[0]).unwrap(), "[{ corrompu");
    }

    #[test]
    fn une_entree_invalide_n_enleve_pas_les_autres() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("library.json");
        let ok = serde_json::to_value(LibraryEntry { id: 1, name: "A".into(), date: String::new(),
            form: QrForm::default(), template: SavedTemplateState::default() }).unwrap();
        let v = serde_json::json!([ok, {"id": "pas un nombre"}]);
        std::fs::write(&p, v.to_string()).unwrap();
        let (entries, backups) = read_library(&p);
        assert_eq!(entries.len(), 1);
        assert_eq!(backups.len(), 1);
    }
}
