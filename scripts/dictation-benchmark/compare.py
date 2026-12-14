"""Offline, paired, file-based dictation comparison. Never opens a microphone."""
import argparse
import hashlib
import json
import os
import platform
import re
import statistics
import subprocess
import sys
import time
import unicodedata
import wave
from pathlib import Path

HERE = Path(__file__).resolve().parent
MODEL_FILES = ("cohere-encoder.int8.onnx", "cohere-decoder.int8.onnx", "tokens.txt")
ENGINES = ("system-speech", "nano-int8")


def sha256(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def words(text):
    text = unicodedata.normalize("NFKC", text).casefold().replace("’", "'")
    return re.findall(r"[^\W_]+(?:'[^\W_]+)*", text)


def distance(a, b):
    row = list(range(len(b) + 1))
    for i, x in enumerate(a, 1):
        nxt = [i]
        for j, y in enumerate(b, 1):
            nxt.append(min(nxt[-1] + 1, row[j] + 1, row[j - 1] + (x != y)))
        row = nxt
    return row[-1]


def score(case, text):
    expected, observed = words(case["text"]), words(text)
    terms = [words(t) for t in case.get("terms", [])]
    matched = sum(any(observed[i:i + len(t)] == t for i in range(len(observed))) for t in terms)
    punctuation = case.get("punctuation")
    marks = "".join(c for c in text if c in ".,!?;:")
    return dict(edits=distance(expected, observed), words=len(expected),
                terms=len(terms), terms_found=matched,
                punctuation_edits=None if punctuation is None else distance(punctuation, marks),
                punctuation_marks=None if punctuation is None else len(punctuation),
                silent_nonempty=bool(text.strip()) if not expected else None)


def load_cases(manifest):
    cases = json.loads(manifest.read_text(encoding="utf-8-sig"))
    if not isinstance(cases, list) or not cases:
        raise ValueError("manifest must be a nonempty JSON array")
    seen = set()
    valid = []
    for row in cases:
        cid, label = row["id"], row["text"]
        if not isinstance(cid, str) or not cid.strip() or cid in seen:
            raise ValueError("case IDs must be nonempty and unique")
        if not isinstance(label, str) or not row.get("source"):
            raise ValueError(f"{cid}: reference text and source are required")
        if not isinstance(row.get("terms", []), list) or any(
            not isinstance(t, str) or not words(t) for t in row.get("terms", [])
        ):
            raise ValueError(f"{cid}: invalid terms")
        if "punctuation" in row and not re.fullmatch(r"[.,!?;:]*", row["punctuation"]):
            raise ValueError(f"{cid}: punctuation must contain only . , ! ? ; :")
        path = (manifest.parent / row["wav"]).resolve()
        with wave.open(str(path), "rb") as audio:
            if (audio.getnchannels(), audio.getsampwidth(), audio.getframerate(), audio.getcomptype()) != (1, 2, 16000, "NONE"):
                raise ValueError(f"{cid}: expected 16-kHz mono PCM16 WAV")
            frames = audio.getnframes()
            if not 8000 <= frames <= 480000 or len(audio.readframes(frames)) != 2 * frames:
                raise ValueError(f"{cid}: expected a complete clip between 0.5 and 30 seconds")
        seen.add(cid)
        valid.append({**row, "path": str(path), "seconds": frames / 16000, "sha256": sha256(path)})
    return valid


def windows_peak():
    import ctypes as c
    from ctypes import wintypes as w

    class Counters(c.Structure):
        _fields_ = [("cb", w.DWORD), ("faults", w.DWORD)] + [
            (name, c.c_size_t) for name in (
                "peak", "current", "quota_peak_paged", "quota_paged",
                "quota_peak_nonpaged", "quota_nonpaged", "pagefile", "pagefile_peak"
            )
        ]

    kernel = c.WinDLL("kernel32", use_last_error=True)
    psapi = c.WinDLL("psapi", use_last_error=True)
    kernel.GetCurrentProcess.restype = w.HANDLE
    psapi.GetProcessMemoryInfo.argtypes = (w.HANDLE, c.POINTER(Counters), w.DWORD)
    psapi.GetProcessMemoryInfo.restype = w.BOOL
    result = Counters()
    result.cb = c.sizeof(result)
    if not psapi.GetProcessMemoryInfo(kernel.GetCurrentProcess(), c.byref(result), result.cb):
        raise c.WinError(c.get_last_error())
    return result.peak


def nano_worker(model, wav, threads):
    from array import array

    import sherpa_onnx

    encoder, decoder, tokens = (model / name for name in MODEL_FILES)
    recognizer = sherpa_onnx.OfflineRecognizer.from_cohere_transcribe(
        encoder=str(encoder), decoder=str(decoder), tokens=str(tokens), num_threads=threads,
        provider="cpu", language="en", use_punct=True, use_itn=False, debug=False
    )
    with wave.open(str(wav), "rb") as audio:
        pcm = array("h", audio.readframes(audio.getnframes()))
    if sys.byteorder != "little":
        pcm.byteswap()
    stream = recognizer.create_stream()
    stream.set_option("language", "en")
    stream.accept_waveform(16000, [sample / 32768.0 for sample in pcm])
    recognizer.decode_stream(stream)
    print(json.dumps({"text": stream.result.text, "peak_working_set_bytes": windows_peak()}))


def run_once(command, timeout):
    start = time.perf_counter()
    try:
        p = subprocess.run(command, capture_output=True, text=True, encoding="utf-8",
                           errors="replace", timeout=timeout, check=False)
    except subprocess.TimeoutExpired:
        return {"error": "timeout", "wall_seconds": time.perf_counter() - start}
    except OSError as exc:
        return {"error": str(exc), "wall_seconds": time.perf_counter() - start}
    elapsed = time.perf_counter() - start
    try:
        if p.returncode:
            raise ValueError(p.stderr.strip()[-1000:] or f"exit {p.returncode}")
        result = json.loads(p.stdout)
        if not isinstance(result.get("text"), str) or type(result.get("peak_working_set_bytes")) is not int or result["peak_working_set_bytes"] <= 0:
            raise ValueError("invalid worker payload")
    except (AttributeError, ValueError) as exc:
        return {"error": str(exc), "wall_seconds": elapsed}
    return {**result, "wall_seconds": elapsed}


def summarize(records):
    out = {}
    good = {engine: {(r["case"], r["repeat"]) for r in records
                     if r["engine"] == engine and "error" not in r} for engine in ENGINES}
    paired = set.intersection(*good.values())
    for engine in ENGINES:
        all_rows = [r for r in records if r["engine"] == engine]
        ok = [r for r in all_rows if "error" not in r and (r["case"], r["repeat"]) in paired]
        speech = [r for r in ok if r["words"]]
        silence = [r for r in ok if not r["words"]]
        selected = [r for r in ok if r["punctuation_edits"] is not None]
        count_words = sum(r["words"] for r in speech)
        out[engine] = dict(
            trials=len(all_rows), failures=sum("error" in r for r in all_rows), paired_trials=len(ok),
            wer_on_complete_pairs=sum(r["edits"] for r in speech) / count_words if count_words else None,
            terms_found=sum(r["terms_found"] for r in ok), terms=sum(r["terms"] for r in ok),
            silence_false_outputs=sum(r["silent_nonempty"] for r in silence), silence_trials=len(silence),
            punctuation_edits=sum(r["punctuation_edits"] for r in selected) if selected else None,
            punctuation_reference_marks=sum(r["punctuation_marks"] for r in selected) if selected else None,
            median_wall_seconds=statistics.median(r["wall_seconds"] for r in ok) if ok else None,
            peak_working_set_bytes=max((r["peak_working_set_bytes"] for r in ok), default=None),
        )
    return out


def main():
    if len(sys.argv) == 5 and sys.argv[1] == "_nano":
        nano_worker(Path(sys.argv[2]), Path(sys.argv[3]), int(sys.argv[4]))
        return 0
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--manifest", required=True, type=Path)
    parser.add_argument("--nano-dir", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--repeats", type=int, default=3)
    parser.add_argument("--threads", type=int, default=2)
    parser.add_argument("--timeout", type=int, default=120)
    args = parser.parse_args()
    if sys.platform != "win32":
        parser.error("paired timing requires Windows and an installed en-US System.Speech recognizer")
    if min(args.repeats, args.threads, args.timeout) < 1:
        parser.error("repeats, threads and timeout must be positive")
    if args.output.exists():
        parser.error("output already exists; use a new path")
    from importlib.metadata import version

    cases = load_cases(args.manifest)
    files = {name: sha256(args.nano_dir / name) for name in MODEL_FILES}
    powershell = Path(os.environ["SystemRoot"]) / "System32/WindowsPowerShell/v1.0/powershell.exe"
    rows = []
    for repeat in range(args.repeats):
        for index, case in enumerate(cases):
            commands = {
                "system-speech": [str(powershell), "-NoProfile", "-NonInteractive", "-File",
                                  str(HERE / "system-speech-file.ps1"), case["path"], str(args.timeout)],
                "nano-int8": [sys.executable, str(Path(__file__).resolve()), "_nano",
                              str(args.nano_dir.resolve()), case["path"], str(args.threads)],
            }
            order = ENGINES if (repeat + index) % 2 == 0 else ENGINES[::-1]
            for engine in order:
                result = run_once(commands[engine], args.timeout)
                if "error" not in result:
                    result.update(score(case, result["text"]))
                rows.append(dict(case=case["id"], repeat=repeat + 1, engine=engine, **result))
    summary = summarize(rows)
    report = dict(schema=1, platform=platform.platform(), architecture=platform.machine(),
                  cpu=os.environ.get("PROCESSOR_IDENTIFIER"), logical_cpus=os.cpu_count(),
                  python=platform.python_version(), sherpa_onnx=version("sherpa-onnx"),
                  language="en", system_speech_culture="en-US", nano_threads=args.threads,
                  timeout=args.timeout, repeats=args.repeats, checkpoint_sha256=files,
                  manifest_sha256=sha256(args.manifest),
                  cases=[{k: v for k, v in case.items() if k != "path"} for case in cases],
                  summary=summary, trials=rows)
    with args.output.open("x", encoding="utf-8") as f:
        json.dump(report, f, ensure_ascii=False, indent=2)
        f.write("\n")
    print(json.dumps(summary, indent=2))
    return int(any(summary[e]["failures"] for e in ENGINES))


if __name__ == "__main__":
    raise SystemExit(main())
