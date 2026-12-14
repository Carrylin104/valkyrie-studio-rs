//! Real-time Windows WASAPI Loopback 32-band FFT + Windows SMTC Media Metadata & Album Art.

use std::f32::consts::PI;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use image::{imageops, RgbImage};
use rustfft::{num_complex::Complex, FftPlanner};
use serde::Serialize;
use windows::core::GUID;
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus,
};
use windows::Storage::Streams::DataReader;
use windows::Win32::Media::Audio::{
    eConsole, eRender, IAudioCaptureClient, IAudioClient, IMMDeviceEnumerator, MMDeviceEnumerator,
    AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK, WAVEFORMATEX, WAVEFORMATEXTENSIBLE,
};
use windows::Win32::Media::KernelStreaming::WAVE_FORMAT_EXTENSIBLE;

/// Standard `KSDATAFORMAT_SUBTYPE_IEEE_FLOAT` ({00000003-0000-0010-8000-00aa00389b71})
const KSDATAFORMAT_SUBTYPE_IEEE_FLOAT: GUID =
    GUID::from_u128(0x00000003_0000_0010_8000_00aa00389b71);
use windows::Win32::Media::Multimedia::WAVE_FORMAT_IEEE_FLOAT;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
    COINIT_MULTITHREADED,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    keybd_event, KEYEVENTF_KEYUP, VK_MEDIA_NEXT_TRACK, VK_MEDIA_PLAY_PAUSE, VK_MEDIA_PREV_TRACK,
    VK_VOLUME_DOWN, VK_VOLUME_MUTE, VK_VOLUME_UP,
};

#[derive(Debug, Clone, Serialize)]
pub struct AudioPublicSnapshot {
    pub active: bool,
    pub lyrics: [String; 2],
    pub has_lyrics: bool,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub app: String,
    pub status: String,
    pub position: f64,
    pub duration: f64,
    pub has_thumbnail: bool,
    pub accent_rgb: [u8; 3],
    pub bands: Vec<f32>,
    pub peaks: Vec<f32>,
    pub bass: f32,
    pub rms: f32,
    pub wasapi_live: bool,
    pub wasapi_device: String,
}

#[derive(Clone)]
pub struct AudioSnapshot {
    pub public: AudioPublicSnapshot,
    pub thumbnail: Option<Arc<RgbImage>>,
    pub thumb_id: u64,
}

struct AudioState {
    lyrics: super::lyrics::Lyrics,
    track_key: String,
    bands: Vec<f32>,
    peaks: Vec<f32>,
    bass: f32,
    rms: f32,
    wasapi_active: bool,
    wasapi_device: String,
    last_audio_t: Option<Instant>,

    active: bool,
    title: String,
    artist: String,
    album: String,
    app: String,
    status: String,
    position: f64,
    duration: f64,
    thumbnail: Option<Arc<RgbImage>>,
    thumb_id: u64,
    accent_rgb: [u8; 3],
    last_update_unix: f64,
}

pub struct AudioSmtcProvider {
    num_bands: usize,
    running: Arc<AtomicBool>,
    state: Arc<Mutex<AudioState>>,
    start_instant: Instant,
    spectrum_until: AtomicU64,
    metadata_until: AtomicU64,
}

fn unix_now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

fn extract_accent_color(img: &RgbImage) -> [u8; 3] {
    let small = imageops::resize(img, 24, 24, imageops::FilterType::Triangle);
    let mut best_score = -1.0f32;
    let mut best = [0u8, 225, 255];
    for p in small.pixels() {
        let r = p[0] as f32;
        let g = p[1] as f32;
        let b = p[2] as f32;
        let mx = r.max(g).max(b);
        let mn = r.min(g).min(b);
        let sat = if mx > 1.0 { (mx - mn) / mx } else { 0.0 };
        let score = sat * (mx / 255.0);
        if score > best_score {
            best_score = score;
            best = [p[0], p[1], p[2]];
        }
    }
    if best[0].max(best[1]).max(best[2]) < 120 {
        return [0, 225, 255];
    }
    [
        ((best[0] as f32) * 1.15).min(255.0) as u8,
        ((best[1] as f32) * 1.15).min(255.0) as u8,
        ((best[2] as f32) * 1.15).min(255.0) as u8,
    ]
}

pub fn send_media_key(vk_code: u8) {
    unsafe {
        keybd_event(vk_code, 0, Default::default(), 0);
        thread::sleep(Duration::from_millis(20));
        keybd_event(vk_code, 0, KEYEVENTF_KEYUP, 0);
    }
}

impl AudioSmtcProvider {
    pub fn new(num_bands: usize) -> Arc<Self> {
        Arc::new(Self {
            num_bands,
            running: Arc::new(AtomicBool::new(false)),
            start_instant: Instant::now(),
            spectrum_until: AtomicU64::new(0),
            metadata_until: AtomicU64::new(0),
            state: Arc::new(Mutex::new(AudioState {
                lyrics: Default::default(),
                track_key: String::new(),
                bands: vec![0.0; num_bands],
                peaks: vec![0.0; num_bands],
                bass: 0.0,
                rms: 0.0,
                wasapi_active: false,
                wasapi_device: String::new(),
                last_audio_t: None,
                active: false,
                title: "等待播放音乐 / 视频".into(),
                artist: "等待 Windows 媒体会话".into(),
                album: String::new(),
                app: "System".into(),
                status: "STOPPED".into(),
                position: 0.0,
                duration: 0.0,
                thumbnail: None,
                thumb_id: 0,
                accent_rgb: [0, 225, 255],
                last_update_unix: unix_now(),
            })),
        })
    }

    pub fn start(self: &Arc<Self>) {
        if self.running.swap(true, Ordering::SeqCst) {
            return;
        }
        let me_w = Arc::clone(self);
        let _ = thread::Builder::new()
            .name("WasapiFFT".into())
            .spawn(move || me_w.wasapi_loop());

        let me_s = Arc::clone(self);
        let _ = thread::Builder::new()
            .name("SmtcPoller".into())
            .spawn(move || me_s.smtc_loop());
    }

    pub fn stop(&self) {
        self.running.store(false, Ordering::SeqCst);
    }

    // A short demand lease lets the last view go away without having to coordinate readers.
    pub fn request_audio(&self, spectrum: bool) {
        let until = self.start_instant.elapsed().as_millis() as u64 + 3500;
        self.metadata_until.store(until, Ordering::Relaxed);
        if spectrum {
            self.spectrum_until.store(until, Ordering::Relaxed);
        }
    }
    fn active(&self, lease: &AtomicU64) -> bool {
        self.start_instant.elapsed().as_millis() < (lease.load(Ordering::Relaxed) as u128)
    }
    pub fn media_action(&self, action: &str) {
        let vk = match action {
            "play_pause" => Some(VK_MEDIA_PLAY_PAUSE.0 as u8),
            "next" => Some(VK_MEDIA_NEXT_TRACK.0 as u8),
            "prev" => Some(VK_MEDIA_PREV_TRACK.0 as u8),
            "mute" => Some(VK_VOLUME_MUTE.0 as u8),
            "vol_up" => Some(VK_VOLUME_UP.0 as u8),
            "vol_down" => Some(VK_VOLUME_DOWN.0 as u8),
            _ => None,
        };
        if let Some(code) = vk {
            send_media_key(code);
        }
    }

    pub fn import_lyrics(&self, title: &str, artist: &str, raw: &str) -> Result<(), String> {
        let key = {
            let s = self.state.lock().unwrap();
            if !s.active || s.title != title || s.artist != artist || s.track_key.is_empty() {
                return Err("曲目已改变，请在播放时重新选择歌词文件".into());
            }
            s.track_key.clone()
        };
        let lyrics = super::lyrics::Lyrics::import(&key, raw)?;
        let mut s = self.state.lock().unwrap();
        if s.track_key == key {
            s.lyrics = lyrics;
        }
        Ok(())
    }
    pub fn snapshot(&self) -> AudioSnapshot {
        let now_sec = self.start_instant.elapsed().as_secs_f32();
        let st = self.state.lock().unwrap();

        let has_live_audio = st
            .last_audio_t
            .map(|t| t.elapsed() < Duration::from_secs(2))
            .unwrap_or(false);

        let (bands, peaks, bass) = if has_live_audio {
            (st.bands.clone(), st.peaks.clone(), st.bass)
        } else {
            // Smooth idle / breathing fallback when output is silent
            let amp = if st.status == "PLAYING" { 0.55 } else { 0.12 };
            let mut b = Vec::with_capacity(self.num_bands);
            for i in 0..self.num_bands {
                let fi = i as f32;
                let v = (0.45
                    + 0.35 * (now_sec * 4.2 + fi * 0.38).sin()
                    + 0.20 * (now_sec * 6.8 - fi * 0.25).cos())
                    * amp
                    * (1.0 - fi / 42.0);
                b.push(v.clamp(0.04, 0.95));
            }
            let p: Vec<f32> = b.iter().map(|&v| (v + 0.06).min(1.0)).collect();
            let bs = b.iter().take(5).sum::<f32>() / 5.0;
            (b, p, bs)
        };

        let mut pos = st.position;
        if st.status == "PLAYING" && st.duration > 0.0 {
            let dt = (unix_now() - st.last_update_unix).clamp(0.0, 3.0);
            pos = (pos + dt).min(st.duration);
        }

        AudioSnapshot {
            public: AudioPublicSnapshot {
                active: st.active,
                has_lyrics: st.active && st.lyrics.available(),
                lyrics: if st.active {
                    st.lyrics.at(pos)
                } else {
                    Default::default()
                },
                title: st.title.clone(),
                artist: st.artist.clone(),
                album: st.album.clone(),
                app: st.app.clone(),
                status: st.status.clone(),
                position: pos,
                duration: st.duration,
                has_thumbnail: st.thumbnail.is_some(),
                accent_rgb: st.accent_rgb,
                bands,
                peaks,
                bass,
                rms: st.rms,
                wasapi_live: st.wasapi_active && has_live_audio,
                wasapi_device: st.wasapi_device.clone(),
            },
            thumbnail: st.thumbnail.clone(),
            thumb_id: st.thumb_id,
        }
    }

    fn wasapi_loop(&self) {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }

        const FFT_SIZE: usize = 1024;
        let mut planner = FftPlanner::<f32>::new();
        let fft = planner.plan_fft_forward(FFT_SIZE);
        let hann: Vec<f32> = (0..FFT_SIZE)
            .map(|i| 0.5 * (1.0 - (2.0 * PI * i as f32 / (FFT_SIZE - 1) as f32).cos()))
            .collect();

        while self.running.load(Ordering::SeqCst) {
            if !self.active(&self.spectrum_until) {
                thread::sleep(Duration::from_millis(220));
                continue;
            }
            if let Err(_e) = self.run_wasapi_session(&fft, &hann) {
                self.state.lock().unwrap().wasapi_active = false;
                thread::sleep(Duration::from_millis(2500));
            }
        }

        unsafe {
            CoUninitialize();
        }
    }

    fn run_wasapi_session(
        &self,
        fft: &Arc<dyn rustfft::Fft<f32>>,
        hann: &[f32],
    ) -> Result<(), String> {
        const FFT_SIZE: usize = 1024;
        unsafe {
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                    .map_err(|e| e.to_string())?;
            let device = enumerator
                .GetDefaultAudioEndpoint(eRender, eConsole)
                .map_err(|e| e.to_string())?;

            let dev_name: String = device
                .GetId()
                .ok()
                .map(|pw| {
                    let s = pw.to_string().unwrap_or_default();
                    CoTaskMemFree(Some(pw.0 as *const _));
                    if s.is_empty() {
                        "WASAPI Loopback".into()
                    } else {
                        "WASAPI Loopback (默认输出)".into()
                    }
                })
                .unwrap_or_else(|| "WASAPI Loopback".into());

            let audio_client: IAudioClient = device
                .Activate(CLSCTX_ALL, None)
                .map_err(|e| e.to_string())?;

            let mix_fmt_ptr = audio_client.GetMixFormat().map_err(|e| e.to_string())?;
            if mix_fmt_ptr.is_null() {
                return Err("Null mix format".into());
            }
            let wf: WAVEFORMATEX = *mix_fmt_ptr;
            let channels = (wf.nChannels as usize).max(1);
            let sample_rate = (wf.nSamplesPerSec as f32).max(8000.0);
            let bits = wf.wBitsPerSample;
            let is_float = if wf.wFormatTag as u32 == WAVE_FORMAT_IEEE_FLOAT {
                true
            } else if wf.wFormatTag as u32 == WAVE_FORMAT_EXTENSIBLE {
                let ext = *(mix_fmt_ptr as *const WAVEFORMATEXTENSIBLE);
                let sub = ext.SubFormat;
                sub == KSDATAFORMAT_SUBTYPE_IEEE_FLOAT
            } else {
                false
            };

            let init_res = audio_client.Initialize(
                AUDCLNT_SHAREMODE_SHARED,
                AUDCLNT_STREAMFLAGS_LOOPBACK,
                1_000_000, // 100ms buffer
                0,
                mix_fmt_ptr,
                None,
            );
            CoTaskMemFree(Some(mix_fmt_ptr as *const _));
            init_res.map_err(|e| e.to_string())?;

            let capture: IAudioCaptureClient =
                audio_client.GetService().map_err(|e| e.to_string())?;

            audio_client.Start().map_err(|e| e.to_string())?;

            {
                let mut st = self.state.lock().unwrap();
                st.wasapi_active = true;
                st.wasapi_device = format!("{dev_name} · {}Hz", sample_rate as u32);
            }

            // Precompute log-spaced frequency bin slices (40Hz .. 16kHz)
            let half = FFT_SIZE / 2;
            let f_min = 40.0f32;
            let f_max = 16000.0f32.min(sample_rate * 0.45);
            let mut bin_slices = Vec::with_capacity(self.num_bands);
            for i in 0..self.num_bands {
                let t0 = i as f32 / self.num_bands as f32;
                let t1 = (i + 1) as f32 / self.num_bands as f32;
                let hz0 = f_min * (f_max / f_min).powf(t0);
                let hz1 = f_min * (f_max / f_min).powf(t1);
                let lo = ((hz0 * FFT_SIZE as f32) / sample_rate).floor() as usize;
                let hi = (((hz1 * FFT_SIZE as f32) / sample_rate).ceil() as usize)
                    .max(lo + 1)
                    .min(half);
                bin_slices.push((lo.min(half - 1), hi));
            }

            let mut ring: Vec<f32> = Vec::with_capacity(FFT_SIZE * 2);
            let mut fft_buf = vec![
                Complex {
                    re: 0.0f32,
                    im: 0.0f32
                };
                FFT_SIZE
            ];
            let mut smooth = vec![0.0f32; self.num_bands];
            let mut peaks = vec![0.0f32; self.num_bands];
            let mut agc_peak = 0.25f32;

            while self.running.load(Ordering::SeqCst) && self.active(&self.spectrum_until) {
                let mut packet_len = capture.GetNextPacketSize().map_err(|e| e.to_string())?;
                if packet_len == 0 {
                    thread::sleep(Duration::from_millis(12));
                    continue;
                }

                while packet_len > 0 && self.running.load(Ordering::SeqCst) {
                    let mut data_ptr = std::ptr::null_mut();
                    let mut num_frames = 0u32;
                    let mut flags = 0u32;
                    capture
                        .GetBuffer(&mut data_ptr, &mut num_frames, &mut flags, None, None)
                        .map_err(|e| e.to_string())?;

                    if !data_ptr.is_null() && num_frames > 0 {
                        let nf = num_frames as usize;
                        if (flags & 0x2) != 0 {
                            // AUDCLNT_BUFFERFLAGS_SILENT
                            ring.extend(std::iter::repeat(0.0).take(nf));
                        } else if is_float && bits == 32 {
                            let slice =
                                std::slice::from_raw_parts(data_ptr as *const f32, nf * channels);
                            for fr in slice.chunks_exact(channels) {
                                let sum: f32 = fr.iter().sum();
                                ring.push(sum / channels as f32);
                            }
                        } else if bits == 16 {
                            let slice =
                                std::slice::from_raw_parts(data_ptr as *const i16, nf * channels);
                            for fr in slice.chunks_exact(channels) {
                                let sum: f32 = fr.iter().map(|&x| x as f32 / 32768.0).sum();
                                ring.push(sum / channels as f32);
                            }
                        }
                    }

                    capture
                        .ReleaseBuffer(num_frames)
                        .map_err(|e| e.to_string())?;
                    packet_len = capture.GetNextPacketSize().map_err(|e| e.to_string())?;
                }

                while ring.len() >= FFT_SIZE {
                    let chunk = &ring[..FFT_SIZE];
                    let mut sq_sum = 0.0f32;
                    for i in 0..FFT_SIZE {
                        let s = chunk[i];
                        sq_sum += s * s;
                        fft_buf[i] = Complex {
                            re: s * hann[i],
                            im: 0.0,
                        };
                    }
                    let rms = (sq_sum / FFT_SIZE as f32).sqrt();
                    fft.process(&mut fft_buf);

                    let inv_norm = 1.0 / (FFT_SIZE as f32 * 0.25);
                    let mut raw_bands = vec![0.0f32; self.num_bands];
                    let mut cur_max = 0.0f32;
                    for (i, &(lo, hi)) in bin_slices.iter().enumerate() {
                        let mut mx = 0.0f32;
                        for c in &fft_buf[lo..hi] {
                            let mag = c.norm() * inv_norm;
                            if mag > mx {
                                mx = mag;
                            }
                        }
                        let weight = 0.85 + (i as f32 / self.num_bands as f32) * 1.65;
                        let val = (mx * weight * 12.0).ln_1p() / 13.0f32.ln();
                        raw_bands[i] = val;
                        if val > cur_max {
                            cur_max = val;
                        }
                    }

                    let mut norm = vec![0.0f32; self.num_bands];
                    let got_audio = cur_max > 0.02;
                    if got_audio {
                        agc_peak = (agc_peak * 0.992 + cur_max * 0.008).max(0.18);
                        let denom = (agc_peak * 1.15).max(0.22);
                        for i in 0..self.num_bands {
                            norm[i] = (raw_bands[i] / denom).clamp(0.0, 1.0);
                        }
                    }

                    for i in 0..self.num_bands {
                        let n = norm[i];
                        smooth[i] = if n > smooth[i] {
                            smooth[i] * 0.35 + n * 0.65
                        } else {
                            smooth[i] * 0.80 + n * 0.20
                        };
                        peaks[i] = (peaks[i] - 0.018).max(smooth[i]);
                    }
                    let bass = smooth.iter().take(5).sum::<f32>() / 5.0;

                    {
                        let mut st = self.state.lock().unwrap();
                        st.bands.copy_from_slice(&smooth);
                        st.peaks.copy_from_slice(&peaks);
                        st.bass = bass;
                        st.rms = rms;
                        if got_audio {
                            st.last_audio_t = Some(Instant::now());
                        }
                    }

                    ring.drain(..FFT_SIZE / 2);
                }
            }

            let _ = audio_client.Stop();
            self.state.lock().unwrap().wasapi_active = false;
            Ok(())
        }
    }

    fn smtc_loop(&self) {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let mut last_track_key = String::new();
        let mut cached_thumb: Option<Arc<RgbImage>> = None;
        let mut cached_thumb_id = 0u64;
        let mut cached_accent = [0u8, 225, 255];

        while self.running.load(Ordering::SeqCst) {
            if !self.active(&self.metadata_until) {
                let mut st = self.state.lock().unwrap();
                if st.active || st.status == "PLAYING" {
                    st.active = false;
                    st.status = "STOPPED".into();
                    st.title.clear();
                    st.artist.clear();
                    st.app.clear();
                    st.album.clear();
                    st.thumbnail = None;
                    st.thumb_id = 0;
                    st.duration = 0.;
                    st.position = 0.;
                }
                drop(st);
                thread::sleep(Duration::from_millis(280));
                continue;
            }
            let _ = self.poll_smtc_once(
                &mut last_track_key,
                &mut cached_thumb,
                &mut cached_thumb_id,
                &mut cached_accent,
            );
            thread::sleep(Duration::from_millis(1200));
        }

        unsafe {
            CoUninitialize();
        }
    }

    fn poll_smtc_once(
        &self,
        last_track_key: &mut String,
        cached_thumb: &mut Option<Arc<RgbImage>>,
        cached_thumb_id: &mut u64,
        cached_accent: &mut [u8; 3],
    ) -> windows::core::Result<()> {
        let mgr = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()?.get()?;
        let mut session = mgr.GetCurrentSession().ok();

        if let Ok(sessions) = mgr.GetSessions() {
            let count = sessions.Size().unwrap_or(0);
            for i in 0..count {
                if let Ok(s) = sessions.GetAt(i) {
                    if let Ok(pb) = s.GetPlaybackInfo() {
                        if pb.PlaybackStatus().ok()
                            == Some(
                                GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing,
                            )
                        {
                            session = Some(s);
                            break;
                        }
                    }
                }
            }
            if session.is_none() && count > 0 {
                session = sessions.GetAt(0).ok();
            }
        }

        let Some(session) = session else {
            let mut st = self.state.lock().unwrap();
            st.active = false;
            st.title.clear();
            st.artist.clear();
            st.album.clear();
            st.app.clear();
            st.position = 0.;
            st.duration = 0.;
            st.thumbnail = None;
            st.thumb_id = 0;
            st.accent_rgb = [0, 225, 255];
            st.status = "STOPPED".into();
            st.last_update_unix = unix_now();
            return Ok(());
        };

        let props = session.TryGetMediaPropertiesAsync()?.get()?;
        let title = props.Title().map(|h| h.to_string()).unwrap_or_default();
        let artist = props.Artist().map(|h| h.to_string()).unwrap_or_default();
        let album = props
            .AlbumTitle()
            .map(|h| h.to_string())
            .unwrap_or_default();

        let app_raw = session
            .SourceAppUserModelId()
            .map(|h| h.to_string())
            .unwrap_or_else(|_| "Media".into());
        let app = app_raw
            .rsplit('!')
            .next()
            .unwrap_or(&app_raw)
            .replace(".exe", "");

        let status = session
            .GetPlaybackInfo()
            .ok()
            .and_then(|pb| pb.PlaybackStatus().ok())
            .map(|s| match s {
                GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing => "PLAYING",
                GlobalSystemMediaTransportControlsSessionPlaybackStatus::Paused => "PAUSED",
                _ => "STOPPED",
            })
            .unwrap_or("STOPPED")
            .to_string();

        let (pos, dur) = session
            .GetTimelineProperties()
            .ok()
            .map(|tl| {
                let p = tl
                    .Position()
                    .map(|t| (t.Duration as f64) / 1e7)
                    .unwrap_or(0.0)
                    .max(0.0);
                let e = tl
                    .EndTime()
                    .map(|t| (t.Duration as f64) / 1e7)
                    .unwrap_or(0.0)
                    .max(0.0);
                (p, e)
            })
            .unwrap_or((0.0, 0.0));

        let track_key = format!("{title}|{artist}");
        if track_key != *last_track_key {
            let lyrics = super::lyrics::Lyrics::load(&track_key);
            let mut s = self.state.lock().unwrap();
            s.lyrics = lyrics;
            s.track_key = track_key.clone();
        }
        if track_key != *last_track_key || cached_thumb.is_none() {
            *last_track_key = track_key;
            *cached_thumb = None;
            *cached_accent = [0, 225, 255];

            if let Ok(thumb_ref) = props.Thumbnail() {
                if let Ok(stream) = thumb_ref.OpenReadAsync().and_then(|op| op.get()) {
                    if let Ok(sz) = stream.Size() {
                        if sz > 0 && sz < 8_000_000 {
                            if let Ok(reader) = DataReader::CreateDataReader(&stream) {
                                if reader.LoadAsync(sz as u32).and_then(|op| op.get()).is_ok() {
                                    let mut raw = vec![0u8; sz as usize];
                                    if reader.ReadBytes(&mut raw).is_ok() {
                                        if let Ok(dyn_img) = image::load_from_memory(&raw) {
                                            let rgb = dyn_img.to_rgb8();
                                            *cached_accent = extract_accent_color(&rgb);
                                            *cached_thumb_id =
                                                cached_thumb_id.wrapping_add(1).max(1);
                                            *cached_thumb = Some(Arc::new(rgb));
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        let mut st = self.state.lock().unwrap();
        st.active = !title.is_empty() || !artist.is_empty();
        st.title = if title.is_empty() {
            "未知曲目".into()
        } else {
            title
        };
        st.artist = if artist.is_empty() {
            app.clone()
        } else {
            artist
        };
        st.album = album;
        st.app = app;
        st.status = status;
        st.position = pos;
        st.duration = dur;
        st.thumbnail = cached_thumb.clone();
        st.thumb_id = *cached_thumb_id;
        st.accent_rgb = *cached_accent;
        st.last_update_unix = unix_now();
        Ok(())
    }
}
