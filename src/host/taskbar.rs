use std::cell::Cell;
use std::ptr;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::UI::Shell::{
    DefSubclassProc, ITaskbarList3, RemoveWindowSubclass, SetWindowSubclass, THB_FLAGS, THB_ICON,
    THB_TOOLTIP, THBF_DISABLED, THBF_ENABLED, THBN_CLICKED, THUMBBUTTON, TaskbarList,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateIcon, DestroyIcon, GetSystemMetrics, HICON, RegisterWindowMessageW, SM_CXSMICON,
    WM_COMMAND,
};
use windows::core::{Result, w};

use super::{MediaKey, Poster};

const SUBCLASS: usize = 0x7275;
const PREVIOUS: u32 = 1;
const TOGGLE: u32 = 2;
const NEXT: u32 = 3;
const SAMPLES: usize = 4;

pub struct Taskbar {
    window: HWND,
    bar: *mut Bar,
}

struct Bar {
    list: ITaskbarList3,
    icons: Icons,
    created: u32,
    added: Cell<bool>,
    state: Cell<State>,
    press: Box<dyn Fn(MediaKey)>,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct State {
    playing: bool,
    controllable: bool,
    present: bool,
}

impl Taskbar {
    pub fn attach(window: isize, press: impl Fn(MediaKey) + 'static) -> Option<Self> {
        let window = HWND(ptr::with_exposed_provenance_mut(window.unsigned_abs()));
        let bar = Bar::open(Box::new(press)).ok()?;
        bar.add(window);
        let bar = Box::into_raw(Box::new(bar));
        let hooked =
            unsafe { SetWindowSubclass(window, Some(listen), SUBCLASS, bar.expose_provenance()) };
        if !hooked.as_bool() {
            drop(unsafe { Box::from_raw(bar) });
            return None;
        }
        Some(Self { window, bar })
    }

    pub fn show(&self, poster: &Poster) {
        let bar = unsafe { &*self.bar };
        let state = State {
            playing: poster.playing,
            controllable: poster.controllable,
            present: !poster.title.is_empty(),
        };
        if bar.state.replace(state) != state {
            bar.update(self.window);
        }
    }
}

impl Drop for Taskbar {
    fn drop(&mut self) {
        unsafe {
            let _ = RemoveWindowSubclass(self.window, Some(listen), SUBCLASS);
            drop(Box::from_raw(self.bar));
        }
    }
}

impl Bar {
    fn open(press: Box<dyn Fn(MediaKey)>) -> Result<Self> {
        let list: ITaskbarList3 =
            unsafe { CoCreateInstance(&TaskbarList, None, CLSCTX_INPROC_SERVER) }?;
        Ok(Self {
            list,
            icons: Icons::draw()?,
            created: unsafe { RegisterWindowMessageW(w!("TaskbarButtonCreated")) },
            added: Cell::new(false),
            state: Cell::default(),
            press,
        })
    }

    fn add(&self, window: HWND) {
        let added = unsafe {
            self.list
                .HrInit()
                .and_then(|()| self.list.ThumbBarAddButtons(window, &self.buttons()))
        };
        self.added.set(added.is_ok());
    }

    fn update(&self, window: HWND) {
        if self.added.get() {
            let _ = unsafe { self.list.ThumbBarUpdateButtons(window, &self.buttons()) };
        } else {
            self.add(window);
        }
    }

    fn buttons(&self) -> [THUMBBUTTON; 3] {
        let state = self.state.get();
        let skippable = state.present && state.controllable;
        let (toggle, label) = if state.playing {
            (self.icons.pause.0, "Pause")
        } else {
            (self.icons.play.0, "Lecture")
        };
        [
            button(PREVIOUS, self.icons.previous.0, "Précédent", skippable),
            button(TOGGLE, toggle, label, state.present),
            button(NEXT, self.icons.next.0, "Suivant", skippable),
        ]
    }
}

fn button(id: u32, icon: HICON, label: &str, enabled: bool) -> THUMBBUTTON {
    let mut tip = [0; 260];
    for (slot, unit) in tip.iter_mut().zip(label.encode_utf16()) {
        *slot = unit;
    }
    THUMBBUTTON {
        dwMask: THB_ICON | THB_TOOLTIP | THB_FLAGS,
        iId: id,
        hIcon: icon,
        szTip: tip,
        dwFlags: if enabled { THBF_ENABLED } else { THBF_DISABLED },
        ..THUMBBUTTON::default()
    }
}

unsafe extern "system" fn listen(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _: usize,
    bar: usize,
) -> LRESULT {
    let bar = unsafe { &*ptr::with_exposed_provenance::<Bar>(bar) };
    if message == bar.created {
        bar.added.set(false);
        bar.add(window);
    } else if message == WM_COMMAND
        && let Some(key) = pressed(wparam.0)
    {
        (bar.press)(key);
        return LRESULT(0);
    }
    unsafe { DefSubclassProc(window, message, wparam, lparam) }
}

fn pressed(command: usize) -> Option<MediaKey> {
    let command = u32::try_from(command & 0xffff_ffff).ok()?;
    if command >> 16 != THBN_CLICKED {
        return None;
    }
    match command & 0xffff {
        PREVIOUS => Some(MediaKey::Previous),
        TOGGLE => Some(MediaKey::Toggle),
        NEXT => Some(MediaKey::Next),
        _ => None,
    }
}

struct Icon(HICON);

impl Drop for Icon {
    fn drop(&mut self) {
        let _ = unsafe { DestroyIcon(self.0) };
    }
}

struct Icons {
    previous: Icon,
    play: Icon,
    pause: Icon,
    next: Icon,
}

impl Icons {
    fn draw() -> Result<Self> {
        Ok(Self {
            previous: draw(|x, y| skips(1.0 - x, y))?,
            play: draw(|x, y| points_right(x, y, 0.22, 0.86, 0.38))?,
            pause: draw(|x, y| {
                (0.12..0.88).contains(&y) && ((0.2..0.42).contains(&x) || (0.58..0.8).contains(&x))
            })?,
            next: draw(skips)?,
        })
    }
}

fn skips(x: f32, y: f32) -> bool {
    points_right(x, y, 0.16, 0.74, 0.34) || ((0.74..0.86).contains(&x) && (0.16..0.84).contains(&y))
}

fn points_right(x: f32, y: f32, left: f32, right: f32, half_height: f32) -> bool {
    (left..right).contains(&x) && (y - 0.5).abs() < half_height * (right - x) / (right - left)
}

fn draw(covers: impl Fn(f32, f32) -> bool) -> Result<Icon> {
    let size = unsafe { GetSystemMetrics(SM_CXSMICON) }.max(16);
    let pixels = paint(size.unsigned_abs() as usize, covers);
    let mask = vec![0_u8; pixels.len() / 32 + size.unsigned_abs() as usize * 4];
    let icon = unsafe { CreateIcon(None, size, size, 1, 32, mask.as_ptr(), pixels.as_ptr()) }?;
    Ok(Icon(icon))
}

#[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
fn paint(size: usize, covers: impl Fn(f32, f32) -> bool) -> Vec<u8> {
    let fine = (size * SAMPLES) as f32;
    let place = |pixel: usize, sample: usize| ((pixel * SAMPLES + sample) as f32 + 0.5) / fine;
    let mut pixels = Vec::with_capacity(size * size * 4);
    for row in 0..size {
        for column in 0..size {
            let hits = (0..SAMPLES * SAMPLES)
                .filter(|sample| {
                    covers(
                        place(column, sample % SAMPLES),
                        place(row, sample / SAMPLES),
                    )
                })
                .count();
            let alpha = (hits * 255 / (SAMPLES * SAMPLES)) as u8;
            pixels.extend_from_slice(&[255, 255, 255, alpha]);
        }
    }
    pixels
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_our_buttons_are_heard() {
        let clicked = |id: u32| pressed(((THBN_CLICKED << 16) | id) as usize);
        assert_eq!(clicked(PREVIOUS), Some(MediaKey::Previous));
        assert_eq!(clicked(TOGGLE), Some(MediaKey::Toggle));
        assert_eq!(clicked(NEXT), Some(MediaKey::Next));
        assert_eq!(clicked(9), None);
        assert_eq!(pressed(TOGGLE as usize), None);
    }

    #[test]
    fn icons_have_smooth_edges() {
        let pixels = paint(16, |x, y| points_right(x, y, 0.22, 0.86, 0.38));
        assert_eq!(pixels.len(), 16 * 16 * 4);
        let alphas: Vec<u8> = pixels.chunks(4).map(|pixel| pixel[3]).collect();
        assert!(alphas.contains(&0) && alphas.contains(&255));
        assert!(alphas.iter().any(|alpha| (1..255).contains(alpha)));
    }
}
