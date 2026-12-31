use windows::Foundation::{TypedEventHandler, Uri};
use windows::Media::{
    MediaPlaybackStatus, MediaPlaybackType, SystemMediaTransportControls,
    SystemMediaTransportControlsButton, SystemMediaTransportControlsButtonPressedEventArgs,
};
use windows::Storage::Streams::RandomAccessStreamReference;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::WinRT::ISystemMediaTransportControlsInterop;
use windows::core::{HSTRING, Ref, Result, factory};

use super::{MediaKey, Poster};

pub struct MediaPanel {
    controls: SystemMediaTransportControls,
    shown: Poster,
}

impl MediaPanel {
    pub fn attach(window: isize, press: impl Fn(MediaKey) + Send + 'static) -> Option<Self> {
        Self::register(window, press).ok()
    }

    fn register(window: isize, press: impl Fn(MediaKey) + Send + 'static) -> Result<Self> {
        let interop =
            factory::<SystemMediaTransportControls, ISystemMediaTransportControlsInterop>()?;
        let window = HWND(std::ptr::with_exposed_provenance_mut(window.unsigned_abs()));
        let controls: SystemMediaTransportControls = unsafe { interop.GetForWindow(window) }?;
        controls.SetIsEnabled(true)?;
        controls.SetIsPlayEnabled(true)?;
        controls.SetIsPauseEnabled(true)?;
        controls.SetIsNextEnabled(true)?;
        controls.SetIsPreviousEnabled(true)?;
        controls.ButtonPressed(&TypedEventHandler::new(
            move |_, pressed: Ref<'_, SystemMediaTransportControlsButtonPressedEventArgs>| {
                let key = match pressed.ok()?.Button()? {
                    SystemMediaTransportControlsButton::Play => MediaKey::Play,
                    SystemMediaTransportControlsButton::Pause => MediaKey::Pause,
                    SystemMediaTransportControlsButton::Next => MediaKey::Next,
                    SystemMediaTransportControlsButton::Previous => MediaKey::Previous,
                    _ => return Ok(()),
                };
                press(key);
                Ok(())
            },
        ))?;
        Ok(Self {
            controls,
            shown: Poster::default(),
        })
    }

    pub fn show(&mut self, poster: Poster) {
        if poster != self.shown && self.display(&poster).is_ok() {
            self.shown = poster;
        }
    }

    fn display(&self, poster: &Poster) -> Result<()> {
        self.controls.SetPlaybackStatus(if poster.playing {
            MediaPlaybackStatus::Playing
        } else {
            MediaPlaybackStatus::Paused
        })?;
        let display = self.controls.DisplayUpdater()?;
        display.ClearAll()?;
        display.SetType(MediaPlaybackType::Music)?;
        let music = display.MusicProperties()?;
        music.SetTitle(&HSTRING::from(poster.title.as_str()))?;
        music.SetArtist(&HSTRING::from(poster.artists.as_str()))?;
        if let Some(cover) = &poster.cover {
            let address = Uri::CreateUri(&HSTRING::from(cover.as_str()))?;
            display.SetThumbnail(&RandomAccessStreamReference::CreateFromUri(&address)?)?;
        }
        display.Update()
    }
}
