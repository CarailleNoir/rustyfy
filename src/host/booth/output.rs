use std::ffi::c_void;
use std::slice;

use rustyfy_sound::Frame;
use windows::Win32::Media::Audio::{
    AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM,
    AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, IAudioClient, IAudioRenderClient,
    IAudioSessionControl, IAudioSessionControl2,
};
use windows::Win32::System::Com::{CLSCTX_ALL, CoTaskMemFree};
use windows::core::{Interface, Result, w};

use super::tap::stereo;
use super::voices::Voice;

const BUFFER: i64 = 2_000_000;
const ADVANCE: u32 = 45;
const LATEST: u32 = 12;
const HIGHEST_RATE: u32 = 96_000;
const USUAL_RATE: u32 = 48_000;

pub struct Output {
    client: IAudioClient,
    buffer: IAudioRenderClient,
    place: String,
    rate: u32,
    size: u32,
    playing: bool,
}

impl Output {
    pub fn open(voice: &Voice) -> Result<Self> {
        let client: IAudioClient = unsafe { voice.device().Activate(CLSCTX_ALL, None) }?;
        let usual = unsafe {
            let format = client.GetMixFormat()?;
            let rate = (*format).nSamplesPerSec;
            CoTaskMemFree(Some(format.cast()));
            rate
        };
        let rate = if usual > HIGHEST_RATE {
            USUAL_RATE
        } else {
            usual
        };
        let wanted = stereo(rate);
        unsafe {
            client.Initialize(
                AUDCLNT_SHAREMODE_SHARED,
                AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY,
                BUFFER,
                0,
                &raw const wanted,
                None,
            )?;
        }
        if let Ok(session) = unsafe { client.GetService::<IAudioSessionControl>() } {
            let _ = unsafe { session.SetDisplayName(w!("Rustyfy"), std::ptr::null()) };
            if let Ok(session) = session.cast::<IAudioSessionControl2>() {
                let _ = unsafe { session.SetDuckingPreference(true) };
            }
        }
        Ok(Self {
            buffer: unsafe { client.GetService() }?,
            size: unsafe { client.GetBufferSize() }?,
            client,
            place: voice.place().to_owned(),
            rate,
            playing: false,
        })
    }

    pub fn rate(&self) -> u32 {
        self.rate
    }

    pub fn serves(&self, voice: &Voice) -> bool {
        self.place == voice.place()
    }

    pub fn say(&mut self, frames: &[Frame]) -> Result<()> {
        let count = u32::try_from(frames.len()).unwrap_or_default();
        let waiting = unsafe { self.client.GetCurrentPadding() }?;
        if waiting == 0 {
            let advance = (self.rate / ADVANCE).min(self.size - count.min(self.size));
            unsafe {
                self.buffer.GetBuffer(advance)?;
                self.buffer
                    .ReleaseBuffer(advance, AUDCLNT_BUFFERFLAGS_SILENT.0.cast_unsigned())?;
            }
        } else if waiting > self.rate / LATEST {
            return Ok(());
        }
        let free = self.size - unsafe { self.client.GetCurrentPadding() }?;
        let count = count.min(free);
        if count > 0 {
            let length = count as usize;
            unsafe {
                let room = self.buffer.GetBuffer(count)?;
                slice::from_raw_parts_mut(room.cast::<c_void>().cast::<Frame>(), length)
                    .copy_from_slice(&frames[..length]);
                self.buffer.ReleaseBuffer(count, 0)?;
            }
        }
        if !self.playing {
            unsafe { self.client.Start() }?;
            self.playing = true;
        }
        Ok(())
    }
}

impl Drop for Output {
    fn drop(&mut self) {
        let _ = unsafe { self.client.Stop() };
    }
}
