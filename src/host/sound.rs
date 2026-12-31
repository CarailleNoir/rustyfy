use windows::Win32::Media::Audio::{
    AudioSessionStateActive, DEVICE_STATE_ACTIVE, IAudioSessionControl2, IAudioSessionManager2,
    IMMDeviceEnumerator, MMDeviceEnumerator, eRender,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use windows::core::{Interface, Result};

pub struct Ear {
    devices: IMMDeviceEnumerator,
    _apartment: Apartment,
}

struct Apartment;

impl Apartment {
    fn enter() -> Result<Self> {
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.ok()?;
        Ok(Self)
    }
}

impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() };
    }
}

impl Ear {
    pub fn open() -> Option<Self> {
        let apartment = Apartment::enter().ok()?;
        let devices = unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }.ok()?;
        Some(Self {
            devices,
            _apartment: apartment,
        })
    }

    pub fn hears(&self, processes: &[u32]) -> bool {
        self.listen(processes).unwrap_or(true)
    }

    fn listen(&self, processes: &[u32]) -> Result<bool> {
        let outputs = unsafe {
            self.devices
                .EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)
        }?;
        let count = unsafe { outputs.GetCount() }?;
        if count == 0 {
            return Ok(true);
        }
        for output in 0..count {
            let manager: IAudioSessionManager2 =
                unsafe { outputs.Item(output)?.Activate(CLSCTX_ALL, None) }?;
            let sessions = unsafe { manager.GetSessionEnumerator() }?;
            for index in 0..unsafe { sessions.GetCount() }? {
                let session: IAudioSessionControl2 =
                    unsafe { sessions.GetSession(index) }?.cast()?;
                let owner = unsafe { session.GetProcessId() }.unwrap_or_default();
                if processes.contains(&owner)
                    && unsafe { session.GetState() }? == AudioSessionStateActive
                {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }
}
