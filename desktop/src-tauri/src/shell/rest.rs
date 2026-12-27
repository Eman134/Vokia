use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};

use tauri::{AppHandle, Manager, WebviewWindow};

// Gravação de voz e ligação dependem de timers precisos, que o Chromium reduz a 1 Hz numa página oculta.
static REST_HELD: AtomicBool = AtomicBool::new(false);
static RESTING: Mutex<Option<HashSet<String>>> = Mutex::new(None);

pub(crate) fn set_rest_held(app: &AppHandle, held: bool) {
    REST_HELD.store(held, Ordering::SeqCst);
    for window in app.webview_windows().values() {
        sync_webview_rest(window);
    }
}

/// Descansa o WebView de uma janela que ninguém vê: para de desenhar e devolve memória. Os scripts seguem rodando e os
/// eventos dos agentes continuam chegando. O WebView2 não percebe sozinho que a janela foi minimizada ou escondida.
pub(super) fn sync_webview_rest(window: &WebviewWindow) {
    let unseen = window.is_minimized().unwrap_or(false) || !window.is_visible().unwrap_or(true);
    let resting = unseen && !REST_HELD.load(Ordering::SeqCst);
    // Redimensionar dispara dezenas de avisos por segundo: só a mudança chega ao WebView.
    let changed = {
        let mut guard = RESTING.lock().unwrap_or_else(PoisonError::into_inner);
        let known = guard.get_or_insert_with(HashSet::new);
        if resting { known.insert(window.label().to_string()) } else { known.remove(window.label()) }
    };
    if changed {
        apply(window, resting);
    }
}

pub(super) fn forget_window(label: &str) {
    if let Some(known) = RESTING.lock().unwrap_or_else(PoisonError::into_inner).as_mut() {
        known.remove(label);
    }
}

#[cfg(windows)]
fn apply(window: &WebviewWindow, resting: bool) {
    let applied = window.with_webview(move |webview| {
        if let Err(error) = set_resting(&webview.controller(), resting) {
            crate::diagnostics::log_warn!("[shell] WebView2 recusou o descanso ({resting}): {error}");
        }
    });
    super::window::report_window_error(applied);
}

// O WebKit do macOS e do Linux já acompanha a visibilidade da janela.
#[cfg(not(windows))]
fn apply(_window: &WebviewWindow, _resting: bool) {}

#[cfg(windows)]
fn set_resting(
    controller: &webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Controller,
    resting: bool,
) -> windows_core::Result<()> {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        ICoreWebView2_19, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
    };
    use windows_core::Interface;

    let level = if resting {
        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
    } else {
        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
    };
    // SAFETY: `with_webview` roda na thread da interface, dona destes objetos COM.
    unsafe {
        controller.SetIsVisible(!resting)?;
        // Runtime antigo não tem a interface 19: parar de desenhar já valeu.
        if let Ok(webview) = controller.CoreWebView2()?.cast::<ICoreWebView2_19>() {
            webview.SetMemoryUsageTargetLevel(level)?;
        }
    }
    Ok(())
}
