import argparse
import json
import sys
from dataclasses import asdict
from pathlib import Path

from . import validate


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(prog="plzdiagram")
    commands = parser.add_subparsers(dest="command", required=True)
    check = commands.add_parser(
        "validate", help="check node IDs, edge references and port names"
    )
    check.add_argument("spec", type=Path)
    args = parser.parse_args(argv)

    try:
        issues = validate(args.spec.read_text(encoding="utf-8"))
    except (OSError, ValueError) as error:
        print(f"plzdiagram: {error}", file=sys.stderr)
        return 2

    print(json.dumps([asdict(issue) for issue in issues]))
    return int(bool(issues))
