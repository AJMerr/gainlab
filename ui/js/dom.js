// Small DOM helpers: an escaping `html` template tag, icons, number formatting, the toast and
// bottom sheets.

/** Markup that is already safe and must not be escaped again. */
export class Raw {
  constructor(s) { this.s = s; }
  toString() { return this.s; }
}

export const raw = (s) => new Raw(String(s));

const ESCAPES = { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" };
export const esc = (s) => String(s).replace(/[&<>"']/g, (c) => ESCAPES[c]);

function part(v) {
  if (v == null || v === false) return "";
  if (v instanceof Raw) return v.s;
  if (Array.isArray(v)) return v.map(part).join("");
  return esc(v);
}

/** Template tag: interpolated values are escaped unless they are `Raw` (or arrays of it). */
export function html(strings, ...values) {
  let out = strings[0];
  values.forEach((v, i) => { out += part(v) + strings[i + 1]; });
  return new Raw(out);
}

export const lb = (w) => {
  if (w == null || Number.isNaN(w)) return "";
  const r = Math.round(w * 10) / 10;
  return Number.isInteger(r) ? String(r) : r.toFixed(1);
};
export const fmt = (n) => Math.round(n).toLocaleString("en-US");
export const plural = (n, word) => `${n} ${word}${n === 1 ? "" : "s"}`;
export const mmss = (seconds) => {
  const s = Math.max(0, Math.floor(seconds));
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
};

const ICONS = {
  today: '<path d="M3 11l9-7 9 7v9a1 1 0 0 1-1 1h-5v-6h-6v6H4a1 1 0 0 1-1-1z"/>',
  train: '<path d="M6.5 6.5v11M17.5 6.5v11M3.5 9v6M20.5 9v6M6.5 12h11"/>',
  progress: '<path d="M4 4v16h16"/><path d="M7 15l4-5 3 3 5-6"/>',
  plus: '<path d="M12 5v14M5 12h14"/>',
  play: '<path d="M8 5.5v13l10.5-6.5z"/>',
  swap: '<path d="M4 8h14l-3.5-3.5M20 16H6l3.5 3.5"/>',
  check: '<path d="M5 12.5l4.5 4.5L19 7.5"/>',
  left: '<path d="M15 5l-7 7 7 7"/>',
  right: '<path d="M9 5l7 7-7 7"/>',
  up: '<path d="M6 15l6-6 6 6"/>',
  down: '<path d="M6 9l6 6 6-6"/>',
  close: '<path d="M6 6l12 12M18 6L6 18"/>',
  clock: '<circle cx="12" cy="12" r="8"/><path d="M12 8v4l2.5 2"/>',
  flag: '<path d="M5 21V4h12l-2.5 4L17 12H5"/>',
  gear: '<circle cx="12" cy="12" r="3"/><path d="M12 2v3M12 19v3M4.2 4.2l2.1 2.1M17.7 17.7l2.1 2.1M2 12h3M19 12h3M4.2 19.8l2.1-2.1M17.7 6.3l2.1-2.1"/>',
  pin: '<path d="M12 21s-7-6.2-7-11.5a7 7 0 0 1 14 0C19 14.8 12 21 12 21z"/><circle cx="12" cy="9.5" r="2.5"/>',
  search: '<circle cx="11" cy="11" r="6.5"/><path d="M16 16l4.5 4.5"/>',
  trash: '<path d="M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13"/>',
  calendar: '<rect x="4" y="5" width="16" height="15" rx="2"/><path d="M4 10h16M9 3v4M15 3v4"/>',
};

export const icon = (name, cls = "") =>
  raw(`<svg class="ic ${cls}" viewBox="0 0 24 24" aria-hidden="true">${ICONS[name] || ""}</svg>`);

let toastTimer = 0;
export function toast(message) {
  const el = document.getElementById("toast");
  el.textContent = String(message);
  el.classList.add("show");
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => el.classList.remove("show"), 2800);
}

// ---- bottom sheets. Their buttons use data-act like screens; handlers come with the sheet.

let sheetActions = {};
let sheetInputs = {};

export function openSheet(content, { actions = {}, inputs = {}, label = "Dialog" } = {}) {
  sheetActions = actions;
  sheetInputs = inputs;
  const host = document.getElementById("sheet-host");
  host.innerHTML = html`<div class="scrim" data-scrim><div class="sheet" role="dialog" aria-modal="true" aria-label="${label}"><div class="grab"></div>${content}</div></div>`.s;
  host.querySelector("input, textarea")?.focus({ preventScroll: true });
}

export function updateSheet(content) {
  const sheet = document.querySelector("#sheet-host .sheet");
  if (sheet) sheet.innerHTML = html`<div class="grab"></div>${content}`.s;
}

export function closeSheet() {
  document.getElementById("sheet-host").innerHTML = "";
  sheetActions = {};
  sheetInputs = {};
}

export const sheetOpen = () => document.getElementById("sheet-host").childElementCount > 0;
export const sheetHandlers = () => ({ actions: sheetActions, inputs: sheetInputs });
