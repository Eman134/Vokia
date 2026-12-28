mod attention;
#[cfg(target_os = "linux")]
mod microphone;
mod rest;
mod tray;
mod tray_action;
mod tray_menu;
mod window;

pub(crate) use attention::{flash_new_reply, sync_user_attention};
#[cfg(target_os = "linux")]
pub(crate) use microphone::allow_microphone;
pub(crate) use rest::set_rest_held;
pub(crate) use tray::setup_tray;
#[cfg(target_os = "macos")]
pub(crate) use window::show_main_window;
pub(crate) use window::{handle_main_window_event, handle_second_instance, hide_main_window, quit_app};
