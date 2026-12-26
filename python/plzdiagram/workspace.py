"""Persistent diagrams in the current directory."""

import json
import sqlite3
import sys
from contextlib import closing
from pathlib import Path

from . import _native

DATABASE = Path(".plz/diagrams.db")


def run(args, seed=None):
    DATABASE.parent.mkdir(exist_ok=True)
    try:
        with closing(sqlite3.connect(DATABASE)) as db, db:
            # Lock before reading on edits so concurrent commands cannot lose updates.
            if args.command in ("new", "use", "add", "connect"):
                db.execute("BEGIN IMMEDIATE")
            db.execute(
                "CREATE TABLE IF NOT EXISTS diagrams "
                "(name TEXT PRIMARY KEY, spec BLOB NOT NULL, active INTEGER DEFAULT 0)"
            )
            return execute(db, args, seed)
    except sqlite3.Error as error:
        raise ValueError(f"cannot access {DATABASE}: {error}") from error


def execute(db, args, seed):
    if args.command == "list":
        rows = db.execute("SELECT name, active FROM diagrams ORDER BY name")
        for name, active in rows:
            marker = "*" if active else " "
            sys.stdout.buffer.write(f"{marker} {name}\n".encode())
        return 0

    if args.command in ("new", "use"):
        name = args.name
        if not name.strip() or not name.isprintable():
            raise ValueError("choose a nonempty, printable diagram name")
        if args.command == "new":
            if seed is None:
                blank = {"domain": args.domain, "nodes": [], "edges": []}
                seed = json.dumps(blank).encode()
            if not valid(seed):
                return 1
            try:
                db.execute("INSERT INTO diagrams(name,spec) VALUES (?,?)", (name, seed))
            except sqlite3.IntegrityError:
                msg = f"{name!r} already exists. Run plz use {name!r}."
                raise ValueError(msg) from None
        db.execute("UPDATE diagrams SET active = 0 WHERE active = 1")
        cursor = db.execute("UPDATE diagrams SET active = 1 WHERE name = ?", (name,))
        if not cursor.rowcount:
            raise ValueError(f"unknown diagram {name!r}. Run plz list.")
        return 0

    if args.diagram is None:
        row = db.execute("SELECT name, spec FROM diagrams WHERE active = 1").fetchone()
        if row is None:
            raise ValueError("no active diagram. Run plz new NAME or plz use NAME.")
    else:
        row = db.execute(
            "SELECT name, spec FROM diagrams WHERE name = ?", (args.diagram,)
        ).fetchone()
        if row is None:
            raise ValueError(f"unknown diagram {args.diagram!r}. Run plz list.")
    name, data = row
    if args.command == "show":
        sys.stdout.buffer.writelines((data, b"\n"))
        return 0
    if args.command in ("validate", "render"):
        return data, DATABASE

    spec = json.loads(data)
    if args.command == "add":
        item = {"id": args.id, "type": args.type}
        if args.props is not None:
            item["props"] = json.loads(args.props)
        spec["nodes"].append(item)
    else:
        item = {"from": args.start, "to": args.end}
        spec.setdefault("edges", []).append(item)
    if args.label is not None:
        item["label"] = args.label
    data = json.dumps(spec, ensure_ascii=False, separators=(",", ":")).encode()
    if not valid(data, editing=True):
        return 1
    db.execute("UPDATE diagrams SET spec = ? WHERE name = ?", (data, name))
    return 0


def valid(data, *, editing=False):
    if data.lstrip().startswith(b"["):
        raise ValueError("expected a JSON object matching spec.schema.json")
    ok, issues = _native.process_json(data, False, editing=editing)
    if not ok:
        sys.stdout.buffer.writelines((issues, b"\n"))
    return ok
