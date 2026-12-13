//! App settings and the recent-campaigns list, kept in the app's config folder
//! (not in any campaign).

use std::path::PathBuf;

use mantel_store::CampaignInfo;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

const FILE: &str = "settings.json";
const RECENT_MAX: usize = 12;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// `dark`, `light` or `parchment`.
    pub theme: String,
    /// Interface scale, 0.8–1.5.
    pub ui_scale: f64,
    /// Where the last campaign was created, offered next time.
    pub last_parent: Option<PathBuf>,
    pub recent: Vec<Recent>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            theme: "dark".into(),
            ui_scale: 1.0,
            last_parent: None,
            recent: vec![],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Recent {
    pub dir: PathBuf,
    pub name: String,
    pub opened: i64,
}

/// A recent campaign as the start screen shows it.
#[derive(Debug, Clone, Serialize)]
pub struct RecentCampaign {
    pub dir: PathBuf,
    pub name: String,
    pub opened: i64,
    /// False if the folder has gone (moved or deleted).
    pub exists: bool,
}

fn path(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_config_dir().ok().map(|d| d.join(FILE))
}

impl Settings {
    pub fn load(app: &AppHandle) -> Settings {
        path(app)
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, app: &AppHandle) -> std::io::Result<()> {
        let p = path(app).ok_or_else(|| std::io::Error::other("no settings folder"))?;
        if let Some(dir) = p.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let mut clean = self.clone();
        clean.ui_scale = clean.ui_scale.clamp(0.8, 1.5);
        std::fs::write(p, serde_json::to_vec_pretty(&clean).expect("serialisable"))
    }

    pub fn remember(&mut self, info: &CampaignInfo) {
        self.recent.retain(|r| r.dir != info.dir);
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as i64);
        self.recent.insert(
            0,
            Recent {
                dir: info.dir.clone(),
                name: info.name.clone(),
                opened: now,
            },
        );
        self.recent.truncate(RECENT_MAX);
        if let Some(parent) = info.dir.parent() {
            self.last_parent = Some(parent.to_path_buf());
        }
    }

    pub fn recent_campaigns(&self) -> Vec<RecentCampaign> {
        self.recent
            .iter()
            .map(|r| RecentCampaign {
                dir: r.dir.clone(),
                name: r.name.clone(),
                opened: r.opened,
                exists: r.dir.join(mantel_store::DB_FILE).is_file(),
            })
            .collect()
    }
}
