import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { openUrl } from "@tauri-apps/plugin-opener";

interface Service {
  port: number; pid: number; address: string; processName: string; cmd: string[];
  cwd: string | null; project: string | null;
  framework: { id: string; name: string; language: string } | null;
}

const COLORS: Record<string, string> = {
  nextjs: "#8e8e93", nuxt: "#00c58e", astro: "#ff5d01", sveltekit: "#ff3e00", remix: "#6366f1",
  angular: "#dd0031", react: "#149eca", vite: "#8b5cf6", nestjs: "#e0234e", express: "#7c8798",
  node: "#5fa04e", bun: "#d6a56a", deno: "#2bb673", laravel: "#ff2d20", php: "#777bb4",
  django: "#0c9b6b", flask: "#7c8798", fastapi: "#009688", python: "#3b7bbf", rails: "#cc0000",
  ruby: "#cc342d", rust: "#d2691e", go: "#00add8", dotnet: "#7b3fe4", spring: "#6db33f",
  java: "#e76f00", postgres: "#336791", mysql: "#00758f", redis: "#dc382d", mongodb: "#47a248",
  docker: "#2496ed",
};

const tauri = "__TAURI_INTERNALS__" in window;
const fw = (id: string, name: string, language: string) => ({ id, name, language });
const mk = (port: number, pid: number, processName: string, project: string | null, framework: Service["framework"]): Service =>
  ({ port, pid, address: "127.0.0.1", processName, cmd: [processName], cwd: project && `C:/dev/${project}`, project, framework });
const MOCK: Service[] = [
  mk(3000, 4101, "node", "storefront", fw("nextjs", "Next.js", "TypeScript")),
  mk(5173, 4102, "node", "dashboard-ui", fw("vite", "Vite", "TypeScript")),
  mk(5432, 812, "postgres", null, fw("postgres", "PostgreSQL", "Database")),
  mk(6379, 813, "redis-server", null, fw("redis", "Redis", "Database")),
  mk(8000, 4210, "php", "billing-api", fw("laravel", "Laravel", "PHP")),
  mk(8001, 4211, "python", "ml-service", fw("fastapi", "FastAPI", "Python")),
  mk(9229, 4399, "mystery-daemon", null, null),
];

const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;
const list = $("list"), empty = $("empty"), count = $("count"), dev = $<HTMLInputElement>("dev");
let services: Service[] = [];
let sel = 0;
let confirming = ""; // key of the row whose Stop awaits confirmation
const errors = new Map<string, string>();
const gone = new Set<string>();
const mockStopped = new Set<string>(); // browser preview only: stopped mock rows stay gone
const key = (s: Service) => `${s.pid}:${s.port}`;
// "dev only" hides desktop apps (no detected framework/runtime); local databases count as dev.
const visible = () => services.filter((s) => !dev.checked || s.framework);

function esc(t: string) { return t.replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]!); }

function row(s: Service, i: number): string {
  const k = key(s), f = s.framework;
  const badge = f
    ? `<span class="badge" style="--c:${COLORS[f.id] ?? "#8e8e93"}">${esc(f.name)}</span>`
    : `<span class="badge" style="--c:#8e8e93">${esc(s.processName)}</span>`;
  const sub = errors.has(k)
    ? `<div class="sub err" role="alert">${esc(errors.get(k)!)}</div>`
    : `<div class="sub" title="${esc(s.cwd ?? s.cmd.join(" "))}">${esc([f?.language, s.processName, `pid ${s.pid}`].filter(Boolean).join(" · "))}</div>`;
  const c = confirming === k;
  return `<li role="option" data-k="${k}" data-i="${i}" aria-selected="${i === sel}" class="${i === sel ? "sel" : ""} ${gone.has(k) ? "gone" : ""}">
    <div class="port">${s.port}</div>
    <div class="main"><div class="top"><span class="proj">${esc(s.project ?? s.processName)}</span>${badge}</div>${sub}</div>
    <div class="actions">
      <button data-a="open" aria-label="Open localhost:${s.port} in browser">Open</button>
      <button data-a="copy" aria-label="Copy URL for port ${s.port}">Copy URL</button>
      <button data-a="stop" class="stop ${c ? "confirm" : ""}" aria-label="${c ? "Confirm stop" : "Stop"} process ${s.pid}">${c ? "Sure?" : gone.has(k) ? "Stopping…" : "Stop"}</button>
    </div></li>`;
}

let last = "";
function render() {
  const v = visible();
  sel = Math.min(sel, Math.max(v.length - 1, 0));
  count.textContent = `${v.length} listening`;
  empty.hidden = v.length > 0;
  const html = v.map(row).join("");
  if (html !== last) { last = html; list.innerHTML = html; } // skip identical renders: no flicker
}

async function load() {
  if (document.hidden) return;
  try { services = tauri ? await invoke<Service[]>("list_services") : MOCK.filter((m) => !mockStopped.has(key(m))); } catch { return; }
  for (const k of [...gone, ...errors.keys()]) if (!services.some((s) => key(s) === k)) { gone.delete(k); errors.delete(k); }
  render();
}

const url = (s: Service) => `http://localhost:${s.port}`;
async function act(s: Service, a: string) {
  const k = key(s);
  if (a !== "stop") confirming = "";
  if (a === "open") await openUrl(url(s)).catch(() => {});
  else if (a === "copy") await navigator.clipboard.writeText(url(s)).catch(() => {});
  else if (confirming !== k) { confirming = k; errors.delete(k); }
  else {
    confirming = ""; gone.add(k); render();
    try {
      if (tauri) await invoke("kill_service", { pid: s.pid }); else mockStopped.add(k);
      services = services.filter((x) => key(x) !== k);
    } catch (e) { gone.delete(k); errors.set(k, String(e)); }
  }
  render();
}

list.addEventListener("click", (e) => {
  const li = (e.target as HTMLElement).closest<HTMLElement>("li");
  const b = (e.target as HTMLElement).closest<HTMLElement>("button");
  if (!li) return;
  sel = +li.dataset.i!;
  const s = visible()[sel];
  if (b && s) act(s, b.dataset.a!); else render();
});
list.addEventListener("dblclick", () => { const s = visible()[sel]; if (s) act(s, "open"); });

document.addEventListener("keydown", (e) => {
  const n = visible().length;
  if (e.key === "Escape") { if (tauri) getCurrentWindow().destroy(); }
  else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
    e.preventDefault(); confirming = "";
    sel = n ? (sel + (e.key === "ArrowDown" ? 1 : n - 1)) % n : 0;
    render(); list.querySelector(".sel")?.scrollIntoView({ block: "nearest" });
  } else if (e.key === "Enter" && !(e.target as HTMLElement).closest("button, input")) {
    const s = visible()[sel]; if (s) act(s, "open");
  }
});

dev.addEventListener("change", render);
$("refresh").addEventListener("click", (e) => {
  const b = e.currentTarget as HTMLElement;
  b.classList.remove("spin"); void b.offsetWidth; b.classList.add("spin");
  load();
});
document.addEventListener("visibilitychange", load);
setInterval(load, 3000);
load();
