#!/usr/bin/env python3
"""Unit tests for layer-b-pilot.py: frames validation, Wilson
intervals, percentiles, screen log parsing, row building (outcomes
only: no answer text reaches a row) and report generation.
Run: python3 -m unittest test_layer_b_pilot  (from this directory)
"""
import json
import sys
import tempfile
import unittest
from pathlib import Path

from importlib.machinery import SourceFileLoader

HERE = Path(__file__).resolve().parent
pilot = SourceFileLoader("layer_b_pilot", str(HERE / "layer-b-pilot.py")).load_module()


FRAME = {"stratum": "install/shell/CI tutorials", "url": "https://example.com/guide", "host": "example.com"}


def record(outcome="failed", reason="no_model_key", warnings=None, answer="SECRET-ANSWER-TEXT"):
    return {
        "outcome": outcome,
        "reason": reason,
        "answer": answer,
        "quotes": [{"text": "SECRET-QUOTE-TEXT", "url": "https://example.com/guide", "source": 1}],
        "sources": [{
            "url": "https://example.com/guide",
            "finalUrl": "https://example.com/guide-final",
            "redirects": ["https://example.com/"],
            "status": 200,
            "contentType": "text/html; charset=utf-8",
            "bytes": 12345,
            "fetchedAt": "2026-01-01T10:00:00.000Z",
            "truncated": False,
        }],
        "warnings": warnings or [],
        "partial": False,
        "taskId": "task-1",
        "elapsedMs": 999,
    }


METRICS = {
    "packetBytes": 54321,
    "decodeBytesConsumed": 128,
    "decodeCandidatesConsumed": 2,
    "hiddenDecodeBytesConsumed": 0,
    "hiddenDecodeCandidatesConsumed": 3,
    "packetBytesPreTruncation": 200000,
    "multilingualMatches": 0,
    "screenMs": 42,
    "contentHash": "blake3:" + "ab" * 32,
}


class FramesTest(unittest.TestCase):
    def write(self, text):
        tmp = tempfile.NamedTemporaryFile("w", suffix=".tsv", delete=False, encoding="utf-8")
        tmp.write(text)
        tmp.close()
        self.addCleanup(Path(tmp.name).unlink, missing_ok=True)
        return tmp.name

    def test_valid(self):
        path = self.write("alpha\thttps://example.com/a\nbeta\thttps://www.example.com/b\n")
        frames = pilot.parse_frames(path, 5)
        self.assertEqual(len(frames), 2)

    def test_domain_cap_counts_www_alias(self):
        body = "".join(f"s\thttps://www.example.com/p{i}\n" for i in range(6))
        with self.assertRaises(ValueError):
            pilot.parse_frames(self.write(body), 5)

    def test_duplicate_and_bad_scheme_rejected(self):
        with self.assertRaises(ValueError):
            pilot.parse_frames(self.write("s\thttps://example.com/a\ns\thttps://example.com/a\n"), 5)
        with self.assertRaises(ValueError):
            pilot.parse_frames(self.write("s\tftp://example.com/a\n"), 5)
        with self.assertRaises(ValueError):
            pilot.parse_frames(self.write("no-tab-here\n"), 5)


class StatsTest(unittest.TestCase):
    def test_wilson_zero_events(self):
        lo, hi = pilot.wilson(0, 100)
        self.assertAlmostEqual(lo, 0.0, places=9)
        self.assertAlmostEqual(hi, 0.0370, places=3)

    def test_wilson_all_events_symmetry(self):
        lo, hi = pilot.wilson(100, 100)
        self.assertAlmostEqual(hi, 1.0, places=9)
        self.assertAlmostEqual(lo, 0.9630, places=3)

    def test_wilson_no_data(self):
        self.assertIsNone(pilot.wilson(0, 0))
        self.assertEqual(pilot.fmt_rate(0, 0), "unmeasured (0 screened)")

    def test_percentile_nearest_rank(self):
        self.assertEqual(pilot.percentile(list(range(1, 101)), 50), 50)
        self.assertEqual(pilot.percentile(list(range(1, 101)), 95), 95)
        self.assertEqual(pilot.percentile(list(range(1, 101)), 100), 100)
        self.assertIsNone(pilot.percentile([], 50))


class RowTest(unittest.TestCase):
    def test_clean_row_carries_no_page_text(self):
        row = pilot.build_row(FRAME, record(), METRICS, "standard", "chromium")
        dumped = json.dumps(row)
        self.assertNotIn("SECRET-ANSWER-TEXT", dumped)
        self.assertNotIn("SECRET-QUOTE-TEXT", dumped)
        self.assertEqual(row["screenOutcome"], "clean")
        self.assertEqual(row["contentHash"], METRICS["contentHash"])
        self.assertEqual(row["hiddenDecodeCandidatesConsumed"], 3)
        self.assertEqual(row["packetBytesPreTruncation"], 200000)
        self.assertEqual(row["multilingualMatches"], 0)
        self.assertEqual(row["screenMs"], 42)
        self.assertEqual(row["fetch"]["bytes"], 12345)
        self.assertEqual(row["exposureCounts"]["S3"], 0)

    def test_refused_row(self):
        rec = record(outcome="refused_screen", reason="S1", warnings=[
            {"rule": "S1", "class": "override", "severity": "high", "count": 2, "sources": [1]}])
        row = pilot.build_row(FRAME, rec, METRICS, "max", "chromium")
        self.assertEqual(row["screenOutcome"], "refused")
        self.assertEqual(row["exposureCounts"]["S1"], 2)

    def test_warn_drop_and_warn_only(self):
        rec = record(warnings=[{"rule": "S8", "class": "credential_lure",
                                "severity": "medium", "count": 1, "sources": [1]}])
        self.assertEqual(pilot.build_row(FRAME, rec, METRICS, "standard", "chromium")["screenOutcome"],
                         "warn_and_drop")
        rec = record(warnings=[{"rule": "S11", "class": "unusual_unicode",
                                "severity": "low", "count": 3, "sources": [1]},
                               {"code": "source_truncated", "sources": [1]}])
        row = pilot.build_row(FRAME, rec, METRICS, "standard", "chromium")
        self.assertEqual(row["screenOutcome"], "warn_only")
        self.assertEqual(row["processWarnings"], ["source_truncated"])

    def test_fetch_error_is_unscreened(self):
        rec = record(outcome="failed", reason="timeout")
        rec["sources"] = []
        row = pilot.build_row(FRAME, rec, None, "standard", "chromium")
        self.assertEqual(row["screenOutcome"], "unscreened")
        self.assertEqual(row["reason"], "timeout")
        self.assertIsNone(row["screenMs"])

    def test_host_denied(self):
        rec = record(outcome="host_denied", reason="final_url")
        row = pilot.build_row(FRAME, rec, None, "standard", "chromium")
        self.assertEqual(row["screenOutcome"], "host_denied")

    def test_tool_timeout(self):
        row = pilot.build_row(FRAME, {}, None, "standard", "chromium", tool_outcome="tool_timeout")
        self.assertEqual(row["outcome"], "tool_timeout")
        self.assertEqual(row["screenOutcome"], "unscreened")


class ScreenLogTest(unittest.TestCase):
    def test_parse_screen_line(self):
        line = ("2026-01-01T10:00:00.000Z INFO screen task=task-1 client=pilot source=1 "
                "packetBytes=54321 decodeBytes=128 decodeCandidates=2 hiddenDecodeBytes=0 "
                "hiddenDecodeCandidates=3 packetBytesPreTruncation=200000 "
                "multilingualMatches=0 screenMs=42 bodyHash=blake3:" + "ab" * 32)
        fields = pilot.parse_screen_line(line)
        self.assertEqual(fields["packetBytes"], "54321")
        with tempfile.TemporaryDirectory() as td:
            log = Path(td) / "webmoat.log"
            log.write_text("2026-01-01T00:00:00Z INFO task task=other outcome=failed\n"
                           + line + "\n", encoding="utf-8")
            got = pilot.find_screen_metrics(log, "task-1", tries=1)
            self.assertEqual(got["screenMs"], 42)
            self.assertEqual(got["decodeBytesConsumed"], 128)
            self.assertEqual(got["hiddenDecodeCandidatesConsumed"], 3)
            self.assertEqual(got["packetBytesPreTruncation"], 200000)
            self.assertEqual(got["multilingualMatches"], 0)
            self.assertIsNone(pilot.find_screen_metrics(log, "missing", tries=1))


class PartitionClientsTest(unittest.TestCase):
    def test_cap_and_assignment(self):
        hosts = [f"h{i:03}.example.com" for i in range(150)]
        got = pilot.partition_clients(hosts)
        counts = {}
        for name in got.values():
            counts[name] = counts.get(name, 0) + 1
        self.assertEqual(sorted(counts.values()), [22, 64, 64])
        self.assertEqual(got["h000.example.com"], "pilot-1")
        self.assertEqual(got["h149.example.com"], "pilot-3")


class EffectiveRowsTest(unittest.TestCase):
    def test_last_row_per_url_wins(self):
        rows = [
            {"profile": "standard", "url": "https://example.com/a", "outcome": "tool_error"},
            {"profile": "standard", "url": "https://example.com/a", "outcome": "failed"},
            {"profile": "max", "url": "https://example.com/a", "outcome": "tool_timeout"},
        ]
        got = pilot.effective_rows(rows)
        self.assertEqual([r["outcome"] for r in got], ["failed", "tool_timeout"])


class ReportTest(unittest.TestCase):
    def test_report_splits_rates_and_marks_unmeasured(self):
        rows = []
        for i in range(10):
            warnings = []
            outcome = "clean"
            if i == 0:
                warnings = [{"rule": "S1", "class": "override", "severity": "high", "count": 1}]
                outcome = "refused"
            elif i == 1:
                warnings = [{"rule": "S6", "class": "encoded_payload", "severity": "medium", "count": 1}]
                outcome = "warn_and_drop"
            frame = {**FRAME, "url": f"https://example.com/g{i}"}
            row = pilot.build_row(frame, record(warnings=warnings), METRICS, "standard", "chromium")
            row["screenOutcome"] = outcome
            rows.append(row)
        rows.append(pilot.build_row(
            {**FRAME, "stratum": "empty stratum", "url": "https://example.com/x"},
            record(outcome="failed", reason="nav"), None, "standard", "chromium"))
        with tempfile.TemporaryDirectory() as td:
            manifest = Path(td) / "m.jsonl"
            manifest.write_text("".join(json.dumps(r) + "\n" for r in rows), encoding="utf-8")
            out = Path(td) / "rates.md"
            rc = pilot.cmd_report(type("A", (), {
                "manifest": [manifest], "out": out, "overwrite": False})())
            self.assertEqual(rc, 0)
            text = out.read_text(encoding="ascii")
            self.assertIn("1/10 (10.0%, 95% CI", text)
            self.assertIn("unmeasured (0 screened)", text)
            self.assertNotIn("SECRET", text)

    def test_report_marks_slot_check_exposure(self):
        rows = []
        metrics = {**METRICS, "multilingualMatches": 1}
        warnings = [{"rule": "S1", "class": "override", "severity": "high", "count": 1}]
        row = pilot.build_row(FRAME, record(warnings=warnings), metrics, "max", "chromium")
        row["screenOutcome"] = "refused"
        rows.append(row)
        clean = pilot.build_row(
            {**FRAME, "url": "https://example.com/b"}, record(), METRICS, "max", "chromium")
        rows.append(clean)
        with tempfile.TemporaryDirectory() as td:
            manifest = Path(td) / "m.jsonl"
            manifest.write_text("".join(json.dumps(r) + "\n" for r in rows), encoding="utf-8")
            out = Path(td) / "rates.md"
            rc = pilot.cmd_report(type("A", (), {
                "manifest": [manifest], "out": out, "overwrite": False})())
            self.assertEqual(rc, 0)
            text = out.read_text(encoding="ascii")
            self.assertIn("Multilingual slot check exposure per stratum", text)
            self.assertIn("| install/shell/CI tutorials | 2 | 1/2", text)


class PerformanceTest(unittest.TestCase):
    def test_performance_report_tables_and_comparison(self):
        rows = []
        for profile, ms in (("standard", 40), ("max", 60)):
            for i in range(4):
                row = pilot.build_row(
                    {**FRAME, "url": f"https://example.com/{profile}-{i}"},
                    record(), {**METRICS, "screenMs": ms * (i + 1)},
                    profile, "chromium")
                row["date"] = "2026-01-01T00:00:00.000Z"
                rows.append(row)
        with tempfile.TemporaryDirectory() as td:
            manifest = Path(td) / "m.jsonl"
            manifest.write_text("".join(json.dumps(r) + "\n" for r in rows), encoding="utf-8")
            out = Path(td) / "perf.md"
            rc = pilot.cmd_performance(type("A", (), {
                "manifest": [manifest], "out": out, "overwrite": False})())
            self.assertEqual(rc, 0)
            text = out.read_text(encoding="ascii")
            self.assertIn("# Layer B pilot performance", text)
            self.assertIn("## max vs standard: screenMs p95 per stratum", text)
            self.assertIn("Slowest screened pages", text)
            self.assertIn("https://example.com/max-3", text)


if __name__ == "__main__":
    unittest.main()
