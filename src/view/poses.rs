use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use rustyfy_scene::Frame;
use rustyfy_theme::Theme;
use slint::{ComponentHandle, Global, Image, LogicalSize, PhysicalPosition, PhysicalSize, Timer};

use super::View;
use crate::ui::{AppWindow, Session};

const GLOW: &str = r#"{"name":"Lueur","author":"Rustyfy","backdrop":{"source":"cover","blur":90,"saturation":130,"dim":48}}"#;
const MINI: LogicalSize = LogicalSize {
    width: 400.0,
    height: 116.0,
};
const COARSE: u32 = 4;
const COARSENESS: f32 = 4.0;
const PATIENCE: Duration = Duration::from_millis(40);

#[derive(Clone, Copy)]
struct Stand {
    size: PhysicalSize,
    corner: PhysicalPosition,
}

#[derive(Default)]
pub struct Pose {
    spread: bool,
    former: Rc<Cell<Option<Stand>>>,
    corner: Option<PhysicalPosition>,
    lit: Option<(String, PhysicalSize)>,
}

impl View {
    pub(super) fn toggle_immersive(&mut self) {
        let session = Session::get(&self.window);
        if session.get_mini() {
            return;
        }
        let entering = !session.get_immersive();
        self.window.window().set_fullscreen(entering);
        session.set_fullscreen(entering);
        session.set_immersive(entering);
        if entering {
            self.light_room();
        } else {
            session.set_glow(Image::default());
            self.pose.lit = None;
        }
        self.sing_along();
    }

    pub(super) fn light_room(&mut self) {
        let session = Session::get(&self.window);
        if !session.get_immersive() {
            return;
        }
        let cover = self.painted.clone().unwrap_or_default();
        let lit = Some((cover, self.window.window().size()));
        if lit == self.pose.lit {
            return;
        }
        if let (Ok(theme), Some(frame)) = (Theme::parse(GLOW), self.frame()) {
            let small = Frame {
                width: (frame.width / COARSE).max(1),
                height: (frame.height / COARSE).max(1),
                scale: frame.scale / COARSENESS,
            };
            session.set_glow(self.stage.glow(&theme, small));
            self.pose.lit = lit;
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
            self.pose.spread = window.window().is_maximized();
            if self.pose.spread {
                window.window().set_maximized(false);
                session.set_maximized(false);
            }
            session.set_mini(true);
            let former = Rc::clone(&self.pose.former);
            let corner = self.pose.corner;
            resize(&window, move |window| {
                let window = window.window();
                former.set(Some(Stand {
                    size: window.size(),
                    corner: window.position(),
                }));
                window.set_size(MINI);
                if let Some(corner) = corner {
                    window.set_position(corner);
                }
            });
        } else {
            session.set_mini(false);
            self.redraw_soon();
            self.pose.corner = Some(window.window().position());
            if let Some(former) = self.pose.former.take() {
                let spread = std::mem::take(&mut self.pose.spread);
                Session::get(&window).set_maximized(spread);
                resize(&window, move |window| {
                    window.window().set_size(former.size);
                    window.window().set_position(former.corner);
                    if spread {
                        window.window().set_maximized(true);
                    }
                });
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
