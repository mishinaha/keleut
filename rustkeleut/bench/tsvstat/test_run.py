"""測定結果と処理系ごとの GC の記録の読み方を検査する。"""

import csv
from pathlib import Path
import tempfile
import unittest

import run


class Measurement(unittest.TestCase):
    def test_normal_and_instrumented_runs_are_separate(self):
        def sample(ms, mib, **stats):
            return dict(mode="kir", kind="gc" if stats else "run", wall_ns=ms * 10**6,
                        rss_kib=mib * 1024, **stats)

        data = [
            sample(400, 11), sample(1000, 12), sample(1600, 10),
            sample(2000, 45, events=3, gc_ns=20_000_000),
            sample(3000, 43, events=7, gc_ns=300_000_000),
            sample(4000, 44, events=5, gc_ns=120_000_000),
            dict(mode="other", kind="run"),
        ]
        row = run.summarize("mixed", "kir", 2 << 20, data)
        self.assertEqual((row["ms"], row["p10_ms"], row["p90_ms"]), (1000, 520, 1480))
        self.assertEqual((row["mib_s"], row["rss_mib"], row["peak_mib"]), (2, 11, 12))
        self.assertEqual((row["events"], row["gc_ms"], row["traced_ms"]), (5, 120, 3000))
        # 割合の中央値は、中央値同士を割った値（4 %）とは異なる。
        self.assertEqual(row["gc_pct"], 3)

    def test_without_gc_is_distinct_from_zero(self):
        sample = dict(mode="rust", kind="run", wall_ns=1000, rss_kib=2048)
        row = run.summarize("help", "rust", 0, [sample])
        self.assertEqual((row["gc_runs"], row["gc_ms"], row["mib_s"]), (0, None, None))
        self.assertEqual(row["p10_ms"], row["p90_ms"])

    def test_without_ocaml_or_gc_still_has_every_column(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "runs.csv"
            run.save_csv(path, [dict(mode="rust", wall_ns=1000)], run.RUN_FIELDS)
            with path.open(encoding="utf-8", newline="") as f:
                row, = csv.DictReader(f)
        self.assertEqual(row["wall_ns"], "1000")
        self.assertEqual((row["events"], row["gc_ns"], row["major_slices"]), ("", "", ""))

    def test_v8_records_and_stdout(self):
        out, stats = run.v8_events(
            b'[14:0x123:1]  15 ms: GC: {"pause":0.124}\nRows\t1\n'
            b'[14:0x123:0]  18 ms: Memory pool: Removed pages: 0, removed large pages: 0\n'
            b', removed zone reservations: 0\n[14:0x123:0]  19 ms: pause=1.5 mutator=1\nColumns\t2\n'
        )
        self.assertEqual(out, b"Rows\t1\nColumns\t2\n")
        self.assertEqual(stats, dict(events=2, gc_ns=1_624_000))
        with self.assertRaises(ValueError):
            run.v8_events(b"[14:0x123:1]  21 ms: unknown\n")

    def test_interrupted_collection_is_an_error(self):
        err = "keleut: gc: GC 1 回、0.010 秒、外した表の項目 0、中断した GC 1\n".encode()
        with self.assertRaises(RuntimeError):
            run.gc_result("kir", None, b"", err)

    def test_stage_counts(self):
        self.assertEqual(run.stage_counts(b""), dict.fromkeys(run.STAGES, 0))
        data = "a\tb\r\n雪\t💡\t\n\nz".encode()
        self.assertEqual(run.stage_counts(data), dict(bytes=17, decode=12, lines=4, split=7, offsets=7))
        self.assertEqual(run.stage_counts(data + b"\n")["lines"], 4)


if __name__ == "__main__":
    unittest.main()
