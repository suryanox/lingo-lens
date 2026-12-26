# lingo-lens

Hold a hotkey, drag a glass over any text and read it in English, in place. On-device translation, written in Rust

![Demo](demo.gif)

## How to run
```bash
make run
```
## How it works

```mermaid
flowchart LR
    A[Hold Option+L] --> B[Capture screen]
    B --> C[Read text with Vision OCR]
    C --> D[Keep non-English messages]
    D --> E{Cached?}
    E -- No --> F[Translate with Hy-MT2]
    F --> G[Show English in the glass]
    E -- Yes --> G
```

Everything runs on your Mac. The internet is needed only to fetch dependencies and the model.

| Action | Result |
|---|---|
| Hold `Option+L` | Show the glass |
| Scroll up or down | Change its height |
| Scroll sideways | Change its width |
| Release | Hide the glass |
| `Ctrl+C` in the terminal | Quit |

## Benchmarks

On my M5, with a few short messages in Chinese, Thai, Indonesian, Japanese and Vietnamese (medians):

| Runtime | Weights | First text | Full translation |
|---|---|---|---|
| llama.cpp | Q4_K_M | ~46 ms | ~159 ms |
| Candle | F16 | ~96 ms | ~400 ms |

I tried Candle first and then moved to llama.cpp. It's not a fair fight since the weights differ, and this is just the model, not the screenshot or OCR. `make bench` runs the llama.cpp one.
