# Windows dictation comparison: System.Speech vs. Cohere Nano

This research-only runner measures **time from process launch until the final editable transcript is available**, maximum process peak working set, word error rate, annotated names/critical terms, punctuation sequence errors and false text on silence. It does not run James, access the microphone, send audio anywhere, submit text, change a setting or add dependencies to the app.

## Same inputs, two engines

- Windows PowerShell 5.1 uses the same `System.Speech` dictation grammar and single recognition call as [James's dictation implementation](../../crates/james-platform/src/dictate.ps1), but [reads a WAV file instead of a live microphone](https://learn.microsoft.com/en-us/dotnet/api/system.speech.recognition.speechrecognitionengine.setinputtowavefile?view=netframework-4.8) and explicitly selects an installed en-US recognizer. Long pauses can end that one recognition call early. This is an endpointing difference to flag, not something to silently fix in the baseline.
- [Cohere Transcribe 2 Nano](https://huggingface.co/CohereLabs/cohere-transcribe-2.0-nano), using the INT8 sherpa-onnx export and CPU runtime from [sherpa-onnx #4481](https://github.com/k2-fsa/sherpa-onnx/pull/4481). Use a Windows x64 Python 3.11+ environment and a sherpa-onnx wheel built from a release that includes #4481; the older Cohere 1.x export is not a substitute. Get the INT8 package from the [upstream model releases](https://github.com/k2-fsa/sherpa-onnx/releases/tag/asr-models) ([INT8 archive](https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/sherpa-onnx-cohere-transcribe-2.0-nano-int8.tar.bz2), SHA-256 `9ebcb7a6e2717f685111d515e39e872bc54e9c2bd45c2b16a52e8b619b9cafb3` as listed by the GitHub release API). The public PyPI 2.0.4 wheel was uploaded before #4481 merged. Do not use it for this run. If no newer published build includes #4481, build the CPU Python wheel using the [upstream source instructions](https://k2-fsa.github.io/sherpa/onnx/python/install.html#method-4-from-source) at [merge commit 6c0b71b](https://github.com/k2-fsa/sherpa-onnx/commit/6c0b71b67a56dfde0ceb08e41789e66419818583). Verify the release archive and binary against upstream checksums where provided, and record exact versions, hashes, hardware and power mode. Extract `cohere-encoder.int8.onnx`, `cohere-decoder.int8.onnx` and `tokens.txt` together. Explicit English, two CPU threads by default, punctuation on, inverse text normalization off. No automatic language detection, GPU, or tuned per-clip decoding.

## Run it

Prepare a UTF-8 JSON manifest as below. Paths to WAVs are relative to the manifest file. Convert each audio source once, if needed, to 16 kHz mono signed PCM16 WAV (0.5–30 seconds). The same file and SHA-256 go to both engines. Freeze references and critical terms before inspecting output.

```json
[
  {"id":"name-01","wav":"name-01.wav","text":"Did Ada Lovelace approve it?","terms":["Ada Lovelace"],"punctuation":"?","source":"Example; replace with the recording's public provenance"},
  {"id":"silence-01","wav":"silence-01.wav","text":"","source":"Two seconds of digital zero"}
]
```

For a small plumbing smoke test only, download `tests/samples.json` and the two listed `en_us` WAVs from the [model publisher's parity set](https://huggingface.co/CohereLabs/cohere-transcribe-2.0-nano/tree/50e1dfa/tests), keeping its organization. The helper checks the audio against the manifest hashes, reads only the supplied references (not model outputs) and adds digital silence. These publisher samples are **not** an independent evaluation.

```powershell
py -3 scripts/dictation-benchmark/prepare_smoke.py C:/public/parity/tests/samples.json C:/public/parity/smoke.json
py -3 scripts/dictation-benchmark/compare.py --manifest C:/public/parity/smoke.json --nano-dir C:/models/sherpa-onnx-cohere-transcribe-2.0-nano-int8 --output C:/public/parity/james-dictation.json
```

Reports include ASR outputs and reference text; use public recordings only and inspect before sharing. A process timeout or failed worker returns a nonzero overall status and stays visible. Quality and resource summaries use only complete pairs; inspect failure counts and raw trials before comparing summaries. WER keeps apostrophes within words, ignores case and punctuation, and does not expand numbers or erase negation. The punctuation score compares the sequence of marks, so it does not detect marks in the wrong position if their sequence is unchanged. Inspect those errors manually. Critical terms are case-insensitive whole-token spans, not general named-entity accuracy.

Each trial is a fresh process, not a cold disk-cache or warm long-running app test. Alternating launch order reduces systematic first-run bias; it does not eliminate file caching or scheduler noise. Both memory readings are lifetime process peak working set, including runtime startup but excluding other processes/system caches. Keep first attempts and repeats in the report; use repeats for variability, not to claim more speakers.

## What would justify an opt-in pilot?

Before testing, freeze a multi-speaker public English panel including short requests, names, negation, punctuation, genuine pauses and silence. For a clean read-speech sanity check, use the [LibriSpeech test-clean](https://openslr.org/12/) archive with its CC BY 4.0 attribution; its transcripts do not have editorial punctuation, so omit that field. Add a separately sourced public command-style panel with written references and provenance. Avoid publisher parity clips as evaluation cases; pretraining overlap on public corpora remains unknown. Record paired results on ordinary Windows x64 hardware, reporting error cases and uncertainty by speaker rather than by repeated run. Compare active punctuation/normalization behavior with James’s UX separately.

Advance only if the independent panel shows fewer consequential name or negation errors, silence behavior is no worse, failures are not higher, and first-use latency/model footprint fit the target machine. Review transcripts for punctuation placement and do a separate opt-in live microphone test covering setup failure, device choice, cancel, fallback and text review without automatic submission. Until then, **keep System.Speech as the default**.

Portable test suite: `python -B -m unittest discover -s scripts/dictation-benchmark -v`. It verifies the harness and does not exercise Windows ASR or Nano inference.
