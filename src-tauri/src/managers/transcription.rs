use crate::audio_toolkit::{
    apply_custom_words, apply_replacements, filter_transcription_output, TextPipelineLanguage,
};
use crate::managers::audio::AudioRecordingManager;
use crate::managers::engine_limits::{
    check_parakeet_input_length, LoadFailureNotification, WEDGED_ENGINE_ERROR,
};
use crate::managers::model::{EngineType, ModelManager};
use crate::managers::watchdog::{run_with_watchdog, GenerationGate, WatchdogOutcome};
use crate::settings::{
    get_settings, ModelUnloadTimeout, OrtAcceleratorSetting, WhisperAcceleratorSetting,
};
use anyhow::Result;
use log::{debug, error, info, warn};
use serde::Serialize;
use specta::Type;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, SystemTime};
use tauri::{AppHandle, Emitter, Manager};
use transcribe_rs::{
    onnx::{
        canary::CanaryModel,
        cohere::CohereModel,
        gigaam::GigaAMModel,
        moonshine::{MoonshineModel, MoonshineVariant, StreamingModel},
        parakeet::{ParakeetModel, ParakeetParams, TimestampGranularity},
        sense_voice::{SenseVoiceModel, SenseVoiceParams},
        Quantization,
    },
    whisper_cpp::{WhisperEngine, WhisperInferenceParams},
    SpeechModel, TranscribeOptions,
};

#[derive(Clone, Debug, Serialize)]
pub struct ModelStateEvent {
    pub event_type: String,
    pub model_id: Option<String>,
    pub model_name: Option<String>,
    pub error: Option<String>,
}

/// Text plus the exact language contract used by every downstream formatter.
#[derive(Clone, Debug)]
pub struct TranscribedText {
    pub text: String,
    pub language: TextPipelineLanguage,
}

enum LoadedEngine {
    Whisper(WhisperEngine),
    Parakeet(ParakeetModel),
    Moonshine(MoonshineModel),
    MoonshineStreaming(StreamingModel),
    SenseVoice(SenseVoiceModel),
    GigaAM(GigaAMModel),
    Canary(CanaryModel),
    Cohere(CohereModel),
}

/// RAII guard that clears the `is_loading` flag and notifies waiters on drop.
/// Ensures the loading flag is always reset, even on early returns or panics.
pub struct LoadingGuard {
    is_loading: Arc<Mutex<bool>>,
    loading_condvar: Arc<Condvar>,
}

impl Drop for LoadingGuard {
    fn drop(&mut self) {
        let mut is_loading = self.is_loading.lock().unwrap();
        *is_loading = false;
        self.loading_condvar.notify_all();
    }
}

fn spawn_model_load_task<F, T>(loading_guard: LoadingGuard, load: F) -> thread::JoinHandle<T>
where
    F: FnOnce() -> T + Send + 'static,
    T: Send + 'static,
{
    thread::spawn(move || {
        let _loading_guard = loading_guard;
        load()
    })
}

/// How long a transcription waits for an in-flight model load before it gives
/// up (issue #90). The load runs in the background from the moment the hotkey
/// goes down, and a large Whisper model on a slow disk can take minutes. This
/// budget is separate from the transcription watchdog, so load time never
/// counts as a stuck engine.
const MODEL_LOAD_WAIT_BUDGET: Duration = Duration::from_secs(600);

/// Transcription error when a model load is still running: past
/// [`MODEL_LOAD_WAIT_BUDGET`], or started after the wait ended. A stable code,
/// not prose:
/// `src/lib/transcription-error.ts` maps it to translated copy that tells the
/// user to try again in a moment.
const MODEL_STILL_LOADING_ERROR: &str = "model_still_loading";

/// Blocks until no model load is in flight or `budget` passes. Returns `true`
/// when the load has settled (finished or failed; the caller checks the
/// engine slot), `false` when it is still running at the deadline.
fn wait_for_model_load(
    is_loading: &Mutex<bool>,
    loading_condvar: &Condvar,
    budget: Duration,
) -> bool {
    let is_loading = is_loading.lock().unwrap_or_else(|p| p.into_inner());
    let (is_loading, _) = loading_condvar
        .wait_timeout_while(is_loading, budget, |loading| *loading)
        .unwrap_or_else(|p| p.into_inner());
    !*is_loading
}

/// Load-failure code for a Whisper model path that is not valid UTF-8.
/// `src/lib/model-state-error.ts` maps it to translated copy.
const WHISPER_MODEL_PATH_NOT_UTF8: &str = "whisper_model_path_not_utf8";

/// Returns the model path to hand to the Whisper engine, or an error when the
/// engine would panic on it.
///
/// Every other engine takes the model as `&Path`. Whisper does not:
/// transcribe-rs 0.3.8 converts it with `to_str().unwrap()`
/// (`whisper_cpp/mod.rs:180`) because whisper-rs takes `&str`. On a path that
/// is not valid UTF-8, such as a Windows profile name with an unpaired
/// surrogate, the load panicked inside the dependency after `loading_started`
/// was sent (issue #80). The selector stayed on "loading", a failed selection
/// was not reverted, and every recording start tried the load again. This
/// turns that into an ordinary load error with the usual toast.
///
/// The error is a stable code, not prose: the frontend maps it to translated
/// copy (`errors.whisperModelPathNotUtf8`) that says what to do, because the
/// user usually cannot rename the folder. The bad character is in the Windows
/// user name. Portable mode keeps models next to the executable instead of
/// under the profile (`portable.rs`).
fn whisper_model_path(model_path: &Path) -> Result<&Path> {
    if model_path.to_str().is_none() {
        return Err(anyhow::anyhow!(WHISPER_MODEL_PATH_NOT_UTF8));
    }
    Ok(model_path)
}

#[derive(Clone)]
pub struct TranscriptionManager {
    engine: Arc<GenerationGate<LoadedEngine>>,
    model_manager: Arc<ModelManager>,
    app_handle: AppHandle,
    current_model_id: Arc<Mutex<Option<String>>>,
    last_activity: Arc<AtomicU64>,
    shutdown_signal: Arc<AtomicBool>,
    watcher_handle: Arc<Mutex<Option<thread::JoinHandle<()>>>>,
    is_loading: Arc<Mutex<bool>>,
    loading_condvar: Arc<Condvar>,
    load_failure_notification: Arc<LoadFailureNotification>,
    /// Number of transcribe calls whose watchdog fired and whose worker has
    /// not resolved yet (issue #58). While nonzero, new transcriptions and
    /// model loads are refused so retries cannot stack additional engines on
    /// top of the one the wedged worker still holds.
    wedged_workers: Arc<AtomicUsize>,
}

impl TranscriptionManager {
    pub fn new(app_handle: &AppHandle, model_manager: Arc<ModelManager>) -> Result<Self> {
        let manager = Self {
            engine: Arc::new(GenerationGate::new()),
            model_manager,
            app_handle: app_handle.clone(),
            current_model_id: Arc::new(Mutex::new(None)),
            last_activity: Arc::new(AtomicU64::new(Self::now_ms())),
            shutdown_signal: Arc::new(AtomicBool::new(false)),
            watcher_handle: Arc::new(Mutex::new(None)),
            is_loading: Arc::new(Mutex::new(false)),
            loading_condvar: Arc::new(Condvar::new()),
            load_failure_notification: Arc::new(LoadFailureNotification::default()),
            wedged_workers: Arc::new(AtomicUsize::new(0)),
        };

        // Start the idle watcher
        {
            let app_handle_cloned = app_handle.clone();
            let manager_cloned = manager.clone();
            let shutdown_signal = manager.shutdown_signal.clone();
            let handle = thread::spawn(move || {
                debug!("Idle watcher thread started");
                while !shutdown_signal.load(Ordering::Relaxed) {
                    thread::sleep(Duration::from_secs(10)); // Check every 10 seconds

                    // Check shutdown signal again after sleep
                    if shutdown_signal.load(Ordering::Relaxed) {
                        break;
                    }

                    let settings = get_settings(&app_handle_cloned);
                    let timeout = settings.model_unload_timeout;

                    // Skip Immediately — that variant is handled by
                    // maybe_unload_immediately() after each transcription.
                    // Treating it as 0s here would unload the model mid-recording.
                    if timeout == ModelUnloadTimeout::Immediately {
                        continue;
                    }

                    // While recording, keep the idle timer fresh so the
                    // model is never unloaded mid-session.
                    let is_recording = app_handle_cloned
                        .try_state::<Arc<AudioRecordingManager>>()
                        .is_some_and(|a| a.is_recording());
                    if is_recording {
                        manager_cloned.touch_activity();
                        continue;
                    }

                    if let Some(limit_seconds) = timeout.to_seconds() {
                        let last = manager_cloned.last_activity.load(Ordering::Relaxed);
                        let now_ms = TranscriptionManager::now_ms();
                        let idle_ms = now_ms.saturating_sub(last);
                        let limit_ms = limit_seconds * 1000;

                        if idle_ms > limit_ms {
                            // idle -> unload
                            if manager_cloned.is_model_loaded() {
                                let unload_start = std::time::Instant::now();
                                info!(
                                    "Model idle for {}s (limit: {}s), unloading",
                                    idle_ms / 1000,
                                    limit_seconds
                                );
                                match manager_cloned.unload_model() {
                                    Ok(()) => {
                                        let unload_duration = unload_start.elapsed();
                                        info!(
                                            "Model unloaded due to inactivity (took {}ms)",
                                            unload_duration.as_millis()
                                        );
                                    }
                                    Err(e) => {
                                        error!("Failed to unload idle model: {}", e);
                                    }
                                }
                            }
                        }
                    }
                }
                debug!("Idle watcher thread shutting down gracefully");
            });
            *manager.watcher_handle.lock().unwrap() = Some(handle);
        }

        Ok(manager)
    }

    pub fn is_model_loaded(&self) -> bool {
        self.engine.is_occupied()
    }

    /// Whether an earlier transcription timed out and its worker is still
    /// running (holding an engine). See `wedged_workers`.
    pub fn is_wedged(&self) -> bool {
        self.wedged_workers.load(Ordering::SeqCst) > 0
    }

    /// Atomically check whether a model load is in progress and, if not, mark
    /// one as starting. Returns a [`LoadingGuard`] whose [`Drop`] impl will
    /// clear the flag and wake waiters. Returns `None` if a load is already in
    /// progress.
    pub fn try_start_loading(&self) -> Option<LoadingGuard> {
        let mut is_loading = self.is_loading.lock().unwrap();
        if *is_loading {
            return None;
        }
        *is_loading = true;
        Some(LoadingGuard {
            is_loading: self.is_loading.clone(),
            loading_condvar: self.loading_condvar.clone(),
        })
    }

    pub fn unload_model(&self) -> Result<()> {
        let unload_start = std::time::Instant::now();
        debug!("Starting to unload model");

        // Dropping the engine frees all resources. clear() also bumps the
        // slot generation, so a transcription currently holding the engine
        // cannot restore it after this unload.
        self.engine.clear();
        self.load_failure_notification.clear();
        {
            let mut current_model = self.current_model_id.lock().unwrap();
            *current_model = None;
        }

        // Emit unloaded event
        let _ = self.app_handle.emit(
            "model-state-changed",
            ModelStateEvent {
                event_type: "unloaded".to_string(),
                model_id: None,
                model_name: None,
                error: None,
            },
        );

        let unload_duration = unload_start.elapsed();
        debug!(
            "Model unloaded manually (took {}ms)",
            unload_duration.as_millis()
        );
        Ok(())
    }

    fn now_ms() -> u64 {
        SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64
    }

    /// Reset the idle timer to now.
    fn touch_activity(&self) {
        self.last_activity.store(Self::now_ms(), Ordering::Relaxed);
    }

    /// Unloads the model immediately if the setting is enabled and the model is loaded
    pub fn maybe_unload_immediately(&self, context: &str) {
        let settings = get_settings(&self.app_handle);
        if settings.model_unload_timeout == ModelUnloadTimeout::Immediately
            && self.is_model_loaded()
        {
            info!("Immediately unloading model after {}", context);
            if let Err(e) = self.unload_model() {
                warn!("Failed to immediately unload model: {}", e);
            }
        }
    }

    pub fn load_model(&self, model_id: &str) -> Result<()> {
        let load_start = std::time::Instant::now();
        debug!("Starting to load model: {}", model_id);
        self.load_failure_notification.clear();

        // Refuse to stack another engine while a wedged transcription still
        // holds one (issue #58) — repeated retries would otherwise pile up
        // engines and exhaust VRAM/RAM. The loading_failed event surfaces the
        // refusal as the usual model-load toast.
        if self.is_wedged() {
            let emitted = self
                .app_handle
                .emit(
                    "model-state-changed",
                    ModelStateEvent {
                        event_type: "loading_failed".to_string(),
                        model_id: Some(model_id.to_string()),
                        model_name: None,
                        error: Some(WEDGED_ENGINE_ERROR.to_string()),
                    },
                )
                .is_ok();
            self.load_failure_notification.record_emission(emitted);
            return Err(anyhow::anyhow!(WEDGED_ENGINE_ERROR));
        }

        // Emit loading started event
        let _ = self.app_handle.emit(
            "model-state-changed",
            ModelStateEvent {
                event_type: "loading_started".to_string(),
                model_id: Some(model_id.to_string()),
                model_name: None,
                error: None,
            },
        );

        let model_info = match self.model_manager.get_model_info(model_id) {
            Some(model_info) => model_info,
            None => {
                let error_msg = format!("Model not found: {}", model_id);
                let emitted = self
                    .app_handle
                    .emit(
                        "model-state-changed",
                        ModelStateEvent {
                            event_type: "loading_failed".to_string(),
                            model_id: Some(model_id.to_string()),
                            model_name: None,
                            // The localized toast title is sufficient here; keep
                            // the backend detail in the Rust error log rather than
                            // surfacing untranslated text in the UI.
                            error: None,
                        },
                    )
                    .is_ok();
                self.load_failure_notification.record_emission(emitted);
                return Err(anyhow::anyhow!(error_msg));
            }
        };

        let emit_loading_failed = |error_msg: &str| {
            let emitted = self
                .app_handle
                .emit(
                    "model-state-changed",
                    ModelStateEvent {
                        event_type: "loading_failed".to_string(),
                        model_id: Some(model_id.to_string()),
                        model_name: Some(model_info.name.clone()),
                        error: Some(error_msg.to_string()),
                    },
                )
                .is_ok();
            self.load_failure_notification.record_emission(emitted);
        };

        if !model_info.is_downloaded {
            let error_msg = "Model not downloaded";
            emit_loading_failed(error_msg);
            return Err(anyhow::anyhow!(error_msg));
        }

        let model_path = self.model_manager.get_model_path(model_id).map_err(|e| {
            let error_msg = format!("Failed to resolve model path for {}: {}", model_id, e);
            emit_loading_failed(&error_msg);
            anyhow::anyhow!(error_msg)
        })?;

        // Create appropriate engine based on model type
        let loaded_engine = match model_info.engine_type {
            EngineType::Whisper => {
                let path = whisper_model_path(&model_path).map_err(|e| {
                    // The event carries the bare code so the toast can be
                    // translated; the returned error keeps the path for logs.
                    emit_loading_failed(WHISPER_MODEL_PATH_NOT_UTF8);
                    anyhow::anyhow!(
                        "Failed to load whisper model {}: {} ({})",
                        model_id,
                        e,
                        model_path.display()
                    )
                })?;
                let engine = WhisperEngine::load(path).map_err(|e| {
                    let error_msg = format!("Failed to load whisper model {}: {}", model_id, e);
                    emit_loading_failed(&error_msg);
                    anyhow::anyhow!(error_msg)
                })?;
                LoadedEngine::Whisper(engine)
            }
            EngineType::Parakeet => {
                let engine =
                    ParakeetModel::load(&model_path, &Quantization::Int8).map_err(|e| {
                        let error_msg =
                            format!("Failed to load parakeet model {}: {}", model_id, e);
                        emit_loading_failed(&error_msg);
                        anyhow::anyhow!(error_msg)
                    })?;
                LoadedEngine::Parakeet(engine)
            }
            EngineType::Moonshine => {
                let engine = MoonshineModel::load(
                    &model_path,
                    MoonshineVariant::Base,
                    &Quantization::default(),
                )
                .map_err(|e| {
                    let error_msg = format!("Failed to load moonshine model {}: {}", model_id, e);
                    emit_loading_failed(&error_msg);
                    anyhow::anyhow!(error_msg)
                })?;
                LoadedEngine::Moonshine(engine)
            }
            EngineType::MoonshineStreaming => {
                let engine = StreamingModel::load(&model_path, 0, &Quantization::default())
                    .map_err(|e| {
                        let error_msg = format!(
                            "Failed to load moonshine streaming model {}: {}",
                            model_id, e
                        );
                        emit_loading_failed(&error_msg);
                        anyhow::anyhow!(error_msg)
                    })?;
                LoadedEngine::MoonshineStreaming(engine)
            }
            EngineType::SenseVoice => {
                let engine =
                    SenseVoiceModel::load(&model_path, &Quantization::Int8).map_err(|e| {
                        let error_msg =
                            format!("Failed to load SenseVoice model {}: {}", model_id, e);
                        emit_loading_failed(&error_msg);
                        anyhow::anyhow!(error_msg)
                    })?;
                LoadedEngine::SenseVoice(engine)
            }
            EngineType::GigaAM => {
                let engine = GigaAMModel::load(&model_path, &Quantization::Int8).map_err(|e| {
                    let error_msg = format!("Failed to load gigaam model {}: {}", model_id, e);
                    emit_loading_failed(&error_msg);
                    anyhow::anyhow!(error_msg)
                })?;
                LoadedEngine::GigaAM(engine)
            }
            EngineType::Canary => {
                let engine = CanaryModel::load(&model_path, &Quantization::Int8).map_err(|e| {
                    let error_msg = format!("Failed to load canary model {}: {}", model_id, e);
                    emit_loading_failed(&error_msg);
                    anyhow::anyhow!(error_msg)
                })?;
                LoadedEngine::Canary(engine)
            }
            EngineType::Cohere => {
                let engine = CohereModel::load(&model_path, &Quantization::Int8).map_err(|e| {
                    let error_msg = format!("Failed to load cohere model {}: {}", model_id, e);
                    emit_loading_failed(&error_msg);
                    anyhow::anyhow!(error_msg)
                })?;
                LoadedEngine::Cohere(engine)
            }
        };

        // Update the current engine and model ID
        self.engine.install(loaded_engine);
        {
            let mut current_model = self.current_model_id.lock().unwrap();
            *current_model = Some(model_id.to_string());
        }

        // Reset idle timer so the watcher doesn't immediately unload a just-loaded model
        self.touch_activity();

        // Emit loading completed event
        let _ = self.app_handle.emit(
            "model-state-changed",
            ModelStateEvent {
                event_type: "loading_completed".to_string(),
                model_id: Some(model_id.to_string()),
                model_name: Some(model_info.name.clone()),
                error: None,
            },
        );

        let load_duration = load_start.elapsed();
        debug!(
            "Successfully loaded transcription model: {} (took {}ms)",
            model_id,
            load_duration.as_millis()
        );
        Ok(())
    }

    /// Kicks off the model loading in a background thread if it's not already loaded
    pub fn initiate_model_load(&self) {
        if self.is_model_loaded() {
            return;
        }

        let Some(loading_guard) = self.try_start_loading() else {
            return;
        };

        // Another path can finish loading between the first check and taking
        // the loading guard. Do not start a redundant load in that case.
        if self.is_model_loaded() {
            return;
        }

        let self_clone = self.clone();
        spawn_model_load_task(loading_guard, move || {
            let settings = get_settings(&self_clone.app_handle);
            if let Err(e) = self_clone.load_model(&settings.selected_model) {
                error!("Failed to load model: {}", e);
            }
        });
    }

    pub fn get_current_model(&self) -> Option<String> {
        let current_model = self.current_model_id.lock().unwrap();
        current_model.clone()
    }

    pub fn transcribe(&self, audio: Vec<f32>) -> Result<TranscribedText> {
        #[cfg(debug_assertions)]
        if std::env::var("HANDY_FORCE_TRANSCRIPTION_FAILURE").is_ok() {
            return Err(anyhow::anyhow!(
                "Simulated transcription failure (HANDY_FORCE_TRANSCRIPTION_FAILURE)"
            ));
        }

        // Manual repro hook for the issue #58 watchdog: simulate a wedged
        // engine so the timeout/recovery path can be exercised in a dev build.
        #[cfg(debug_assertions)]
        if std::env::var("HANDY_FORCE_TRANSCRIPTION_HANG").is_ok() {
            warn!("Simulating wedged engine (HANDY_FORCE_TRANSCRIPTION_HANG); blocking forever");
            loop {
                thread::sleep(Duration::from_secs(60));
            }
        }

        // Update last activity timestamp
        self.touch_activity();

        let st = std::time::Instant::now();

        debug!("Audio vector length: {}", audio.len());

        if audio.is_empty() {
            debug!("Empty audio vector");
            self.maybe_unload_immediately("empty audio");
            return Ok(TranscribedText {
                text: String::new(),
                language: TextPipelineLanguage::unknown(),
            });
        }

        {
            // `transcribe_with_watchdog` already waited for any load in flight
            // (issue #90). A load that started since then is not waited on:
            // this runs inside the watchdog, so waiting here would count load
            // time against the transcription deadline again.
            if *self.is_loading.lock().unwrap() {
                return Err(anyhow::anyhow!(MODEL_STILL_LOADING_ERROR));
            }

            if !self.engine.is_occupied() {
                return Err(anyhow::anyhow!(self
                    .load_failure_notification
                    .take_missing_engine_error()));
            }
            // A usable engine means any earlier load-failure notification did
            // not cause this transcription attempt to fail.
            self.load_failure_notification.clear();
        }

        // Get current settings for configuration
        let settings = get_settings(&self.app_handle);

        // When opt-in personalization (issue #16) is enabled, fold the learned dictionary into the
        // effective lists handed to the existing matcher: learned words bias/fuzzy-correct exactly
        // like `custom_words`, and learned replacements run deterministically like
        // `word_replacements`. When disabled these are the user-authored lists verbatim, so the
        // pipeline behaves identically to before.
        let effective_custom_words: Vec<String> = if settings.personalization.enabled {
            settings
                .custom_words
                .iter()
                .chain(settings.personalization.learned_words.iter())
                .cloned()
                .collect()
        } else {
            settings.custom_words.clone()
        };
        let effective_replacements: Vec<crate::settings::WordReplacement> =
            if settings.personalization.enabled {
                settings
                    .word_replacements
                    .iter()
                    .chain(settings.personalization.learned_replacements.iter())
                    .cloned()
                    .collect()
            } else {
                settings.word_replacements.clone()
            };

        let model_info = self.model_manager.get_model_info(&settings.selected_model);

        // Validate selected language against the model's supported languages.
        // If the language isn't supported, fall back to "auto" to prevent errors.
        let validated_language = if settings.selected_language == "auto" {
            "auto".to_string()
        } else {
            let is_supported = model_info
                .as_ref()
                .map(|info| {
                    info.supported_languages.is_empty()
                        || info
                            .supported_languages
                            .contains(&settings.selected_language)
                })
                .unwrap_or(true);

            if is_supported {
                settings.selected_language.clone()
            } else {
                warn!(
                    "Language '{}' not supported by current model, falling back to auto-detect",
                    settings.selected_language
                );
                "auto".to_string()
            }
        };

        let translation_is_effective = settings.translate_to_english
            && model_info
                .as_ref()
                .is_some_and(|info| info.supports_translation);
        let fixed_model_language = model_info.as_ref().and_then(|info| {
            (!info.supports_language_selection && info.supported_languages.len() == 1)
                .then(|| info.supported_languages[0].as_str())
        });
        let language = TextPipelineLanguage::from_transcription_settings(
            &validated_language,
            translation_is_effective,
            model_info
                .as_ref()
                .is_none_or(|info| info.supports_language_selection),
            fixed_model_language,
        );

        // Perform transcription with the appropriate engine.
        // We use catch_unwind to prevent engine panics from poisoning the mutex,
        // which would make the app hang indefinitely on subsequent operations.
        let result = {
            // Take the engine out so we own it during transcription, together
            // with the slot generation observed at take time.
            // If the engine panics, we simply don't put it back (effectively unloading it)
            // instead of poisoning the mutex.
            let (mut engine, taken_generation) = match self.engine.take() {
                Some(taken) => taken,
                None => {
                    return Err(anyhow::anyhow!(self
                        .load_failure_notification
                        .take_missing_engine_error()));
                }
            };

            // take() released the slot lock — no mutex held during the engine call

            // Parakeet silently drops audio past its baked positional-encoding
            // range (issue #169); refuse over-long input with an explicit
            // error instead, restoring the engine so it stays usable.
            if matches!(engine, LoadedEngine::Parakeet(_)) {
                if let Err(message) = check_parakeet_input_length(audio.len()) {
                    if self.engine.try_restore(engine, taken_generation) {
                        // Match the successful-transcription and empty-audio
                        // paths: a refused recording is still a completed use
                        // of the engine for immediate-unload policy purposes.
                        self.maybe_unload_immediately("parakeet length refusal");
                    } else {
                        warn!(
                            "Engine slot changed while checking Parakeet input length; \
                             dropping the stale engine instead of restoring it"
                        );
                    }
                    return Err(anyhow::anyhow!(message));
                }
            }

            let transcribe_result = catch_unwind(AssertUnwindSafe(
                || -> Result<transcribe_rs::TranscriptionResult> {
                    match &mut engine {
                        LoadedEngine::Whisper(whisper_engine) => {
                            let whisper_language = if validated_language == "auto" {
                                None
                            } else {
                                let normalized = if validated_language == "zh-Hans"
                                    || validated_language == "zh-Hant"
                                {
                                    "zh".to_string()
                                } else {
                                    validated_language.clone()
                                };
                                Some(normalized)
                            };

                            let params = WhisperInferenceParams {
                                language: whisper_language,
                                translate: translation_is_effective,
                                initial_prompt: if effective_custom_words.is_empty() {
                                    None
                                } else {
                                    Some(effective_custom_words.join(", "))
                                },
                                ..Default::default()
                            };

                            whisper_engine
                                .transcribe_with(&audio, &params)
                                .map_err(|e| anyhow::anyhow!("Whisper transcription failed: {}", e))
                        }
                        LoadedEngine::Parakeet(parakeet_engine) => {
                            let params = ParakeetParams {
                                timestamp_granularity: Some(TimestampGranularity::Segment),
                                ..Default::default()
                            };
                            parakeet_engine
                                .transcribe_with(&audio, &params)
                                .map_err(|e| {
                                    anyhow::anyhow!("Parakeet transcription failed: {}", e)
                                })
                        }
                        LoadedEngine::Moonshine(moonshine_engine) => moonshine_engine
                            .transcribe(&audio, &TranscribeOptions::default())
                            .map_err(|e| anyhow::anyhow!("Moonshine transcription failed: {}", e)),
                        LoadedEngine::MoonshineStreaming(streaming_engine) => streaming_engine
                            .transcribe(&audio, &TranscribeOptions::default())
                            .map_err(|e| {
                                anyhow::anyhow!("Moonshine streaming transcription failed: {}", e)
                            }),
                        LoadedEngine::SenseVoice(sense_voice_engine) => {
                            let language = match validated_language.as_str() {
                                "zh" | "zh-Hans" | "zh-Hant" => Some("zh".to_string()),
                                "en" => Some("en".to_string()),
                                "ja" => Some("ja".to_string()),
                                "ko" => Some("ko".to_string()),
                                "yue" => Some("yue".to_string()),
                                _ => None,
                            };
                            let params = SenseVoiceParams {
                                language,
                                use_itn: Some(true),
                            };
                            sense_voice_engine
                                .transcribe_with(&audio, &params)
                                .map_err(|e| {
                                    anyhow::anyhow!("SenseVoice transcription failed: {}", e)
                                })
                        }
                        LoadedEngine::GigaAM(gigaam_engine) => gigaam_engine
                            .transcribe(&audio, &TranscribeOptions::default())
                            .map_err(|e| anyhow::anyhow!("GigaAM transcription failed: {}", e)),
                        LoadedEngine::Canary(canary_engine) => {
                            let lang = if validated_language == "auto" {
                                None
                            } else {
                                Some(validated_language.clone())
                            };
                            let options = TranscribeOptions {
                                language: lang,
                                translate: translation_is_effective,
                                ..Default::default()
                            };
                            canary_engine
                                .transcribe(&audio, &options)
                                .map_err(|e| anyhow::anyhow!("Canary transcription failed: {}", e))
                        }
                        LoadedEngine::Cohere(cohere_engine) => {
                            let lang = if validated_language == "auto" {
                                None
                            } else if validated_language == "zh-Hans"
                                || validated_language == "zh-Hant"
                            {
                                Some("zh".to_string())
                            } else {
                                Some(validated_language.clone())
                            };
                            let options = TranscribeOptions {
                                language: lang,
                                ..Default::default()
                            };
                            cohere_engine
                                .transcribe(&audio, &options)
                                .map_err(|e| anyhow::anyhow!("Cohere transcription failed: {}", e))
                        }
                    }
                },
            ));

            match transcribe_result {
                Ok(inner_result) => {
                    // Success or normal error — put the engine back, unless
                    // the slot changed while we were out (model unloaded or a
                    // different one loaded, e.g. after this call wedged and
                    // its watchdog fired). Restoring then would clobber the
                    // current engine or resurrect an unloaded one, so the
                    // stale engine is dropped instead (issue #58).
                    if self.engine.try_restore(engine, taken_generation) {
                        // Only the engine this call used may be unloaded
                        // here. After a refused restore, the slot can hold
                        // an engine that another request just loaded (#252).
                        if inner_result.is_ok() {
                            self.maybe_unload_immediately("transcription");
                        }
                    } else {
                        warn!(
                            "Engine slot changed while a transcription was running; \
                             dropping the stale engine instead of restoring it"
                        );
                    }
                    inner_result?
                }
                Err(panic_payload) => {
                    // Engine panicked — do NOT put it back (it's in an unknown state).
                    // The engine is dropped here, effectively unloading it.
                    let panic_msg = if let Some(s) = panic_payload.downcast_ref::<&str>() {
                        s.to_string()
                    } else if let Some(s) = panic_payload.downcast_ref::<String>() {
                        s.clone()
                    } else {
                        "unknown panic".to_string()
                    };
                    error!(
                        "Transcription engine panicked: {}. Model has been unloaded.",
                        panic_msg
                    );

                    // Clear the model ID so it will be reloaded on next attempt
                    {
                        let mut current_model = self
                            .current_model_id
                            .lock()
                            .unwrap_or_else(|e| e.into_inner());
                        *current_model = None;
                    }

                    let _ = self.app_handle.emit(
                        "model-state-changed",
                        ModelStateEvent {
                            event_type: "unloaded".to_string(),
                            model_id: None,
                            model_name: None,
                            error: Some(format!("Engine panicked: {}", panic_msg)),
                        },
                    );

                    return Err(anyhow::anyhow!(
                        "Transcription engine panicked: {}. The model has been unloaded and will reload on next attempt.",
                        panic_msg
                    ));
                }
            }
        };

        // Apply word correction if custom words are configured.
        // Skip for Whisper models since custom words are already passed as initial_prompt.
        let is_whisper = model_info
            .as_ref()
            .map(|info| matches!(info.engine_type, EngineType::Whisper))
            .unwrap_or(false);

        let corrected_result = if !effective_custom_words.is_empty() && !is_whisper {
            apply_custom_words(
                &result.text,
                &effective_custom_words,
                settings.word_correction_threshold,
            )
        } else {
            result.text
        };

        // Apply deterministic literal replacements. Unlike the fuzzy dictionary these are exact
        // and safe, so they run for every engine (Whisper still mishears) -- this is the path
        // that fixes large mishears like "clawed" -> "Claude".
        let corrected_result = if effective_replacements.is_empty() {
            corrected_result
        } else {
            apply_replacements(&corrected_result, &effective_replacements)
        };

        // Filter out filler words and hallucinations.
        let filtered_result = filter_transcription_output(
            &corrected_result,
            &language,
            &settings.custom_filler_words,
        );

        let et = std::time::Instant::now();
        let translation_note = if translation_is_effective {
            " (translated)"
        } else {
            ""
        };
        info!(
            "Transcription completed in {}ms{}",
            (et - st).as_millis(),
            translation_note
        );

        let final_result = filtered_result;

        if final_result.is_empty() {
            info!("Transcription result is empty");
        } else {
            info!("Transcription result: {}", final_result);
        }

        Ok(TranscribedText {
            text: final_result,
            language,
        })
    }

    /// Watchdog-guarded transcription (issue #58).
    ///
    /// While an earlier timed-out call is still running (wedged) this refuses
    /// immediately instead of starting another engine call: the wedged worker
    /// still holds the engine it took out of the slot, and stacking more
    /// engines on retries would exhaust VRAM/RAM. Model loads are refused for
    /// the same reason (see [`Self::load_model`]). If the wedged worker ever
    /// resolves, the count clears and — when the slot generation is unchanged
    /// — its engine is restored, so the manager recovers without a restart.
    pub async fn transcribe_with_watchdog(
        &self,
        audio: Vec<f32>,
        timeout: Duration,
    ) -> WatchdogOutcome<Result<TranscribedText>> {
        if self.is_wedged() {
            return WatchdogOutcome::Completed(Err(anyhow::anyhow!(WEDGED_ENGINE_ERROR)));
        }
        // Issue #90: the hotkey starts the model load in the background, so a
        // cold start can reach this point mid-load. Wait for it here, before
        // the watchdog starts timing. Inside the watchdog, a slow load read as
        // a stuck engine: a false timeout, then the retry was refused.
        let is_loading = Arc::clone(&self.is_loading);
        let loading_condvar = Arc::clone(&self.loading_condvar);
        let load_settled = tokio::task::spawn_blocking(move || {
            wait_for_model_load(&is_loading, &loading_condvar, MODEL_LOAD_WAIT_BUDGET)
        })
        .await
        .unwrap_or(false);
        if !load_settled {
            return WatchdogOutcome::Completed(Err(anyhow::anyhow!(MODEL_STILL_LOADING_ERROR)));
        }
        // The wait can be long, and an earlier transcription can time out
        // during it. Check again so this call never runs beside a wedged one.
        if self.is_wedged() {
            return WatchdogOutcome::Completed(Err(anyhow::anyhow!(WEDGED_ENGINE_ERROR)));
        }
        let manager = self.clone();
        run_with_watchdog(
            "transcription",
            timeout,
            Arc::clone(&self.wedged_workers),
            move || manager.transcribe(audio),
        )
        .await
    }
}

/// Apply the user's accelerator preferences to the transcribe-rs global atomics.
/// Called on startup and whenever the user changes the setting.
pub fn apply_accelerator_settings(app: &tauri::AppHandle) {
    use transcribe_rs::accel;

    let settings = get_settings(app);

    let whisper_pref = match settings.whisper_accelerator {
        WhisperAcceleratorSetting::Auto => accel::WhisperAccelerator::Auto,
        WhisperAcceleratorSetting::Cpu => accel::WhisperAccelerator::CpuOnly,
        WhisperAcceleratorSetting::Gpu => accel::WhisperAccelerator::Gpu,
    };
    accel::set_whisper_accelerator(whisper_pref);
    accel::set_whisper_gpu_device(settings.whisper_gpu_device);
    info!(
        "Whisper accelerator set to: {}, gpu_device: {}",
        whisper_pref,
        if settings.whisper_gpu_device == accel::GPU_DEVICE_AUTO {
            "auto".to_string()
        } else {
            settings.whisper_gpu_device.to_string()
        }
    );

    let ort_pref = match settings.ort_accelerator {
        OrtAcceleratorSetting::Auto => accel::OrtAccelerator::Auto,
        OrtAcceleratorSetting::Cpu => accel::OrtAccelerator::CpuOnly,
        OrtAcceleratorSetting::Cuda => accel::OrtAccelerator::Cuda,
        OrtAcceleratorSetting::DirectMl => accel::OrtAccelerator::DirectMl,
        OrtAcceleratorSetting::Rocm => accel::OrtAccelerator::Rocm,
    };
    accel::set_ort_accelerator(ort_pref);
    info!("ORT accelerator set to: {}", ort_pref);
}

#[derive(Serialize, Clone, Debug, Type)]
pub struct GpuDeviceOption {
    pub id: i32,
    pub name: String,
    pub total_vram_mb: usize,
}

static GPU_DEVICES: OnceLock<Vec<GpuDeviceOption>> = OnceLock::new();

fn cached_gpu_devices() -> &'static [GpuDeviceOption] {
    use transcribe_rs::whisper_cpp::gpu::list_gpu_devices;

    GPU_DEVICES.get_or_init(|| {
        // ggml's Vulkan backend uses FMA3 instructions internally.
        // On older CPUs without FMA3 (e.g. Sandy Bridge Xeons) this causes
        // a SIGILL crash that cannot be caught. Skip enumeration entirely
        // on those CPUs — GPU-accelerated whisper won't work there anyway.
        #[cfg(target_arch = "x86_64")]
        if !std::arch::is_x86_feature_detected!("fma") {
            warn!("CPU lacks FMA3 support — skipping GPU device enumeration");
            return Vec::new();
        }

        list_gpu_devices()
            .into_iter()
            .map(|d| GpuDeviceOption {
                id: d.id,
                name: d.name,
                total_vram_mb: d.total_vram / (1024 * 1024),
            })
            .collect()
    })
}

#[derive(Serialize, Clone, Debug, Type)]
pub struct AvailableAccelerators {
    pub whisper: Vec<String>,
    pub ort: Vec<String>,
    pub gpu_devices: Vec<GpuDeviceOption>,
}

/// Return which accelerators are compiled into this build.
pub fn get_available_accelerators() -> AvailableAccelerators {
    use transcribe_rs::accel::OrtAccelerator;

    let ort_options: Vec<String> = OrtAccelerator::available()
        .into_iter()
        .map(|a| a.to_string())
        .collect();

    let whisper_options = vec!["auto".to_string(), "cpu".to_string(), "gpu".to_string()];

    AvailableAccelerators {
        whisper: whisper_options,
        ort: ort_options,
        gpu_devices: cached_gpu_devices().to_vec(),
    }
}

impl Drop for TranscriptionManager {
    fn drop(&mut self) {
        // Skip shutdown unless this is the very last clone. TranscriptionManager
        // is cloned by initiate_model_load() and the watcher thread — those
        // clones dropping must not kill the watcher. The watcher thread holds
        // its own clone, so engine's strong_count is always >= 2 while the
        // watcher is alive. When it reaches 1, only this instance remains
        // and we can safely shut down.
        if Arc::strong_count(&self.engine) > 1 {
            return;
        }

        // Signal the watcher thread to shutdown
        self.shutdown_signal.store(true, Ordering::Relaxed);

        // Wait for the thread to finish gracefully
        if let Some(handle) = self.watcher_handle.lock().unwrap().take() {
            if let Err(e) = handle.join() {
                warn!("Failed to join idle watcher thread: {:?}", e);
            } else {
                debug!("Idle watcher thread joined successfully");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Valid Unicode (Cyrillic, CJK, accented Latin) must reach the Whisper
    // engine unchanged; only a path the engine would panic on is refused.
    #[test]
    fn whisper_model_path_accepts_unicode_paths() {
        let path = Path::new(
            "/models/\u{041f}\u{043e}\u{043b}\u{044c}-\u{7528}\u{6237}-An\u{e7}a/ggml-small.bin",
        );
        assert_eq!(whisper_model_path(path).unwrap(), path);
    }

    // Issue #80: a non-UTF-8 path used to panic inside transcribe-rs. It must
    // now fail the load with an error that names the cause.
    #[test]
    #[cfg(any(unix, windows))]
    fn whisper_model_path_rejects_non_utf8_paths() {
        #[cfg(unix)]
        let name = {
            use std::os::unix::ffi::OsStringExt;
            std::ffi::OsString::from_vec(b"audiobud-models-\xff".to_vec())
        };
        #[cfg(windows)]
        let name = {
            use std::os::windows::ffi::OsStringExt;
            let mut wide: Vec<u16> = "audiobud-models-".encode_utf16().collect();
            wide.push(0xD800); // unpaired surrogate: valid in Windows paths, not valid UTF-8
            std::ffi::OsString::from_wide(&wide)
        };
        let path = std::path::PathBuf::from(name).join("ggml-small.bin");
        assert!(
            path.to_str().is_none(),
            "test setup: path must be non-UTF-8"
        );

        let error = whisper_model_path(&path).expect_err("non-UTF-8 path must be refused");
        assert_eq!(error.to_string(), WHISPER_MODEL_PATH_NOT_UTF8);
    }

    fn loading_guard() -> (LoadingGuard, Arc<Mutex<bool>>) {
        let is_loading = Arc::new(Mutex::new(true));
        let guard = LoadingGuard {
            is_loading: Arc::clone(&is_loading),
            loading_condvar: Arc::new(Condvar::new()),
        };
        (guard, is_loading)
    }

    #[test]
    fn wait_for_model_load_returns_at_once_when_nothing_is_loading() {
        let is_loading = Mutex::new(false);
        let started = std::time::Instant::now();

        assert!(wait_for_model_load(
            &is_loading,
            &Condvar::new(),
            Duration::from_secs(30)
        ));
        assert!(started.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn wait_for_model_load_returns_when_the_load_finishes() {
        let (guard, is_loading) = loading_guard();
        let loading_condvar = Arc::clone(&guard.loading_condvar);
        let load = spawn_model_load_task(guard, || thread::sleep(Duration::from_millis(200)));

        assert!(wait_for_model_load(
            &is_loading,
            &loading_condvar,
            Duration::from_secs(30)
        ));
        load.join().expect("model load task must not panic");
    }

    #[test]
    fn wait_for_model_load_gives_up_at_the_budget() {
        let (guard, is_loading) = loading_guard();

        assert!(!wait_for_model_load(
            &is_loading,
            &guard.loading_condvar,
            Duration::from_millis(100)
        ));
        assert!(*is_loading.lock().unwrap(), "the load itself keeps running");
    }

    #[test]
    fn model_load_task_clears_loading_after_an_error() {
        let (guard, is_loading) = loading_guard();
        let result = spawn_model_load_task(guard, || Err::<(), _>("simulated load error"))
            .join()
            .expect("model load task must not panic");

        assert_eq!(result, Err("simulated load error"));
        assert!(!*is_loading.lock().unwrap());
    }

    #[test]
    fn model_load_task_clears_loading_after_a_panic() {
        let (guard, is_loading) = loading_guard();
        let result = spawn_model_load_task(guard, || panic!("simulated load panic")).join();

        assert!(result.is_err());
        assert!(!*is_loading.lock().unwrap());
    }
}
