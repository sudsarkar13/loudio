use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Engine {
    WhisperCpp,
    OpenaiWhisper,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeProfile {
    pub id: String,
    pub title: String,
    pub description: String,
    pub engine: Engine,
    pub model: String,
    pub recommended: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub profile_id: String,
    pub custom_model: Option<String>,
    pub language: String,
    pub task: String,
    pub auto_copy: bool,
    pub temperature: f32,
    pub beam_size: u8,
    pub manual_engine_path: Option<String>,
    /// Domain terms biased toward during decoding, one per line. Whisper
    /// conditions on prior text, so naming terms up front makes them likely
    /// instead of unlikely ("Supabase" rather than "super base").
    #[serde(default)]
    pub custom_vocabulary: String,
    /// Learned `heard -> intended` corrections, applied after decoding.
    #[serde(default)]
    pub learned_terms: Vec<LearnedTerm>,
    /// Language the translate task should output, as ISO-639-1.
    ///
    /// "auto" (the default) means English, which Whisper produces on its own.
    /// Any other value routes the transcript through NLLB-200 afterwards.
    /// `serde(default)` keeps settings files written before this field existed
    /// loadable — without it every existing install would fail to parse.
    #[serde(default = "default_translate_target")]
    pub translate_target_language: String,
    /// Which NLLB checkpoint translation uses: "small" or "large".
    ///
    /// Opt-in rather than automatic: the large model is more accurate but costs
    /// roughly twice the disk and is slower per sentence, and that trade is the
    /// user's to make.
    #[serde(default = "default_translation_model_size")]
    pub translation_model_size: String,
    /// Spoken triggers that expand to saved text.
    #[serde(default)]
    pub snippets: Vec<Snippet>,
    /// How much the text is tidied after transcription: "exact" or "light".
    /// Exact by default, so existing installs get the same text as before.
    #[serde(default = "default_cleanup_level")]
    pub cleanup_level: String,
    /// Dictate into other apps with a held key. Off until the user turns it on.
    #[serde(default)]
    pub dictation_enabled: bool,
    /// Keep the text of each dictation in History. Audio is never kept.
    #[serde(default = "default_true")]
    pub keep_history: bool,
    /// Keep what was said and how it was written, to train a model with. Off
    /// until the person turns it on.
    #[serde(default)]
    pub keep_examples: bool,
    /// The keys held to dictate, as `dictation::shortcut` writes them: "Fn",
    /// "ControlLeft+Space". Older versions saved "fn", "rightOption",
    /// "rightCommand" or "rightControl".
    #[serde(default = "default_dictation_key")]
    pub dictation_key: String,
    /// Add words the person fixes right after dictating to the dictionary.
    #[serde(default = "default_true")]
    pub learn_from_corrections: bool,
    /// Keep the Bar on screen while idle, as a dash that opens on hover.
    #[serde(default = "default_true")]
    pub show_bar_always: bool,
    /// A short tip above the Bar after each dictation.
    #[serde(default = "default_true")]
    pub show_tips: bool,
    /// The local model punctuates every tone, Exact and Light included. Keeps
    /// the model loaded (about 1.3 GB of memory) until it goes unused for 10
    /// minutes.
    #[serde(default = "default_true")]
    pub smart_punctuation: bool,
    /// The languages the person speaks, the first being their main one. With
    /// Auto Detect, a guess outside these, or an unsure one, is transcribed
    /// again in the main language: Whisper often mistakes a short or noisy
    /// English dictation for Korean or Malay.
    #[serde(default = "default_spoken_languages")]
    pub spoken_languages: Vec<String>,
    /// When a call app starts using the microphone, the Bar offers to take
    /// notes. Nothing is recorded without a click.
    #[serde(default = "default_true")]
    pub offer_notes_for_calls: bool,
    /// A second key that does what `dictation_key` does, or "none".
    #[serde(default = "default_second_key")]
    pub dictation_key_2: String,
    /// The rewriting model, by its id in `rewrite::REWRITE_MODELS`.
    #[serde(default = "default_rewrite_model")]
    pub rewrite_model: String,
    /// The microphone notes record you from: "builtin" for this computer's
    /// own, "system" for whatever the system uses, or a device's id. Built-in
    /// by default, so connecting headphones moves only the call's sound.
    #[serde(default = "default_notes_microphone")]
    pub notes_microphone: String,
    /// With text selected, a spoken instruction ("make this shorter") edits it.
    #[serde(default = "default_true")]
    pub edit_by_voice: bool,
    /// Closing the window leaves Loudio running in the menu bar.
    #[serde(default = "default_true")]
    pub keep_running: bool,
    /// Show Loudio's icon in the Dock (macOS). The menu-bar icon stays either way.
    #[serde(default = "default_true")]
    pub show_in_dock: bool,
    /// The voice answers are read aloud in, by its id in `work::voice::VOICES`.
    #[serde(default = "default_read_aloud_voice")]
    pub read_aloud_voice: String,
    /// Chat may offer notes to remember. Each waits for the person's OK.
    #[serde(default = "default_true")]
    pub learn_from_chats: bool,
    /// What Chat may do on the computer: Settings, Safety. Each change still
    /// waits for the person's OK.
    #[serde(default = "default_true")]
    pub may_look: bool,
    #[serde(default = "default_true")]
    pub may_clean: bool,
    #[serde(default = "default_true")]
    pub may_close: bool,
    #[serde(default = "default_true")]
    pub may_admin: bool,
    /// Loudio looks after this computer, in Chat and in Code: it looks, cleans
    /// what comes back by itself and closes programs without a card. What
    /// could be lost for good still has one. Off until the person turns it on.
    #[serde(default)]
    pub look_after: bool,
    /// How long a model that can think does so before it answers in Chat:
    /// "off", "low", "medium" or "high".
    #[serde(default = "default_chat_thinking")]
    pub chat_thinking: String,
}

fn default_chat_thinking() -> String {
    "low".into()
}

fn default_read_aloud_voice() -> String {
    "am_michael".into()
}

fn default_dictation_key() -> String {
    "fn".into()
}

fn default_true() -> bool {
    true
}

fn default_rewrite_model() -> String {
    "qwen2.5-1.5b".into()
}

fn default_notes_microphone() -> String {
    "builtin".into()
}

fn default_second_key() -> String {
    "none".into()
}

fn default_spoken_languages() -> Vec<String> {
    vec!["en".into()]
}

/// What a fresh install starts with; every other field has its own default.
const FIRST_RUN_SETTINGS: &str = r#"{"profileId":"recommended-local","customModel":null,
    "language":"auto","task":"transcribe","autoCopy":false,"temperature":0.0,
    "beamSize":5,"manualEnginePath":null}"#;

impl AppSettings {
    pub fn defaults() -> Self {
        serde_json::from_str(FIRST_RUN_SETTINGS).expect("the built-in defaults are valid")
    }

    /// The saved settings, or the defaults when nothing has been saved yet.
    pub fn load_or_default(path: &std::path::Path) -> anyhow::Result<Self> {
        match std::fs::read_to_string(path) {
            Ok(raw) => Ok(serde_json::from_str(&raw)?),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Self::defaults()),
            Err(error) => Err(error.into()),
        }
    }
}

/// Saying `trigger` types `expansion`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Snippet {
    pub trigger: String,
    pub expansion: String,
}

fn default_cleanup_level() -> String {
    "exact".to_string()
}

fn default_translate_target() -> String {
    "auto".to_string()
}

fn default_translation_model_size() -> String {
    "small".to_string()
}

/// One confirmed correction. Stored rather than inferred, so a typo in an
/// edited transcript never silently becomes vocabulary.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LearnedTerm {
    /// What the engine produced, e.g. "super base".
    pub heard: String,
    /// What it should have been, e.g. "Supabase".
    pub intended: String,
    /// How often this correction has been confirmed; used to rank terms into
    /// the prompt, which is capped well below an unbounded dictionary.
    #[serde(default = "one")]
    pub hits: u32,
    /// Added by the person in the Dictionary, so trusted at once.
    #[serde(default)]
    pub manual: bool,
}

fn one() -> u32 {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TranscriptionRequest {
    pub audio_path: String,
    pub settings: AppSettings,
    /// Text already written before the cursor, when dictating into a field:
    /// a rewriting tone makes the new words continue it. Never changed itself.
    #[serde(default)]
    pub context_before: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TranscriptionResponse {
    pub text: String,
    pub language_detected: Option<String>,
    pub elapsed_ms: u128,
    pub model_used: String,
    /// The text before the tone and the snippets; empty when a snippet was
    /// said, as what it expands to is nothing to learn from.
    #[serde(skip)]
    pub said: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MicrophoneTranscriptionRequest {
    pub audio_base64: String,
    pub mime_type: Option<String>,
    pub settings: AppSettings,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeBootstrapProgressEvent {
    pub percent: u8,
    pub message: String,
    pub done: bool,
    /// True when `percent` was not measured: the UI shows the step as ongoing.
    pub indeterminate: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TranscriptionProgressEvent {
    pub partial_text: Option<String>,
    pub status: String,
    pub done: bool,
    pub error: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordingHistoryItem {
    pub id: String,
    pub file_name: String,
    pub absolute_path: String,
    pub extension: String,
    pub size_bytes: u64,
    pub created_at_epoch_ms: u128,
    pub created_at_iso: String,
}

/// A previous bundle identifier's output directory that still holds microphone
/// recordings. Used by the migration flow so users do not lose history when
/// the bundle identifier changes between releases.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LegacyRecordingDir {
    pub bundle_id: String,
    pub absolute_path: String,
    pub file_count: usize,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LegacyMigrationResult {
    pub migrated_files: usize,
    pub migrated_bytes: u64,
    pub skipped_files: usize,
    pub sources: Vec<String>,
    pub errors: Vec<String>,
}

/// Extracts the `M<n>` family from a CPU brand string such as `Apple M4 Pro`.
///
/// Parses the number rather than matching a fixed list, so a chip released
/// after this code was written is still recognised. The previous
/// `["M4", "M3", "M2", "M1"]` list downgraded anything newer to the generic
/// ARM64 profile and told the user there was no Metal acceleration — which
/// matters more now that Apple Silicon is the only macOS target.
fn parse_apple_silicon_generation(brand: &str) -> Option<String> {
    let upper = brand.to_uppercase();
    let bytes = upper.as_bytes();

    for (index, byte) in bytes.iter().enumerate() {
        if *byte != b'M' {
            continue;
        }

        // The M must start a word, otherwise "ARM64" and "AMD" look like families.
        if index > 0 && bytes[index - 1].is_ascii_alphanumeric() {
            continue;
        }

        let digits: String = upper[index + 1..]
            .chars()
            .take_while(char::is_ascii_digit)
            .collect();

        if !digits.is_empty() {
            return Some(format!("M{digits}"));
        }
    }

    None
}

fn apple_silicon_generation() -> Option<String> {
    if !cfg!(target_os = "macos") || !cfg!(target_arch = "aarch64") {
        return None;
    }

    let output = std::process::Command::new("sysctl")
        .args(["-n", "machdep.cpu.brand_string"])
        .output()
        .ok()?;

    parse_apple_silicon_generation(&String::from_utf8_lossy(&output.stdout))
}

fn recommended_runtime_title() -> String {
    if let Some(generation) = apple_silicon_generation() {
        return format!("Recommended ({generation} Fast Local)");
    }

    if cfg!(target_arch = "x86_64") {
        if cfg!(target_os = "linux") {
            "Recommended (Linux x86_64 Local)".into()
        } else if cfg!(target_os = "windows") {
            "Recommended (Windows x86_64 Local)".into()
        } else if cfg!(target_os = "macos") {
            "Recommended (Intel Mac Local)".into()
        } else {
            "Recommended (x86_64 Local)".into()
        }
    } else if cfg!(target_arch = "aarch64") {
        "Recommended (ARM64 Local)".into()
    } else {
        "Recommended (Local)".into()
    }
}

fn recommended_runtime_description() -> String {
    if apple_silicon_generation().is_some() {
        "whisper.cpp with Metal acceleration. Best speed + offline reliability on Apple Silicon."
            .into()
    } else if cfg!(target_os = "linux") {
        "whisper.cpp local runtime tuned for this Linux processor. Offline transcription without Mac-specific assumptions."
            .into()
    } else if cfg!(target_os = "windows") {
        "whisper.cpp local runtime tuned for this Windows processor. Offline transcription without Mac-specific assumptions."
            .into()
    } else {
        "whisper.cpp local runtime tuned for this processor. Offline transcription without Mac-specific assumptions."
            .into()
    }
}

/// A phone gets one profile with a smaller model; the others need programs it
/// cannot run or more power than it has.
#[cfg(target_os = "android")]
pub fn runtime_profiles() -> Vec<RuntimeProfile> {
    vec![RuntimeProfile {
        id: "recommended-local".into(),
        title: "On this device".into(),
        description: "whisper.cpp inside the app. Offline after the first model download.".into(),
        engine: Engine::WhisperCpp,
        model: "base".into(),
        recommended: true,
    }]
}

#[cfg(not(target_os = "android"))]
pub fn runtime_profiles() -> Vec<RuntimeProfile> {
    vec![
        RuntimeProfile {
            id: "recommended-local".into(),
            title: recommended_runtime_title(),
            description: recommended_runtime_description(),
            engine: Engine::WhisperCpp,
            model: "small".into(),
            recommended: true,
        },
        RuntimeProfile {
            id: "high-accuracy".into(),
            title: "High Accuracy (Local)".into(),
            description: "whisper.cpp with medium model for better accuracy on difficult audio."
                .into(),
            engine: Engine::WhisperCpp,
            model: "medium".into(),
            recommended: false,
        },
        RuntimeProfile {
            id: "python-whisper".into(),
            title: "Python Whisper Compatibility".into(),
            description:
                "OpenAI Whisper Python runtime for compatibility with existing whisper CLI flows."
                    .into(),
            engine: Engine::OpenaiWhisper,
            model: "small".into(),
            recommended: false,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::parse_apple_silicon_generation;

    #[test]
    fn detects_every_apple_silicon_family() {
        for (brand, expected) in [
            ("Apple M1", "M1"),
            ("Apple M1 Pro", "M1"),
            ("Apple M2 Max", "M2"),
            ("Apple M3 Ultra", "M3"),
            ("Apple M4 Pro", "M4"),
            // The reason this parses rather than matching a list: chips that
            // did not exist when this was written must still be recognised.
            ("Apple M5", "M5"),
            ("Apple M10 Max", "M10"),
        ] {
            assert_eq!(
                parse_apple_silicon_generation(brand).as_deref(),
                Some(expected),
                "failed on {brand}"
            );
        }
    }

    #[test]
    fn ignores_brands_that_merely_contain_an_m() {
        for brand in [
            "Intel(R) Core(TM) i7-9750H",
            "AMD Ryzen 9 5900X",
            "ARM64 Neoverse-N1",
            "12th Gen Intel(R) Core(TM) i9-12900K",
            "",
        ] {
            assert_eq!(
                parse_apple_silicon_generation(brand),
                None,
                "false positive on {brand}"
            );
        }
    }
}
