use slint::winit_030::winit::event::{ElementState, MouseButton, WindowEvent};
use slint::winit_030::winit::window::{ResizeDirection, Window};
use slint::winit_030::{EventResult, WinitWindowAccessor};
use slint::{ComponentHandle, Global};

use crate::ui::{Actions, AppWindow, Session};

const DIRECTIONS: [ResizeDirection; 8] = [
    ResizeDirection::West,
    ResizeDirection::East,
    ResizeDirection::North,
    ResizeDirection::South,
    ResizeDirection::NorthWest,
    ResizeDirection::NorthEast,
    ResizeDirection::SouthWest,
    ResizeDirection::SouthEast,
];

pub fn connect(window: &AppWindow) {
    let actions = Actions::get(window);
    actions.on_drag_window(native(window, |native| {
        let _ = native.drag_window();
    }));
    let weak = window.as_weak();
    actions.on_resize_window(move |edge| {
        let direction = usize::try_from(edge)
            .ok()
            .and_then(|edge| DIRECTIONS.get(edge));
        if let (Some(window), Some(&direction)) = (weak.upgrade(), direction) {
            window
                .window()
                .with_winit_window(|native| native.drag_resize_window(direction));
        }
    });
    let weak = window.as_weak();
    actions.on_minimize(move || {
        if let Some(window) = weak.upgrade() {
            window.window().set_minimized(true);
        }
    });
    let weak = window.as_weak();
    actions.on_toggle_maximized(move || {
        if let Some(window) = weak.upgrade() {
            let maximized = !window.window().is_maximized();
            window.window().set_maximized(maximized);
            Session::get(&window).set_maximized(maximized);
        }
    });
    let weak = window.as_weak();
    actions.on_toggle_fullscreen(move || {
        if let Some(window) = weak.upgrade() {
            let fullscreen = !window.window().is_fullscreen();
            window.window().set_fullscreen(fullscreen);
            Session::get(&window).set_fullscreen(fullscreen);
        }
    });
    follow_events(window);
    round_corners(window);
    actions.on_close(|| {
        let _ = slint::quit_event_loop();
    });
}

fn follow_events(window: &AppWindow) {
    let weak = window.as_weak();
    window.window().on_winit_window_event(move |shown, event| {
        let Some(window) = weak.upgrade() else {
            return EventResult::Propagate;
        };
        match event {
            WindowEvent::Resized(_) => {
                Session::get(&window).set_maximized(shown.is_maximized());
                EventResult::Propagate
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button,
                ..
            } => {
                if *button == MouseButton::Left {
                    reclaim_focus(shown);
                }
                press(&window, *button)
            }
            _ => EventResult::Propagate,
        }
    });
}

fn press(window: &AppWindow, button: MouseButton) -> EventResult {
    let actions = Actions::get(window);
    match button {
        MouseButton::Left => {
            window.invoke_release_focus();
            return EventResult::Propagate;
        }
        MouseButton::Back => actions.invoke_go_back(),
        MouseButton::Forward => actions.invoke_go_forward(),
        _ => return EventResult::Propagate,
    }
    EventResult::PreventDefault
}

#[cfg(windows)]
fn reclaim_focus(window: &slint::Window) {
    window.with_winit_window(|native| {
        if let Some(handle) = handle_of(native) {
            crate::host::take_focus(handle);
        }
    });
}

#[cfg(not(windows))]
fn reclaim_focus(_: &slint::Window) {}

#[cfg(windows)]
fn handle_of(native: &Window) -> Option<isize> {
    use slint::winit_030::winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};

    match native.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(handle) => Some(handle.hwnd.get()),
        _ => None,
    }
}

#[cfg(windows)]
fn round_corners(window: &AppWindow) {
    use slint::winit_030::winit::platform::windows::{CornerPreference, WindowExtWindows};

    let window = window.clone_strong();
    let _ = slint::spawn_local(async move {
        if let Ok(native) = window.window().winit_window().await {
            native.set_corner_preference(CornerPreference::Round);
            native.set_undecorated_shadow(true);
        }
    });
}

#[cfg(not(windows))]
pub fn when_native(_: &AppWindow, _: impl FnOnce(isize) + 'static) {}

#[cfg(windows)]
pub fn when_native(window: &AppWindow, action: impl FnOnce(isize) + 'static) {
    let window = window.clone_strong();
    let _ = slint::spawn_local(async move {
        if let Ok(native) = window.window().winit_window().await
            && let Some(handle) = handle_of(&native)
        {
            action(handle);
        }
    });
}

#[cfg(not(windows))]
fn round_corners(_: &AppWindow) {}

fn native(window: &AppWindow, action: fn(&Window)) -> impl Fn() + 'static {
    let weak = window.as_weak();
    move || {
        if let Some(window) = weak.upgrade() {
            window.window().with_winit_window(action);
        }
    }
}
