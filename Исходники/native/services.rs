use crate::platform::*;
use std::sync::mpsc::{self, Receiver, Sender};
use windows::{
    core::{w, BSTR, VARIANT},
    Devices::Radios::*,
    Media::Control::*,
    Storage::Streams::DataReader,
    Win32::{
        Media::Audio::{Endpoints::IAudioEndpointVolume, *},
        System::{Com::*, Wmi::*},
    },
};
pub fn volume(set: Option<i32>, toggle: bool) -> (i32, bool) {
    let read = || unsafe {
        let e: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let d = e.GetDefaultAudioEndpoint(eRender, eMultimedia).ok()?;
        let v: IAudioEndpointVolume = d.Activate(CLSCTX_ALL, None).ok()?;
        if let Some(x) = set {
            v.SetMasterVolumeLevelScalar(x.clamp(0, 100) as f32 / 100., std::ptr::null())
                .ok()?;
            v.SetMute(false, std::ptr::null()).ok()?;
        }
        if toggle {
            v.SetMute(!v.GetMute().ok()?.as_bool(), std::ptr::null())
                .ok()?;
        }
        Some((
            (v.GetMasterVolumeLevelScalar().ok()? * 100.).round() as i32,
            v.GetMute().ok()?.as_bool(),
        ))
    };
    read().unwrap_or((-1, false))
}
unsafe fn brightness(set: Option<i32>) -> Option<i32> {
    let locator: IWbemLocator = CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER).ok()?;
    let nil = BSTR::new();
    let root = BSTR::from("ROOT\\WMI");
    let svc = locator
        .ConnectServer(&root, &nil, &nil, &nil, 0, &nil, None)
        .ok()?;
    let q = if set.is_some() {
        "SELECT * FROM WmiMonitorBrightnessMethods WHERE Active=TRUE"
    } else {
        "SELECT * FROM WmiMonitorBrightness WHERE Active=TRUE"
    };
    let rows = svc
        .ExecQuery(
            &BSTR::from("WQL"),
            &BSTR::from(q),
            WBEM_FLAG_FORWARD_ONLY,
            None,
        )
        .ok()?;
    let mut buf = [None];
    let mut n = 0;
    rows.Next(1800, &mut buf, &mut n).ok().ok()?;
    let row = buf[0].take()?;
    let mut v = VARIANT::default();
    if let Some(x) = set {
        row.Get(w!("__PATH"), 0, &mut v, None, None).ok()?;
        let path = BSTR::try_from(&v).ok()?;
        let mut obj = None;
        svc.GetObject(
            &BSTR::from("WmiMonitorBrightnessMethods"),
            WBEM_FLAG_RETURN_WBEM_COMPLETE,
            None,
            Some(&mut obj),
            None,
        )
        .ok()?;
        let mut sig = None;
        obj?.GetMethod(w!("WmiSetBrightness"), 0, &mut sig, std::ptr::null_mut())
            .ok()?;
        let input = sig?.SpawnInstance(0).ok()?;
        input.Put(w!("Timeout"), 0, &VARIANT::from(1i32), 0).ok()?;
        input
            .Put(w!("Brightness"), 0, &VARIANT::from(x as u8), 0)
            .ok()?;
        svc.ExecMethod(
            &path,
            &BSTR::from("WmiSetBrightness"),
            WBEM_FLAG_RETURN_WBEM_COMPLETE,
            None,
            &input,
            None,
            None,
        )
        .ok()?;
        return Some(x);
    }
    row.Get(w!("CurrentBrightness"), 0, &mut v, None, None)
        .ok()?;
    i32::try_from(&v).ok()
}
#[derive(Default)]
pub struct Media {
    pub title: String,
    pub artist: String,
    pub playing: bool,
    pub pos: i64,
    pub end: i64,
    pub art: Vec<u8>,
    pub stamp: i64,
}
fn media(cmd: i32, previous: &mut String) -> Option<Media> {
    let manager = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
        .ok()?
        .get()
        .ok()?;
    let s = manager.GetCurrentSession().ok()?;
    match cmd {
        1 => {
            s.TrySkipPreviousAsync().ok()?.get().ok()?;
        }
        2 => {
            s.TryTogglePlayPauseAsync().ok()?.get().ok()?;
        }
        3 => {
            s.TrySkipNextAsync().ok()?.get().ok()?;
        }
        1000..=2000 => {
            let end = s.GetTimelineProperties().ok()?.EndTime().ok()?.Duration;
            s.TryChangePlaybackPositionAsync((end / 1000) * (cmd - 1000) as i64)
                .ok()?
                .get()
                .ok()?;
        }
        _ => {}
    }
    let props = s.TryGetMediaPropertiesAsync().ok()?.get().ok()?;
    let title = props.Title().ok()?.to_string();
    let artist = props.Artist().ok()?.to_string();
    let mut art = vec![];
    let key = format!("{title} {artist}");
    if key != *previous {
        *previous = key;
        if let Some(stream) = props
            .Thumbnail()
            .ok()
            .and_then(|p| p.OpenReadAsync().ok()?.get().ok())
        {
            let len = stream.Size().unwrap_or(0);
            if len > 0 && len <= 4_000_000 {
                if let Some(reader) = stream
                    .GetInputStreamAt(0)
                    .ok()
                    .and_then(|st| DataReader::CreateDataReader(&st).ok())
                {
                    if reader
                        .LoadAsync(len as u32)
                        .ok()
                        .and_then(|op| op.get().ok())
                        == Some(len as u32)
                    {
                        art.resize(len as usize, 0);
                        if reader.ReadBytes(&mut art).is_err() {
                            art.clear();
                        }
                    }
                }
            }
        }
    }
    let playing = s.GetPlaybackInfo().ok()?.PlaybackStatus().ok()?
        == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
    let line = s.GetTimelineProperties().ok();
    let pos = line
        .as_ref()
        .and_then(|p| p.Position().ok())
        .map(|v| v.Duration / 10000)
        .unwrap_or(0);
    let end = line
        .and_then(|p| p.EndTime().ok())
        .map(|v| v.Duration / 10000)
        .unwrap_or(0);
    Some(Media {
        title,
        artist,
        playing,
        pos,
        end,
        art,
        stamp: time(),
    })
}
pub enum Request {
    Light(Option<i32>),
    Player(i32),
    Radio,
}
pub enum Reply {
    Light(i32),
    Player(Option<Media>),
    Radio(bool),
}
pub fn worker() -> (Sender<Request>, Receiver<Reply>) {
    let (tx, rx) = mpsc::channel();
    let (send, recv) = mpsc::channel();
    std::thread::spawn(move || {
        unsafe {
            RoInitialize(1);
        }
        let mut prev = String::new();
        for request in rx {
            let reply = match request {
                Request::Light(x) => Reply::Light(unsafe { brightness(x) }.unwrap_or(-1)),
                Request::Player(n) => {
                    let v = media(n, &mut prev);
                    if v.is_none() {
                        prev.clear();
                    }
                    Reply::Player(v)
                }
                Request::Radio => Reply::Radio(
                    Radio::GetRadiosAsync()
                        .ok()
                        .and_then(|op| op.get().ok())
                        .is_some_and(|radios| {
                            radios.into_iter().any(|r| {
                                r.Kind().ok() == Some(RadioKind::Bluetooth)
                                    && r.State().ok() == Some(RadioState::On)
                            })
                        }),
                ),
            };
            if send.send(reply).is_err() {
                break;
            }
        }
    });
    (tx, recv)
}
