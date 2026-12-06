//! Is music playing, and how loud? Used for the cat's headphones and swaying.
//!
//! Nothing is recorded: no audio is captured or analysed (on GNOME any capture, even of the
//! output monitor, shows the microphone indicator). Only playback state and volume levels are read:
//!
//! - Linux: MPRIS players on the session bus (browsers, Spotify, VLC, …) plus the PulseAudio /
//!   PipeWire playback streams from `pactl`. Streams of apps that have an MPRIS player are judged by
//!   MPRIS (a paused browser tab can keep its stream open); other streams (games, calls, mpv) count
//!   while they are not corked. Loudness = output device volume × stream volume × player volume.
//! - Windows: the output device's peak meter (a level meter, not a capture) tells whether anything
//!   is audible; loudness = the system volume.
//! - macOS: CoreAudio "the output device is running somewhere"; loudness = the system volume.
//!
//! Loudness is 0…1 as on the volume slider; from 0.5 the cat counts it as loud.

use std::sync::Mutex;
use std::time::{Duration, Instant};

/// The last state sent to the cat: (playing, loudness). Sent again to a restarted cat process.
pub static LAST: Mutex<(bool, f32)> = Mutex::new((false, 0.0));

/// Sound must last this long before the headphones go on (not for a notification beep)…
const ON_AFTER: Duration = Duration::from_millis(1200);
/// …and be gone this long before they come off (pauses between tracks).
const OFF_AFTER: Duration = Duration::from_millis(4000);

/// Turns the raw "something is playing right now" into a steady on/off.
#[derive(Default)]
struct Debounce {
    since: Option<Instant>,
    last: Option<Instant>,
}

impl Debounce {
    fn update(&mut self, playing: bool, now: Instant) -> bool {
        if playing {
            self.since.get_or_insert(now);
            self.last = Some(now);
        } else if self.last.map_or(true, |l| now - l > OFF_AFTER) {
            self.since = None;
        }
        self.since.map_or(false, |s| now - s >= ON_AFTER)
    }
}

pub struct Detector {
    debounce: Debounce,
    level: f32,
    sys: imp::Sys,
}

impl Detector {
    /// How often to sample while the cat is shown and the feature is on.
    pub const INTERVAL: Duration = imp::INTERVAL;

    pub fn new() -> Self {
        Self { debounce: Debounce::default(), level: 0.0, sys: imp::Sys::new() }
    }

    /// (playing, loudness 0…1)
    pub fn sample(&mut self) -> (bool, f32) {
        let now = Instant::now();
        let (playing, level) = self.sys.sample().unwrap_or((false, 0.0));
        if playing {
            self.level = level;
        }
        let on = self.debounce.update(playing && level > 0.01, now);
        (on, if on { (self.level * 100.0).round() / 100.0 } else { 0.0 })
    }

    /// The feature was turned off or the cat hidden: start over.
    pub fn reset(&mut self) {
        self.debounce = Debounce::default();
    }
}

/* ---------- Linux: MPRIS + pactl ---------- */
#[cfg(target_os = "linux")]
mod imp {
    use serde_json::Value;
    use std::collections::HashSet;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};
    use zbus::blocking::Connection;
    use zbus::zvariant::OwnedValue;

    pub const INTERVAL: Duration = Duration::from_millis(1000);

    pub struct Sys {
        bus: Option<Connection>,
        retry_at: Instant,
    }

    struct Player {
        playing: bool,
        volume: f64,
        pid: Option<u32>,
        binary: Option<String>,
    }

    fn pactl(args: &[&str]) -> Option<Value> {
        let out = Command::new("pactl")
            .args(["-f", "json"])
            .args(args)
            .env("LC_ALL", "C")
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .ok()?;
        serde_json::from_slice(&out.stdout).ok()
    }

    /// The loudest channel of a pactl volume object, 1.0 = 100 %.
    fn volume(v: &Value) -> f64 {
        v.as_object().map_or(1.0, |chans| {
            chans.values().filter_map(|c| c["value"].as_f64()).fold(0.0, f64::max) / 65536.0
        })
    }

    impl Sys {
        pub fn new() -> Self {
            Self { bus: None, retry_at: Instant::now() }
        }

        fn bus(&mut self) -> Option<&Connection> {
            if self.bus.is_none() && Instant::now() >= self.retry_at {
                self.bus = zbus::blocking::connection::Builder::session()
                    .and_then(|b| b.method_timeout(Duration::from_millis(400)).build())
                    .ok();
                if self.bus.is_none() {
                    self.retry_at = Instant::now() + Duration::from_secs(10);
                }
            }
            self.bus.as_ref()
        }

        fn players(&mut self) -> Vec<Player> {
            let Some(bus) = self.bus() else { return vec![] };
            let names: Vec<String> = match bus
                .call_method(Some("org.freedesktop.DBus"), "/org/freedesktop/DBus", Some("org.freedesktop.DBus"), "ListNames", &())
                .and_then(|m| m.body().deserialize::<Vec<String>>())
            {
                Ok(n) => n,
                Err(_) => {
                    self.bus = None;
                    return vec![];
                }
            };
            names
                .into_iter()
                .filter(|n| n.starts_with("org.mpris.MediaPlayer2."))
                .map(|name| {
                    let prop = |p: &str| -> Option<OwnedValue> {
                        bus.call_method(
                            Some(name.as_str()),
                            "/org/mpris/MediaPlayer2",
                            Some("org.freedesktop.DBus.Properties"),
                            "Get",
                            &("org.mpris.MediaPlayer2.Player", p),
                        )
                        .ok()?
                        .body()
                        .deserialize::<OwnedValue>()
                        .ok()
                    };
                    let playing = prop("PlaybackStatus").and_then(|v| String::try_from(v).ok()).map_or(false, |s| s == "Playing");
                    let volume = prop("Volume").and_then(|v| f64::try_from(v).ok()).unwrap_or(1.0).clamp(0.0, 1.0);
                    let pid = bus
                        .call_method(
                            Some("org.freedesktop.DBus"),
                            "/org/freedesktop/DBus",
                            Some("org.freedesktop.DBus"),
                            "GetConnectionUnixProcessID",
                            &(name.as_str(),),
                        )
                        .ok()
                        .and_then(|m| m.body().deserialize::<u32>().ok());
                    let binary = pid.and_then(|p| std::fs::read_to_string(format!("/proc/{p}/comm")).ok()).map(|s| s.trim().to_string());
                    Player { playing, volume, pid, binary }
                })
                .collect()
        }

        pub fn sample(&mut self) -> Option<(bool, f32)> {
            let players = self.players();
            let sinks = pactl(&["list", "sinks"]);
            let inputs = pactl(&["list", "sink-inputs"]);
            let default_sink = pactl(&["info"]).and_then(|i| i["default_sink_name"].as_str().map(String::from));

            // output devices: index -> volume (0 if muted)
            let sink_vol = |pred: &dyn Fn(&Value) -> bool| -> Option<f64> {
                sinks.as_ref()?.as_array()?.iter().find(|s| pred(s)).map(|s| {
                    if s["mute"].as_bool().unwrap_or(false) { 0.0 } else { volume(&s["volume"]) }
                })
            };
            let default_vol = sink_vol(&|s| default_sink.as_deref().map_or(false, |d| s["name"].as_str() == Some(d)));

            let pids: HashSet<u32> = players.iter().filter_map(|p| p.pid).collect();
            let bins: HashSet<&str> = players.iter().filter_map(|p| p.binary.as_deref()).collect();
            let player_playing = players.iter().any(|p| p.playing);
            let player_vol = players.iter().filter(|p| p.playing).map(|p| p.volume).fold(0.0, f64::max);

            // playback streams that are not paused and not muted (and not notification sounds)
            let mut other = 0.0_f64; // loudest stream of an app without an MPRIS player
            let mut covered = 0.0_f64; // loudest stream of an app with an MPRIS player
            let mut any_covered = false;
            let mut has_other = false;
            for s in inputs.as_ref().and_then(|v| v.as_array()).into_iter().flatten() {
                let props = &s["properties"];
                if s["corked"].as_bool().unwrap_or(false) || s["mute"].as_bool().unwrap_or(false) {
                    continue;
                }
                if matches!(props["media.role"].as_str(), Some("event" | "notification" | "a11y")) {
                    continue;
                }
                let dev = s["sink"].as_u64();
                let out = sink_vol(&|k| k["index"].as_u64() == dev).or(default_vol).unwrap_or(1.0);
                let v = volume(&s["volume"]) * out;
                let pid = props["application.process.id"].as_str().and_then(|p| p.parse::<u32>().ok());
                let bin = props["application.process.binary"].as_str();
                if pid.map_or(false, |p| pids.contains(&p)) || bin.map_or(false, |b| bins.contains(b)) {
                    covered = covered.max(v);
                    any_covered = true;
                } else {
                    other = other.max(v);
                    has_other |= v > 0.0;
                }
            }

            let player_level = if !player_playing {
                0.0
            } else if any_covered {
                covered * player_vol
            } else {
                // no stream info (no pactl): the system volume
                default_vol.unwrap_or(1.0) * player_vol
            };
            let playing = player_playing || has_other;
            let level = player_level.max(if has_other { other } else { 0.0 });
            Some((playing, level.clamp(0.0, 1.0) as f32))
        }
    }

}

/* ---------- Windows: peak meter + system volume ---------- */
#[cfg(windows)]
mod imp {
    use std::time::{Duration, Instant};
    use windows::Win32::Media::Audio::Endpoints::{IAudioEndpointVolume, IAudioMeterInformation};
    use windows::Win32::Media::Audio::{eConsole, eRender, IMMDeviceEnumerator, MMDeviceEnumerator};
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED};

    pub const INTERVAL: Duration = Duration::from_millis(250);

    pub struct Sys {
        dev: Option<(IAudioMeterInformation, IAudioEndpointVolume)>,
        /// the default device can change: look it up again every few seconds
        refresh_at: Instant,
    }

    impl Sys {
        pub fn new() -> Self {
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            }
            Self { dev: None, refresh_at: Instant::now() }
        }

        fn open() -> Option<(IAudioMeterInformation, IAudioEndpointVolume)> {
            unsafe {
                let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
                let dev = en.GetDefaultAudioEndpoint(eRender, eConsole).ok()?;
                let meter: IAudioMeterInformation = dev.Activate(CLSCTX_ALL, None).ok()?;
                let vol: IAudioEndpointVolume = dev.Activate(CLSCTX_ALL, None).ok()?;
                Some((meter, vol))
            }
        }

        pub fn sample(&mut self) -> Option<(bool, f32)> {
            if self.dev.is_none() || Instant::now() >= self.refresh_at {
                self.dev = Self::open();
                self.refresh_at = Instant::now() + Duration::from_secs(3);
            }
            let (meter, vol) = self.dev.as_ref()?;
            let r = unsafe {
                let peak = meter.GetPeakValue().ok()?;
                let muted = vol.GetMute().ok()?.as_bool();
                let level = vol.GetMasterVolumeLevelScalar().ok()?;
                (peak > 0.003 && !muted, if muted { 0.0 } else { level })
            };
            Some(r)
        }
    }
}

/* ---------- macOS: CoreAudio ---------- */
#[cfg(target_os = "macos")]
mod imp {
    use std::ffi::c_void;
    use std::time::Duration;

    pub const INTERVAL: Duration = Duration::from_millis(1000);

    #[repr(C)]
    struct Addr {
        selector: u32,
        scope: u32,
        element: u32,
    }

    #[link(name = "CoreAudio", kind = "framework")]
    extern "C" {
        fn AudioObjectHasProperty(id: u32, addr: *const Addr) -> u8;
        fn AudioObjectGetPropertyData(id: u32, addr: *const Addr, qsize: u32, q: *const c_void, size: *mut u32, data: *mut c_void) -> i32;
    }

    const fn cc(s: &[u8; 4]) -> u32 {
        (s[0] as u32) << 24 | (s[1] as u32) << 16 | (s[2] as u32) << 8 | s[3] as u32
    }
    const SYSTEM: u32 = 1;
    const GLOBAL: u32 = cc(b"glob");
    const OUTPUT: u32 = cc(b"outp");
    const DEFAULT_OUTPUT: u32 = cc(b"dOut");
    const RUNNING_SOMEWHERE: u32 = cc(b"gone");
    const VIRTUAL_MAIN_VOLUME: u32 = cc(b"vmvc");
    const VOLUME: u32 = cc(b"volm");
    const MUTE: u32 = cc(b"mute");

    fn get<T: Copy + Default>(id: u32, selector: u32, scope: u32, element: u32) -> Option<T> {
        let a = Addr { selector, scope, element };
        let mut v = T::default();
        let mut size = std::mem::size_of::<T>() as u32;
        unsafe {
            if AudioObjectHasProperty(id, &a) == 0 {
                return None;
            }
            (AudioObjectGetPropertyData(id, &a, 0, std::ptr::null(), &mut size, &mut v as *mut T as *mut c_void) == 0).then_some(v)
        }
    }

    pub struct Sys;

    impl Sys {
        pub fn new() -> Self {
            Sys
        }

        pub fn sample(&mut self) -> Option<(bool, f32)> {
            let dev: u32 = get(SYSTEM, DEFAULT_OUTPUT, GLOBAL, 0)?;
            let running = get::<u32>(dev, RUNNING_SOMEWHERE, GLOBAL, 0).unwrap_or(0) != 0;
            let muted = get::<u32>(dev, MUTE, OUTPUT, 0).unwrap_or(0) != 0;
            let vol = get::<f32>(dev, VIRTUAL_MAIN_VOLUME, OUTPUT, 0)
                .or_else(|| get::<f32>(dev, VOLUME, OUTPUT, 0))
                .or_else(|| get::<f32>(dev, VOLUME, OUTPUT, 1))
                .unwrap_or(1.0);
            Some((running && !muted, if muted { 0.0 } else { vol }))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debounce_ignores_short_sounds_and_bridges_gaps() {
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        let mut d = Debounce::default();
        assert!(!d.update(true, at(0)));
        assert!(!d.update(true, at(1000)));
        assert!(d.update(true, at(1300)));
        // a short pause between tracks keeps it on
        assert!(d.update(false, at(3000)));
        assert!(d.update(false, at(5000)));
        // a long one turns it off
        assert!(!d.update(false, at(6000)));
        // a short beep does not turn it on
        assert!(!d.update(true, at(7000)));
        assert!(!d.update(false, at(7500)));
        assert!(!d.update(false, at(12000)));
        assert!(!d.update(true, at(12100)));
    }

    /// What the detector sees right now: cargo test --lib live_music -- --ignored --nocapture
    #[test]
    #[ignore]
    fn live_music() {
        let mut sys = imp::Sys::new();
        for _ in 0..3 {
            let t = std::time::Instant::now();
            println!("playing, loudness: {:?} in {:?}", sys.sample(), t.elapsed());
            std::thread::sleep(Detector::INTERVAL);
        }
    }
}
