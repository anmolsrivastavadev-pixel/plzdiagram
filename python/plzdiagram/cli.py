import os
import stat
import sys
from functools import lru_cache
from pathlib import Path
from types import SimpleNamespace

from . import _native


# A batch parses every line with the same parser.
@lru_cache(maxsize=1)
def build_parser(prog):
    import argparse

    from . import edits

    parser = argparse.ArgumentParser(
        prog=prog,
        description="Build diagrams or render a JSON spec with plz SPEC [-o FILE].",
        epilog="SPEC is a file, JSON or - for stdin. Omit for the active diagram.",
    )
    parser.add_argument("-d", "--diagram", help="target NAME without switching")
    commands = parser.add_subparsers(dest="command", required=True)
    new = commands.add_parser("new", help="create and select a diagram")
    new.add_argument("name")
    source = new.add_mutually_exclusive_group()
    source.add_argument(
        "--domain", default="electrical", help="electrical (default), flowchart or math"
    )
    source.add_argument("--prompt", help="start from a short English description")
    source.add_argument("--from", dest="spec", help="start from a JSON file, JSON or -")
    use = commands.add_parser("use", help="switch the active diagram")
    use.add_argument("name")
    commands.add_parser("list", help="list diagrams (* marks the active one)")
    commands.add_parser("show", help="print the diagram as JSON")
    edits.register(commands)
    commands.add_parser("undo", help="reverse the last edit to this diagram")
    commands.add_parser("redo", help="restore the last undone edit")
    catalog = commands.add_parser(
        "catalog", help="browse component types, ports and properties"
    )
    catalog.add_argument("kind", nargs="?", help="show one type, such as resistor")
    catalog.add_argument("--domain", help="limit results to one diagram domain")
    catalog.add_argument(
        "--json", action="store_true", help="output machine-readable JSON"
    )
    prompt = commands.add_parser(
        "prompt",
        help="turn a short English description into a JSON spec",
        description="Describe a series or parallel circuit, or a sequence of flowchart steps.",
        epilog='Examples: plz prompt "9V battery and a 1k resistor" or plz prompt "flowchart: Draft -> Review -> Publish" -o review.svg',
    )
    prompt.add_argument("text", help="a circuit or flowchart description")
    prompt.add_argument(
        "-o",
        "--output",
        type=Path,
        help="render to a file instead of printing the spec",
    )
    check = commands.add_parser("validate", help="print processor issues as JSON")
    render = commands.add_parser("render", help="export a supported diagram")
    for command in (check, render):
        command.add_argument("spec", nargs="?", help="file, JSON or -")
    render.add_argument(
        "-o", "--output", type=Path, help="output file (default: stdout)"
    )
    render.add_argument(
        "--format",
        help="svg, png, pdf or json (default: output extension or SVG on stdout)",
    )
    batch = commands.add_parser(
        "batch",
        help="run several commands from a file in one process",
        description="Run one command per line and stop at the first failure. "
        "Each command saves on its own, so earlier lines are kept.",
        epilog='Example line: ["add","B","battery","--props","{\\"voltage_v\\":9}"]',
    )
    batch.add_argument("file", help="text file with one JSON array of arguments a line")
    return parser, commands


def parse_args(argv):
    # These explicit forms need no workspace or option parsing. Keep all other
    # arguments (including help and dash-prefixed paths) on the full parser.
    match argv:
        case [("validate" | "render") as command, spec] if not spec.startswith("-"):
            return SimpleNamespace(command=command, spec=spec)
        case ["render", spec, "-o" | "--output", output] if not (
            spec.startswith("-") or output.startswith("-")
        ):
            return SimpleNamespace(command="render", spec=spec, output=Path(output))

    parser, commands = build_parser(Path(sys.argv[0]).stem)
    first = argv[0] if argv else "-h"
    if first == "-" or (not first.startswith("-") and first not in commands.choices):
        argv = ["render", *argv]
    args = parser.parse_args(argv or ["-h"])
    has_spec = getattr(args, "spec", None) is not None
    manages = args.command in ("new", "use", "list", "catalog", "prompt", "batch")
    if args.diagram is not None and (manages or has_spec):
        parser.error("--diagram needs an edit, show, validate or render without SPEC")
    return args


def read_spec(source):
    if source == "-":
        return sys.stdin.buffer.read(), sys.stdin.fileno()
    if source.lstrip().startswith(("{", "[")):
        return source.encode(), None
    path = Path(source)
    return path.read_bytes(), path


def write_output(output, source, data):
    from tempfile import TemporaryDirectory

    try:
        dest = output.lstat()
    except FileNotFoundError:
        dest = None
    if dest is not None:
        from .workspace import DATABASE

        if (
            not stat.S_ISREG(dest.st_mode)
            or not dest.st_mode & 0o222
            or not os.access(output, os.W_OK)
        ):
            raise ValueError(f"{output}: choose a writable regular file for output")
        if source is not None and os.path.samestat(dest, os.stat(source)):
            raise ValueError(
                f"{output}: choose an output path different from the input"
            )
        if DATABASE.exists() and output.samefile(DATABASE):
            raise ValueError(f"choose an output path different from {DATABASE}")

    # A private directory lets the OS apply the normal file creation mask.
    with TemporaryDirectory(dir=output.parent) as directory:
        temp = Path(directory) / "drawing"
        temp.write_bytes(data)
        if dest is not None and os.name == "posix":
            temp.chmod(dest.st_mode & 0o777)
        temp.replace(output)


def process(data, render=False, output=None, source=None, output_format=None):
    if output_format is None and output and output.suffix:
        output_format = output.suffix[1:]
    ok, result = _native.process_json(data, render, output_format)
    if ok and render:
        if output is None:
            sys.stdout.buffer.write(result)
        else:
            write_output(output, source, result)
    else:
        sys.stdout.buffer.writelines((result, b"\n"))
    return int(not ok)


def print_catalog(args):
    import json

    entries = [
        item
        for item in json.loads(_native.catalog_json())
        if (args.kind is None or item["kind"] == args.kind)
        and (args.domain is None or item["domain"] == args.domain)
    ]
    if not entries:
        raise ValueError("no matching component. Run plz catalog to see all types.")
    if args.json:
        print(json.dumps(entries, indent=2))
        return
    for item in entries:
        ports = ", ".join(item["ports"])
        print(
            f"{item['domain']}: {item['kind']}"
            + (f"  (ports: {ports})" if ports else "")
        )
        for key, rule in item["properties"].items():
            print(f"  {key}: {', '.join(rule) if isinstance(rule, list) else rule}")


def run_batch(file):
    prog = Path(sys.argv[0]).stem
    number = code = 0
    try:
        if file == "-":
            raise ValueError("batch needs a file. Standard input is kept for specs.")
        with open(file, "rb") as lines:
            for number, line in enumerate(lines, 1):
                line = line.rstrip()
                if not line:
                    continue
                try:
                    args = parse_args(read_command(line))
                    if args.command == "batch":
                        raise ValueError("a batch cannot run another batch")
                    code = run_command(args)
                except SystemExit as stop:  # argparse exits on --help and bad usage
                    code = stop.code
                # Text and binary output share stdout but not a buffer.
                sys.stdout.flush()
                if code:
                    break
    except (OSError, ValueError) as error:
        print(f"{prog}: {error}", file=sys.stderr)
        code = 2
    if code and number:
        print(
            f"{prog}: batch stopped at line {number}. Earlier lines already ran. "
            "Fix the problem, then run a batch from this line on.",
            file=sys.stderr,
        )
    return code


def read_command(line):
    import json

    try:
        argv = json.loads(line)
    except json.JSONDecodeError as error:
        raise ValueError(f"invalid JSON at column {error.colno}: {error.msg}") from None
    if (
        not isinstance(argv, list)
        or not argv
        or not all(isinstance(arg, str) for arg in argv)
    ):
        raise ValueError(
            'expected a JSON array of strings such as ["add","R","resistor"]. '
            "Quote numbers and --props JSON as strings."
        )
    return argv


def main(argv: list[str] | None = None) -> int:
    args = parse_args(sys.argv[1:] if argv is None else argv)
    return run_batch(args.file) if args.command == "batch" else run_command(args)


def run_command(args):
    try:
        if args.command == "catalog":
            print_catalog(args)
            return 0
        if args.command == "prompt":
            from .workspace import valid

            data = _native.prompt_json(args.text)
            if not valid(data):
                return 1
            if args.output is not None:
                return process(data, True, args.output)
            sys.stdout.buffer.write(data + b"\n")
            return 0
        if args.command in ("validate", "render") and args.spec is not None:
            data, path = read_spec(args.spec)
        else:
            from .workspace import run

            seed = None
            if args.command == "new" and args.spec is not None:
                seed, _ = read_spec(args.spec)
            elif args.command == "new" and args.prompt is not None:
                seed = _native.prompt_json(args.prompt)
            result = run(args, seed)
            if isinstance(result, int):
                return result
            data, path = result
        output = getattr(args, "output", None)
        return process(
            data, args.command == "render", output, path, getattr(args, "format", None)
        )
    except (OSError, ValueError) as error:
        print(f"{Path(sys.argv[0]).stem}: {error}", file=sys.stderr)
        return 2
