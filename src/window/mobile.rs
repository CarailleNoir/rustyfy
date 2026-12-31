use slint::Global;

use crate::ui::{AppWindow, Session};

pub fn connect(window: &AppWindow) {
    Session::get(window).set_windowed(false);
}

pub fn when_native(_: &AppWindow, _: impl FnOnce(isize) + 'static) {}
