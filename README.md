# lingo-lens

Hold a hotkey, drag a glass over any text and read it in English, in place. On-device translation, written in Rust

## How to run

Requirements: an Apple Silicon Mac on macOS 15.2 or later, Rust, CMake (`brew install cmake`) and Xcode Command Line Tools (`xcode-select --install`).

```bash
make run
```

The first run downloads the model into `models/`. Allow Screen Recording for your terminal when macOS asks, then restart the terminal.

Other commands: `make model` downloads the model only, and `make bench` measures translation speed (recommend running bench first on your machine).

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