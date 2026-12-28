// O WebKitGTK vem com a captura de mídia desligada e nega todo pedido sem tratador.

use tauri::{AppHandle, Manager};
use webkit2gtk::glib::prelude::{Cast, ObjectExt};
use webkit2gtk::{
    DeviceInfoPermissionRequest, PermissionRequest, PermissionRequestExt, SettingsExt,
    UserMediaPermissionRequest, UserMediaPermissionRequestExt, WebViewExt,
};

use super::window::{report_window_error, MAIN_WINDOW_LABEL};

pub(crate) fn allow_microphone(app: &AppHandle) {
    let Some(window) = app.get_webview_window(MAIN_WINDOW_LABEL) else {
        return;
    };
    let applied = window.with_webview(|webview| {
        let view = webview.inner();
        if let Some(settings) = WebViewExt::settings(&view) {
            settings.set_enable_media_stream(true);
        }
        view.connect_permission_request(|_, request| allow_audio_request(request));
    });
    report_window_error(applied);
}

// Libera o microfone e a lista de dispositivos; o resto (câmera inclusive) segue a recusa padrão.
fn allow_audio_request(request: &PermissionRequest) -> bool {
    let audio_only = request
        .downcast_ref::<UserMediaPermissionRequest>()
        .is_some_and(|media| media.is_for_audio_device() && !media.is_for_video_device());
    if audio_only || request.is::<DeviceInfoPermissionRequest>() {
        request.allow();
        return true;
    }
    false
}
