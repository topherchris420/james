"""Create a plumbing-only manifest from already downloaded Cohere parity clips."""
import argparse
import json
import os
import wave
from pathlib import Path

from compare import sha256


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("samples", type=Path, help="tests/samples.json from the pinned model repository")
    parser.add_argument("output", type=Path, help="new output manifest; its parent directory must exist")
    args = parser.parse_args()
    source = "https://huggingface.co/CohereLabs/cohere-transcribe-2.0-nano/tree/50e1dfa/tests"
    rows = []
    for entry in json.loads(args.samples.read_text(encoding="utf-8"))["samples"]:
        if entry["language"] != "en":
            continue
        wave_path = args.samples.parent / entry["audio"]
        if sha256(wave_path) != entry["audio_sha256"]:
            parser.error(f"SHA-256 mismatch for {wave_path.name}")
        reference = entry["reference"]
        rows.append(dict(id=entry["sample_id"], wav=os.path.relpath(wave_path, args.output.parent),
                         text=reference, source=source,
                         punctuation="".join(c for c in reference if c in ".,!?;:")))
    if len(rows) != 2:
        parser.error("expected two English smoke clips at the pinned reference")
    silence = args.output.with_name(f"{args.output.stem}-silence.wav")
    if args.output.exists() or silence.exists():
        parser.error("output already exists; choose a new manifest path")
    with silence.open("xb") as file, wave.open(file, "wb") as audio:
        audio.setparams((1, 2, 16000, 0, "NONE", "not compressed"))
        audio.writeframes(b"\0" * 64000)
    rows.append(dict(id="synthetic-silence", wav=silence.name, text="", source="two seconds of digital zero"))
    with args.output.open("x", encoding="utf-8") as file:
        json.dump(rows, file, ensure_ascii=False, indent=2)
        file.write("\n")


if __name__ == "__main__":
    main()
