use std::num::NonZeroU32;
use std::path::Path;

use anyhow::{ensure, Result};
use encoding_rs::{Decoder, UTF_8};
use llama_cpp_2::context::params::LlamaContextParams;
use llama_cpp_2::context::LlamaContext;
use llama_cpp_2::llama_backend::LlamaBackend;
use llama_cpp_2::llama_batch::LlamaBatch;
use llama_cpp_2::model::params::LlamaModelParams;
use llama_cpp_2::model::{LlamaChatMessage, LlamaChatTemplate, LlamaModel};
use llama_cpp_2::sampling::LlamaSampler;
use llama_cpp_2::token::LlamaToken;

const CONTEXT_SIZE: u32 = 2048;
const MAX_NEW_TOKENS: usize = 256;
const GPU_LAYERS: u32 = 999;

pub trait Translator {
    fn translate(&mut self, text: &str, on_delta: &mut dyn FnMut(&str)) -> Result<String>;
}

pub struct LlamaEngine {
    model: LlamaModel,
    backend: LlamaBackend,
}

impl LlamaEngine {
    pub fn load(path: impl AsRef<Path>) -> Result<Self> {
        let backend = LlamaBackend::init()?;
        let params = LlamaModelParams::default().with_n_gpu_layers(GPU_LAYERS);
        let model = LlamaModel::load_from_file(&backend, path, &params)?;
        Ok(Self { model, backend })
    }

    pub fn translator(&self) -> Result<LlamaTranslator<'_>> {
        let params = LlamaContextParams::default()
            .with_n_ctx(NonZeroU32::new(CONTEXT_SIZE))
            .with_n_batch(CONTEXT_SIZE);
        Ok(LlamaTranslator {
            model: &self.model,
            context: self.model.new_context(&self.backend, params)?,
            template: self.model.chat_template(None)?,
        })
    }
}

pub struct LlamaTranslator<'engine> {
    model: &'engine LlamaModel,
    context: LlamaContext<'engine>,
    template: LlamaChatTemplate,
}

impl Translator for LlamaTranslator<'_> {
    fn translate(&mut self, text: &str, on_delta: &mut dyn FnMut(&str)) -> Result<String> {
        let prompt = self.tokenize_prompt(text)?;
        self.generate(&prompt, on_delta)
    }
}

impl LlamaTranslator<'_> {
    fn tokenize_prompt(&self, text: &str) -> Result<Vec<LlamaToken>> {
        let content = format!(
            "Translate the following text into English. \
             Note that you should only output the translated result \
             without any additional explanation:\n\n{text}"
        );
        let message = LlamaChatMessage::new("user".to_string(), content)?;
        let prompt = self
            .model
            .apply_chat_template(&self.template, &[message], true)?;

        let vocab = self.model.vocab();
        let mut tokens = vocab.tokenize(prompt.as_bytes(), false, true);
        if vocab.should_add_bos() && tokens.first() != Some(&vocab.bos()) {
            tokens.insert(0, vocab.bos());
        }
        ensure!(
            tokens.len() + MAX_NEW_TOKENS <= CONTEXT_SIZE as usize,
            "text is too long to translate"
        );
        Ok(tokens)
    }

    fn generate(
        &mut self,
        prompt: &[LlamaToken],
        on_delta: &mut dyn FnMut(&str),
    ) -> Result<String> {
        self.context.clear_kv_cache();

        let mut batch = LlamaBatch::new(CONTEXT_SIZE as usize, 1);
        for (position, &token) in prompt.iter().enumerate() {
            batch.add(token, position as i32, &[0], position == prompt.len() - 1)?;
        }
        self.context.decode(&mut batch)?;

        let vocab = self.model.vocab();
        let mut sampler = LlamaSampler::greedy();
        let mut decoder = UTF_8.new_decoder_without_bom_handling();
        let mut output = String::new();
        let start = prompt.len() as i32;

        for position in start..start + MAX_NEW_TOKENS as i32 {
            let token = sampler.sample(&self.context, batch.n_tokens() - 1);
            if vocab.is_eog(token) {
                break;
            }

            let piece = decode_piece(&mut decoder, &vocab.token_to_piece(token, false, None));
            if !piece.is_empty() {
                on_delta(&piece);
                output.push_str(&piece);
            }

            batch.clear();
            batch.add(token, position, &[0], true)?;
            self.context.decode(&mut batch)?;
        }

        Ok(output)
    }
}

fn decode_piece(decoder: &mut Decoder, bytes: &[u8]) -> String {
    let capacity = decoder
        .max_utf8_buffer_length(bytes.len())
        .unwrap_or(bytes.len() * 3);
    let mut piece = String::with_capacity(capacity);
    let _ = decoder.decode_to_string(bytes, &mut piece, false);
    piece
}
