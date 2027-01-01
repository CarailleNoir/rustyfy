use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use rustyfy_scene::{self as scene, Area, Decor, Frame, Picture, render};
use rustyfy_theme::{Color, Edge, Side, Theme, Zone};
use slint::{ComponentHandle, Global, Image, Rgb8Pixel, SharedPixelBuffer, Timer, TimerMode};

use super::artwork::Piece;
use super::costume;
use super::{NEUTRAL_TINT, View};
use crate::covers::Pixels;
use crate::ui::{AppWindow, Blueprint, Place, Session, Theme as Dress};
use crate::with_view;

const FADE: Duration = Duration::from_millis(900);
const TILE: (u32, u32) = (480, 270);
const TILE_SCALE: f32 = 0.5;
const BLURRED: u16 = 20;
const BURST: Duration = Duration::from_millis(250);
const REST: Duration = Duration::from_millis(90);

type Plain = SharedPixelBuffer<Rgb8Pixel>;

pub struct Stagehand {
    theme: Theme,
    cover: Option<Pixels>,
    tint: Color,
    lit: Option<(String, u32)>,
    wallpaper: Option<Pixels>,
    curtain: Timer,
    moved: Option<Instant>,
    rest: Timer,
}

impl Default for Stagehand {
    fn default() -> Self {
        Self {
            theme: Theme::default(),
            cover: None,
            tint: Color::from(NEUTRAL_TINT.0),
            lit: None,
            wallpaper: None,
            curtain: Timer::default(),
            moved: None,
            rest: Timer::default(),
        }
    }
}

impl Stagehand {
    fn decor(&self) -> Decor<'_> {
        Decor {
            cover: self.cover.as_ref().map(picture),
            wallpaper: self.wallpaper.as_ref().map(picture),
        }
    }

    pub fn tint(&self) -> Color {
        self.tint
    }

    pub fn tile(&self, theme: &Theme) -> Image {
        if !theme.is_scenic() {
            return Image::default();
        }
        let decor = Decor {
            wallpaper: None,
            ..self.decor()
        };
        let (width, height) = TILE;
        let frame = Frame {
            width,
            height,
            scale: TILE_SCALE,
        };
        painted(theme, self.tint, frame, decor, &tile_zones(theme))
    }

    pub fn wears(&self, theme: &Theme) -> bool {
        self.theme == *theme
    }

    pub fn glow(&self, theme: &Theme, frame: Frame) -> Image {
        let decor = Decor {
            wallpaper: None,
            ..self.decor()
        };
        painted(theme, self.tint, frame, decor, &[])
    }
}

impl View {
    pub(super) fn dress(&mut self, theme: &Theme) {
        self.stage.theme = theme.clone();
        costume::dress(&self.window, theme, self.stage.tint);
        self.redraw_scene();
        self.window.window().request_redraw();
    }

    pub(super) fn follow_blueprint(&mut self) {
        if Session::get(&self.window).get_mini() {
            return;
        }
        if !self.stage.theme.is_scenic() {
            self.redraw_scene();
            return;
        }
        let now = Instant::now();
        let burst = self
            .stage
            .moved
            .replace(now)
            .is_some_and(|before| now.duration_since(before) < BURST);
        if burst {
            self.redraw_soon();
        } else {
            self.redraw_scene();
        }
    }

    pub(super) fn redraw_soon(&mut self) {
        self.stage.rest.start(TimerMode::SingleShot, REST, || {
            with_view(View::redraw_scene);
        });
    }

    pub(super) fn redraw_scene(&mut self) {
        if Session::get(&self.window).get_mini() {
            return;
        }
        let view = Dress::get(&self.window);
        let theme = &self.stage.theme;
        let blueprint = self.window.get_blueprint();
        view.set_scene_width(blueprint.width);
        view.set_scene_height(blueprint.height);
        view.set_scenic(theme.is_scenic());
        if !theme.is_scenic() {
            view.set_scene(Image::default());
            view.set_former_scene(Image::default());
            return;
        }
        let Some(frame) = self.frame() else {
            return;
        };
        let zones = zones(&blueprint);
        view.set_scene(painted(
            theme,
            self.stage.tint,
            frame,
            self.stage.decor(),
            &zones,
        ));
    }

    pub(super) fn frame(&self) -> Option<Frame> {
        let size = self.window.window().size();
        (size.width > 0 && size.height > 0).then(|| Frame {
            width: size.width,
            height: size.height,
            scale: self.window.window().scale_factor(),
        })
    }

    pub(super) fn light_scene(&mut self, url: Option<&str>, piece: Option<&Piece>) {
        if url.is_some() && piece.is_none() {
            return;
        }
        let lit = url
            .zip(piece)
            .map(|(url, piece)| (url.to_owned(), piece.image.size().width));
        if lit == self.stage.lit {
            return;
        }
        let same = lit.as_ref().map(|(url, _)| url) == self.stage.lit.as_ref().map(|(url, _)| url);
        self.stage.lit = lit;
        let tint = piece.map_or(NEUTRAL_TINT, |piece| piece.tint);
        self.stage.tint = Color::from(tint.0);
        self.stage.cover = piece.and_then(|piece| piece.image.to_rgba8());
        let theme = self.stage.theme.clone();
        if !theme.follows_cover() || (same && theme.backdrop.blur.get() >= BLURRED) {
            return;
        }
        if theme.is_scenic() && !same {
            let view = Dress::get(&self.window);
            view.set_former_scene(view.get_scene());
            view.set_scene_turn(view.get_scene_turn().wrapping_add(1));
            let window = self.window.as_weak();
            self.stage
                .curtain
                .start(TimerMode::SingleShot, FADE, move || {
                    if let Some(window) = window.upgrade() {
                        Dress::get(&window).set_former_scene(Image::default());
                    }
                });
        }
        self.dress(&theme);
    }

    pub(super) fn decorate(&mut self, wallpaper: Option<Pixels>) {
        let picture = wallpaper.clone().map(Image::from_rgba8);
        Dress::get(&self.window).set_wallpaper(picture.unwrap_or_default());
        self.stage.wallpaper = wallpaper;
        self.redraw_scene();
    }

    pub(super) fn behind_glass(&self, show: impl FnOnce(&AppWindow) + 'static) {
        let me = self.me.clone();
        Timer::single_shot(Duration::ZERO, move || {
            if let Some(view) = me.upgrade() {
                frost(&view);
                let window = view.borrow().window.clone_strong();
                show(&window);
            }
        });
    }

    pub(super) fn thaw(&self) {
        Dress::get(&self.window).set_frost(Image::default());
    }

    fn wants_frost(&self) -> bool {
        let menu = self.stage.theme.plate(Zone::Menu);
        self.stage.theme.is_scenic() && menu.fill.iter().any(|ink| ink.strength < 100)
    }
}

pub fn frost(view: &Rc<RefCell<View>>) {
    if !view.borrow().wants_frost() {
        return;
    }
    let window = view.borrow().window.clone_strong();
    let Ok(shot) = window.window().take_snapshot() else {
        return;
    };
    let scale = window.window().scale_factor();
    let stage = &view.borrow().stage;
    let palette = stage.theme.palette(stage.tint);
    let (width, height, bytes) = scene::frost(&stage.theme, &palette, picture(&shot), scale);
    let pane = Plain::clone_from_slice(&bytes, width, height);
    Dress::get(&window).set_frost(Image::from_rgb8(pane));
}

fn painted(
    theme: &Theme,
    tint: Color,
    frame: Frame,
    decor: Decor<'_>,
    zones: &[(Zone, Area)],
) -> Image {
    let mut pixels = Plain::new(frame.width, frame.height);
    render(
        theme,
        &theme.palette(tint),
        frame,
        decor,
        zones,
        pixels.make_mut_bytes(),
    );
    Image::from_rgb8(pixels)
}

fn picture(pixels: &Pixels) -> Picture<'_> {
    Picture {
        width: pixels.width(),
        height: pixels.height(),
        rgba: pixels.as_bytes(),
    }
}

fn zones(blueprint: &Blueprint) -> [(Zone, Area); 5] {
    let area = |place: &Place| Area {
        x: place.x,
        y: place.y,
        width: place.width,
        height: place.height,
    };
    [
        (Zone::Top, area(&blueprint.top)),
        (Zone::Library, area(&blueprint.library)),
        (Zone::Page, area(&blueprint.page)),
        (Zone::Side, area(&blueprint.side)),
        (Zone::Player, area(&blueprint.player)),
    ]
}

fn tile_zones(theme: &Theme) -> [(Zone, Area); 5] {
    let (width, height) = (960.0, 540.0);
    let (bar, top, library, side) = (72.0, 56.0, 220.0, 190.0);
    let gap = f32::from(theme.shape.gap.get());
    let margin = f32::from(theme.layout.player_margin.get());
    let spread = f32::from(theme.layout.player_width.get()) / 100.0;
    let above = theme.layout.player == Edge::Top;
    let space = bar + margin + if margin > 0.0 { gap } else { 0.0 };
    let y = top + if above { space } else { 0.0 };
    let body = height - top - space - if above { gap } else { 0.0 };
    let page = width - library - side - gap * 4.0;
    let right = theme.layout.library == Side::Right;
    let (left, far) = if right {
        (width - gap - library, gap)
    } else {
        (gap, width - gap - side)
    };
    let middle = if right { side } else { library } + gap * 2.0;
    let long = (width - 2.0 * margin).min(width * spread);
    let area = |x: f32, y: f32, width: f32, height: f32| Area {
        x,
        y,
        width,
        height,
    };
    let player = if above {
        top + margin
    } else {
        height - bar - margin
    };
    [
        (Zone::Top, area(gap, 4.0, width - 2.0 * gap, top - 8.0)),
        (Zone::Library, area(left, y, library, body)),
        (Zone::Page, area(middle, y, page, body)),
        (Zone::Side, area(far, y, side, body)),
        (Zone::Player, area((width - long) / 2.0, player, long, bar)),
    ]
}
