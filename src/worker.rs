use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::thread;

use anyhow::Result;

use crate::translator::{LlamaEngine, Translator};

pub struct Translation {
    pub source: String,
    pub english: String,
}

pub struct TranslationWorker {
    jobs: Sender<Vec<String>>,
    results: Receiver<Translation>,
}

impl TranslationWorker {
    pub fn spawn(model: PathBuf) -> Self {
        let (jobs, job_queue) = channel();
        let (result_sender, results) = channel();
        thread::spawn(move || {
            if let Err(error) = work(model, job_queue, result_sender) {
                eprintln!("translator stopped: {error}");
            }
        });
        Self { jobs, results }
    }

    pub fn submit(&self, sources: Vec<String>) {
        let _ = self.jobs.send(sources);
    }

    pub fn poll(&self) -> impl Iterator<Item = Translation> + '_ {
        self.results.try_iter()
    }
}

fn work(model: PathBuf, jobs: Receiver<Vec<String>>, results: Sender<Translation>) -> Result<()> {
    let engine = LlamaEngine::load(model)?;
    let mut translator = engine.translator()?;
    let mut pending = Vec::new();

    loop {
        if pending.is_empty() {
            pending = jobs.recv()?;
        }
        if let Some(newer) = jobs.try_iter().last() {
            pending = newer;
        }
        if pending.is_empty() {
            continue;
        }
        let source: String = pending.remove(0);
        let mut english = String::new();
        let outcome = translator.translate(&source, &mut |delta| {
            english.push_str(delta);
            let _ = results.send(Translation {
                source: source.clone(),
                english: english.clone(),
            });
        });
        if let Err(error) = outcome {
            eprintln!("could not translate: {error}");
        }
    }
}
