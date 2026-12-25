use std::time::{Duration, Instant};

use anyhow::Result;
use lingo_lens::translator::{LlamaEngine, Translator};

const DEFAULT_MODEL: &str = "models/hy-mt2-gguf/Hy-MT2-1.8B-Q4_K_M.gguf";
const ROUNDS: usize = 5;

const SAMPLES: &[&str] = &[
    "今天下午的会议能推迟到四点吗？",
    "รบกวนช่วยรีวิว PR ให้หน่อยได้ไหมครับ",
    "Bisa tolong cek log produksi? Kayaknya ada error lagi.",
    "デプロイは終わりました。確認お願いします！",
    "Anh ơi, cái API này bị timeout rồi.",
];

fn main() -> Result<()> {
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| DEFAULT_MODEL.to_string());
    let engine = LlamaEngine::load(path)?;
    let mut translator = engine.translator()?;
    benchmark(&mut translator)
}

fn benchmark(translator: &mut dyn Translator) -> Result<()> {
    translator.translate("你好", &mut |_| {})?;

    let mut firsts = Vec::new();
    let mut totals = Vec::new();

    for round in 0..ROUNDS {
        for text in SAMPLES {
            let mut first = None;
            let start = Instant::now();
            let output = translator.translate(text, &mut |_| {
                first.get_or_insert_with(|| start.elapsed());
            })?;
            let total = start.elapsed();
            let first = first.unwrap_or(total);
            firsts.push(first);
            totals.push(total);

            if round == 0 {
                println!("\n{text}\n-> {output}\n   first: {first:?}, total: {total:?}");
            }
        }
    }

    println!("\nmedian first text: {:?}", median(&mut firsts));
    println!("median total:      {:?}", median(&mut totals));
    Ok(())
}

fn median(values: &mut [Duration]) -> Duration {
    values.sort();
    values[values.len() / 2]
}
