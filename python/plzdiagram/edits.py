"""Edits to a diagram spec, shared by the commands and the library."""

import json


def register(commands):
    add = commands.add_parser("add", help="add a node")
    add.add_argument("id")
    add.add_argument("type")
    add.add_argument("--label")
    add.add_argument("--props", help="JSON object of component properties")
    connect = commands.add_parser("connect", help="add an edge between IDs or ID.port")
    connect.add_argument("start", metavar="FROM")
    connect.add_argument("end", metavar="TO")
    connect.add_argument("--label")
    edit = commands.add_parser("edit", help="change a node's properties or label")
    edit.add_argument("id")
    edit.add_argument(
        "--props", help="JSON object to merge; a null value removes that property"
    )
    edit.add_argument("--label")
    remove = commands.add_parser("remove", help="delete a node and its edges")
    remove.add_argument("id")
    rename = commands.add_parser("rename", help="change a node ID and its references")
    rename.add_argument("id")
    rename.add_argument("new_id", metavar="NEW_ID")
    disconnect = commands.add_parser("disconnect", help="delete an edge")
    disconnect.add_argument("start", metavar="FROM")
    disconnect.add_argument("end", metavar="TO")
    disconnect.add_argument(
        "--label", help='pick between parallel edges ("" for the unlabeled one)'
    )


def apply(spec, args):
    """Run a command on spec in place. After a ValueError, discard it."""
    match args.command:
        case "add":
            props = ... if args.props is None else json.loads(args.props)
            add(spec, args.id, args.type, label=args.label, props=props)
        case "connect":
            connect(spec, args.start, args.end, label=args.label)
        case "edit":
            _find(spec, args.id)
            if args.props is None and args.label is None:
                raise ValueError(
                    "nothing to edit. Pass --props JSON, --label TEXT or both."
                )
            props = None if args.props is None else json.loads(args.props)
            if args.props is not None and not isinstance(props, dict):
                raise ValueError(
                    '--props needs a JSON object such as {"name":"value"}.'
                )
            edit(spec, args.id, label=args.label, props=props)
        case "remove":
            remove(spec, args.id)
        case "rename":
            rename(spec, args.id, args.new_id)
        case "disconnect":
            disconnect(spec, args.start, args.end, label=args.label)


# The library and the commands share these. Each changes spec in place and may
# leave it half edited after a ValueError.


def add(spec, node_id, kind, *, label=None, props=...):
    """Any props given are stored as they are, even null, for Rust to check."""
    node = {"id": node_id, "type": kind}
    if props is not ...:
        node["props"] = props
    if label is not None:
        node["label"] = label
    spec["nodes"].append(node)


def connect(spec, start, end, *, label=None):
    edge = {"from": start, "to": end}
    if label is not None:
        edge["label"] = label
    spec.setdefault("edges", []).append(edge)


def edit(spec, node_id, *, label=None, props=None):
    node = _find(spec, node_id)
    if props is not None:
        current = node.setdefault("props", {})
        for name, value in props.items():
            if value is not None:
                current[name] = value
            elif name in current:
                del current[name]
            else:
                names = ", ".join(current) or "none"
                raise ValueError(
                    f"{node_id!r} has no property {name!r} to remove. "
                    f"Current properties: {names}."
                )
    if label is not None:
        node["label"] = label


def remove(spec, node_id):
    spec["nodes"].remove(_find(spec, node_id))
    spec["edges"] = [
        edge
        for edge in spec.get("edges", [])
        if node_id not in (_owner(edge["from"]), _owner(edge["to"]))
    ]


def rename(spec, old, new):
    node = _find(spec, old)
    if not new.strip() or "." in new:
        raise ValueError("choose a nonempty node ID without '.', which separates ports")
    if new != old and any(other["id"] == new for other in spec["nodes"]):
        raise ValueError(f"node {new!r} already exists. Choose an unused ID.")
    node["id"] = new
    for edge in spec.get("edges", []):
        for side in ("from", "to"):
            if _owner(edge[side]) == old:
                edge[side] = new + edge[side][len(old) :]
    if spec["domain"] == "electrical":
        # Voltmeters also name the parts they measure.
        for other in spec["nodes"]:
            across = other.get("props", {}).get("across")
            if isinstance(across, list):
                other["props"]["across"] = [new if i == old else i for i in across]


def disconnect(spec, start, end, *, label=None, option="--label "):
    edges = spec.get("edges", [])
    matches = [e for e in edges if (e["from"], e["to"]) == (start, end)]
    if label is not None:
        matches = [e for e in matches if (e.get("label") or "") == label]
    if not matches:
        nodes = {_owner(start), _owner(end)}
        nearby = [e for e in edges if {_owner(e["from"]), _owner(e["to"])} == nodes]
        raise ValueError(
            f"no matching edge from {start!r} to {end!r}. "
            f"Edges between these nodes: {_describe(nearby, option)}."
        )
    if len({e.get("label") or "" for e in matches}) > 1:
        raise ValueError(
            f"several edges match. Pass {option.strip()} to pick one: {_describe(matches, option)}."
        )
    spec["edges"] = [edge for edge in edges if edge not in matches]


def _find(spec, node_id):
    for node in spec["nodes"]:
        if node["id"] == node_id:
            return node
    ids = ", ".join(node["id"] for node in spec["nodes"]) or "none"
    raise ValueError(f"unknown node {node_id!r}. Existing nodes: {ids}.")


def _owner(endpoint):
    return endpoint.partition(".")[0]


def _describe(edges, option):
    found = []
    for edge in edges:
        label = json.dumps(edge.get("label") or "", ensure_ascii=False)
        found.append(f"{edge['from']} {edge['to']} {option}{label}")
    return "; ".join(found) or "none"
