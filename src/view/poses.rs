use std::time::Duration;

use rustyfy_theme::Theme;
use slint::{ComponentHandle, Global, Image, LogicalSize, PhysicalSize, Timer};

use super::View;
use crate::ui::{AppWindow, Session};

const GLOW: &str = r#"{"name":"Lueur","author":"Rustyfy","backdrop":{"source":"cover","blur":90,"saturation":130,"dim":48}}"#;
const MINI: LogicalSize = LogicalSize {
    width: 400.0,
    height: 112.0,
};
const PATIENCE: Duration = Duration::from_millis(40);

#[derive(Default)]
pub struct Pose {
    filled: bool,
    former: Option<PhysicalSize>,
}

impl View {
    pub(super) fn toggle_immersive(&mut self) {
        let session = Session::get(&self.window);
        if session.get_mini() {
            return;
        }
        let entering = !session.get_immersive();
        if entering {
            self.pose.filled = session.get_fullscreen();
        }
        let filled = entering || self.pose.filled;
        self.window.window().set_fullscreen(filled);
        session.set_fullscreen(filled);
        session.set_immersive(entering);
        if entering {
            self.light_room();
        } else {
            session.set_glow(Image::default());
        }
        self.sing_along();
    }

    pub(super) fn light_room(&self) {
        let session = Session::get(&self.window);
        if !session.get_immersive() {
            return;
        }
        if let (Ok(theme), Some(frame)) = (Theme::parse(GLOW), self.frame()) {
            session.set_glow(self.stage.glow(&theme, frame));
        }
    }

    pub(super) fn toggle_mini(&mut self) {
        let window = self.window.clone_strong();
        let session = Session::get(&window);
        if session.get_immersive() {
            self.toggle_immersive();
        }
        let entering = !session.get_mini();
        if entering {
            if session.get_fullscreen() {
                window.window().set_fullscreen(false);
                session.set_fullscreen(false);
            }
            if window.window().is_maximized() {
                window.window().set_maximized(false);
                session.set_maximized(false);
            }
            self.pose.former = Some(window.window().size());
            session.set_mini(true);
            resize(&window, |window| window.window().set_size(MINI));
        } else {
            session.set_mini(false);
            if let Some(size) = self.pose.former.take() {
                resize(&window, move |window| window.window().set_size(size));
            }
        }
    }
}

fn resize(window: &AppWindow, action: impl FnOnce(&AppWindow) + 'static) {
    let weak = window.as_weak();
    Timer::single_shot(PATIENCE, move || {
        if let Some(window) = weak.upgrade() {
            action(&window);
        }
    });
}
