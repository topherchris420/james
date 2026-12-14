import json
import sys
import tempfile
import unittest
import wave
from pathlib import Path

from compare import ENGINES, load_cases, run_once, score, summarize


class DictationBenchmarkTests(unittest.TestCase):
    def test_metrics_preserve_negation_and_score_punctuation_separately(self):
        out = score(dict(text="Don't send it to Ada.", terms=["Ada", "don't"], punctuation="."),
                    "Send it to ADA!")
        self.assertEqual((out["edits"], out["words"], out["terms_found"]), (1, 5, 1))
        self.assertEqual(out["punctuation_edits"], 1)

    def test_silence_not_word_error_denominator(self):
        self.assertTrue(score({"text": ""}, "Hello.")["silent_nonempty"])
        self.assertFalse(score({"text": ""}, "")["silent_nonempty"])
        self.assertIsNone(score({"text": "Hello."}, "hello")["punctuation_edits"])

    def test_known_success_and_failure_at_process_boundary(self):
        ok = run_once([sys.executable, "-c", 'print(\'{"text":"Hello","peak_working_set_bytes":10}\')'], 3)
        self.assertEqual(ok["text"], "Hello")
        self.assertGreater(ok["wall_seconds"], 0)
        self.assertIn("error", run_once([sys.executable, "-c", 'print("not JSON")'], 3))
        self.assertEqual(run_once([sys.executable, "-c", "import time; time.sleep(2)"], 0.1)["error"], "timeout")

    def test_missing_engine_result_excludes_pair_without_hiding_failure(self):
        def row(case, engine, expected, text):
            return dict(case=case, repeat=1, engine=engine, wall_seconds=1,
                        peak_working_set_bytes=10, **score({"text": expected}, text))
        a, b = ENGINES
        result = summarize([row("1", a, "A book", "A book"), row("1", b, "A book", "A"),
                            row("2", a, "A book", ""), dict(case="2", repeat=1, engine=b, error="timeout")])
        self.assertEqual(result[a]["wer_on_complete_pairs"], 0)
        self.assertEqual(result[b]["wer_on_complete_pairs"], 0.5)
        self.assertEqual(result[b]["failures"], 1)
        self.assertEqual(result[a]["paired_trials"], 1)

    def test_audio_hash_format_and_duplicate_ids(self):
        with tempfile.TemporaryDirectory() as d:
            folder = Path(d)
            wav = folder / "sample.wav"
            def write(rate):
                with wave.open(str(wav), "wb") as out:
                    out.setparams((1, 2, rate, 0, "NONE", "not compressed"))
                    out.writeframes(b"\0\0" * 16000)
            write(16000)
            manifest = folder / "inputs.json"
            row = dict(id="one", source="synthetic test", wav="sample.wav", text="")
            manifest.write_text(json.dumps([row]))
            cases = load_cases(manifest)
            self.assertEqual(cases[0]["seconds"], 1)
            self.assertEqual(len(cases[0]["sha256"]), 64)
            manifest.write_text(json.dumps([row, row]))
            with self.assertRaisesRegex(ValueError, "unique"):
                load_cases(manifest)
            manifest.write_text(json.dumps([row]))
            write(8000)
            with self.assertRaisesRegex(ValueError, "16-kHz"):
                load_cases(manifest)


if __name__ == "__main__":
    unittest.main()
