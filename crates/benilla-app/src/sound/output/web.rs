//! web_client: vystup zvuku v prohlizeci pres Web Audio.
//!
//! Prevzato z wenilly (`crates/benilla-app/src/sound/web_backend.rs`, MIT nebo Apache 2.0)
//! a upraveno na rozhrani nasi vystupni vrstvy: [`WebOutput`] ma stejne metody jako nativni
//! `OutputBackend` (`sample_rate`, `stream_errors`, `service`, `select`), takze mixer nevi, na
//! cem bezi. Navic proti wenille: kontext se po prvnim kliknuti nebo klavese sam rozbehne
//! (prohlizec ho do te doby drzi pozastaveny) a fronta se doplnuje i z kazdeho snimku.
//!
//! The browser has no audio thread we can run Rust on (no wasm threads), so the mix is rendered on
//! the main thread and handed to Web Audio as a queue of `AudioBufferSourceNode`s, each started at
//! an exact `AudioContext` time. The only thing that decides whether that stutters is how far
//! ahead of the playhead the queue reaches: a main-thread stall longer than the lead (a stream-in
//! burst, a collider build, a long frame) leaves the device with nothing to play.
//!
//! [`Scheduler`]:
//! - queues short chunks ([`CHUNK_FRAMES`]) up to a target lead, refilled from every chunk's
//!   `ended` (an audio event, so it keeps running in a background tab where timers are throttled);
//! - adapts the lead: an underrun grows it (×1.5, up to [`MAX_LEAD_S`]) unless the stall was
//!   longer than any lead could cover; a quiet stretch walks it back down one chunk at a time to
//!   the floor, so latency is only paid while the page is janky;
//! - on an underrun, resyncs the cursor to just ahead of the playhead — one gap, never overlap;
//! - reuses its `AudioBuffer`s (a pool refilled on `ended`) instead of allocating per chunk.
//!
//! `?audiolead=<ms>` (`WOW_AUDIOLEAD`) sets the floor for experiments; `window.__benilla_audio`
//! reports `{ underruns, silence_ms, lead_ms, ahead_ms, hold, state, peak }` as they change and
//! about once a second (`peak` is the loudest sample since the last report, the proof the mix is
//! not silent; `silence_ms` is every gap an underrun left, summed since launch).
//!
//! Hero Defense (web_client): nacitaci obrazovka pri vstupu do sveta drzi hlavni vlakno i pres
//! dve sekundy v kuse a zadny predstih, se kterym by se dalo hrat, to nepokryje. Po tu dobu ale
//! zadny novy zvuk nezacina (`SoundConfig::world_hold`), hraje jen hudba menu.
//! [`WebOutput::hold_ahead`] proto na tu dobu namicha [`HOLD_LEAD_S`] dopredu
//! a [`WebOutput::release_ahead`] po odkryti sveta necha namichanou zasobu doznit pres vlastni
//! zesilovac (`GainNode`) a nove kusy pusti hned, s beznym predstihem. Bez toho by se vse, co
//! zacne po odkryti, ozvalo az po dohrani zasoby.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::{Rc, Weak};

use anyhow::Result;
use kira::backend::{Backend, Renderer};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{
    AudioBuffer, AudioBufferSourceNode, AudioContext, AudioContextOptions, AudioContextState,
    AudioScheduledSourceNode, GainNode,
};
use web_time::Instant;

use super::{device, Event, OutputSettings, Window};

/// kira mixes stereo and so does every browser output.
const CHANNELS: usize = 2;
/// Frames per scheduled chunk: ~23 ms at 44.1 kHz. Short enough that the lead is adjustable in
/// fine steps and an underrun costs little; long enough that the per-chunk JS calls (create,
/// connect, start) stay negligible.
const CHUNK_FRAMES: usize = 1024;
/// The lead floor: how far ahead of the playhead the queue reaches on a page that keeps up.
const MIN_LEAD_S: f64 = 0.08;
/// The lead ceiling an underrun-prone page can grow to.
const MAX_LEAD_S: f64 = 0.35;
/// After an underrun, the first chunk starts this far ahead of the playhead.
const RESYNC_MARGIN_S: f64 = 0.01;
/// How long the queue must run without an underrun before the lead starts stepping down. Long
/// enough to ride out world entry's streaming stalls, which come a few seconds apart.
const DECAY_AFTER_S: f64 = 5.0;
/// Then one chunk per this long: ceiling to floor in ~12 s.
const DECAY_STEP_S: f64 = 1.0;
/// The lead while the game holds the mix ahead ([`WebOutput::hold_ahead`]): longer than any
/// main-thread stall the world-entry load has shown (2.4 s on a fast desktop), with room for a
/// machine a couple of times slower.
const HOLD_LEAD_S: f64 = 6.0;
/// Chunks one pump renders at most (~1.5 s of audio, a few tens of ms of work), so banking the
/// held lead, or refilling it after a long stall, is spread over a few tasks instead of one.
const MAX_CHUNKS_PER_PUMP: usize = 64;
/// Buffers kept for reuse; the held lead has a few hundred in flight, a normal one under twenty.
const MAX_FREE_BUFFERS: usize = 64;
/// How often `service` refreshes `window.__benilla_audio`, in context seconds.
const PUBLISH_EVERY_S: f64 = 1.0;
/// The gestures a browser accepts as the user's leave to start sound.
const GESTURES: [&str; 3] = ["pointerdown", "keydown", "touchstart"];

enum State {
    /// `setup` ran; `start` has not.
    Set,
    Running(Rc<RefCell<Scheduler>>),
}

/// kira's [`Backend`] over the browser's default output, with the native backend's surface.
pub(in crate::sound) struct WebOutput {
    state: State,
    sample_rate: u32,
    /// Events raised before the first `service` (the open), drained by it.
    pending: Vec<Event>,
    /// Underruns already reported in an earlier window.
    underruns_seen: u32,
}

impl Backend for WebOutput {
    type Settings = OutputSettings;
    type Error = anyhow::Error;

    fn setup(_settings: Self::Settings, _internal_buffer_size: usize) -> Result<(Self, u32)> {
        // The rate the mixer already sized its limiter with (`super::probe_sample_rate`); the
        // context is opened at it, and the browser resamples to the device underneath.
        let sample_rate = device::default_output()?.sample_rate;
        Ok((
            Self {
                state: State::Set,
                sample_rate,
                pending: Vec::new(),
                underruns_seen: 0,
            },
            sample_rate,
        ))
    }

    fn start(&mut self, renderer: Renderer) -> Result<()> {
        if !matches!(self.state, State::Set) {
            anyhow::bail!("the audio backend was started twice");
        }
        let scheduler = Scheduler::start(self.sample_rate, renderer).map_err(js_err)?;
        self.pending.push(Event::Opened {
            device: "Web Audio".to_string(),
            sample_rate: self.sample_rate,
            buffer_frames: CHUNK_FRAMES as u32,
            mix_ahead_ms: (scheduler.borrow().lead * 1000.0).round() as u32,
            realtime_latency_frames: 0,
        });
        self.state = State::Running(scheduler);
        Ok(())
    }
}

impl WebOutput {
    /// The rate the renderer runs at.
    pub(in crate::sound) fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// Stream-side failures since launch; the page has one output and never reopens it.
    pub(in crate::sound) fn stream_errors(&self) -> u64 {
        0
    }

    /// Main-thread service, once a frame: top the queue up (the `ended` events do most of it)
    /// and drain the window's meters.
    pub(in crate::sound) fn service(&mut self) -> (Window, Vec<Event>) {
        let events = std::mem::take(&mut self.pending);
        let mut window = Window::default();
        if let State::Running(scheduler) = &self.state {
            if let Ok(mut s) = scheduler.try_borrow_mut() {
                s.pump();
                window.underruns = u64::from(s.underruns - self.underruns_seen);
                self.underruns_seen = s.underruns;
                window.underrun_ms = std::mem::take(&mut s.window_silence) * 1000.0;
                window.render_chunks = std::mem::take(&mut s.window_chunks);
                window.render_wall_max_ms = std::mem::take(&mut s.window_render_max_ms);
                window.chunk_ms = s.step * 1000.0;
                window.cycle_ms = s.step * 1000.0;
                window.cycles = window.render_chunks;
                if s.ctx.current_time() - s.last_publish >= PUBLISH_EVERY_S {
                    s.publish();
                }
            }
        }
        (window, events)
    }

    /// The page has the one output; a device choice changes nothing.
    pub(in crate::sound) fn select(&mut self, _device: Option<String>) -> Vec<Event> {
        Vec::new()
    }

    /// Hold the mix [`HOLD_LEAD_S`] ahead of the playhead (`true`) or go back to the adaptive
    /// lead (`false`). For a stretch where the main thread is about to stall for seconds and no
    /// new sound starts; whatever is then banked plays out before anything mixed later, so a
    /// caller that needs the mix prompt again ends the hold with [`Self::release_ahead`].
    pub(in crate::sound) fn hold_ahead(&mut self, on: bool) {
        if let State::Running(scheduler) = &self.state {
            if let Ok(mut s) = scheduler.try_borrow_mut() {
                s.hold_ahead(on);
            }
        }
    }

    /// End a hold and make the mix prompt at once: the banked audio fades out over `old_fade_s`
    /// on its own gain stage while chunks mixed from now on start at the playhead, faded in over
    /// `new_fade_s` (0 = at full level). Returns whether there was banked audio to hand over;
    /// `false` leaves the queue as it was.
    ///
    /// The two play together for `old_fade_s`, so a sound that runs through the hold is heard
    /// twice unless the caller stops it in the mixer first.
    pub(in crate::sound) fn release_ahead(&mut self, old_fade_s: f64, new_fade_s: f64) -> bool {
        let State::Running(scheduler) = &self.state else {
            return false;
        };
        let Ok(mut s) = scheduler.try_borrow_mut() else {
            return false;
        };
        match s.release_ahead(old_fade_s, new_fade_s) {
            Ok(handed_over) => handed_over,
            Err(e) => {
                bevy::log::warn!("audio: releasing the held mix failed: {e:?}");
                false
            }
        }
    }
}

/// The chunk queue: renders the mix and keeps it [`Scheduler::lead`] ahead of the playhead.
struct Scheduler {
    ctx: AudioContext,
    renderer: Renderer,
    rate: f32,
    /// Seconds per chunk.
    step: f64,
    /// Context time the next chunk starts at; 0 until the first pump.
    cursor: f64,
    lead: f64,
    min_lead: f64,
    /// Context time of the last underrun.
    last_underrun: f64,
    /// Context time of the last lead step-down.
    last_step: f64,
    underruns: u32,
    /// The gaps those underruns left, in seconds: since launch, and since the last `service`.
    silence: f64,
    window_silence: f64,
    /// The mix is held [`HOLD_LEAD_S`] ahead ([`WebOutput::hold_ahead`]).
    hold: bool,
    /// Underruns and silence when the hold began, for the line its end logs.
    hold_mark: (u32, f64),
    /// Where chunks play into: a gain stage in front of the destination. `release_ahead` leaves
    /// the old one to fade its banked chunks out and starts a new one.
    bus: GainNode,
    /// Scheduled chunks that have not ended, oldest first.
    queued: VecDeque<AudioBufferSourceNode>,
    /// Chunks rendered and the longest render since the last `service`.
    window_chunks: u64,
    window_render_max_ms: f64,
    /// The loudest sample rendered since the last `publish`, and when that was.
    peak: f32,
    last_publish: f64,
    interleaved: Vec<f32>,
    planar: Vec<f32>,
    /// Buffers whose chunk has ended, ready to be refilled.
    free: Vec<AudioBuffer>,
    on_ended: Option<Closure<dyn FnMut(web_sys::Event)>>,
    /// The gesture listener that resumes a context the autoplay policy holds suspended.
    on_gesture: Option<Closure<dyn FnMut(web_sys::Event)>>,
}

impl Scheduler {
    fn start(sample_rate: u32, renderer: Renderer) -> Result<Rc<RefCell<Self>>, JsValue> {
        let opts = AudioContextOptions::new();
        opts.set_sample_rate(sample_rate as f32);
        let ctx = AudioContext::new_with_context_options(&opts)?;
        let destination = ctx.destination();
        if CHANNELS as u32 <= destination.max_channel_count() {
            destination.set_channel_count(CHANNELS as u32);
        }
        let bus = new_bus(&ctx)?;
        let min_lead = crate::webenv::var("WOW_AUDIOLEAD")
            .and_then(|v| v.trim().parse::<f64>().ok())
            .filter(|ms| ms.is_finite() && *ms > 0.0)
            .map_or(MIN_LEAD_S, |ms| (ms / 1000.0).min(MAX_LEAD_S));
        let scheduler = Rc::new(RefCell::new(Self {
            ctx,
            renderer,
            rate: sample_rate as f32,
            step: CHUNK_FRAMES as f64 / f64::from(sample_rate),
            cursor: 0.0,
            lead: min_lead,
            min_lead,
            last_underrun: 0.0,
            last_step: 0.0,
            underruns: 0,
            silence: 0.0,
            window_silence: 0.0,
            hold: false,
            hold_mark: (0, 0.0),
            bus,
            queued: VecDeque::new(),
            window_chunks: 0,
            window_render_max_ms: 0.0,
            peak: 0.0,
            last_publish: 0.0,
            interleaved: vec![0.0; CHUNK_FRAMES * CHANNELS],
            planar: vec![0.0; CHUNK_FRAMES],
            free: Vec::new(),
            on_ended: None,
            on_gesture: None,
        }));
        let weak: Weak<RefCell<Self>> = Rc::downgrade(&scheduler);
        let on_ended = Closure::<dyn FnMut(web_sys::Event)>::new(move |event: web_sys::Event| {
            let Some(scheduler) = weak.upgrade() else {
                return;
            };
            // Re-entrancy cannot happen (events are tasks), but a panic elsewhere could leave the
            // cell borrowed; skip the pump rather than abort the page.
            let Ok(mut s) = scheduler.try_borrow_mut() else {
                return;
            };
            if let Some(source) = event
                .target()
                .and_then(|t| t.dyn_into::<AudioBufferSourceNode>().ok())
            {
                // Chunks end in the order they were queued; one handed to a fading bus by
                // `release_ahead` is no longer in the queue.
                if let Some(at) = s.queued.iter().position(|queued| *queued == source) {
                    s.queued.remove(at);
                }
                if s.free.len() < MAX_FREE_BUFFERS {
                    if let Some(buffer) = source.buffer() {
                        s.free.push(buffer);
                    }
                }
            }
            s.pump();
        });
        // The autoplay policy: a context made before the first gesture stays suspended until
        // one resumes it, and a gesture is the only place a browser lets that happen.
        let weak: Weak<RefCell<Self>> = Rc::downgrade(&scheduler);
        let on_gesture = Closure::<dyn FnMut(web_sys::Event)>::new(move |_: web_sys::Event| {
            let Some(scheduler) = weak.upgrade() else {
                return;
            };
            let Ok(s) = scheduler.try_borrow() else {
                return;
            };
            if s.ctx.state() != AudioContextState::Running {
                // The promise settles on its own; `publish` shows the state at the next change.
                let _ = s.ctx.resume();
            }
        });
        if let Some(window) = web_sys::window() {
            for gesture in GESTURES {
                let _ = window.add_event_listener_with_callback_and_bool(
                    gesture,
                    on_gesture.as_ref().unchecked_ref(),
                    true,
                );
            }
        }
        {
            let mut s = scheduler.borrow_mut();
            s.on_ended = Some(on_ended);
            s.on_gesture = Some(on_gesture);
            s.pump();
            s.publish();
        }
        Ok(scheduler)
    }

    /// Top the queue up to the target lead, first resyncing (and growing the lead) if the
    /// playhead overtook it.
    fn pump(&mut self) {
        let now = self.ctx.current_time();
        if self.cursor < now + RESYNC_MARGIN_S {
            if self.cursor > 0.0 {
                self.underruns += 1;
                let gap = now + RESYNC_MARGIN_S - self.cursor;
                self.silence += gap;
                self.window_silence += gap;
                // A stall no lead could have covered — world entry's loads, a hidden tab — says
                // nothing about the lead being short; growing it would only add latency for the
                // next minute. Grow only when the stall was within reach of the ceiling.
                let stall = self.lead + (now - self.cursor);
                if stall <= MAX_LEAD_S {
                    self.lead = (self.lead * 1.5).min(MAX_LEAD_S);
                }
                self.publish();
            }
            self.cursor = now + RESYNC_MARGIN_S;
            self.last_underrun = now;
        } else if self.lead > self.min_lead
            && now - self.last_underrun > DECAY_AFTER_S
            && now - self.last_step > DECAY_STEP_S
        {
            self.lead = (self.lead - self.step).max(self.min_lead);
            self.last_step = now;
            self.publish();
        }
        let lead = if self.hold {
            HOLD_LEAD_S.max(self.lead)
        } else {
            self.lead
        };
        // What the budget leaves short, the next chunk's `ended` (one chunk away) tops up.
        let mut budget = MAX_CHUNKS_PER_PUMP;
        while self.cursor < now + lead && budget > 0 {
            if let Err(e) = self.schedule_chunk() {
                bevy::log::warn!("audio: scheduling a chunk failed: {e:?}");
                return;
            }
            budget -= 1;
        }
    }

    /// [`WebOutput::hold_ahead`].
    fn hold_ahead(&mut self, on: bool) {
        if self.hold == on {
            return;
        }
        self.hold = on;
        if on {
            self.hold_mark = (self.underruns, self.silence);
            bevy::log::info!("audio: mix held {HOLD_LEAD_S:.0} s ahead of the playhead");
            self.pump();
        } else {
            self.log_hold_end("dropped; the banked mix plays out");
        }
        self.publish();
    }

    /// [`WebOutput::release_ahead`].
    fn release_ahead(&mut self, old_fade_s: f64, new_fade_s: f64) -> Result<bool, JsValue> {
        let was_held = std::mem::replace(&mut self.hold, false);
        let now = self.ctx.current_time();
        let banked = self.cursor - now;
        // Within the adaptive lead there is nothing to hand over: the queue is already prompt.
        if banked <= self.lead + self.step {
            if was_held {
                self.log_hold_end("ended with nothing banked");
                self.publish();
            }
            return Ok(false);
        }
        let fresh = new_bus(&self.ctx)?;
        if new_fade_s > 0.0 {
            let gain = fresh.gain();
            gain.set_value_at_time(0.0, now)?;
            gain.linear_ramp_to_value_at_time(1.0, now + new_fade_s)?;
        }
        let old = std::mem::replace(&mut self.bus, fresh);
        let gain = old.gain();
        gain.set_value_at_time(1.0, now)?;
        gain.linear_ramp_to_value_at_time(0.0, now + old_fade_s)?;
        // Past the fade the banked chunks are silent; stop them so the old bus can be collected.
        for source in self.queued.drain(..) {
            let _ = AudioScheduledSourceNode::stop_with_when(
                &source,
                now + old_fade_s + self.step,
            );
        }
        // Twice the margin: the pump below reads the clock again, and a cursor it found inside
        // the margin would count as an underrun.
        self.cursor = now + 2.0 * RESYNC_MARGIN_S;
        self.log_hold_end(&format!(
            "released: {banked:.1} s banked fades over {:.0} ms",
            old_fade_s * 1000.0
        ));
        self.pump();
        self.publish();
        Ok(true)
    }

    /// One line per hold: what it cost in underruns, the number a regression test reads.
    fn log_hold_end(&self, how: &str) {
        bevy::log::info!(
            "audio: held mix {how} — {} underrun(s), {:.0} ms of silence while held",
            self.underruns - self.hold_mark.0,
            (self.silence - self.hold_mark.1) * 1000.0,
        );
    }

    /// Render one chunk of the mix and start it at the cursor.
    fn schedule_chunk(&mut self) -> Result<(), JsValue> {
        let began = Instant::now();
        self.renderer.on_start_processing();
        self.renderer.process(&mut self.interleaved, CHANNELS as u16);
        self.window_chunks += 1;
        let loudest = self.interleaved.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        self.peak = self.peak.max(loudest);
        self.window_render_max_ms = self
            .window_render_max_ms
            .max(began.elapsed().as_secs_f64() * 1000.0);
        let buffer = match self.free.pop() {
            Some(buffer) => buffer,
            None => self
                .ctx
                .create_buffer(CHANNELS as u32, CHUNK_FRAMES as u32, self.rate)?,
        };
        for channel in 0..CHANNELS {
            for (frame, out) in self.planar.iter_mut().enumerate() {
                *out = self.interleaved[frame * CHANNELS + channel];
            }
            buffer.copy_to_channel(&self.planar, channel as i32)?;
        }
        let source = self.ctx.create_buffer_source()?;
        source.set_buffer(Some(&buffer));
        source.connect_with_audio_node(&self.bus)?;
        if let Some(on_ended) = &self.on_ended {
            AudioScheduledSourceNode::set_onended(&source, Some(on_ended.as_ref().unchecked_ref()));
        }
        source.start_with_when(self.cursor)?;
        self.queued.push_back(source);
        self.cursor += self.step;
        Ok(())
    }

    /// `window.__benilla_audio = { underruns, silence_ms, lead_ms, ahead_ms, hold, state, peak }`.
    fn publish(&mut self) {
        self.last_publish = self.ctx.current_time();
        let Some(window) = web_sys::window() else {
            return;
        };
        let state = match self.ctx.state() {
            AudioContextState::Running => "running",
            AudioContextState::Suspended => "suspended",
            _ => "closed",
        };
        let stats = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&stats, &"underruns".into(), &self.underruns.into());
        let _ = js_sys::Reflect::set(
            &stats,
            &"lead_ms".into(),
            &(self.lead * 1000.0).round().into(),
        );
        let _ = js_sys::Reflect::set(
            &stats,
            &"silence_ms".into(),
            &(self.silence * 1000.0).round().into(),
        );
        let _ = js_sys::Reflect::set(
            &stats,
            &"ahead_ms".into(),
            &((self.cursor - self.last_publish).max(0.0) * 1000.0)
                .round()
                .into(),
        );
        let _ = js_sys::Reflect::set(&stats, &"hold".into(), &self.hold.into());
        let _ = js_sys::Reflect::set(&stats, &"state".into(), &state.into());
        let _ = js_sys::Reflect::set(&stats, &"peak".into(), &std::mem::take(&mut self.peak).into());
        let _ = js_sys::Reflect::set(&window, &"__benilla_audio".into(), &stats);
    }
}

impl Drop for Scheduler {
    fn drop(&mut self) {
        if let (Some(window), Some(on_gesture)) = (web_sys::window(), &self.on_gesture) {
            for gesture in GESTURES {
                let _ = window.remove_event_listener_with_callback_and_bool(
                    gesture,
                    on_gesture.as_ref().unchecked_ref(),
                    true,
                );
            }
        }
        let _ = self.ctx.close();
    }
}

/// A unity gain stage into the destination, for the chunks to play through.
fn new_bus(ctx: &AudioContext) -> Result<GainNode, JsValue> {
    let bus = ctx.create_gain()?;
    bus.connect_with_audio_node(&ctx.destination())?;
    Ok(bus)
}

fn js_err(e: JsValue) -> anyhow::Error {
    anyhow::anyhow!("{e:?}")
}
