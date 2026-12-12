use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::{Rc, Weak};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread;
use std::time::Duration;

use std::sync::mpsc::{self, Receiver};

use aura_core::{
    AppCommand, IslandState, IslandStateMachine, LrcLyrics, MediaHistory, MediaSnapshot,
    PomodoroState, Result, WeatherSnapshot, format_mmss, weather_icon_kind,
};
use aura_settings::{AppSettings, SettingsStore};
use aura_ui::{
    DynamicIslandWindow, ForecastDayModel, SettingsWindow, apply_theme_to_window, image_from_rgba,
};
use aura_windows::{
    BackdropKind, Rect, apply_overlay_styles, apply_window_chrome, is_fullscreen_app_active,
    primary_monitor, set_rounded_hit_region, system_prefers_reduced_motion,
};
use slint::{ComponentHandle, ModelRc, SharedString, Timer, TimerMode, VecModel};
use tracing::{error, info, warn};

use crate::platform::{
    ISLAND_CANVAS_W, hwnd_from_window, position_island, refresh_clock, safe_scale, wire_island_drag,
};

const ISLAND_PILL_Y: f32 = 6.0;
const REGION_SHRINK_DELAY: Duration = Duration::from_millis(310);

type RegionRect = (i32, i32, i32, i32);

/// Coordinates settings, Dynamic Island state machine, native Win32 chrome, and Slint windows.
pub struct AppController {
    store: SettingsStore,
    settings: AppSettings,
    island_sm: IslandStateMachine,
    island_win: DynamicIslandWindow,
    settings_win: SettingsWindow,
    fullscreen_hidden: bool,
    chrome_initialized: bool,
    island_hovered: bool,
    island_region: Cell<RegionRect>,
    region_generation: Cell<u64>,
    last_work_area: Cell<Rect>,
    notif_generation: Cell<u64>,
    effect_phase_a: Cell<f32>,
    effect_phase_b: Cell<f32>,
    effect_phase_c: Cell<f32>,
    effect_phase_d: Cell<f32>,
    lightning_flash: Cell<f32>,
    lightning_tick: Cell<u32>,
    self_weak: Weak<RefCell<AppController>>,
    _maintenance_timer: Timer,
    _effect_timer: Timer,
    pomodoro: PomodoroState,
    _pomodoro_timer: Timer,
    _weather_timer: Timer,
    weather: Option<WeatherSnapshot>,
    weather_updated_at: String,
    weather_rx: Option<Receiver<std::result::Result<(f64, f64, WeatherSnapshot), String>>>,
    media: MediaSnapshot,
    media_rx: Option<Receiver<crate::media::MediaPollResult>>,
    media_running: Arc<AtomicBool>,
    cleaner_running: Arc<AtomicBool>,
    media_session_idx: Arc<AtomicUsize>,
    media_lyrics: LrcLyrics,
    media_history: MediaHistory,
    media_favorites: HashSet<String>,
    last_track_key: String,
    system_volume: f32,
    prev_cpu: crate::system_ctrl::CpuTimes,
    prev_net: crate::system_ctrl::NetCounters,
}

impl AppController {
    pub fn create(store: SettingsStore) -> Result<Rc<RefCell<Self>>> {
        let mut settings = store.load_resilient();
        let pomodoro_minutes = settings.general.pomodoro_minutes;
        if system_prefers_reduced_motion() {
            settings.appearance.reduced_motion = true;
        }

        let island_win = DynamicIslandWindow::new()
            .map_err(|e| aura_core::AuraError::Platform(format!("island window error: {e}")))?;
        let settings_win = SettingsWindow::new()
            .map_err(|e| aura_core::AuraError::Platform(format!("settings window error: {e}")))?;

        let controller = Rc::new(RefCell::new(Self {
            store,
            settings,
            island_sm: IslandStateMachine::new(),
            island_win,
            settings_win,
            fullscreen_hidden: false,
            chrome_initialized: false,
            island_hovered: false,
            island_region: Cell::new((0, 0, 0, 0)),
            region_generation: Cell::new(0),
            last_work_area: Cell::new(primary_monitor().work_area),
            notif_generation: Cell::new(0),
            effect_phase_a: Cell::new(0.05),
            effect_phase_b: Cell::new(0.32),
            effect_phase_c: Cell::new(0.61),
            effect_phase_d: Cell::new(0.84),
            lightning_flash: Cell::new(0.0),
            lightning_tick: Cell::new(0),
            self_weak: Weak::new(),
            _maintenance_timer: Timer::default(),
            _effect_timer: Timer::default(),
            pomodoro: PomodoroState::new(pomodoro_minutes),
            _pomodoro_timer: Timer::default(),
            _weather_timer: Timer::default(),
            weather: None,
            weather_updated_at: "Auto 30m".into(),
            weather_rx: None,
            media: MediaSnapshot::default(),
            media_rx: None,
            media_running: Arc::new(AtomicBool::new(true)),
            cleaner_running: Arc::new(AtomicBool::new(false)),
            media_session_idx: Arc::new(AtomicUsize::new(0)),
            media_lyrics: LrcLyrics::default(),
            media_history: MediaHistory::new(25),
            media_favorites: HashSet::new(),
            last_track_key: String::new(),
            system_volume: 0.5,
            prev_cpu: crate::system_ctrl::CpuTimes::default(),
            prev_net: crate::system_ctrl::NetCounters::default(),
        }));
        controller.borrow_mut().self_weak = Rc::downgrade(&controller);

        Self::wire_callbacks(&controller);
        {
            let mut ctrl = controller.borrow_mut();
            ctrl.sync_all_ui();
            ctrl.position_windows();
            // Always start in Compact Pill Bar (Idle) mode on launch.
            ctrl.sync_island_ui();
            ctrl.start_maintenance_timer(&controller);
            ctrl.start_weather_auto_timer(&controller);
            ctrl.start_media_monitor();
            ctrl.start_effect_timer(&controller);
            ctrl.start_pomodoro_timer(&controller);
            if ctrl.settings.weather.enabled {
                ctrl.start_weather_refresh();
            }
        }

        Ok(controller)
    }

    pub fn show_initial_windows(&mut self) {
        if self.settings.island.enabled
            && let Err(e) = self.island_win.show()
        {
            error!(error = %e, "failed to show Dynamic Island window");
        }
        self.apply_native_chrome();
    }

    fn apply_native_chrome(&mut self) {
        if let Some(hwnd) = hwnd_from_window(self.island_win.window()) {
            apply_overlay_styles(hwnd);
            self.update_island_hit_region(hwnd);
        }
        self.apply_settings_chrome();
        self.chrome_initialized = true;
    }

    fn apply_settings_chrome(&self) {
        if let Some(hwnd) = hwnd_from_window(self.settings_win.window()) {
            let dark = !self.settings.appearance.theme.palette().is_light;
            apply_window_chrome(hwnd, dark, true, BackdropKind::Mica);
        }
    }

    fn island_pill_geometry(&self) -> (f32, f32, f32) {
        let state = self.island_sm.state();
        if state == IslandState::Expanded {
            if self.island_win.get_show_weather_page() {
                (440.0, 316.0, 28.0)
            } else if self.island_win.get_show_system_page() {
                (440.0, 280.0, 28.0)
            } else {
                (540.0, 276.0, 28.0)
            }
        } else if self.island_sm.active_notification().is_some() {
            (368.0, 76.0, 24.0)
        } else {
            (820.0, 64.0, 32.0)
        }
    }

    fn update_island_hit_region(&self, hwnd: isize) {
        let scale = safe_scale(self.island_win.window().scale_factor());
        let (w, h, r) = self.island_pill_geometry();
        let pad = 3.0;
        let rect = (
            (((ISLAND_CANVAS_W - w) / 2.0 - pad) * scale).max(0.0) as i32,
            ((ISLAND_PILL_Y - pad).max(0.0) * scale) as i32,
            (((ISLAND_CANVAS_W + w) / 2.0 + pad) * scale) as i32,
            ((ISLAND_PILL_Y + h + pad) * scale) as i32,
        );
        let radius = ((r + pad) * scale) as i32;
        let prev = self.island_region.get();
        if rect == prev {
            return;
        }
        let grows = rect.2 - rect.0 >= prev.2 - prev.0 && rect.3 - rect.1 >= prev.3 - prev.1;
        let next_gen = self.region_generation.get().wrapping_add(1);
        self.region_generation.set(next_gen);

        if grows || self.settings.appearance.reduced_motion {
            self.island_region.set(rect);
            set_rounded_hit_region(hwnd, rect.0, rect.1, rect.2, rect.3, radius);
            return;
        }
        let weak = self.self_weak.clone();
        Timer::single_shot(REGION_SHRINK_DELAY, move || {
            let Some(ctrl) = weak.upgrade() else { return };
            let Ok(c) = ctrl.try_borrow() else { return };
            if c.region_generation.get() != next_gen {
                return;
            }
            if let Some(hwnd) = hwnd_from_window(c.island_win.window()) {
                c.island_region.set((0, 0, 0, 0));
                c.update_island_hit_region(hwnd);
            }
        });
    }

    fn schedule_notification_auto_dismiss(&self, duration_ms: u32) {
        if duration_ms == 0 {
            return;
        }
        let next_gen = self.notif_generation.get().wrapping_add(1);
        self.notif_generation.set(next_gen);
        let weak = self.self_weak.clone();

        Timer::single_shot(Duration::from_millis(u64::from(duration_ms)), move || {
            let Some(ctrl) = weak.upgrade() else { return };
            let Ok(mut c) = ctrl.try_borrow_mut() else {
                return;
            };
            if c.notif_generation.get() != next_gen || c.island_sm.active_notification().is_none() {
                return;
            }
            if c.island_hovered || c.island_sm.state() == IslandState::Expanded {
                c.schedule_notification_auto_dismiss(2500);
            } else {
                c.handle_command(AppCommand::DismissNotification);
            }
        });
    }

    pub fn handle_command(&mut self, cmd: AppCommand) {
        match cmd {
            AppCommand::ToggleIslandExpanded => {
                self.island_sm.toggle_expanded();
                if self.island_sm.state() != IslandState::Expanded {
                    self.island_win.set_show_weather_page(false);
                    self.island_win.set_show_system_page(false);
                    self.island_win.set_confirm_power_action(0);
                }
                self.sync_island_ui();
            }
            AppCommand::SetIslandHover(hovered) => {
                self.island_hovered = hovered;
                self.island_sm.set_hover(hovered);
                self.sync_island_ui();
            }
            AppCommand::SetIslandVisible(visible) => {
                self.settings.island.enabled = visible;
                let _ = if visible {
                    self.island_win.show()
                } else {
                    self.island_win.hide()
                };
                if visible && let Some(hwnd) = hwnd_from_window(self.island_win.window()) {
                    apply_overlay_styles(hwnd);
                    self.update_island_hit_region(hwnd);
                }
                self.persist_and_sync();
                self.restart_effect_timer();
            }
            AppCommand::PushNotification(notif) => {
                let dur = notif.duration_ms;
                self.island_sm.push_notification(notif);
                self.sync_island_ui();
                self.schedule_notification_auto_dismiss(dur);
            }
            AppCommand::DismissNotification => {
                self.island_sm.dismiss_notification();
                self.sync_island_ui();
                if let Some(next) = self.island_sm.active_notification() {
                    self.schedule_notification_auto_dismiss(next.duration_ms);
                }
            }
            AppCommand::OpenSettings => {
                if let Err(e) = self.settings_win.show() {
                    error!(error = %e, "failed to show Settings window");
                }
                self.apply_settings_chrome();
            }
            AppCommand::CloseSettings => {
                let _ = self.settings_win.hide();
            }
            AppCommand::SelectTheme(theme) => {
                self.settings.appearance.theme = theme;
                self.apply_settings_chrome();
                self.persist_and_sync();
            }
            AppCommand::SelectSkin(skin) => {
                self.settings.appearance.skin = skin;
                self.persist_and_sync();
            }
            AppCommand::SetMode(mode) => {
                self.settings.general.active_mode = mode;
                self.settings.appearance.theme = match mode {
                    aura_core::ModeId::Meeting | aura_core::ModeId::Study => {
                        aura_core::ThemeId::ArcticFrost
                    }
                    aura_core::ModeId::Coding | aura_core::ModeId::Gaming => {
                        aura_core::ThemeId::PureBlack
                    }
                    aura_core::ModeId::Zen | aura_core::ModeId::Rain => aura_core::ThemeId::Aurora,
                    _ => aura_core::ThemeId::MidnightGlass,
                };
                self.persist_and_sync();
            }
            AppCommand::SetGlassBlur(blur) => {
                if blur.is_finite() {
                    self.settings.appearance.glass_blur_px = blur.clamp(0.0, 32.0);
                    self.persist_and_sync();
                }
            }
            AppCommand::SetAnimatedBorder(enabled) => {
                self.settings.appearance.animated_border = enabled;
                self.persist_and_sync();
            }
            AppCommand::SetGrainStrength(strength) => {
                if strength.is_finite() {
                    self.settings.appearance.grain_strength = strength.clamp(0.0, 0.25);
                    self.persist_and_sync();
                }
            }
            AppCommand::SelectEffect(effect) => {
                self.settings.appearance.effect = effect;
                self.persist_and_sync();
                self.restart_effect_timer();
            }
            AppCommand::SetEffectDensity(density) => {
                if density.is_finite() {
                    self.settings.appearance.effect_density = density.clamp(0.0, 1.0);
                    self.persist_and_sync();
                }
            }
            AppCommand::SetEffectSpeed(speed) => {
                if speed.is_finite() {
                    self.settings.appearance.effect_speed = speed.clamp(0.0, 1.0);
                    self.persist_and_sync();
                }
            }
            AppCommand::SetEffectOpacity(opacity) => {
                if opacity.is_finite() {
                    self.settings.appearance.effect_opacity = opacity.clamp(0.0, 1.0);
                    self.persist_and_sync();
                }
            }
            AppCommand::SetLightningEnabled(enabled) => {
                self.settings.appearance.lightning_enabled = enabled;
                self.persist_and_sync();
            }
            AppCommand::TogglePomodoro => {
                self.pomodoro.toggle(self.settings.general.pomodoro_minutes);
                self.persist_and_sync();
            }
            AppCommand::SetFocusTask(task) => {
                let safe = task.trim().chars().take(160).collect::<String>();
                self.settings.general.focus_task = safe;
                self.persist_and_sync();
            }
            AppCommand::SetWeatherEnabled(enabled) => {
                self.settings.weather.enabled = enabled;
                self.persist_and_sync();
                if enabled {
                    self.start_weather_refresh();
                } else {
                    self.weather = None;
                    self.weather_rx = None;
                    self.sync_island_ui();
                }
            }
            AppCommand::SetWeatherLocation(query) => {
                let q = query.trim().chars().take(80).collect::<String>();
                if q.is_empty() {
                    // Empty query resets to automatic IP location.
                    self.settings.weather.latitude = None;
                    self.settings.weather.longitude = None;
                    self.settings.weather.location_name = "Auto-detecting...".into();
                    self.persist_and_sync();
                    self.start_weather_refresh();
                } else {
                    self.settings.weather.enabled = true;
                    let (tx, rx) = mpsc::channel();
                    self.weather_rx = Some(rx);
                    thread::spawn(move || {
                        let result = crate::weather::geocode_location(&q).and_then(
                            |(lat, lon, name)| {
                                crate::weather::fetch_current_location_weather(
                                    Some(lat),
                                    Some(lon),
                                    Some(&name),
                                )
                            },
                        );
                        let _ = tx.send(result);
                    });
                }
            }
            AppCommand::RefreshWeather => {
                if self.settings.weather.enabled {
                    self.start_weather_refresh();
                }
            }
            AppCommand::SetWeather(weather) => {
                self.weather = Some(weather);
                self.sync_island_ui();
            }
            AppCommand::MediaPlayPause => {
                let idx = self.media_session_idx.load(Ordering::Relaxed);
                thread::spawn(move || {
                    crate::media::send_media_action(idx, crate::media::MediaAction::PlayPause);
                });
            }
            AppCommand::MediaNext => {
                let idx = self.media_session_idx.load(Ordering::Relaxed);
                thread::spawn(move || {
                    crate::media::send_media_action(idx, crate::media::MediaAction::Next);
                });
            }
            AppCommand::MediaPrevious => {
                let idx = self.media_session_idx.load(Ordering::Relaxed);
                thread::spawn(move || {
                    crate::media::send_media_action(idx, crate::media::MediaAction::Previous);
                });
            }
            AppCommand::MediaSeek(ratio) => {
                let idx = self.media_session_idx.load(Ordering::Relaxed);
                thread::spawn(move || {
                    crate::media::send_media_action(idx, crate::media::MediaAction::SeekRatio(ratio));
                });
            }
            AppCommand::MediaSwitchSource => {
                let count = self.media.session_count.max(1);
                let next = (self.media_session_idx.load(Ordering::Relaxed) + 1) % count;
                self.media_session_idx.store(next, Ordering::Relaxed);
            }
            AppCommand::MediaToggleFavorite => {
                let key = self.media.track_key();
                if !key.is_empty() {
                    if !self.media_favorites.remove(&key) {
                        self.media_favorites.insert(key);
                    }
                    self.sync_island_ui();
                }
            }
            AppCommand::SetSystemVolume(level) => {
                if level.is_finite() {
                    let clamped = level.clamp(0.0, 1.0);
                    self.system_volume = clamped;
                    self.island_win.set_system_volume(clamped);
                    thread::spawn(move || crate::media::set_system_volume(clamped));
                }
            }
            AppCommand::SetSystemBrightness(level) => {
                if level.is_finite() {
                    let pct = (level.clamp(0.0, 1.0) * 100.0).round() as u32;
                    thread::spawn(move || crate::system_ctrl::set_display_brightness(pct));
                }
            }
            AppCommand::OpenWindowsUri(uri) => {
                thread::spawn(move || {
                    let _ = crate::system_ctrl::open_windows_settings_uri(&uri);
                });
            }
            AppCommand::SystemPowerLock => {
                thread::spawn(crate::system_ctrl::lock_workstation);
            }
            AppCommand::SystemPowerSleep => {
                thread::spawn(crate::system_ctrl::sleep_system);
            }
            AppCommand::SystemPowerRestart => {
                thread::spawn(crate::system_ctrl::restart_system);
            }
            AppCommand::SystemPowerShutdown => {
                thread::spawn(crate::system_ctrl::shutdown_system);
            }
            AppCommand::SetGlassOpacity(opacity) => {
                if opacity.is_finite() {
                    self.settings.appearance.glass_opacity = opacity.clamp(0.4, 1.0);
                    self.persist_and_sync();
                }
            }
            AppCommand::SetReducedMotion(reduced) => {
                self.settings.appearance.reduced_motion = reduced;
                self.persist_and_sync();
                self.restart_effect_timer();
            }
            AppCommand::CleanSystemTemp => {
                // EC-01 singleflight guard: prevent concurrent cleanup passes.
                if self.cleaner_running.swap(true, Ordering::SeqCst) {
                    return;
                }
                let flag = Arc::clone(&self.cleaner_running);
                let _ = thread::Builder::new()
                    .name("aura-cleaner".into())
                    .spawn(move || {
                        let report = crate::cleaner::clean_system_temp();
                        flag.store(false, Ordering::SeqCst);
                        crate::dispatch_to_ui(AppCommand::PushNotification(
                            aura_core::IslandNotification {
                                id: 9001,
                                title: "PC Clean Complete".into(),
                                body: report.summary(),
                                priority: aura_core::NotificationPriority::Normal,
                                duration_ms: 4500,
                            },
                        ));
                    });
            }
            AppCommand::ResetSettings => {
                self.settings = AppSettings::default();
                self.apply_settings_chrome();
                self.persist_and_sync();
                self.position_windows();
                self.restart_effect_timer();
            }
            AppCommand::Quit => {
                info!("shutting down AURA Desktop");
                self.media_running.store(false, Ordering::SeqCst);
                if let Err(e) = self.store.save(&self.settings) {
                    warn!(error = %e, "failed to save settings on exit");
                }
                let _ = self.island_win.hide();
                let _ = self.settings_win.hide();
                let _ = slint::quit_event_loop();
            }
        }
    }

    fn persist_and_sync(&mut self) {
        if let Err(e) = self.store.save(&self.settings) {
            warn!(error = %e, "failed to persist settings");
        }
        self.sync_all_ui();
    }

    fn start_weather_refresh(&mut self) {
        // EC-23 singleflight guard: skip if a weather fetch is already in flight.
        if self.weather_rx.is_some() {
            return;
        }
        let lat = self.settings.weather.latitude;
        let lon = self.settings.weather.longitude;
        let saved_name = self.settings.weather.location_name.clone();
        let (tx, rx) = mpsc::channel();
        self.weather_rx = Some(rx);
        thread::spawn(move || {
            let result = crate::weather::fetch_current_location_weather(lat, lon, Some(&saved_name));
            let _ = tx.send(result);
        });
    }

    fn start_media_monitor(&mut self) {
        let (tx, rx) = mpsc::channel();
        self.media_rx = Some(rx);
        let session_idx = Arc::clone(&self.media_session_idx);
        let running = Arc::clone(&self.media_running);
        let _ = thread::Builder::new().name("aura-media".into()).spawn(move || {
            let mut last_track = String::new();
            while running.load(Ordering::SeqCst) {
                let idx = session_idx.load(Ordering::Relaxed);
                let probe = crate::media::query_active_media(idx, false);
                let track_key = probe.snapshot.track_key();
                let need_art = probe.snapshot.has_session && track_key != last_track;
                let result = if need_art {
                    last_track = track_key;
                    crate::media::query_active_media(idx, true)
                } else {
                    if !probe.snapshot.has_session {
                        last_track.clear();
                    }
                    probe
                };
                if tx.send(result).is_err() {
                    break;
                }
                thread::sleep(Duration::from_millis(1200));
            }
        });
    }

    fn start_weather_auto_timer(&mut self, controller: &Rc<RefCell<Self>>) {
        let weak = Rc::downgrade(controller);
        self._weather_timer
            .start(TimerMode::Repeated, Duration::from_secs(30 * 60), move || {
                if let Some(ctrl) = weak.upgrade()
                    && let Ok(mut c) = ctrl.try_borrow_mut()
                    && c.settings.weather.enabled
                {
                    c.start_weather_refresh();
                }
            });
    }

    fn sync_all_ui(&self) {
        let theme = self.settings.appearance.theme;
        let opacity = self.settings.appearance.glass_opacity;
        let reduced = self.settings.appearance.reduced_motion;
        apply_theme_to_window(&self.island_win, theme, opacity, reduced);
        apply_theme_to_window(&self.settings_win, theme, opacity, reduced);

        self.sync_island_ui();
        self.sync_settings_ui();
        self.sync_effect_ui();
    }

    fn sync_island_ui(&self) {
        let state = self.island_sm.state();
        self.island_win
            .set_is_expanded(state == IslandState::Expanded);
        self.island_win.set_is_hovered(state == IslandState::Hover);
        self.island_win
            .set_state_label(SharedString::from(format!("{state:?}")));
        refresh_clock(&self.island_win);
        self.island_win
            .set_pomodoro_text(SharedString::from(self.pomodoro.text()));
        self.island_win.set_focus_task(SharedString::from(
            self.settings.general.focus_task.as_str(),
        ));
        let weather_text = self
            .weather
            .as_ref()
            .map(WeatherSnapshot::summary)
            .unwrap_or_else(|| {
                if self.settings.weather.enabled {
                    "Weather: updating...".to_string()
                } else {
                    "Weather: disabled".to_string()
                }
            });
        self.island_win
            .set_weather_text(SharedString::from(weather_text));
        if let Some(w) = self.weather.as_ref() {
            self.island_win
                .set_weather_location(SharedString::from(w.location_name.as_str()));
            self.island_win
                .set_weather_temp(SharedString::from(format!("{:.0}°C", w.temperature_c)));
            self.island_win
                .set_weather_condition(SharedString::from(w.condition_label()));
            self.island_win
                .set_weather_wind(SharedString::from(format!("{:.0} km/h", w.wind_kmh)));
            self.island_win
                .set_weather_feels(SharedString::from(format!("{:.0}°C", w.apparent_temp_c)));
            self.island_win
                .set_weather_humidity(SharedString::from(format!("{}%", w.humidity_pct)));
            self.island_win.set_weather_uv_rain(SharedString::from(format!(
                "UV {:.0} · {:.1}mm",
                w.uv_index, w.precipitation_mm
            )));
            self.island_win.set_weather_hilo(SharedString::from(format!(
                "H:{:.0}° L:{:.0}°",
                w.temp_max_c, w.temp_min_c
            )));
            self.island_win
                .set_weather_rain_prob(SharedString::from(format!("{}%", w.rain_probability_pct)));
            self.island_win
                .set_weather_sunrise(SharedString::from(w.sunrise.as_str()));
            self.island_win
                .set_weather_sunset(SharedString::from(w.sunset.as_str()));
            self.island_win
                .set_weather_daylight(SharedString::from(w.daylight_duration.as_str()));
            self.island_win
                .set_weather_icon_kind(weather_icon_kind(w.weather_code));
            let days: Vec<ForecastDayModel> = w
                .daily
                .iter()
                .enumerate()
                .map(|(i, d)| ForecastDayModel {
                    day: SharedString::from(d.day_label.as_str()),
                    icon_kind: weather_icon_kind(d.weather_code),
                    max_temp: SharedString::from(format!("{:.0}°", d.temp_max_c)),
                    min_temp: SharedString::from(format!("{:.0}°", d.temp_min_c)),
                    is_today: i == 0,
                })
                .collect();
            self.island_win
                .set_weather_daily(ModelRc::new(VecModel::from(days)));
        } else {
            self.island_win
                .set_weather_location(SharedString::from(self.settings.weather.location_name.as_str()));
            self.island_win.set_weather_temp(SharedString::from("--°C"));
            self.island_win.set_weather_condition(SharedString::from(
                if self.settings.weather.enabled { "Updating..." } else { "Disabled" },
            ));
            self.island_win.set_weather_wind(SharedString::from("-- km/h"));
            self.island_win.set_weather_feels(SharedString::from("--°C"));
            self.island_win.set_weather_humidity(SharedString::from("--%"));
            self.island_win.set_weather_uv_rain(SharedString::from("UV --"));
            self.island_win.set_weather_hilo(SharedString::default());
        }
        self.island_win
            .set_weather_updated(SharedString::from(self.weather_updated_at.as_str()));
        self.island_win.set_media_active(self.media.has_session);
        self.island_win.set_media_playing(self.media.is_playing);
        self.island_win
            .set_media_title(SharedString::from(self.media.title.as_str()));
        self.island_win
            .set_media_artist(SharedString::from(self.media.artist.as_str()));
        self.island_win
            .set_media_compact_title(SharedString::from(self.media.compact_label()));
        self.island_win
            .set_media_source(SharedString::from(self.media.source_app.as_str()));
        self.island_win
            .set_media_session_count(self.media.session_count as i32);
        self.island_win
            .set_media_progress(self.media.progress_ratio());
        self.island_win
            .set_media_pos_text(SharedString::from(format_mmss(self.media.position_secs)));
        self.island_win
            .set_media_dur_text(SharedString::from(format_mmss(self.media.duration_secs)));
        let lyric = self
            .media_lyrics
            .current_line(self.media.position_secs)
            .unwrap_or("");
        self.island_win.set_media_lyric(SharedString::from(lyric));
        self.island_win
            .set_media_is_favorite(self.media_favorites.contains(&self.media.track_key()));
        self.island_win.set_system_volume(self.system_volume);
        if state != IslandState::Expanded {
            self.island_win.set_show_weather_page(false);
            self.island_win.set_show_system_page(false);
            self.island_win.set_confirm_power_action(0);
            self.island_win.set_media_minimized(false);
        }
        self.island_win
            .set_pending_notifications(self.island_sm.pending_notifications() as i32);
        self.island_win
            .set_skin_index(self.settings.appearance.skin.as_index());
        self.island_win
            .set_glass_blur(self.settings.appearance.glass_blur_px);
        self.island_win
            .set_animated_border(self.settings.appearance.animated_border);
        self.island_win
            .set_grain_strength(self.settings.appearance.grain_strength);
        self.island_win.set_mode_name(SharedString::from(
            self.settings.general.active_mode.display_name(),
        ));
        self.island_win
            .set_mode_index(self.settings.general.active_mode.as_index());
        self.island_win
            .set_mode_quick_index(self.settings.general.active_mode.quick_index());
        self.island_win
            .set_effect_index(self.settings.appearance.effect.as_index());
        self.island_win
            .set_effect_density(self.settings.appearance.effect_density);
        self.island_win
            .set_effect_speed(self.settings.appearance.effect_speed);
        self.island_win
            .set_effect_opacity(self.settings.appearance.effect_opacity);
        self.island_win
            .set_lightning_enabled(self.settings.appearance.lightning_enabled);
        self.island_win
            .set_effect_phase_a(self.effect_phase_a.get());
        self.island_win
            .set_effect_phase_b(self.effect_phase_b.get());
        self.island_win
            .set_effect_phase_c(self.effect_phase_c.get());
        self.island_win
            .set_effect_phase_d(self.effect_phase_d.get());
        self.island_win
            .set_lightning_flash(self.lightning_flash.get());

        if let Some(notif) = self.island_sm.active_notification() {
            self.island_win.set_has_notification(true);
            self.island_win
                .set_notification_priority(notif.priority as i32);
            self.island_win
                .set_notification_title(SharedString::from(notif.title.as_str()));
            self.island_win
                .set_notification_body(SharedString::from(notif.body.as_str()));
            self.island_win.set_notification_progress(1.0);
        } else {
            self.island_win.set_has_notification(false);
            self.island_win.set_notification_priority(2);
            self.island_win
                .set_notification_title(SharedString::default());
            self.island_win
                .set_notification_body(SharedString::default());
        }

        if self.chrome_initialized
            && let Some(hwnd) = hwnd_from_window(self.island_win.window())
        {
            self.update_island_hit_region(hwnd);
        }
        // Dynamically size the Win32 window to the active pill so invisible canvas never blocks clicks on other apps.
        let (pw, ph, _) = self.island_pill_geometry();
        self.island_win
            .window()
            .set_size(slint::LogicalSize::new(pw + 8.0, ph + 12.0));
    }

    fn sync_settings_ui(&self) {
        self.settings_win
            .set_island_enabled(self.settings.island.enabled);
        self.settings_win
            .set_weather_enabled(self.settings.weather.enabled);
        let location = self
            .weather
            .as_ref()
            .map(|weather| weather.location_name.clone())
            .unwrap_or_else(|| self.settings.weather.location_name.clone());
        self.settings_win
            .set_weather_location(SharedString::from(location));
        self.settings_win
            .set_glass_opacity(self.settings.appearance.glass_opacity);
        self.settings_win
            .set_reduced_motion(self.settings.appearance.reduced_motion);
        self.settings_win
            .set_glass_blur(self.settings.appearance.glass_blur_px);
        self.settings_win
            .set_animated_border(self.settings.appearance.animated_border);
        self.settings_win
            .set_grain_strength(self.settings.appearance.grain_strength);
        self.settings_win
            .set_skin_index(self.settings.appearance.skin.as_index());
        self.settings_win
            .set_effect_index(self.settings.appearance.effect.as_index());
        self.settings_win
            .set_effect_density(self.settings.appearance.effect_density);
        self.settings_win
            .set_effect_speed(self.settings.appearance.effect_speed);
        self.settings_win
            .set_effect_opacity(self.settings.appearance.effect_opacity);
        self.settings_win
            .set_lightning_enabled(self.settings.appearance.lightning_enabled);
    }

    fn sync_effect_ui(&self) {
        self.island_win
            .set_effect_index(self.settings.appearance.effect.as_index());
        self.island_win
            .set_effect_density(self.settings.appearance.effect_density);
        self.island_win
            .set_effect_speed(self.settings.appearance.effect_speed);
        self.island_win
            .set_effect_opacity(self.settings.appearance.effect_opacity);
        self.island_win
            .set_lightning_enabled(self.settings.appearance.lightning_enabled);
        self.island_win
            .set_effect_phase_a(self.effect_phase_a.get());
        self.island_win
            .set_effect_phase_b(self.effect_phase_b.get());
        self.island_win
            .set_effect_phase_c(self.effect_phase_c.get());
        self.island_win
            .set_effect_phase_d(self.effect_phase_d.get());
        self.island_win
            .set_lightning_flash(self.lightning_flash.get());
    }

    fn sync_effect_phases(&self) {
        self.island_win
            .set_effect_phase_a(self.effect_phase_a.get());
        self.island_win
            .set_effect_phase_b(self.effect_phase_b.get());
        self.island_win
            .set_effect_phase_c(self.effect_phase_c.get());
        self.island_win
            .set_effect_phase_d(self.effect_phase_d.get());
        self.island_win
            .set_lightning_flash(self.lightning_flash.get());
        self.settings_win
            .set_config_path(SharedString::from(self.store.path().display().to_string()));
    }

    fn position_windows(&self) {
        position_island(&self.island_win, &self.settings.island);
    }

    fn advance_background_effect(&mut self) {
        if self.fullscreen_hidden
            || !self.settings.island.enabled
            || self.settings.appearance.reduced_motion
            || self.settings.appearance.effect == aura_core::EffectId::Off
        {
            self.lightning_flash.set(0.0);
            self._effect_timer.stop();
            return;
        }

        let step = 0.008 + self.settings.appearance.effect_speed * 0.024;
        for phase in [
            &self.effect_phase_a,
            &self.effect_phase_b,
            &self.effect_phase_c,
            &self.effect_phase_d,
        ] {
            let next = (phase.get() + step).fract();
            phase.set(next);
        }

        if self.settings.appearance.effect == aura_core::EffectId::Storm
            && self.settings.appearance.lightning_enabled
        {
            let tick = self.lightning_tick.get();
            if tick == 9 {
                self.lightning_flash.set(0.18);
                self.lightning_tick.set(10);
            } else if tick == 10 {
                self.lightning_flash.set(0.0);
                self.lightning_tick.set(11);
            } else if tick >= 11 {
                self.lightning_tick.set(0);
            } else {
                self.lightning_tick.set(tick + 1);
            }
        } else {
            self.lightning_flash.set(0.0);
            self.lightning_tick.set(0);
        }
    }

    fn start_maintenance_timer(&mut self, controller: &Rc<RefCell<Self>>) {
        let weak = Rc::downgrade(controller);
        self._maintenance_timer
            .start(TimerMode::Repeated, Duration::from_secs(3), move || {
                if let Some(ctrl) = weak.upgrade() {
                    let Ok(mut c) = ctrl.try_borrow_mut() else {
                        return;
                    };
                    refresh_clock(&c.island_win);
                    let (down_txt, up_txt) = crate::system_ctrl::query_network_speed(&mut c.prev_net);
                    c.island_win.set_net_down_text(SharedString::from(down_txt));
                    c.island_win.set_net_up_text(SharedString::from(up_txt));
                    if c.island_win.get_show_system_page() {
                        let snap = crate::system_ctrl::query_system_telemetry(&mut c.prev_cpu);
                        c.island_win
                            .set_sys_cpu_text(SharedString::from(format!("{}%", snap.cpu_pct)));
                        c.island_win.set_sys_ram_text(SharedString::from(format!(
                            "{} ({}%)",
                            snap.ram_text, snap.ram_pct
                        )));
                        c.island_win
                            .set_sys_battery_text(SharedString::from(snap.battery_text));
                    }
                    if let Some(rx) = c.media_rx.as_ref() {
                        let mut latest = None;
                        while let Ok(res) = rx.try_recv() {
                            latest = Some(res);
                        }
                        if let Some(res) = latest {
                            if let Some(vol) = res.volume {
                                c.system_volume = vol;
                            }
                            let key = res.snapshot.track_key();
                            if res.snapshot.has_session && key != c.last_track_key {
                                c.last_track_key = key;
                                c.media_history.record(&res.snapshot.title, &res.snapshot.artist);
                                c.media_lyrics = crate::media::load_local_lyrics(
                                    &res.snapshot.artist,
                                    &res.snapshot.title,
                                );
                                if let Some(art) = res.artwork
                                    && let Some(img) = image_from_rgba(art.width, art.height, &art.rgba)
                                {
                                    c.island_win.set_media_artwork(img);
                                    c.island_win.set_media_has_artwork(true);
                                } else {
                                    c.island_win.set_media_has_artwork(false);
                                }
                            } else if !res.snapshot.has_session {
                                c.last_track_key.clear();
                                c.island_win.set_media_has_artwork(false);
                            }
                            c.media = res.snapshot;
                            c.sync_island_ui();
                        }
                    }
                    if let Some(rx) = c.weather_rx.as_ref()
                        && let Ok(result) = rx.try_recv()
                    {
                        match result {
                            Ok((lat, lon, weather)) => {
                                c.settings.weather.latitude = Some(lat);
                                c.settings.weather.longitude = Some(lon);
                                c.settings.weather.location_name = weather.location_name.clone();
                                c.weather_updated_at = format!(
                                    "Updated {} · Auto 30m",
                                    crate::platform::local_time_hhmm()
                                );
                                c.weather = Some(weather);
                                c.weather_rx = None;
                                c.persist_and_sync();
                            }
                            Err(error) => {
                                warn!(error = %error, "weather refresh failed");
                                c.weather_rx = None;
                                c.sync_island_ui();
                            }
                        }
                    }

                    let wa = primary_monitor().work_area;
                    if wa != c.last_work_area.get() {
                        c.last_work_area.set(wa);
                        c.position_windows();
                    }

                    let fs = is_fullscreen_app_active();
                    if fs && !c.fullscreen_hidden {
                        c.fullscreen_hidden = true;
                        let _ = c.island_win.hide();
                        c.restart_effect_timer();
                    } else if !fs && c.fullscreen_hidden {
                        c.fullscreen_hidden = false;
                        if c.settings.island.enabled {
                            let _ = c.island_win.show();
                        }
                        c.restart_effect_timer();
                    }
                }
            });
    }

    fn start_effect_timer(&mut self, controller: &Rc<RefCell<Self>>) {
        let weak = Rc::downgrade(controller);
        self._effect_timer
            .start(TimerMode::Repeated, Duration::from_millis(500), move || {
                if let Some(ctrl) = weak.upgrade() {
                    let Ok(mut c) = ctrl.try_borrow_mut() else {
                        return;
                    };
                    c.advance_background_effect();
                    c.sync_effect_phases();
                }
            });
    }

    fn restart_effect_timer(&mut self) {
        if self.fullscreen_hidden
            || !self.settings.island.enabled
            || self.settings.appearance.reduced_motion
            || self.settings.appearance.effect == aura_core::EffectId::Off
        {
            self._effect_timer.stop();
            return;
        }

        let weak = self.self_weak.clone();
        self._effect_timer
            .start(TimerMode::Repeated, Duration::from_millis(500), move || {
                if let Some(ctrl) = weak.upgrade() {
                    let Ok(mut c) = ctrl.try_borrow_mut() else {
                        return;
                    };
                    c.advance_background_effect();
                    c.sync_effect_phases();
                }
            });
    }

    fn start_pomodoro_timer(&mut self, controller: &Rc<RefCell<Self>>) {
        let weak = Rc::downgrade(controller);
        self._pomodoro_timer
            .start(TimerMode::Repeated, Duration::from_secs(1), move || {
                if let Some(ctrl) = weak.upgrade() {
                    let Ok(mut c) = ctrl.try_borrow_mut() else {
                        return;
                    };
                    if c.pomodoro.running {
                        let finished = c.pomodoro.tick();
                        c.island_win
                            .set_pomodoro_text(SharedString::from(c.pomodoro.text()));
                        if finished {
                            c.handle_command(AppCommand::PushNotification(
                                aura_core::IslandNotification {
                                    id: 300,
                                    title: "Pomodoro complete".into(),
                                    body: "Take a short break".into(),
                                    priority: aura_core::NotificationPriority::High,
                                    duration_ms: 5000,
                                },
                            ));
                        }
                    }
                }
            });
    }

    fn wire_callbacks(controller: &Rc<RefCell<Self>>) {
        let c = controller.borrow();

        let weak = Rc::downgrade(controller);
        c.island_win.on_toggle_expand(move || {
            if let Some(ctrl) = weak.upgrade() {
                ctrl.borrow_mut()
                    .handle_command(AppCommand::ToggleIslandExpanded);
            }
        });
        let weak = Rc::downgrade(controller);
        wire_island_drag(&c.island_win, move |position| {
            if let Some(ctrl) = weak.upgrade() {
                let mut ctrl = ctrl.borrow_mut();
                ctrl.settings.island.position = Some(position);
                ctrl.persist_and_sync();
            }
        });
        let weak = Rc::downgrade(controller);
        c.island_win.on_hover_changed(move |hovered| {
            if let Some(ctrl) = weak.upgrade() {
                ctrl.borrow_mut()
                    .handle_command(AppCommand::SetIslandHover(hovered));
            }
        });
        let weak = Rc::downgrade(controller);
        c.island_win.on_dismiss_notification(move || {
            if let Some(ctrl) = weak.upgrade() {
                ctrl.borrow_mut()
                    .handle_command(AppCommand::DismissNotification);
            }
        });
        let weak = Rc::downgrade(controller);
        c.island_win.on_open_settings(move || {
            if let Some(ctrl) = weak.upgrade() {
                ctrl.borrow_mut().handle_command(AppCommand::OpenSettings);
            }
        });
        let weak = Rc::downgrade(controller);
        c.island_win.on_clean_system(move || {
            if let Some(ctrl) = weak.upgrade()
                && let Ok(mut ctrl) = ctrl.try_borrow_mut()
            {
                ctrl.handle_command(AppCommand::CleanSystemTemp);
            }
        });
        let weak = Rc::downgrade(controller);
        c.island_win.on_refresh_weather(move || {
            if let Some(ctrl) = weak.upgrade()
                && let Ok(mut ctrl) = ctrl.try_borrow_mut()
            {
                ctrl.handle_command(AppCommand::RefreshWeather);
            }
        });
        let weak = Rc::downgrade(controller);
        c.island_win.on_set_weather_location(move |query| {
            if let Some(ctrl) = weak.upgrade()
                && let Ok(mut ctrl) = ctrl.try_borrow_mut()
            {
                ctrl.handle_command(AppCommand::SetWeatherLocation(query.to_string()));
            }
        });
        let weak = Rc::downgrade(controller);
        c.island_win.on_media_play_pause(move || {
            if let Some(ctrl) = weak.upgrade()
                && let Ok(mut ctrl) = ctrl.try_borrow_mut()
            {
                ctrl.handle_command(AppCommand::MediaPlayPause);
            }
        });
        let weak = Rc::downgrade(controller);
        c.island_win.on_media_next(move || {
            if let Some(ctrl) = weak.upgrade()
                && let Ok(mut ctrl) = ctrl.try_borrow_mut()
            {
                ctrl.handle_command(AppCommand::MediaNext);
            }
        });
        let weak = Rc::downgrade(controller);
        c.island_win.on_media_previous(move || {
            if let Some(ctrl) = weak.upgrade()
                && let Ok(mut ctrl) = ctrl.try_borrow_mut()
            {
                ctrl.handle_command(AppCommand::MediaPrevious);
            }
        });
        let weak = Rc::downgrade(controller);
        c.island_win.on_media_seek(move |ratio| {
            if let Some(ctrl) = weak.upgrade()
                && let Ok(mut ctrl) = ctrl.try_borrow_mut()
            {
                ctrl.handle_command(AppCommand::MediaSeek(ratio));
            }
        });
        let weak = Rc::downgrade(controller);
        c.island_win.on_media_switch_source(move || {
            if let Some(ctrl) = weak.upgrade()
                && let Ok(mut ctrl) = ctrl.try_borrow_mut()
            {
                ctrl.handle_command(AppCommand::MediaSwitchSource);
            }
        });
        let weak = Rc::downgrade(controller);
        c.island_win.on_media_toggle_favorite(move || {
            if let Some(ctrl) = weak.upgrade()
                && let Ok(mut ctrl) = ctrl.try_borrow_mut()
            {
                ctrl.handle_command(AppCommand::MediaToggleFavorite);
            }
        });
        let weak = Rc::downgrade(controller);
        c.island_win.on_set_system_volume(move |vol| {
            if let Some(ctrl) = weak.upgrade()
                && let Ok(mut ctrl) = ctrl.try_borrow_mut()
            {
                ctrl.handle_command(AppCommand::SetSystemVolume(vol));
            }
        });
        let weak = Rc::downgrade(controller);
        c.island_win.on_set_system_brightness(move |lvl| {
            if let Some(ctrl) = weak.upgrade()
                && let Ok(mut ctrl) = ctrl.try_borrow_mut()
            {
                ctrl.handle_command(AppCommand::SetSystemBrightness(lvl));
            }
        });
        let weak = Rc::downgrade(controller);
        c.island_win.on_open_windows_uri(move |uri| {
            if let Some(ctrl) = weak.upgrade()
                && let Ok(mut ctrl) = ctrl.try_borrow_mut()
            {
                ctrl.handle_command(AppCommand::OpenWindowsUri(uri.to_string()));
            }
        });
        let weak = Rc::downgrade(controller);
        c.island_win.on_system_power_lock(move || {
            if let Some(ctrl) = weak.upgrade()
                && let Ok(mut ctrl) = ctrl.try_borrow_mut()
            {
                ctrl.handle_command(AppCommand::SystemPowerLock);
            }
        });
        let weak = Rc::downgrade(controller);
        c.island_win.on_system_power_sleep(move || {
            if let Some(ctrl) = weak.upgrade()
                && let Ok(mut ctrl) = ctrl.try_borrow_mut()
            {
                ctrl.handle_command(AppCommand::SystemPowerSleep);
            }
        });
        let weak = Rc::downgrade(controller);
        c.island_win.on_system_power_restart(move || {
            if let Some(ctrl) = weak.upgrade()
                && let Ok(mut ctrl) = ctrl.try_borrow_mut()
            {
                ctrl.handle_command(AppCommand::SystemPowerRestart);
            }
        });
        let weak = Rc::downgrade(controller);
        c.island_win.on_system_power_shutdown(move || {
            if let Some(ctrl) = weak.upgrade()
                && let Ok(mut ctrl) = ctrl.try_borrow_mut()
            {
                ctrl.handle_command(AppCommand::SystemPowerShutdown);
            }
        });
        let weak = Rc::downgrade(controller);
        c.island_win.on_cycle_theme(move || {
            if let Some(ctrl) = weak.upgrade() {
                let next = ctrl.borrow().settings.appearance.theme.next();
                ctrl.borrow_mut()
                    .handle_command(AppCommand::SelectTheme(next));
            }
        });
        let weak = Rc::downgrade(controller);
        c.island_win.on_select_mode(move |idx| {
            if let Some(ctrl) = weak.upgrade() {
                ctrl.borrow_mut()
                    .handle_command(AppCommand::SetMode(aura_core::ModeId::from_index(idx)));
            }
        });
        let weak = Rc::downgrade(controller);
        c.island_win.on_select_effect(move |idx| {
            if let Some(ctrl) = weak.upgrade() {
                ctrl.borrow_mut().handle_command(AppCommand::SelectEffect(
                    aura_core::EffectId::from_index(idx),
                ));
            }
        });
        let weak = Rc::downgrade(controller);
        c.island_win.on_toggle_pomodoro(move || {
            if let Some(ctrl) = weak.upgrade() {
                ctrl.borrow_mut().handle_command(AppCommand::TogglePomodoro);
            }
        });
        let weak = Rc::downgrade(controller);
        c.island_win.on_focus_task_edited(move |task| {
            if let Some(ctrl) = weak.upgrade() {
                ctrl.borrow_mut()
                    .handle_command(AppCommand::SetFocusTask(task.to_string()));
            }
        });

        let weak = Rc::downgrade(controller);
        c.settings_win.on_set_island_enabled(move |v| {
            if let Some(ctrl) = weak.upgrade() {
                ctrl.borrow_mut()
                    .handle_command(AppCommand::SetIslandVisible(v));
            }
        });
        let weak = Rc::downgrade(controller);
        c.settings_win.on_set_weather_enabled(move |enabled| {
            if let Some(ctrl) = weak.upgrade() {
                ctrl.borrow_mut()
                    .handle_command(AppCommand::SetWeatherEnabled(enabled));
            }
        });
        let weak = Rc::downgrade(controller);
        c.settings_win.on_select_theme(move |idx| {
            if let Some(ctrl) = weak.upgrade() {
                ctrl.borrow_mut()
                    .handle_command(AppCommand::SelectTheme(aura_core::ThemeId::from_index(idx)));
            }
        });
        let weak = Rc::downgrade(controller);
        c.settings_win.on_set_glass_opacity(move |opacity| {
            if let Some(ctrl) = weak.upgrade() {
                ctrl.borrow_mut()
                    .handle_command(AppCommand::SetGlassOpacity(opacity));
            }
        });
        let weak = Rc::downgrade(controller);
        c.settings_win.on_select_skin(move |idx| {
            if let Some(ctrl) = weak.upgrade() {
                ctrl.borrow_mut()
                    .handle_command(AppCommand::SelectSkin(aura_core::SkinId::from_index(idx)));
            }
        });
        let weak = Rc::downgrade(controller);
        c.settings_win.on_set_glass_blur(move |blur| {
            if let Some(ctrl) = weak.upgrade() {
                ctrl.borrow_mut()
                    .handle_command(AppCommand::SetGlassBlur(blur));
            }
        });
        let weak = Rc::downgrade(controller);
        c.settings_win.on_set_animated_border(move |enabled| {
            if let Some(ctrl) = weak.upgrade() {
                ctrl.borrow_mut()
                    .handle_command(AppCommand::SetAnimatedBorder(enabled));
            }
        });
        let weak = Rc::downgrade(controller);
        c.settings_win.on_set_grain_strength(move |strength| {
            if let Some(ctrl) = weak.upgrade() {
                ctrl.borrow_mut()
                    .handle_command(AppCommand::SetGrainStrength(strength));
            }
        });
        let weak = Rc::downgrade(controller);
        c.settings_win.on_select_effect(move |idx| {
            if let Some(ctrl) = weak.upgrade() {
                ctrl.borrow_mut().handle_command(AppCommand::SelectEffect(
                    aura_core::EffectId::from_index(idx),
                ));
            }
        });
        let weak = Rc::downgrade(controller);
        c.settings_win.on_set_effect_density(move |density| {
            if let Some(ctrl) = weak.upgrade() {
                ctrl.borrow_mut()
                    .handle_command(AppCommand::SetEffectDensity(density));
            }
        });
        let weak = Rc::downgrade(controller);
        c.settings_win.on_set_effect_speed(move |speed| {
            if let Some(ctrl) = weak.upgrade() {
                ctrl.borrow_mut()
                    .handle_command(AppCommand::SetEffectSpeed(speed));
            }
        });
        let weak = Rc::downgrade(controller);
        c.settings_win.on_set_effect_opacity(move |opacity| {
            if let Some(ctrl) = weak.upgrade() {
                ctrl.borrow_mut()
                    .handle_command(AppCommand::SetEffectOpacity(opacity));
            }
        });
        let weak = Rc::downgrade(controller);
        c.settings_win.on_set_lightning_enabled(move |enabled| {
            if let Some(ctrl) = weak.upgrade() {
                ctrl.borrow_mut()
                    .handle_command(AppCommand::SetLightningEnabled(enabled));
            }
        });
        let weak = Rc::downgrade(controller);
        c.settings_win.on_set_reduced_motion(move |v| {
            if let Some(ctrl) = weak.upgrade() {
                ctrl.borrow_mut()
                    .handle_command(AppCommand::SetReducedMotion(v));
            }
        });
        let weak = Rc::downgrade(controller);
        c.settings_win.on_reset_defaults(move || {
            if let Some(ctrl) = weak.upgrade() {
                ctrl.borrow_mut().handle_command(AppCommand::ResetSettings);
            }
        });

        c.settings_win
            .window()
            .on_close_requested(|| slint::CloseRequestResponse::HideWindow);
    }
}
