"""Command line: `plzdiagram validate spec.json`, `plzdiagram render spec.json`."""

from __future__ import annotations

import argparse
import sys

from plzdiagram.diagram import Diagram


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(prog="plzdiagram")
    sub = parser.add_subparsers(dest="command", required=True)

    v = sub.add_parser("validate", help="check a spec for mistakes")
    v.add_argument("spec")

    r = sub.add_parser("render", help="draw a spec as SVG or PNG")
    r.add_argument("spec")
    r.add_argument("-o", "--output", default="out.svg")

    args = parser.parse_args(argv)
    diagram = Diagram.from_file(args.spec)

    if args.command == "validate":
        issues = diagram.validate()
        for issue in issues:
            print(issue)
        print("OK" if not issues else f"{len(issues)} problem(s)")
        return 1 if issues else 0

    if args.command == "render":
        fmt = "png" if args.output.endswith(".png") else "svg"
        with open(args.output, "wb") as f:
            f.write(diagram.render(fmt))
        print(f"wrote {args.output}")
        return 0

    return 2


if __name__ == "__main__":
    sys.exit(main())
