use std::ptr;
use std::sync::mpsc::Sender;

use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Media::Audio::{
    AudioSessionDisconnectReason, AudioSessionState, AudioSessionStateActive, DEVICE_STATE_ACTIVE,
    IAudioSessionControl, IAudioSessionControl2, IAudioSessionEvents, IAudioSessionEvents_Impl,
    IAudioSessionManager2, IAudioSessionNotification, IAudioSessionNotification_Impl,
    IChannelAudioVolume, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator, eConsole, eRender,
};
use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree, STGM_READ};
use windows::core::{BOOL, GUID, Interface, PCWSTR, PWSTR, Ref, Result, implement};

use crate::mixer::Order;

pub const WHISPER: f32 = 0.0001;
const HUSHED: f32 = 0.01;
static FRIENDLY_NAME: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0xa45c_254e_df1c_4efd_8020_67d1_46a8_50e0),
    pid: 14,
};

#[implement(IAudioSessionEvents)]
struct Listener(Sender<Order>);

impl IAudioSessionEvents_Impl for Listener_Impl {
    fn OnDisplayNameChanged(&self, _: &PCWSTR, _: *const GUID) -> Result<()> {
        Ok(())
    }

    fn OnIconPathChanged(&self, _: &PCWSTR, _: *const GUID) -> Result<()> {
        Ok(())
    }

    fn OnSimpleVolumeChanged(&self, _: f32, _: BOOL, _: *const GUID) -> Result<()> {
        Ok(())
    }

    fn OnChannelVolumeChanged(&self, _: u32, _: *const f32, _: u32, _: *const GUID) -> Result<()> {
        Ok(())
    }

    fn OnGroupingParamChanged(&self, _: *const GUID, _: *const GUID) -> Result<()> {
        Ok(())
    }

    fn OnStateChanged(&self, _: AudioSessionState) -> Result<()> {
        let _ = self.0.send(Order::Look);
        Ok(())
    }

    fn OnSessionDisconnected(&self, _: AudioSessionDisconnectReason) -> Result<()> {
        let _ = self.0.send(Order::Look);
        Ok(())
    }
}

#[implement(IAudioSessionNotification)]
struct Doorbell(Sender<Order>);

impl IAudioSessionNotification_Impl for Doorbell_Impl {
    fn OnSessionCreated(&self, _: Ref<'_, IAudioSessionControl>) -> Result<()> {
        let _ = self.0.send(Order::Look);
        Ok(())
    }
}

struct Room {
    place: String,
    device: IMMDevice,
    manager: IAudioSessionManager2,
    doorbell: IAudioSessionNotification,
}

impl Drop for Room {
    fn drop(&mut self) {
        let _ = unsafe { self.manager.UnregisterSessionNotification(&self.doorbell) };
    }
}

pub struct Voice {
    place: String,
    device: IMMDevice,
    owner: u32,
    name: String,
    session: IAudioSessionControl2,
    listener: IAudioSessionEvents,
}

impl Drop for Voice {
    fn drop(&mut self) {
        let _ = unsafe {
            self.session
                .UnregisterAudioSessionNotification(&self.listener)
        };
    }
}

impl Voice {
    pub fn place(&self) -> &str {
        &self.place
    }

    pub fn device(&self) -> &IMMDevice {
        &self.device
    }

    pub fn owner(&self) -> u32 {
        self.owner
    }

    fn is_active(&self) -> bool {
        unsafe { self.session.GetState() }.is_ok_and(|state| state == AudioSessionStateActive)
    }

    fn set_strength(&self, strength: f32) -> Result<()> {
        let volume: IChannelAudioVolume = self.session.cast()?;
        unsafe {
            let count = volume.GetChannelCount()?;
            for channel in 0..count {
                let current = volume.GetChannelVolume(channel)?;
                let changing = if strength < HUSHED {
                    current > strength * 1.01
                } else {
                    current < HUSHED
                };
                if changing {
                    volume.SetChannelVolume(channel, strength, ptr::null())?;
                }
            }
        }
        Ok(())
    }
}

pub struct Voices {
    devices: IMMDeviceEnumerator,
    rooms: Vec<Room>,
    known: Vec<Voice>,
    orders: Sender<Order>,
}

impl Voices {
    pub fn open(orders: Sender<Order>) -> Result<Self> {
        let devices = unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }?;
        Ok(Self {
            devices,
            rooms: Vec::new(),
            known: Vec::new(),
            orders,
        })
    }

    pub fn scan(&mut self, owners: &[u32]) -> Result<()> {
        self.visit_rooms()?;
        let mut present = Vec::new();
        for room in &self.rooms {
            let sessions = unsafe { room.manager.GetSessionEnumerator() }?;
            for index in 0..unsafe { sessions.GetCount() }? {
                let session: IAudioSessionControl2 =
                    unsafe { sessions.GetSession(index) }?.cast()?;
                let owner = unsafe { session.GetProcessId() }.unwrap_or_default();
                if !owners.contains(&owner) {
                    continue;
                }
                let name = owned(unsafe { session.GetSessionInstanceIdentifier() }?);
                present.push(name.clone());
                if self.known.iter().any(|voice| voice.name == name) {
                    continue;
                }
                let listener: IAudioSessionEvents = Listener(self.orders.clone()).into();
                unsafe { session.RegisterAudioSessionNotification(&listener) }?;
                self.known.push(Voice {
                    place: room.place.clone(),
                    device: room.device.clone(),
                    owner,
                    name,
                    session,
                    listener,
                });
            }
        }
        self.known.retain(|voice| present.contains(&voice.name));
        Ok(())
    }

    fn visit_rooms(&mut self) -> Result<()> {
        let outputs = unsafe {
            self.devices
                .EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)
        }?;
        let mut present = Vec::new();
        for index in 0..unsafe { outputs.GetCount() }? {
            let device = unsafe { outputs.Item(index) }?;
            let place = owned(unsafe { device.GetId() }?);
            present.push(place.clone());
            if self.rooms.iter().any(|room| room.place == place) {
                continue;
            }
            let manager: IAudioSessionManager2 = unsafe { device.Activate(CLSCTX_ALL, None) }?;
            let doorbell: IAudioSessionNotification = Doorbell(self.orders.clone()).into();
            unsafe {
                manager.GetSessionEnumerator()?;
                manager.RegisterSessionNotification(&doorbell)?;
            }
            self.rooms.push(Room {
                place,
                device,
                manager,
                doorbell,
            });
        }
        self.rooms.retain(|room| present.contains(&room.place));
        self.known.retain(|voice| present.contains(&voice.place));
        Ok(())
    }

    pub fn active(&self) -> Option<&Voice> {
        self.known.iter().find(|voice| voice.is_active())
    }

    pub fn leader(&self) -> Option<&Voice> {
        self.active().or_else(|| self.known.first())
    }

    pub fn any_active(&self) -> bool {
        self.active().is_some()
    }

    pub fn whisper(&self) {
        for voice in &self.known {
            let _ = voice.set_strength(WHISPER);
        }
    }

    pub fn speak_up(&self) -> bool {
        !self.known.is_empty()
            && self
                .known
                .iter()
                .map(|voice| voice.set_strength(1.0))
                .all(|outcome| outcome.is_ok())
    }

    pub fn output_name(&self) -> Option<String> {
        let device = match self.leader() {
            Some(voice) => voice.device.clone(),
            None => unsafe { self.devices.GetDefaultAudioEndpoint(eRender, eConsole) }.ok()?,
        };
        unsafe {
            let properties = device.OpenPropertyStore(STGM_READ).ok()?;
            let name = properties.GetValue(&raw const FRIENDLY_NAME).ok()?;
            Some(owned(PropVariantToStringAlloc(&raw const name).ok()?))
        }
    }
}

fn owned(text: PWSTR) -> String {
    let copy = unsafe { text.to_string() }.unwrap_or_default();
    unsafe { CoTaskMemFree(Some(text.0.cast())) };
    copy
}
