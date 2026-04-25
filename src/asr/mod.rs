pub mod fake;
pub mod openai_http;

use std::path::Path;

pub trait AsrBackend {
    fn backend_name(&self) -> &str;
    fn transcribe_text_mode(&self, input: &str) -> Result<String, String>;
    fn transcribe_file(&self, audio_path: &Path) -> Result<String, String>;
}
