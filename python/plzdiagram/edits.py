"""Mutate a diagram before the workspace validates and saves the edit."""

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
    """Change spec in place. After a ValueError, discard it."""
    COMMANDS[args.command](spec, args)


def _add(spec, args):
    node = {"id": args.id, "type": args.type}
    if args.props is not None:
        node["props"] = json.loads(args.props)
    if args.label is not None:
        node["label"] = args.label
    spec["nodes"].append(node)


def _connect(spec, args):
    edge = {"from": args.start, "to": args.end}
    if args.label is not None:
        edge["label"] = args.label
    spec.setdefault("edges", []).append(edge)


def _edit(spec, args):
    node = _find(spec, args.id)
    if args.props is None and args.label is None:
        raise ValueError("nothing to edit. Pass --props JSON, --label TEXT or both.")
    if args.props is not None:
        changes = json.loads(args.props)
        if not isinstance(changes, dict):
            raise ValueError('--props needs a JSON object such as {"name":"value"}.')
        props = node.setdefault("props", {})
        for name, value in changes.items():
            if value is not None:
                props[name] = value
            elif name in props:
                del props[name]
            else:
                current = ", ".join(props) or "none"
                raise ValueError(
                    f"{args.id!r} has no property {name!r} to remove. "
                    f"Current properties: {current}."
                )
    if args.label is not None:
        node["label"] = args.label


def _remove(spec, args):
    spec["nodes"].remove(_find(spec, args.id))
    spec["edges"] = [
        edge
        for edge in spec.get("edges", [])
        if args.id not in (_owner(edge["from"]), _owner(edge["to"]))
    ]


def _rename(spec, args):
    old, new = args.id, args.new_id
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


def _disconnect(spec, args):
    edges = spec.get("edges", [])
    matches = [e for e in edges if (e["from"], e["to"]) == (args.start, args.end)]
    if args.label is not None:
        matches = [e for e in matches if (e.get("label") or "") == args.label]
    if not matches:
        nodes = {_owner(args.start), _owner(args.end)}
        nearby = [e for e in edges if {_owner(e["from"]), _owner(e["to"])} == nodes]
        raise ValueError(
            f"no matching edge from {args.start!r} to {args.end!r}. "
            f"Edges between these nodes: {_describe(nearby)}."
        )
    if len({e.get("label") or "" for e in matches}) > 1:
        raise ValueError(
            f"several edges match. Pass --label to pick one: {_describe(matches)}."
        )
    spec["edges"] = [edge for edge in edges if edge not in matches]


COMMANDS = {
    "add": _add,
    "connect": _connect,
    "edit": _edit,
    "remove": _remove,
    "rename": _rename,
    "disconnect": _disconnect,
}


def _find(spec, node_id):
    for node in spec["nodes"]:
        if node["id"] == node_id:
            return node
    ids = ", ".join(node["id"] for node in spec["nodes"]) or "none"
    raise ValueError(f"unknown node {node_id!r}. Existing nodes: {ids}.")


def _owner(endpoint):
    return endpoint.partition(".")[0]


def _describe(edges):
    found = []
    for edge in edges:
        label = json.dumps(edge.get("label") or "", ensure_ascii=False)
        found.append(f"{edge['from']} {edge['to']} --label {label}")
    return "; ".join(found) or "none"
