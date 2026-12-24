import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { getVersion } from "@tauri-apps/api/app";
import { openUrl } from "@tauri-apps/plugin-opener";
import * as si from "simple-icons";

interface Service {
  port: number; pid: number; address: string; processName: string; cmd: string[];
  cwd: string | null; project: string | null; branch: string | null;
  framework: { id: string; name: string; language: string } | null;
  container: { name: string; image: string; project: string | null } | null;
}
interface Probe { status: number | null; title: string | null }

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
  editor: svg("m8 8-5 4 5 4M16 8l5 4-5 4M14 5l-4 14", STROKE),
  terminal: svg("M4 5h16v14H4zM8 10l2 2-2 2M12 14h4", STROKE),
  folder: svg("M3 6h6l2 2h10v11H3z", STROKE),
  branch: svg("M6 4v16M18 4v4a4 4 0 0 1-4 4H6", STROKE),
  restart: svg("M20 12a8 8 0 1 1-2.5-5.8M20 4v5h-5", STROKE),
};

const tauri = "__TAURI_INTERNALS__" in window;
// The macOS popup is a transparent window over the system's menu material (see lib.rs).
if (tauri && navigator.userAgent.includes("Mac")) document.documentElement.classList.add("vibrant");
const fw = (id: string, name: string, language: string) => ({ id, name, language });
const MOCK_BRANCH: Record<string, string> = { shop: "feat/checkout", "ml-service": "agent/embeddings" };
const mk = (port: number, pid: number, processName: string, project: string | null, framework: Service["framework"], address = "127.0.0.1"): Service =>
  ({ port, pid, address, processName, cmd: [processName], cwd: project && `C:/dev/${project}`, project, branch: project && (MOCK_BRANCH[project] ?? "main"), framework, container: null });
const MOCK: Service[] = [
  mk(3000, 4101, "node", "storefront", fw("nextjs", "Next.js", "TypeScript")),
  mk(3001, 4120, "node", "shop", fw("nextjs", "Next.js", "TypeScript")),
  { ...mk(5433, 4130, "docker-proxy", "shop", fw("docker", "Docker", "Container")), cwd: null, branch: null,
    container: { name: "shop-db-1", image: "postgres:16", project: "shop" } },
  mk(5173, 4102, "node", "dashboard-ui", fw("vite", "Vite", "TypeScript"), "0.0.0.0"),
  mk(5432, 812, "postgres", null, fw("postgres", "PostgreSQL", "Database")),
  mk(6379, 813, "redis-server", null, fw("redis", "Redis", "Database")),
  mk(8000, 4210, "php", "billing-api", fw("laravel", "Laravel", "PHP")),
  mk(8001, 4211, "python", "ml-service", fw("fastapi", "FastAPI", "Python")),
  mk(9229, 4399, "mystery-daemon", null, null),
];
const MOCK_PROBE: Record<number, Probe> = {
  3000: { status: 200, title: "Storefront – Home" }, 3001: { status: 200, title: "Shop admin" },
  5173: { status: 200, title: "Dashboard" }, 8000: { status: 404, title: "Not Found" },
  8001: { status: 301, title: null }, 5433: { status: null, title: null },
};
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

const INFRA = new Set(["postgres", "mysql", "redis", "mongodb"]);
const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;
const list = $("list"), empty = $("empty"), count = $("count");
const showApps = $<HTMLInputElement>("showApps"), health = $<HTMLInputElement>("health"), login = $<HTMLInputElement>("login");
// Settings live in localStorage: the popup's webview is destroyed on close, its storage is not.
for (const el of [showApps, health]) {
  const v = localStorage.getItem(el.id);
  if (v != null) el.checked = v === "1";
  el.addEventListener("change", () => { localStorage.setItem(el.id, el.checked ? "1" : "0"); render(); if (el === health) probeAll(false); });
}
let services: Service[] = [];
let flat: Service[] = []; // visible rows in display order; data-i indexes into this
let sel = 0;
let confirming = ""; // key of the row (or "g:<group>") whose Stop awaits confirmation
let copied = ""; // key of the row that just copied its URL
const errors = new Map<string, string>(); // by row key or "g:<group>"
const gone = new Set<string>();
const restarting = new Set<string>();
const mockStopped = new Set<string>(); // browser preview only: stopped mock rows stay gone
const probes = new Map<string, Probe>();
const probing = new Set<string>();
const key = (s: Service) => `${s.pid}:${s.port}`;
// Desktop apps = no detected framework/runtime; local databases and Docker count as dev.
const visible = () => services.filter((s) => showApps.checked || s.framework);
const isLoop = (a: string) => /^127\./.test(a) || a === "::1" || a === "[::1]" || a === "localhost";
const canRestart = (s: Service) => !!s.framework && !INFRA.has(s.framework.id) && s.framework.id !== "docker" && !!s.cwd;

function esc(t: string) { return t.replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]!); }

function row(s: Service, i: number): string {
  const k = key(s), f = s.framework, ct = s.container, pr = health.checked ? probes.get(k) : undefined;
  const icon = f && ICONS[f.id];
  const logo = `<div class="logo" style="--c:${f ? COLORS[f.id] ?? FG : "var(--dim)"}" title="${esc(f ? `${f.name} · ${f.language}` : s.processName)}">${icon ? svg(icon.path) : GLYPH.app}</div>`;
  // Inside a project group the header already names the project, so the row names the framework instead.
  const inProject = !!s.project && !ct && !!f;
  const name = ct?.name ?? (inProject ? f!.name : s.processName);
  const base = ct ? ct.image : inProject ? s.processName : f?.name ?? s.address;
  const sub = errors.has(k)
    ? `<div class="sub err" role="alert">${esc(errors.get(k)!)}</div>`
    : pr?.title
      ? `<div class="sub" title="${esc(pr.title)}">${esc(inProject ? pr.title : `${base} · ${pr.title}`)}</div>`
      : `<div class="sub" title="${esc(s.cwd ?? s.cmd.join(" "))}">${esc(base)}</div>`;
  const lan = isLoop(s.address) ? "" :
    ` <span class="lan" title="Reachable from other devices on your network (bound to ${esc(s.address)})" aria-label="Reachable from other devices on your network (bound to ${esc(s.address)})">LAN</span>`;
  const dot = pr?.status == null ? "" : `<span class="dot ${pr.status < 400 ? "ok" : "warn"}" title="HTTP ${pr.status}" aria-label="HTTP ${pr.status}"></span>`;
  const c = confirming === k, stopping = gone.has(k), rs = restarting.has(k);
  const restart = canRestart(s)
    ? `<button data-a="restart" title="Restart" aria-label="Restart process ${s.pid}" ${rs ? "disabled" : ""}>${rs ? "…" : GLYPH.restart}</button>` : "";
  return `<li role="option" data-k="${k}" data-i="${i}" aria-selected="${i === sel}" class="${i === sel ? "sel" : ""} ${stopping ? "gone" : ""}">
    ${logo}
    <div class="main"><div class="proj"><span>${esc(name)}</span>${lan}</div>${sub}</div>
    <div class="port"><span class="pn">${dot}${s.port}</span><small>pid ${s.pid}</small></div>
    <div class="actions ${c ? "confirming" : ""}">
      <button data-a="open" title="Open in browser" aria-label="Open localhost:${s.port} in browser">${GLYPH.open}</button>
      <button data-a="copy" title="Copy URL" aria-label="Copy URL for port ${s.port}">${copied === k ? GLYPH.check : GLYPH.copy}</button>
      ${restart}
      <button data-a="stop" title="Stop" class="stop ${c ? "confirm" : ""}" aria-label="${c ? "Confirm stop" : "Stop"} process ${s.pid}">${c ? "Stop?" : stopping ? "…" : GLYPH.stop}</button>
    </div></li>`;
}

const OTHER = "";
function header(g: string, rows: Service[]): string {
  const gk = `g:${g}`, c = confirming === gk;
  // Container cwd belongs to Docker, so only non-container services can anchor project actions.
  const anchor = g === OTHER ? undefined : rows.find((s) => s.cwd && !s.container);
  const act = (a: string, label: string) => `<button data-g="${esc(g)}" data-a="${a}" title="${label}" aria-label="${label} for ${esc(g)}">${GLYPH[a as "editor"]}</button>`;
  const tools = anchor ? act("editor", "Open in editor") + act("terminal", "Open terminal") + act("folder", "Show folder") : "";
  const title = g === OTHER ? "Other" : g;
  // Usually one; same-named folders of different worktrees share a group, so list each branch.
  const branches = [...new Set(rows.flatMap((s) => s.branch ?? []))].join(", ");
  return `<li class="grp" role="presentation"><div class="gh">
    <span class="gname" title="${esc(anchor?.cwd ?? title)}">${esc(title)}</span>${rows.length > 1 ? `<span class="gcount">${rows.length}</span>` : ""}${branches ? `<span class="gbranch" title="Git branch: ${esc(branches)}">${GLYPH.branch}<span>${esc(branches)}</span></span>` : ""}
    <div class="gact ${c ? "confirming" : ""}">${tools}<button data-g="${esc(g)}" data-a="stopall" class="stop ${c ? "confirm" : ""}" title="Stop all" aria-label="${c ? "Confirm stop all" : "Stop all"} in ${esc(title)}">${c ? "Stop all?" : GLYPH.stop}</button></div>
    </div>${errors.has(gk) ? `<div class="sub err" role="alert">${esc(errors.get(gk)!)}</div>` : ""}</li>`;
}

function groups(v: Service[]): [string, Service[]][] {
  const m = new Map<string, Service[]>();
  for (const s of [...v].sort((a, b) => a.port - b.port)) {
    const g = s.project ?? OTHER;
    (m.get(g) ?? m.set(g, []).get(g)!).push(s);
  }
  // Map keeps insertion order = ascending lowest port; "Other" always last.
  return [...m].sort(([a], [b]) => (a === OTHER ? 1 : 0) - (b === OTHER ? 1 : 0));
}

let last = "", loaded = false;
function render() {
  const v = visible(), gs = groups(v);
  flat = gs.flatMap(([, r]) => r);
  sel = Math.min(sel, Math.max(flat.length - 1, 0));
  count.textContent = settingsOpen() ? "Settings" : loaded ? `${v.length} listening` : "";
  if (!loaded) return; // keep the skeleton rows until the first scan lands
  empty.hidden = v.length > 0;
  let i = 0;
  const html = gs.map(([g, r]) => header(g, r) + r.map((s) => row(s, i++)).join("")).join("");
  if (html !== last) { last = html; list.innerHTML = html; list.removeAttribute("aria-busy"); } // skip identical renders: no flicker
}

async function load() {
  if (document.hidden) return;
  try { services = tauri ? await invoke<Service[]>("list_services") : MOCK.filter((m) => !mockStopped.has(key(m))); } catch { return; }
  loaded = true;
  const keys = new Set(services.map(key));
  for (const k of [...gone, ...restarting, ...errors.keys(), ...probes.keys()])
    if (!k.startsWith("g:") && !keys.has(k)) { gone.delete(k); restarting.delete(k); errors.delete(k); probes.delete(k); }
  render();
  probeAll(false);
}

// Probes never block rendering: a small pool fills the cache and re-renders as results land.
let probeAt = 0;
async function probeAll(force: boolean) {
  if (document.hidden || !health.checked || (force && Date.now() - probeAt < 9000)) return;
  if (force) probeAt = Date.now();
  const todo = services.filter((s) => !(s.framework && INFRA.has(s.framework.id)) && !probing.has(key(s)) && (force || !probes.has(key(s))));
  const worker = async () => {
    for (let s; (s = todo.shift()); ) {
      const k = key(s); probing.add(k);
      try {
        const r = tauri ? await invoke<Probe>("probe_port", { port: s.port }) : (await sleep(150), MOCK_PROBE[s.port] ?? { status: null, title: null });
        probes.set(k, r);
      } catch { /* keep the previous result */ }
      probing.delete(k); render();
    }
  };
  await Promise.all([worker(), worker(), worker()]);
}

const url = (s: Service) => `http://localhost:${s.port}`;
const kill = async (s: Service) => { if (tauri) await invoke("kill_service", { pid: s.pid }); else mockStopped.add(key(s)); };

async function act(s: Service, a: string) {
  const k = key(s);
  if (a !== "stop") confirming = "";
  if (a === "open") await openUrl(url(s)).catch(() => {});
  else if (a === "copy") {
    await navigator.clipboard.writeText(url(s)).catch(() => {});
    copied = k;
    setTimeout(() => { if (copied === k) { copied = ""; render(); } }, 1200);
  }
  else if (a === "restart") {
    errors.delete(k); restarting.add(k); render();
    try { if (tauri) await invoke("restart_service", { pid: s.pid }); else await sleep(600); restarting.delete(k); await load(); }
    catch (e) { restarting.delete(k); errors.set(k, String(e)); }
  }
  else if (confirming !== k) { confirming = k; errors.delete(k); }
  else {
    confirming = ""; gone.add(k); render();
    try { await kill(s); services = services.filter((x) => key(x) !== k); }
    catch (e) { gone.delete(k); errors.set(k, String(e)); }
  }
  render();
}

async function groupAct(g: string, a: string) {
  const gk = `g:${g}`, rows = flat.filter((s) => (s.project ?? OTHER) === g);
  if (a !== "stopall") confirming = "";
  if (a === "stopall") {
    if (confirming !== gk) { confirming = gk; errors.delete(gk); return render(); }
    confirming = ""; rows.forEach((s) => gone.add(key(s))); render();
    const fails: string[] = [];
    for (const s of rows) {
      try { await kill(s); services = services.filter((x) => key(x) !== key(s)); }
      catch (e) { gone.delete(key(s)); fails.push(`${s.port}: ${e}`); }
    }
    if (fails.length) errors.set(gk, fails.join("; "));
  } else {
    errors.delete(gk);
    const pid = rows.find((s) => s.cwd && !s.container)?.pid;
    try { if (pid != null && tauri) await invoke("open_project", { pid, target: a }); }
    catch (e) { errors.set(gk, String(e)); }
  }
  render();
}

list.addEventListener("click", (e) => {
  const t = e.target as HTMLElement;
  const li = t.closest<HTMLElement>("li");
  const b = t.closest<HTMLElement>("button");
  if (!li) return;
  if (li.classList.contains("grp")) { if (b) groupAct(b.dataset.g!, b.dataset.a!); return; }
  sel = +li.dataset.i!;
  const s = flat[sel];
  if (b && s) act(s, b.dataset.a!); else render();
});
list.addEventListener("dblclick", (e) => {
  if ((e.target as HTMLElement).closest(".grp")) return;
  const s = flat[sel]; if (s) act(s, "open");
});

document.addEventListener("keydown", (e) => {
  const n = flat.length;
  if (e.key === "Escape") { if (settingsOpen()) toggleSettings(); else if (tauri) getCurrentWindow().destroy(); }
  else if (settingsOpen()) return;
  else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
    e.preventDefault(); confirming = "";
    sel = n ? (sel + (e.key === "ArrowDown" ? 1 : n - 1)) % n : 0;
    render(); list.querySelector(".sel")?.scrollIntoView({ block: "nearest" });
  } else if (e.key === "Enter" && !(e.target as HTMLElement).closest("button, input")) {
    const s = flat[sel]; if (s) act(s, "open");
  }
});

const gear = $("gear");
const settingsOpen = () => document.body.classList.contains("settings-open");
function toggleSettings() {
  const open = document.body.classList.toggle("settings-open");
  gear.setAttribute("aria-expanded", String(open));
  render();
  if (open) (showApps as HTMLElement).focus();
}
gear.addEventListener("click", toggleSettings);
$("mod").textContent = navigator.userAgent.includes("Mac") ? "Cmd" : "Ctrl";
$("gh").addEventListener("click", (e) => { e.preventDefault(); openUrl((e.currentTarget as HTMLAnchorElement).href).catch(() => {}); });
if (tauri) {
  getVersion().then((v) => { $("ver").textContent = `v${v}`; });
  invoke<boolean>("autostart").then((on) => { login.checked = on; }).catch(() => { login.disabled = true; });
} else $("ver").textContent = "preview";
const LOGIN_HINT = $("loginHint").textContent!;
login.addEventListener("change", async () => {
  if (!tauri) return;
  // Show the real state afterwards, in case the OS refused the change.
  const hint = $("loginHint");
  try { login.checked = await invoke<boolean>("autostart", { enable: login.checked }); hint.className = ""; hint.textContent = LOGIN_HINT; }
  catch (e) { login.checked = !login.checked; hint.className = "err"; hint.textContent = `Couldn't change this: ${e}`; }
});

$("refresh").addEventListener("click", (e) => {
  const b = e.currentTarget as HTMLElement;
  b.classList.remove("spin"); void b.offsetWidth; b.classList.add("spin");
  load();
});
document.addEventListener("visibilitychange", load);
setInterval(load, 3000);
setInterval(() => probeAll(true), 10000);
load();
