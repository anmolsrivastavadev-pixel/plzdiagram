"""MCP server: lets AI apps call plzdiagram as a tool.

Keep this thin. All real work happens in the library.
Planned tools:
  - validate_diagram(spec) -> list of issues
  - render_diagram(spec, fmt) -> image
  - list_parts(domain) -> catalog
"""


def main() -> None:
    # TODO: build with the official `mcp` Python SDK (pip install "plzdiagram[mcp]").
    raise NotImplementedError("MCP server coming soon")


if __name__ == "__main__":
    main()
