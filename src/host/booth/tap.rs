use std::mem::ManuallyDrop;
use std::ptr;
use std::slice;
use std::sync::mpsc::{self, Sender};
use std::time::Duration;

use rustyfy_sound::Frame;
use windows::Win32::Foundation::{CloseHandle, E_FAIL, HANDLE};
use windows::Win32::Media::Audio::{
    AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_EVENTCALLBACK,
    AUDCLNT_STREAMFLAGS_LOOPBACK, AUDIOCLIENT_ACTIVATION_PARAMS, AUDIOCLIENT_ACTIVATION_PARAMS_0,
    AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK, AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS,
    ActivateAudioInterfaceAsync, IActivateAudioInterfaceAsyncOperation,
    IActivateAudioInterfaceCompletionHandler, IActivateAudioInterfaceCompletionHandler_Impl,
    IAudioCaptureClient, IAudioClient, PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE,
    VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK, WAVEFORMATEX,
};
use windows::Win32::System::Com::BLOB;
use windows::Win32::System::Com::StructuredStorage::{
    PROPVARIANT, PROPVARIANT_0, PROPVARIANT_0_0, PROPVARIANT_0_0_0,
};
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
use windows::Win32::System::Variant::VT_BLOB;
use windows::core::{Error, HRESULT, Interface, Ref, Result, implement};

use super::voices::Voice;

const PATIENCE: Duration = Duration::from_secs(3);
const BUFFER: i64 = 200_000;
const LONGEST_WAIT: u32 = 100;
const FLOATING: u16 = 3;
const FRAME_BYTES: u16 = 8;

#[implement(IActivateAudioInterfaceCompletionHandler)]
struct Answer(Sender<()>);

impl IActivateAudioInterfaceCompletionHandler_Impl for Answer_Impl {
    fn ActivateCompleted(&self, _: Ref<'_, IActivateAudioInterfaceAsyncOperation>) -> Result<()> {
        let _ = self.0.send(());
        Ok(())
    }
}

struct Bell(HANDLE);

impl Drop for Bell {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

pub struct Tap {
    client: IAudioClient,
    packets: IAudioCaptureClient,
    bell: Bell,
    owner: u32,
}

impl Drop for Tap {
    fn drop(&mut self) {
        let _ = unsafe { self.client.Stop() };
    }
}

impl Tap {
    pub fn open(owner: u32, rate: u32) -> Result<Self> {
        let client = activate(owner)?;
        let format = stereo(rate);
        let bell = Bell(unsafe { CreateEventW(None, false, false, None) }?);
        unsafe {
            client.Initialize(
                AUDCLNT_SHAREMODE_SHARED,
                AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_EVENTCALLBACK,
                BUFFER,
                0,
                &raw const format,
                None,
            )?;
            client.SetEventHandle(bell.0)?;
        }
        Ok(Self {
            packets: unsafe { client.GetService() }?,
            client,
            bell,
            owner,
        })
    }

    pub fn hears(&self, voice: &Voice) -> bool {
        self.owner == voice.owner()
    }

    pub fn start(&self) -> Result<()> {
        unsafe { self.client.Start() }
    }

    pub fn wait(&self) {
        unsafe { WaitForSingleObject(self.bell.0, LONGEST_WAIT) };
    }

    pub fn take(&self, frames: &mut Vec<Frame>) -> Result<bool> {
        frames.clear();
        if unsafe { self.packets.GetNextPacketSize() }? == 0 {
            return Ok(false);
        }
        let (mut data, mut count, mut flags) = (ptr::null_mut(), 0, 0);
        unsafe {
            self.packets
                .GetBuffer(&raw mut data, &raw mut count, &raw mut flags, None, None)?;
        }
        let length = count as usize;
        if flags & AUDCLNT_BUFFERFLAGS_SILENT.0.cast_unsigned() != 0 || data.is_null() {
            frames.resize(length, [0.0; 2]);
        } else {
            frames.extend_from_slice(unsafe { slice::from_raw_parts(data.cast(), length) });
        }
        unsafe { self.packets.ReleaseBuffer(count) }?;
        Ok(true)
    }
}

pub fn stereo(rate: u32) -> WAVEFORMATEX {
    WAVEFORMATEX {
        wFormatTag: FLOATING,
        nChannels: 2,
        nSamplesPerSec: rate,
        nAvgBytesPerSec: rate * u32::from(FRAME_BYTES),
        nBlockAlign: FRAME_BYTES,
        wBitsPerSample: 32,
        cbSize: 0,
    }
}

fn activate(owner: u32) -> Result<IAudioClient> {
    let mut wanted = AUDIOCLIENT_ACTIVATION_PARAMS {
        ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
        Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 {
            ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS {
                TargetProcessId: owner,
                ProcessLoopbackMode: PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE,
            },
        },
    };
    let request = ManuallyDrop::new(PROPVARIANT {
        Anonymous: PROPVARIANT_0 {
            Anonymous: ManuallyDrop::new(PROPVARIANT_0_0 {
                vt: VT_BLOB,
                wReserved1: 0,
                wReserved2: 0,
                wReserved3: 0,
                Anonymous: PROPVARIANT_0_0_0 {
                    blob: BLOB {
                        cbSize: u32::try_from(size_of_val(&wanted)).unwrap_or_default(),
                        pBlobData: (&raw mut wanted).cast(),
                    },
                },
            }),
        },
    });
    let (sender, answer) = mpsc::channel();
    let handler: IActivateAudioInterfaceCompletionHandler = Answer(sender).into();
    let operation = unsafe {
        ActivateAudioInterfaceAsync(
            VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK,
            &IAudioClient::IID,
            Some(&raw const *request),
            &handler,
        )
    }?;
    answer
        .recv_timeout(PATIENCE)
        .map_err(|_| Error::from(E_FAIL))?;
    let (mut outcome, mut found) = (HRESULT(0), None);
    unsafe { operation.GetActivateResult(&raw mut outcome, &raw mut found) }?;
    outcome.ok()?;
    found.ok_or_else(|| Error::from(E_FAIL))?.cast()
}
