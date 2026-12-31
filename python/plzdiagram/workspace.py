"""Persistent diagrams in the current directory."""

import json
import sqlite3
import sys
from contextlib import closing
from pathlib import Path

from . import _native, edits

DATABASE = Path(".plz/diagrams.db")


def run(args, seed=None):
    DATABASE.parent.mkdir(exist_ok=True)
    try:
        with closing(sqlite3.connect(DATABASE)) as db, db:
            # Lock before reading on edits so concurrent commands cannot lose updates.
            if args.command not in ("list", "show", "validate", "render"):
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
            if not valid(seed, draft=True):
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

    db.execute(
        "CREATE TABLE IF NOT EXISTS history ("
        "name TEXT NOT NULL, stack TEXT NOT NULL, step INTEGER NOT NULL, "
        "spec BLOB NOT NULL, PRIMARY KEY (name, stack, step)) WITHOUT ROWID"
    )
    if args.command in ("undo", "redo"):
        stack = args.command
        row = db.execute(
            "SELECT step, spec FROM history WHERE name = ? AND stack = ? "
            "ORDER BY step DESC LIMIT 1",
            (name, stack),
        ).fetchone()
        if row is None:
            raise ValueError(f"nothing to {stack} for diagram {name!r}")
        step, updated = row
        db.execute(
            "DELETE FROM history WHERE name = ? AND stack = ? AND step = ?",
            (name, stack, step),
        )
        push(db, name, "redo" if stack == "undo" else "undo", data)
    else:
        spec = json.loads(data)
        edits.apply(spec, args)
        updated = json.dumps(spec, ensure_ascii=False, separators=(",", ":")).encode()
        if not valid(updated, editing=True):
            return 1
        if spec == json.loads(data):
            return 0
        db.execute("DELETE FROM history WHERE name = ? AND stack = 'redo'", (name,))
        push(db, name, "undo", data)
    db.execute("UPDATE diagrams SET spec = ? WHERE name = ?", (updated, name))
    return 0


def push(db, name, stack, data):
    db.execute(
        "INSERT INTO history(name, stack, step, spec) "
        "SELECT ?, ?, COALESCE(MAX(step), 0) + 1, ? FROM history "
        "WHERE name = ? AND stack = ?",
        (name, stack, data, name, stack),
    )


def valid(data, *, editing=False, draft=False):
    if data.lstrip().startswith(b"["):
        raise ValueError("expected a JSON object matching spec.schema.json")
    ok, issues = _native.process_json(data, False, editing=editing, draft=draft)
    if not ok:
        sys.stdout.buffer.writelines((issues, b"\n"))
    return ok
