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
