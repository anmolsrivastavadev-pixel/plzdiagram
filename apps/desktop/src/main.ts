import { invoke } from "@tauri-apps/api/core";
import type { ResolvedLayout } from "./generated/layout";
import { createViewer } from "./viewer";

interface Issue {
  code: string;
  path: string;
  message: string;
  hint: string;
}

type View = { name: string } & ({ svg: string; layout: ResolvedLayout } | { issues: Issue[] });

const byId = (id: string) => document.getElementById(id) as HTMLElement;
const viewer = createViewer(byId("stage"), select, (percent) => {
  byId("percent").textContent = `${percent}%`;
});
let layout: ResolvedLayout | undefined;
let busy = false;

function element(tag: string, className: string, ...children: (Node | string)[]): HTMLElement {
  const node = document.createElement(tag);
  node.className = className;
  node.append(...children);
  return node;
}

function say(message: string, failed = false): void {
  byId("status").textContent = message;
  document.body.classList.toggle("failed", failed);
}

function show(view: View): void {
  layout = "layout" in view ? view.layout : undefined;
  byId("name").textContent = byId("name").title = view.name;
  byId("welcome").hidden = true;
  byId("problems").hidden = !!layout;
  for (const id of ["stage", "inspector", "zoom"]) byId(id).hidden = !layout;
  for (const format of document.querySelectorAll<HTMLButtonElement>("header .segments button")) {
    format.disabled = !layout;
  }
  document.querySelector<HTMLElement>("header [data-action=reload]")!.hidden = false;
  if ("svg" in view) {
    viewer.show(view.svg);
    listParts(view.layout);
  } else {
    byId("stage").replaceChildren();
    listIssues(view);
  }
  select(null);
}

function listIssues({ name, issues }: { name: string; issues: Issue[] }): void {
  const count = issues.length === 1 ? "1 problem" : `${issues.length} problems`;
  byId("summary").textContent = `${count} in ${name}`;
  byId("issues").replaceChildren(
    ...issues.map(({ code, path, message, hint }) => {
      const where = element("p", "where", element("code", "", code));
      if (path) where.prepend(element("code", "path", path));
      return element("li", "", element("h3", "", message), element("p", "", hint), where);
    }),
  );
  byId("problems").scrollTop = 0;
}

function listParts({ spec }: ResolvedLayout): void {
  byId("count").textContent = String(spec.nodes.length);
  byId("parts").replaceChildren(
    ...spec.nodes.map(({ id, type }) => {
      const button = element("button", "", element("code", "", id), element("span", "", type));
      button.dataset.part = id;
      button.addEventListener("click", () => select(id));
      return element("li", "", button);
    }),
  );
  byId("parts").scrollTop = 0;
}

function select(id: string | null): void {
  viewer.select(id);
  describe(id);
  // The details change the height left for the list, so scroll it last.
  for (const button of byId("parts").querySelectorAll<HTMLElement>("button")) {
    const current = button.dataset.part === id;
    button.setAttribute("aria-pressed", String(current));
    if (current) button.scrollIntoView({ block: "nearest" });
  }
}

function describe(id: string | null): void {
  const node = layout?.spec.nodes.find((node) => node.id === id);
  if (!layout || !node) {
    byId("details").replaceChildren(element("p", "", "Select a part to see its details."));
    return;
  }
  const pins = Object.keys(layout.geometry.scene.nodes[node.id]?.ports ?? {});
  const list = element("dl", "");
  const row = (name: string | Node, value: string) =>
    list.append(element("div", "", element("dt", "", name), element("dd", "", value)));
  row("Type", node.type);
  if (node.label) row("Label", node.label);
  row("Pins", pins.join(", ") || "None");
  const props = Object.entries(node.props ?? {});
  for (const [key, value] of props) {
    const text = Array.isArray(value) ? value.join(", ") : String(value);
    row(element("code", "", key), text);
  }
  if (!props.length) row("Properties", "None supplied");
  byId("details").replaceChildren(element("h2", "", element("code", "", node.id)), list);
  byId("details").scrollTop = 0;
}

async function load(command: "open" | "reload"): Promise<void> {
  const view = await invoke<View | null>(command);
  if (view) show(view);
}

async function save(format: string): Promise<void> {
  const path = await invoke<string | null>("export", { format });
  if (path) say(`Saved ${path}`);
}

function run(action: string): void {
  if (action === "fit") return viewer.fit();
  if (action === "zoom-in") return viewer.zoomBy(1.25);
  if (action === "zoom-out") return viewer.zoomBy(1 / 1.25);
  if (busy) return;
  busy = true;
  say("");
  document.body.classList.add("busy");
  (action === "open" || action === "reload" ? load(action) : save(action))
    .catch((error: unknown) => say(String(error), true))
    .finally(() => {
      busy = false;
      document.body.classList.remove("busy");
    });
}

document.addEventListener("click", (event) => {
  const button = (event.target as Element).closest<HTMLElement>("[data-action]");
  if (button?.dataset.action) run(button.dataset.action);
});

document.addEventListener("keydown", (event) => {
  if (event.altKey) return;
  const key = event.key.toLowerCase();
  if (key === "o" && (event.ctrlKey || event.metaKey)) run("open");
  else if (!layout) return;
  else if (key === "escape") select(null);
  else if (key === "+" || key === "=") run("zoom-in");
  else if (key === "-") run("zoom-out");
  else if (key === "0") run("fit");
  else if (event.target !== byId("stage")) return;
  else if (key === "arrowleft") viewer.panBy(48, 0);
  else if (key === "arrowright") viewer.panBy(-48, 0);
  else if (key === "arrowup") viewer.panBy(0, 48);
  else if (key === "arrowdown") viewer.panBy(0, -48);
  else return;
  event.preventDefault();
});

// Rust remembers the file if the webview itself is reloaded.
run("reload");
