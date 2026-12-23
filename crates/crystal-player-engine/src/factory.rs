//! Default engine construction for application startup.

use tracing::info;

use crate::{MediaEngine, MockEngine};

/// Result of selecting the process-default media engine.
pub struct DefaultEngine {
    /// Engine instance used by [`create_default_engine`].
    pub engine: Box<dyn MediaEngine>,
    /// Optional user-visible notice (for example mpv init failure fallback).
    pub startup_notice: Option<String>,
}

/// Creates the process-default media engine.
///
/// When the `mpv` feature is enabled, attempts to start [`crate::MpvEngine`].
/// On initialization failure (missing DLL, etc.), falls back to [`MockEngine`]
/// and returns a startup notice for the UI.
pub fn create_default_engine() -> DefaultEngine {
    #[cfg(feature = "mpv")]
    {
        match crate::MpvEngine::new() {
            Ok(engine) => {
                info!("using libmpv media engine");
                DefaultEngine {
                    engine: Box::new(engine),
                    startup_notice: None,
                }
            }
            Err(error) => {
                tracing::warn!(
                    %error,
                    "failed to initialize libmpv; falling back to MockEngine"
                );
                DefaultEngine {
                    engine: Box::new(MockEngine::new()),
                    startup_notice: Some(format!("libmpv unavailable ({error}); using MockEngine")),
                }
            }
        }
    }

    #[cfg(not(feature = "mpv"))]
    {
        info!("using MockEngine (mpv feature disabled)");
        DefaultEngine {
            engine: Box::new(MockEngine::new()),
            startup_notice: None,
        }
    }
}
