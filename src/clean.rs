use std::process::Child;

use tracing::warn;

#[derive(Debug)]
/// Kills a spawned child process (the whisper transcription worker)
/// when the player shuts down.
pub struct ProcessCleaner {
    whisper_child: Child,
}
impl ProcessCleaner {
    /// Wrap a child process so it can be terminated on drop.
    pub fn new(whisper_child: Child) -> Self {
        Self { whisper_child }
    }
        /// Terminate the wrapped child process, logging any error.
    pub fn clean(&mut self) {
        if let Err(e) = self.whisper_child.kill() {
            warn!("killing child process err:{}", e);
        }
    }
}
