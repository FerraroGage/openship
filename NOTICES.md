# Other people's work

Inside this project:

| What | From | License |
|---|---|---|
| Schibsted Grotesk, the typeface | [schibsted/schibsted-grotesk](https://github.com/schibsted/schibsted-grotesk) | [SIL Open Font License 1.1](ui/fonts/OFL.txt) |
| [ZXing core](https://github.com/zxing/zxing), reads the PC's code in the Android app | the ZXing authors | Apache 2.0 |
| `src-tauri/src/sounds.bz2`, how words sound | made from the word lists of [Misaki](https://github.com/hexgrad/misaki) | Apache 2.0 |

Downloaded by the app when you ask for the voices:

| What | From | License |
|---|---|---|
| Parakeet, writes down what is said | NVIDIA, packed by [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx) | CC BY 4.0 |
| Supertonic 3, reads aloud | Supertone, packed by sherpa-onnx | MIT |
| Kokoro, reads aloud | [hexgrad/kokoro](https://github.com/hexgrad/kokoro), packed by sherpa-onnx | Apache 2.0 |
| Silero VAD, notices speech | [snakers4/silero-vad](https://github.com/snakers4/silero-vad) | MIT |

The app is built with [Tauri](https://tauri.app) (MIT or Apache 2.0) and sherpa-onnx (Apache 2.0). The Rust packages it uses are
listed in `src-tauri/Cargo.lock`, each with its license on crates.io.

Amazon, eBay, Shopify, Walmart, Etsy, USPS, UPS, FedEx, DHL and Shippo are names of their owners. This project has nothing to do
with them. Their icons aren't in here: the app loads them from each company's own site.
