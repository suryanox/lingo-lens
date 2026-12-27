MODEL_REPO := tencent/Hy-MT3-1.8B-GGUF
MODEL_FILE := Hy-MT3-1.8B-Q4_K_M.gguf
MODEL := models/hy-mt3-gguf/$(MODEL_FILE)
MODEL_URL := https://huggingface.co/$(MODEL_REPO)/resolve/main/$(MODEL_FILE)

.PHONY: run bench model

run: $(MODEL)
	cargo run --release

bench: $(MODEL)
	cargo run --release --bin bench -- $(MODEL)

model: $(MODEL)

$(MODEL):
	mkdir -p $(@D)
	curl --location --fail --continue-at - --output $@.part $(MODEL_URL)
	mv $@.part $@
