use std::io::Read;
use serde::{Deserialize, Serialize};

fn default_module_px() -> u32 { 10 }
fn default_quiet_zone() -> u32 { 4 }
fn default_logo_ratio() -> f32 { 0.0 }
fn default_logo_pos()   -> f32 { 0.5 }  // center
fn default_logo_pad()   -> u32 { 4 }

#[derive(Clone, Serialize, Deserialize)]
pub struct StyleProfile {
    pub name: String,
    pub fg: [u8; 3],
    pub bg: [u8; 3],

    #[serde(default = "default_module_px")]
    pub module_px: u32,
    #[serde(default = "default_quiet_zone")]
    pub quiet_zone: u32,

    // ── Logo / image incrustée ──────────────────────────────────────────────
    #[serde(default)]
    pub logo_path: String,
    /// URL source du logo (vide si chargé localement)
    #[serde(default)]
    pub logo_url: String,
    /// Taille relative (0.0 = aucun, max 0.30 recommandé)
    #[serde(default = "default_logo_ratio")]
    pub logo_ratio: f32,
    /// Position horizontale : 0.0 = gauche, 0.5 = centre, 1.0 = droite
    #[serde(default = "default_logo_pos")]
    pub logo_pos_x: f32,
    /// Position verticale   : 0.0 = haut,   0.5 = centre, 1.0 = bas
    #[serde(default = "default_logo_pos")]
    pub logo_pos_y: f32,
    /// Marge blanche autour du logo (px)
    #[serde(default = "default_logo_pad")]
    pub logo_padding: u32,
}

impl Default for StyleProfile {
    fn default() -> Self {
        Self {
            name: "Default".into(),
            fg: [0, 0, 0],
            bg: [255, 255, 255],
            module_px: 10,
            quiet_zone: 4,
            logo_path: String::new(),
            logo_url: String::new(),
            logo_ratio: 0.0,
            logo_pos_x: 0.5,
            logo_pos_y: 0.5,
            logo_padding: 4,
        }
    }
}

impl StyleProfile {
    pub fn named(name: &str) -> Self {
        Self { name: name.into(), ..Default::default() }
    }
    pub fn fg_rgba(&self) -> [u8; 4] { [self.fg[0], self.fg[1], self.fg[2], 255] }
    pub fn bg_rgba(&self) -> [u8; 4] { [self.bg[0], self.bg[1], self.bg[2], 255] }
    pub fn has_logo(&self) -> bool { !self.logo_path.is_empty() && self.logo_ratio > 0.001 }

    /// Télécharge `logo_url` dans le cache et remplit `logo_path`.
    /// Appelé depuis un thread en arrière-plan.
    pub fn download_logo_to_cache(url: &str) -> Result<std::path::PathBuf, String> {
        let resp = ureq::get(url)
            .timeout(std::time::Duration::from_secs(15))
            .call()
            .map_err(|e| e.to_string())?;

        // Déduire l'extension depuis Content-Type ou l'URL
        let ct = resp.header("content-type").unwrap_or("").to_lowercase();
        let ext = if ct.contains("png") { "png" }
            else if ct.contains("jpeg") || ct.contains("jpg") { "jpg" }
            else if ct.contains("webp") { "webp" }
            else if ct.contains("bmp")  { "bmp" }
            else {
                url.rsplit('.').next().unwrap_or("png")
            };

        let mut bytes: Vec<u8> = Vec::new();
        resp.into_reader().read_to_end(&mut bytes).map_err(|e| e.to_string())?;

        // Nom de fichier déterministe basé sur le hash de l'URL
        let hash = url.bytes().fold(0u64, |h, b| h.wrapping_mul(31).wrapping_add(b as u64));
        let cache_dir = crate::workdir::work_dir().join("logo_cache");
        std::fs::create_dir_all(&cache_dir).map_err(|e| e.to_string())?;

        let path = cache_dir.join(format!("{hash:016X}.{ext}"));
        std::fs::write(&path, &bytes).map_err(|e| e.to_string())?;
        Ok(path)
    }
}

// ─── Persistence ─────────────────────────────────────────────────────────────

fn profiles_path() -> std::path::PathBuf {
    crate::workdir::work_dir().join("profiles.json")
}

/// Saved profiles, or the default set named in the user language on first run.
/// Renvoie aussi les copies `.bak-<date>` créées si le fichier est illisible : les profils par
/// défaut ne doivent jamais écraser sans trace les profils de l'utilisateur.
pub fn load_profiles(lang: &crate::lang::Lang) -> (Vec<StyleProfile>, Vec<std::path::PathBuf>) {
    let path = profiles_path();
    let (saved, backups) = read_profiles(&path);
    if !saved.is_empty() {
        return (saved, backups);
    }
    (default_profiles(lang), backups)
}

/// Lit les profils enregistrés, un par un ; copie de sécurité si le fichier est (en partie) illisible.
pub fn read_profiles(path: &std::path::Path) -> (Vec<StyleProfile>, Vec<std::path::PathBuf>) {
    let Ok(data) = std::fs::read_to_string(path) else { return (Vec::new(), Vec::new()) };
    let items = match serde_json::from_str::<Vec<serde_json::Value>>(&data) {
        Ok(v) => v,
        Err(_) => return (Vec::new(), crate::safe_io::backup_unreadable(path).into_iter().collect()),
    };
    let total = items.len();
    let profiles: Vec<StyleProfile> = items.into_iter().filter_map(|v| serde_json::from_value(v).ok()).collect();
    let backups = if profiles.len() < total {
        crate::safe_io::backup_unreadable(path).into_iter().collect()
    } else {
        Vec::new()
    };
    (profiles, backups)
}

fn default_profiles(lang: &crate::lang::Lang) -> Vec<StyleProfile> {
    vec![
        StyleProfile::named(&lang.t("profiles.default_bw")),
        StyleProfile {
            name: lang.t("profiles.default_blue"),
            fg: [20, 40, 120], bg: [240, 245, 255],
            ..Default::default()
        },
        StyleProfile {
            name: lang.t("profiles.default_green"),
            fg: [30, 100, 50], bg: [230, 255, 235],
            ..Default::default()
        },
    ]
}

pub fn save_profiles(profiles: &[StyleProfile]) {
    if let Ok(json) = serde_json::to_string_pretty(profiles) {
        let _ = crate::safe_io::write_atomic(&profiles_path(), json.as_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profils_minimaux_d_anciennes_versions_se_relisent() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("profiles.json");
        // Seuls nom et couleurs : les champs ajoutés ensuite prennent leur valeur par défaut.
        let full = serde_json::to_value(vec![StyleProfile::named("Perso")]).unwrap();
        let mut v = full.clone();
        let o = v[0].as_object_mut().unwrap();
        o.retain(|k, _| k == "name" || k == "fg" || k == "bg");
        std::fs::write(&p, v.to_string()).unwrap();
        let (profiles, backups) = read_profiles(&p);
        assert!(backups.is_empty());
        assert_eq!(profiles.len(), 1);
        assert_eq!(profiles[0].name, "Perso");
    }

    #[test]
    fn profils_illisibles_sont_copies() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("profiles.json");
        std::fs::write(&p, "{pas une liste").unwrap();
        let (profiles, backups) = read_profiles(&p);
        assert!(profiles.is_empty());
        assert_eq!(std::fs::read_to_string(&backups[0]).unwrap(), "{pas une liste");
    }
}
