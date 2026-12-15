"""Compare compatible Writwell black-box benchmark reports."""
import argparse
import json
import statistics
from pathlib import Path


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("baseline", type=Path)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("--allow-different-environment", action="store_true")
    parser.add_argument("--warn-percent", type=float, default=30)
    args = parser.parse_args()
    left, right = [json.loads(path.read_text(encoding="utf-8"))
                   for path in (args.baseline, args.candidate)]
    if any(report["format"] != "writwell.performance/v1" for report in (left, right)):
        parser.error("unsupported report format")
    same = all(left[key] == right[key] for key in ("environment", "configuration"))
    if not same and not args.allow_different_environment:
        parser.error("environment or workload differs")
    print(f"Compatible configurations: {same}")
    for label, fields in (("direct", ("direct",)), ("mediated", ("mediated", "write")),
                          ("denied", ("mediated", "denial")), ("signature verification", ("mediated", "evidence")),
                          ("baseline replay", ("mediated", "baseline")), ("bounded search", ("bounded",))):
        def median(report):
            values = []
            for trial in report["rounds"]:
                result = trial
                for field in fields:
                    result = result[field]
                values.extend(result["samples_ms"])
            return statistics.median(values)

        before, after = median(left), median(right)
        percent = 100 * (after - before) / before
        warning = " warning" if percent >= args.warn_percent else ""
        print(f"{label}: {before:.3f} ms to {after:.3f} ms, {after-before:+.3f} ms, {percent:+.1f}%{warning}")


if __name__ == "__main__":
    main()
