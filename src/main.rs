use std::path::PathBuf;

use anyhow::Result;
use lingo_lens::app;

const DEFAULT_MODEL: &str = "models/hy-mt2-gguf/Hy-MT2-1.8B-Q4_K_M.gguf";

fn main() -> Result<()> {
    let model = std::env::args()
        .nth(1)
        .map_or_else(|| PathBuf::from(DEFAULT_MODEL), PathBuf::from);
    app::run(model)
}
