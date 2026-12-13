// Hide the console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod atlas;
mod settings;

use std::path::PathBuf;
use std::sync::Mutex;

use mantel_core::{Command, EntityBundle, Id, KindDef};
use mantel_store::{Applied, Campaign, CampaignInfo, HistoryEntry, SnapshotInfo};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use settings::{RecentCampaign, Settings};

/// The open campaign, if any. One per app; Mantel opens one campaign at a time.
#[derive(Default)]
pub(crate) struct Open(pub(crate) Mutex<Option<Campaign>>);

/// Errors reach the interface as plain messages.
pub(crate) type Res<T> = Result<T, String>;

pub(crate) fn msg(e: impl std::fmt::Display) -> String {
    e.to_string()
}

pub(crate) fn with<T>(state: &State<Open>, f: impl FnOnce(&mut Campaign) -> Res<T>) -> Res<T> {
    let mut guard = state.0.lock().map_err(msg)?;
    let c = guard
        .as_mut()
        .ok_or_else(|| "No campaign is open.".to_string())?;
    f(c)
}

#[derive(Serialize)]
struct AppInfo {
    version: &'static str,
}

#[tauri::command]
fn app_info() -> AppInfo {
    AppInfo {
        version: mantel_core::VERSION,
    }
}

/// What the interface needs to know about the open campaign.
#[derive(Serialize)]
struct CampaignState {
    info: CampaignInfo,
    undo: Option<String>,
    redo: Option<String>,
}

fn state_of(c: &Campaign) -> Res<CampaignState> {
    Ok(CampaignState {
        info: c.info().map_err(msg)?,
        undo: c.undo_label().map_err(msg)?,
        redo: c.redo_label().map_err(msg)?,
    })
}

/// Sent to every window after the campaign changes.
#[derive(Clone, Serialize)]
struct ChangedEvent {
    label: String,
    changes: mantel_store::Changes,
    undo: Option<String>,
    redo: Option<String>,
}

pub(crate) fn changed(app: &AppHandle, c: &Campaign, applied: &Applied) -> Res<()> {
    let ev = ChangedEvent {
        label: applied.label.clone(),
        changes: applied.changes.clone(),
        undo: c.undo_label().map_err(msg)?,
        redo: c.redo_label().map_err(msg)?,
    };
    app.emit("campaign-changed", ev).map_err(msg)
}

// ---- Settings and recent campaigns ---------------------------------------------

#[tauri::command]
fn settings_get(app: AppHandle) -> Settings {
    Settings::load(&app)
}

#[tauri::command]
fn settings_set(app: AppHandle, settings: Settings) -> Res<()> {
    settings.save(&app).map_err(msg)
}

#[tauri::command]
fn recent_campaigns(app: AppHandle) -> Vec<RecentCampaign> {
    Settings::load(&app).recent_campaigns()
}

#[tauri::command]
fn forget_recent(app: AppHandle, dir: PathBuf) -> Res<()> {
    let mut s = Settings::load(&app);
    s.recent.retain(|r| r.dir != dir);
    s.save(&app).map_err(msg)
}

// ---- Opening and closing -------------------------------------------------------

fn opened(app: &AppHandle, state: &State<Open>, c: Campaign) -> Res<CampaignState> {
    let st = state_of(&c)?;
    let mut s = Settings::load(app);
    s.remember(&st.info);
    s.save(app).map_err(msg)?;
    *state.0.lock().map_err(msg)? = Some(c);
    Ok(st)
}

/// Make a new campaign in a folder called `<name>.mantel` inside `parent`.
#[tauri::command]
fn create_campaign(
    app: AppHandle,
    state: State<Open>,
    parent: PathBuf,
    name: String,
) -> Res<CampaignState> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Enter a name for the campaign.".into());
    }
    let safe: String = name
        .chars()
        .map(|c| {
            if r#"<>:"/\|?*"#.contains(c) || c.is_control() {
                '-'
            } else {
                c
            }
        })
        .collect();
    let dir = parent.join(format!("{}.mantel", safe.trim_end_matches(['.', ' '])));
    close_campaign(state.clone())?;
    let c = Campaign::create(&dir, name).map_err(msg)?;
    opened(&app, &state, c)
}

#[tauri::command]
fn open_campaign(app: AppHandle, state: State<Open>, dir: PathBuf) -> Res<CampaignState> {
    close_campaign(state.clone())?;
    let c = Campaign::open(&dir).map_err(msg)?;
    opened(&app, &state, c)
}

#[tauri::command]
fn close_campaign(state: State<Open>) -> Res<()> {
    state.0.lock().map_err(msg)?.take();
    Ok(())
}

#[tauri::command]
fn campaign_state(state: State<Open>) -> Res<Option<CampaignState>> {
    let guard = state.0.lock().map_err(msg)?;
    guard.as_ref().map(state_of).transpose()
}

// ---- Reading -------------------------------------------------------------------

#[tauri::command]
fn kinds(state: State<Open>) -> Res<Vec<KindDef>> {
    with(&state, |c| Ok(c.kinds().all().cloned().collect()))
}

#[tauri::command]
fn link_types(state: State<Open>) -> Res<Vec<mantel_core::LinkTypeDef>> {
    with(&state, |c| Ok(c.kinds().link_types().cloned().collect()))
}

#[tauri::command]
fn references(state: State<Open>, id: mantel_core::Id) -> Res<Vec<mantel_store::Reference>> {
    with(&state, |c| c.references(id).map_err(msg))
}

#[tauri::command]
fn values_of_kind(state: State<Open>, kind: String) -> Res<Vec<mantel_core::FieldValue>> {
    with(&state, |c| c.values_of_kind(&kind).map_err(msg))
}

/// Export the open campaign as a folder of Markdown files inside `parent`.
#[tauri::command]
fn export_markdown(state: State<Open>, parent: String) -> Res<mantel_io::markdown::Exported> {
    with(&state, |c| {
        let info = c.info().map_err(msg)?;
        let entities = c.entities(None).map_err(msg)?;
        let values = c.all_values().map_err(msg)?;
        let links = c.all_links().map_err(msg)?;
        mantel_io::markdown::export(
            &mantel_io::markdown::Campaign {
                name: &info.name,
                kinds: c.kinds(),
                entities: &entities,
                values: &values,
                links: &links,
                assets_dir: Some(&c.dir().join("assets")),
            },
            std::path::Path::new(&parent),
        )
        .map_err(msg)
    })
}
#[tauri::command]
fn search(
    state: State<Open>,
    text: String,
    kind: Option<String>,
    limit: Option<usize>,
) -> Res<Vec<mantel_store::SearchHit>> {
    with(&state, |c| {
        c.search(&text, kind.as_deref(), limit.unwrap_or(50).min(500))
            .map_err(msg)
    })
}
#[tauri::command]
fn list_entities(state: State<Open>, kind: Option<String>) -> Res<Vec<mantel_core::Entity>> {
    with(&state, |c| c.entities(kind.as_deref()).map_err(msg))
}

#[tauri::command]
fn get_bundle(state: State<Open>, id: Id) -> Res<Option<EntityBundle>> {
    with(&state, |c| c.bundle(id).map_err(msg))
}

#[tauri::command]
fn ancestry(state: State<Open>, id: Id) -> Res<Vec<mantel_core::Entity>> {
    with(&state, |c| c.ancestry(id).map_err(msg))
}

#[tauri::command]
fn history(state: State<Open>, limit: i64) -> Res<Vec<HistoryEntry>> {
    with(&state, |c| c.history(limit).map_err(msg))
}

// ---- Changing ------------------------------------------------------------------

#[tauri::command]
fn execute(
    app: AppHandle,
    state: State<Open>,
    label: String,
    command: Command,
    merge: Option<String>,
) -> Res<Applied> {
    with(&state, |c| {
        let applied = c
            .execute_merging(&label, "gm", command, merge.as_deref())
            .map_err(msg)?;
        changed(&app, c, &applied)?;
        Ok(applied)
    })
}

#[tauri::command]
fn undo(app: AppHandle, state: State<Open>) -> Res<Option<Applied>> {
    with(&state, |c| {
        let applied = c.undo().map_err(msg)?;
        if let Some(a) = &applied {
            changed(&app, c, a)?;
        }
        Ok(applied)
    })
}

#[tauri::command]
fn redo(app: AppHandle, state: State<Open>) -> Res<Option<Applied>> {
    with(&state, |c| {
        let applied = c.redo().map_err(msg)?;
        if let Some(a) = &applied {
            changed(&app, c, a)?;
        }
        Ok(applied)
    })
}

// ---- Snapshots -----------------------------------------------------------------

#[tauri::command]
fn snapshot(state: State<Open>, label: Option<String>) -> Res<SnapshotInfo> {
    with(&state, |c| {
        c.snapshot(label.as_deref().filter(|l| !l.trim().is_empty()), false)
            .map_err(msg)
    })
}

#[tauri::command]
fn snapshots(state: State<Open>) -> Res<Vec<SnapshotInfo>> {
    with(&state, |c| c.snapshots().map_err(msg))
}

#[tauri::command]
fn restore_snapshot(app: AppHandle, state: State<Open>, name: String) -> Res<CampaignState> {
    let mut guard = state.0.lock().map_err(msg)?;
    let c = guard
        .take()
        .ok_or_else(|| "No campaign is open.".to_string())?;
    let dir = c.dir().to_path_buf();
    let restored = match c.restore_snapshot(&name) {
        Ok(r) => r,
        Err(e) => {
            // Put the campaign back open whatever happened.
            *guard = Campaign::open(&dir).ok();
            return Err(msg(e));
        }
    };
    let st = state_of(&restored)?;
    *guard = Some(restored);
    app.emit("campaign-reloaded", ()).map_err(msg)?;
    Ok(st)
}

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Open::default())
        .manage(atlas::TileJobs::default())
        .register_asynchronous_uri_scheme_protocol("mtl", atlas::protocol)
        .setup(|app| {
            // Make sure the settings folder exists.
            if let Ok(dir) = app.path().app_config_dir() {
                let _ = std::fs::create_dir_all(dir);
            }
            Ok(())
        })
        // Pop-out windows belong to the main one: they close with it.
        .on_window_event(|window, event| {
            if window.label() == "main" && matches!(event, tauri::WindowEvent::Destroyed) {
                for (label, w) in window.app_handle().webview_windows() {
                    if label != "main" {
                        let _ = w.close();
                    }
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            app_info,
            settings_get,
            settings_set,
            recent_campaigns,
            forget_recent,
            create_campaign,
            open_campaign,
            close_campaign,
            campaign_state,
            kinds,
            link_types,
            references,
            values_of_kind,
            export_markdown,
            search,
            list_entities,
            get_bundle,
            ancestry,
            history,
            execute,
            undo,
            redo,
            snapshot,
            snapshots,
            restore_snapshot,
            atlas::atlas,
            atlas::assets,
            atlas::import_assets,
            atlas::tile_info,
            atlas::ensure_tiles,
            atlas::import_map,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Mantel");
}
