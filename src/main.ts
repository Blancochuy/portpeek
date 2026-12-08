import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { openUrl } from "@tauri-apps/plugin-opener";
import * as si from "simple-icons";

interface Service {
  port: number; pid: number; address: string; processName: string; cmd: string[];
  cwd: string | null; project: string | null;
  framework: { id: string; name: string; language: string } | null;
}

// Brand marks from simple-icons (CC0); only these are bundled.
const ICONS: Record<string, { path: string }> = {
  nextjs: si.siNextdotjs, nuxt: si.siNuxt, astro: si.siAstro, sveltekit: si.siSvelte, remix: si.siRemix,
  angular: si.siAngular, react: si.siReact, vite: si.siVite, nestjs: si.siNestjs, express: si.siExpress,
  node: si.siNodedotjs, bun: si.siBun, deno: si.siDeno, laravel: si.siLaravel, php: si.siPhp,
  django: si.siDjango, flask: si.siFlask, fastapi: si.siFastapi, python: si.siPython, rails: si.siRubyonrails,
  ruby: si.siRuby, rust: si.siRust, go: si.siGo, dotnet: si.siDotnet, spring: si.siSpringboot,
  java: si.siOpenjdk, postgres: si.siPostgresql, mysql: si.siMysql, redis: si.siRedis, mongodb: si.siMongodb,
  docker: si.siDocker,
};
// Tuned to read on both themes; black brand marks follow the text color instead.
const FG = "var(--fg)";
const COLORS: Record<string, string> = {
  nextjs: FG, nuxt: "#00c58e", astro: "#bc52ee", sveltekit: "#ff3e00", remix: FG,
  angular: "#dd0031", react: "#149eca", vite: "#8b5cf6", nestjs: "#e0234e", express: FG,
  node: "#5fa04e", bun: "#d6a56a", deno: FG, laravel: "#ff2d20", php: "#777bb4",
  django: "#0c9b6b", flask: "#3babc3", fastapi: "#009688", python: "#3b7bbf", rails: "#d30001",
  ruby: "#cc342d", rust: "#d2691e", go: "#00add8", dotnet: "#7b3fe4", spring: "#6db33f",
  java: "#e76f00", postgres: "#5b82f0", mysql: "#00758f", redis: "#ff4438", mongodb: "#47a248",
  docker: "#2496ed",
};
const svg = (d: string, attrs = 'viewBox="0 0 24 24" fill="currentColor"') => `<svg ${attrs} aria-hidden="true"><path d="${d}"/></svg>`;
const STROKE = 'viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"';
const GLYPH = {
  open: svg("M7 17 17 7M8 7h9v9", STROKE),
  copy: svg("M9 9h11v11H9zM5 15H4V4h11v1", STROKE),
  check: svg("m5 12 5 5 9-10", STROKE),
  stop: svg("M7 7h10v10H7z", 'viewBox="0 0 24 24" fill="currentColor"'),
  app: svg("M4 5h16v14H4zM8 10l2 2-2 2M12 14h4", STROKE),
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
let copied = ""; // key of the row that just copied its URL
const errors = new Map<string, string>();
const gone = new Set<string>();
const mockStopped = new Set<string>(); // browser preview only: stopped mock rows stay gone
const key = (s: Service) => `${s.pid}:${s.port}`;
// "dev only" hides desktop apps (no detected framework/runtime); local databases count as dev.
const visible = () => services.filter((s) => !dev.checked || s.framework);

function esc(t: string) { return t.replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]!); }

function row(s: Service, i: number): string {
  const k = key(s), f = s.framework;
  const icon = f && ICONS[f.id];
  const logo = `<div class="logo" style="--c:${f ? COLORS[f.id] ?? FG : "var(--dim)"}" title="${esc(f ? `${f.name} · ${f.language}` : s.processName)}">${icon ? svg(icon.path) : GLYPH.app}</div>`;
  const sub = errors.has(k)
    ? `<div class="sub err" role="alert">${esc(errors.get(k)!)}</div>`
    : `<div class="sub" title="${esc(s.cwd ?? s.cmd.join(" "))}">${esc(f?.name ?? s.address)}</div>`;
  const c = confirming === k, stopping = gone.has(k);
  return `<li role="option" data-k="${k}" data-i="${i}" aria-selected="${i === sel}" class="${i === sel ? "sel" : ""} ${stopping ? "gone" : ""}">
    ${logo}
    <div class="main"><div class="proj">${esc(s.project ?? s.processName)}</div>${sub}</div>
    <div class="port">${s.port}<small>pid ${s.pid}</small></div>
    <div class="actions ${c ? "confirming" : ""}">
      <button data-a="open" title="Open in browser" aria-label="Open localhost:${s.port} in browser">${GLYPH.open}</button>
      <button data-a="copy" title="Copy URL" aria-label="Copy URL for port ${s.port}">${copied === k ? GLYPH.check : GLYPH.copy}</button>
      <button data-a="stop" title="Stop" class="stop ${c ? "confirm" : ""}" aria-label="${c ? "Confirm stop" : "Stop"} process ${s.pid}">${c ? "Stop?" : stopping ? "…" : GLYPH.stop}</button>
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
  else if (a === "copy") {
    await navigator.clipboard.writeText(url(s)).catch(() => {});
    copied = k;
    setTimeout(() => { if (copied === k) { copied = ""; render(); } }, 1200);
  }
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
