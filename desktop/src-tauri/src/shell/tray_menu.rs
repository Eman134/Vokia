use tauri::menu::{CheckMenuItemBuilder, Menu, MenuItemBuilder, PredefinedMenuItem, Submenu, SubmenuBuilder};
use tauri::{AppHandle, Manager, Wry};

use super::tray_action::{
    TrayAction, PAGE_BACKLOG, PAGE_CONVERSATIONS, PAGE_INBOX, PAGE_SETTINGS, PAGE_TERMINALS, PAGE_WORK,
};
use crate::awake::{AwakeConfig, AWAKE_PRESET_MINUTES};
use crate::commands::work_hub::global_active_threads;
use crate::db::{Db, DbState};
use crate::i18n::{self, Locale};
use crate::state::AppState;

const RECENT_THREADS_LIMIT: usize = 8;
const LABEL_MAX_CHARS: usize = 48;
const PAGES: [(&str, &str); 5] = [
    (PAGE_CONVERSATIONS, "shell.trayPageConversations"),
    (PAGE_WORK, "shell.trayPageWork"),
    (PAGE_BACKLOG, "shell.trayPageBacklog"),
    (PAGE_TERMINALS, "shell.trayPageTerminals"),
    (PAGE_SETTINGS, "shell.trayPageSettings"),
];

struct MenuContext<'a> {
    app: &'a AppHandle,
    locale: Locale,
}

struct PendingEntry {
    label: String,
    action: TrayAction,
}

pub(super) fn build_tray_menu(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let context = MenuContext { app, locale: i18n::locale_from_app(app) };
    let db_state = app.try_state::<DbState>();
    let db = db_state.as_ref().and_then(|state| state.require().ok());

    let menu = Menu::new(app)?;
    menu.append(&context.item("shell.trayOpen", &TrayAction::Open)?)?;
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    menu.append(&context.pages()?)?;
    if let Some(db) = db {
        menu.append(&context.projects(db)?)?;
        menu.append(&context.recent_threads(db)?)?;
    }
    menu.append(&context.pending()?)?;
    menu.append(&context.awake(db)?)?;
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    menu.append(&context.item("shell.trayQuit", &TrayAction::Quit)?)?;
    Ok(menu)
}

impl MenuContext<'_> {
    fn text(&self, key: &str) -> String {
        i18n::text(self.locale, key).to_string()
    }

    fn item(&self, key: &str, action: &TrayAction) -> tauri::Result<tauri::menu::MenuItem<Wry>> {
        MenuItemBuilder::with_id(action.menu_id(), self.text(key)).build(self.app)
    }

    /// Submenu de textos vindos do usuário; sem entradas, mostra o aviso de lista vazia desabilitado.
    fn dynamic_submenu(
        &self,
        title: String,
        empty_key: &str,
        entries: impl IntoIterator<Item = (String, TrayAction)>,
    ) -> tauri::Result<Submenu<Wry>> {
        let submenu = SubmenuBuilder::new(self.app, title).build()?;
        let mut empty = true;
        for (label, action) in entries {
            empty = false;
            let item = MenuItemBuilder::with_id(action.menu_id(), menu_label(&label)).build(self.app)?;
            submenu.append(&item)?;
        }
        if empty {
            let item = MenuItemBuilder::new(self.text(empty_key)).enabled(false).build(self.app)?;
            submenu.append(&item)?;
        }
        Ok(submenu)
    }

    fn pages(&self) -> tauri::Result<Submenu<Wry>> {
        let submenu = SubmenuBuilder::new(self.app, self.text("shell.trayPages")).build()?;
        for (page, key) in PAGES {
            submenu.append(&self.item(key, &TrayAction::page(page))?)?;
        }
        Ok(submenu)
    }

    fn projects(&self, db: &Db) -> tauri::Result<Submenu<Wry>> {
        let projects = db.list_projects().unwrap_or_default();
        let entries = projects
            .into_iter()
            .map(|project| (project.name, TrayAction::Project { project_id: project.id }));
        self.dynamic_submenu(self.text("shell.trayProjects"), "shell.trayNoProjects", entries)
    }

    fn recent_threads(&self, db: &Db) -> tauri::Result<Submenu<Wry>> {
        let entries = global_active_threads(db, None)
            .unwrap_or_default()
            .into_iter()
            .filter(|thread| thread.message_count > 0)
            .take(RECENT_THREADS_LIMIT)
            .map(|thread| {
                let label = format!("{} · {}", thread.project_name, thread.title);
                let action = TrayAction::Thread { project_id: thread.project_id, item_id: thread.item_id };
                (label, action)
            });
        self.dynamic_submenu(self.text("shell.trayThreads"), "shell.trayNoThreads", entries)
    }

    fn pending(&self) -> tauri::Result<Submenu<Wry>> {
        let mut entries = Vec::new();
        let mut total = 0;
        if let Some(state) = self.app.try_state::<AppState>() {
            entries = pending_decisions(&state);
            total = entries.len();
            let permissions = state.permissions.pending_count();
            if permissions > 0 {
                total += permissions;
                entries.push(PendingEntry {
                    label: i18n::format(self.locale, "shell.trayPermissions", &[("count", &permissions.to_string())]),
                    action: TrayAction::page(PAGE_INBOX),
                });
            }
        }
        let title = i18n::format(self.locale, "shell.trayPending", &[("count", &total.to_string())]);
        let entries = entries.into_iter().map(|entry| (entry.label, entry.action));
        self.dynamic_submenu(title, "shell.trayNoPending", entries)
    }

    fn awake(&self, db: Option<&Db>) -> tauri::Result<Submenu<Wry>> {
        let current = db.map(AwakeConfig::load).unwrap_or_default();
        let submenu = SubmenuBuilder::new(self.app, self.text("shell.trayAwake")).build()?;
        for (mode, key) in [
            ("off", "shell.trayAwakeOff"),
            ("tasks", "shell.trayAwakeTasks"),
            ("full", "shell.trayAwakeFull"),
        ] {
            let checked = current.mode == mode;
            submenu.append(&self.check(self.text(key), &TrayAction::awake(mode, None), checked)?)?;
        }
        submenu.append(&PredefinedMenuItem::separator(self.app)?)?;
        for minutes in AWAKE_PRESET_MINUTES {
            let label = i18n::format(self.locale, "shell.trayAwakeTimed", &[("minutes", &minutes.to_string())]);
            let checked = current.mode == "timed" && current.timed_minutes == Some(minutes);
            submenu.append(&self.check(label, &TrayAction::awake("timed", Some(minutes)), checked)?)?;
        }
        Ok(submenu)
    }

    fn check(
        &self,
        label: String,
        action: &TrayAction,
        checked: bool,
    ) -> tauri::Result<tauri::menu::CheckMenuItem<Wry>> {
        CheckMenuItemBuilder::with_id(action.menu_id(), label)
            .checked(checked)
            .build(self.app)
    }
}

fn pending_decisions(state: &AppState) -> Vec<PendingEntry> {
    let Ok(decisions) = state.decisions.lock() else {
        return Vec::new();
    };
    let mut ids: Vec<_> = decisions.keys().copied().collect();
    ids.sort_unstable();
    ids.iter()
        .filter_map(|id| decisions.get(id))
        .map(|decision| PendingEntry {
            label: decision.title.clone(),
            action: match &decision.item_id {
                Some(item_id) => TrayAction::Thread { project_id: decision.project_id, item_id: item_id.clone() },
                None => TrayAction::page(PAGE_INBOX),
            },
        })
        .collect()
}

/// `&` marca atalho de teclado em menus nativos, então precisa ser duplicado para aparecer.
fn menu_label(text: &str) -> String {
    let mut label: String = text.chars().take(LABEL_MAX_CHARS).collect();
    if text.chars().count() > LABEL_MAX_CHARS {
        label.push('…');
    }
    label.replace('&', "&&")
}
