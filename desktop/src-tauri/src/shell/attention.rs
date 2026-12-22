use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

use tauri::image::Image;
use tauri::{AppHandle, Manager, UserAttentionType, Window};

use crate::state::AppState;

use super::tray::MAIN_TRAY_ID;
use super::window::MAIN_WINDOW_LABEL;

const OVERLAY_ICON_SIZE: u32 = 16;
const DOT_COLOR: [u8; 4] = [239, 68, 68, 255];
const BORDER_COLOR: [u8; 4] = [255, 255, 255, 235];

static ATTENTION_ACTIVE: AtomicBool = AtomicBool::new(false);
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
static OVERLAY_DOT_ICON: OnceLock<Image<'static>> = OnceLock::new();
static TRAY_BADGED_ICON: OnceLock<Option<Image<'static>>> = OnceLock::new();

fn needs_user_action(app: &AppHandle) -> bool {
    let Some(state) = app.try_state::<AppState>() else {
        return false;
    };
    let has_decisions = state
        .decisions
        .lock()
        .is_ok_and(|decisions| !decisions.is_empty());
    has_decisions || state.permissions.pending_count() > 0
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn overlay_dot_icon() -> &'static Image<'static> {
    OVERLAY_DOT_ICON.get_or_init(build_taskbar_dot_icon)
}

fn tray_badged_icon(app: &AppHandle) -> Option<&'static Image<'static>> {
    TRAY_BADGED_ICON
        .get_or_init(|| {
            app.default_window_icon()
                .map(|base| build_tray_badged_icon(base))
        })
        .as_ref()
}

/// Sincroniza a bolinha vermelha nos ícones da barra de tarefas e da bandeja,
/// além de piscar a janela quando uma nova ação do usuário é necessária fora de foco.
pub(crate) fn sync_user_attention(app: &AppHandle, flash_if_unfocused: bool) {
    let active = needs_user_action(app);
    let changed = ATTENTION_ACTIVE.swap(active, Ordering::SeqCst) != active;

    if changed {
        apply_tray_badge(app, active);
        apply_window_overlay(app, active);
    }

    if let Some(window) = app.get_webview_window(MAIN_WINDOW_LABEL) {
        if active && flash_if_unfocused {
            let visible = window.is_visible().unwrap_or(false);
            let focused = window.is_focused().unwrap_or(false);
            if visible && !focused {
                let _ = window.request_user_attention(Some(UserAttentionType::Critical));
            }
        } else if !active {
            let _ = window.request_user_attention(None);
        }
    }
}

/// Reaplica o overlay na barra de tarefas quando a janela volta da bandeja.
pub(crate) fn refresh_window_attention_visuals(app: &AppHandle) {
    let active = needs_user_action(app);
    ATTENTION_ACTIVE.store(active, Ordering::SeqCst);
    apply_tray_badge(app, active);
    apply_window_overlay(app, active);
}

pub(super) fn refresh_tray_badge(app: &AppHandle) {
    apply_tray_badge(app, needs_user_action(app));
}

pub(crate) fn clear_window_flash(window: &Window) {
    let _ = window.request_user_attention(None);
}

fn apply_tray_badge(app: &AppHandle, active: bool) {
    let Some(tray) = app.tray_by_id(MAIN_TRAY_ID) else {
        return;
    };
    let icon = if active {
        tray_badged_icon(app).cloned()
    } else {
        app.default_window_icon().cloned()
    };
    if let Some(icon) = icon {
        let _ = tray.set_icon(Some(icon));
    }
}

#[cfg(target_os = "windows")]
fn apply_window_overlay(app: &AppHandle, active: bool) {
    let Some(window) = app.get_webview_window(MAIN_WINDOW_LABEL) else {
        return;
    };
    let overlay = if active {
        Some(overlay_dot_icon().clone())
    } else {
        None
    };
    let _ = window.set_overlay_icon(overlay);
}

#[cfg(target_os = "macos")]
fn apply_window_overlay(app: &AppHandle, active: bool) {
    let Some(window) = app.get_webview_window(MAIN_WINDOW_LABEL) else {
        return;
    };
    let label = if active { Some("•".to_string()) } else { None };
    let _ = window.set_badge_label(label);
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
fn apply_window_overlay(_app: &AppHandle, _active: bool) {}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn build_taskbar_dot_icon() -> Image<'static> {
    let size = OVERLAY_ICON_SIZE;
    let mut rgba = vec![0u8; (size * size * 4) as usize];
    let center = (size as f32 - 1.0) / 2.0;
    let outer_radius = size as f32 * 0.44;
    let inner_radius = size as f32 * 0.34;
    draw_bordered_dot(&mut rgba, size, size, center, center, inner_radius, outer_radius);
    Image::new_owned(rgba, size, size)
}

fn build_tray_badged_icon(base: &Image<'_>) -> Image<'static> {
    let width = base.width();
    let height = base.height();
    let mut rgba = base.rgba().to_vec();
    let min_dim = width.min(height) as f32;
    let cx = width as f32 * 0.72;
    let cy = height as f32 * 0.72;
    let outer_radius = (min_dim * 0.27).max(4.0);
    let inner_radius = (min_dim * 0.21).max(3.0);
    draw_bordered_dot(&mut rgba, width, height, cx, cy, inner_radius, outer_radius);
    Image::new_owned(rgba, width, height)
}

fn draw_bordered_dot(
    rgba: &mut [u8],
    width: u32,
    height: u32,
    cx: f32,
    cy: f32,
    inner_radius: f32,
    outer_radius: f32,
) {
    for y in 0..height {
        for x in 0..width {
            let dx = x as f32 - cx;
            let dy = y as f32 - cy;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist > outer_radius + 0.75 {
                continue;
            }
            let idx = ((y * width + x) * 4) as usize;
            let border_cov = clamp01(outer_radius + 0.5 - dist);
            let dot_cov = clamp01(inner_radius + 0.5 - dist);

            if border_cov > 0.0 {
                blend_pixel(&mut rgba[idx..idx + 4], BORDER_COLOR, border_cov);
            }
            if dot_cov > 0.0 {
                blend_pixel(&mut rgba[idx..idx + 4], DOT_COLOR, dot_cov);
            }
        }
    }
}

fn clamp01(value: f32) -> f32 {
    value.clamp(0.0, 1.0)
}

fn blend_pixel(dst: &mut [u8], src: [u8; 4], coverage: f32) {
    let src_a = (src[3] as f32 / 255.0) * coverage;
    let dst_a = dst[3] as f32 / 255.0;
    let out_a = src_a + dst_a * (1.0 - src_a);
    if out_a <= 0.0 {
        return;
    }
    for channel in 0..3 {
        let s = src[channel] as f32;
        let d = dst[channel] as f32;
        let out = (s * src_a + d * dst_a * (1.0 - src_a)) / out_a;
        dst[channel] = out.round().clamp(0.0, 255.0) as u8;
    }
    dst[3] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
}

#[cfg(test)]
mod tests {
    use super::{build_taskbar_dot_icon, build_tray_badged_icon, OVERLAY_ICON_SIZE};
    use tauri::image::Image;

    #[test]
    fn gera_overlay_com_pixel_vermelho_no_centro() {
        let icon = build_taskbar_dot_icon();
        assert_eq!(icon.width(), OVERLAY_ICON_SIZE);
        assert_eq!(icon.height(), OVERLAY_ICON_SIZE);
        let center = ((OVERLAY_ICON_SIZE / 2 * OVERLAY_ICON_SIZE + OVERLAY_ICON_SIZE / 2) * 4) as usize;
        let rgba = icon.rgba();
        assert!(rgba[center] > 200);
        assert!(rgba[center + 1] < 100);
        assert!(rgba[center + 3] > 200);
    }

    #[test]
    fn gera_tray_badged_sem_alterar_dimensoes() {
        let base = Image::new_owned(vec![0u8; 32 * 32 * 4], 32, 32);
        let badged = build_tray_badged_icon(&base);
        assert_eq!(badged.width(), 32);
        assert_eq!(badged.height(), 32);
        let idx = ((23 * 32 + 23) * 4) as usize;
        assert!(badged.rgba()[idx] > 200);
        assert!(badged.rgba()[idx + 3] > 200);
    }
}
