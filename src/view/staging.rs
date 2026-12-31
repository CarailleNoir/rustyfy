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
const TILE: (u32, u32) = (440, 208);
const MOST_TILES: usize = 160;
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
    tiles: Vec<(Theme, Image)>,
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
            tiles: Vec::new(),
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

    pub fn tile(&mut self, theme: &Theme) -> Image {
        if !theme.is_scenic() {
            return Image::default();
        }
        if let Some((_, tile)) = self.tiles.iter().find(|(known, _)| known == theme) {
            return tile.clone();
        }
        let decor = Decor {
            wallpaper: None,
            ..self.decor()
        };
        let (width, height) = TILE;
        let frame = Frame {
            width,
            height,
            scale: 1.0,
        };
        let tile = painted(theme, self.tint, frame, decor, &tile_zones(theme));
        if self.tiles.len() < MOST_TILES {
            self.tiles.push((theme.clone(), tile.clone()));
        }
        tile
    }

    pub fn forget_tiles(&mut self) {
        self.tiles = Vec::new();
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

fn tile_zones(theme: &Theme) -> [(Zone, Area); 3] {
    let (width, height) = (440.0, 208.0);
    let top = theme.layout.player == Edge::Top;
    let side = width * 0.24;
    let (y, body) = (if top { 52.0 } else { 28.0 }, height - 80.0);
    let right = theme.layout.library == Side::Right;
    let (library, page) = if right {
        (width - side - 8.0, 8.0)
    } else {
        (8.0, side + 16.0)
    };
    let area = |x: f32, y: f32, width: f32, height: f32| Area {
        x,
        y,
        width,
        height,
    };
    [
        (Zone::Library, area(library, y, side, body)),
        (Zone::Page, area(page, y, width - side - 24.0, body)),
        (
            Zone::Player,
            area(
                8.0,
                if top { 22.0 } else { height - 44.0 },
                width - 16.0,
                36.0,
            ),
        ),
    ]
}
