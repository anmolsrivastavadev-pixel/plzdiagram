import argparse
import os
import stat
import sys
from pathlib import Path

from . import _native


def parse_args(argv):
    parser = argparse.ArgumentParser(
        prog=Path(sys.argv[0]).stem,
        description="Build diagrams or render a JSON spec with plz SPEC [-o FILE].",
        epilog="SPEC is a file, JSON or - for stdin. Omit for the active diagram.",
    )
    parser.add_argument("-d", "--diagram", help="target NAME without switching")
    commands = parser.add_subparsers(dest="command", required=True)
    new = commands.add_parser("new", help="create and select a diagram")
    new.add_argument("name")
    source = new.add_mutually_exclusive_group()
    source.add_argument("--domain", default="electrical")
    source.add_argument("--from", dest="spec", help="start from a JSON file, JSON or -")
    use = commands.add_parser("use", help="switch the active diagram")
    use.add_argument("name")
    commands.add_parser("list", help="list diagrams (* marks the active one)")
    commands.add_parser("show", help="print the diagram as JSON")
    add = commands.add_parser("add", help="add a node")
    add.add_argument("id")
    add.add_argument("type")
    add.add_argument("--label")
    add.add_argument("--props", help="JSON object of component properties")
    connect = commands.add_parser("connect", help="add an edge between IDs or ID.port")
    connect.add_argument("start", metavar="FROM")
    connect.add_argument("end", metavar="TO")
    connect.add_argument("--label")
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

    first = argv[0] if argv else "-h"
    if first == "-" or (not first.startswith("-") and first not in commands.choices):
        argv = ["render", *argv]
    args = parser.parse_args(argv or ["-h"])
    has_spec = getattr(args, "spec", None) is not None
    manages = args.command in ("new", "use", "list")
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


def main(argv: list[str] | None = None) -> int:
    args = parse_args(sys.argv[1:] if argv is None else argv)
    try:
        if args.command in ("validate", "render") and args.spec is not None:
            data, path = read_spec(args.spec)
        else:
            from .workspace import run

            seed = None
            if args.command == "new" and args.spec is not None:
                seed, _ = read_spec(args.spec)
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
