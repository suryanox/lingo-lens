use std::time::Instant;
use hy_mt::Translator;

const SAMPLES: &[&str] = &[
    "今天下午的会议能推迟到四点吗？",
    "รบกวนช่วยรีวิว PR ให้หน่อยได้ไหมครับ",
    "Bisa tolong cek log produksi? Kayaknya ada error lagi.",
    "デプロイは終わりました。確認お願いします！",
    "Anh ơi, cái API này bị timeout rồi.",
];


fn main() -> anyhow::Result<()> {
    let model_dir = "models/hy-mt2";
    let start = Instant::now();

    let mut translator = Translator::from_pretrained(&model_dir)?;
    println!("load: {:?}", start.elapsed());

        translator.translate("你好", "en")?;

    let mut timings = Vec::new();
    for text in SAMPLES {
        let start = Instant::now();
        let out = translator.translate(text, "en")?;
        let took = start.elapsed();
        timings.push(took);
        println!("\n{text}\n-> {}\n   {took:?}", out.text);
    }

    timings.sort();
    println!("\nmedian: {:?}", timings[timings.len() / 2]);
    println!("worst:  {:?}", timings[timings.len() - 1]);
    Ok(())
}