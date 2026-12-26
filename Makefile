MODEL_REPO := tencent/Hy-MT2-1.8B-GGUF
MODEL_FILE := Hy-MT2-1.8B-Q4_K_M.gguf
MODEL := models/hy-mt2-gguf/$(MODEL_FILE)
MODEL_URL := https://huggingface.co/$(MODEL_REPO)/resolve/main/$(MODEL_FILE)

.PHONY: run bench model

run: $(MODEL)
	cargo run --release -- $(MODEL)

bench: $(MODEL)
	cargo run --release --bin bench -- $(MODEL)

model: $(MODEL)

$(MODEL):
	mkdir -p $(@D)
	curl --location --fail --continue-at - --output $@.part $(MODEL_URL)
	mv $@.part $@
