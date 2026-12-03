// Settings: theme, how sensitive the progression flags are, and your gyms.

import { api } from "../api.js";
import { html, icon, toast } from "../dom.js";
import { subheader } from "../parts.js";

function storedTheme() {
  try { return localStorage.getItem("theme") || "system"; } catch { return "system"; }
}

export default {
  tab: null,

  async load() {
    const [settings, gyms] = await Promise.all([api.settings(), api.gyms()]);
    return { settings, gyms };
  },

  render({ settings, gyms }) {
    const theme = storedTheme();
    return {
      top: subheader("#/today", "GainLab", "Settings"),
      body: html`<div class="stack" style="margin-top:12px">
        <section class="card stack"><span class="eyebrow">Theme</span>
          <div class="seg">${["system", "dark", "light"].map((t) => html`<button class="${theme === t ? "on" : ""}" data-act="theme" data-v="${t}">${t[0].toUpperCase() + t.slice(1)}</button>`)}</div>
        </section>

        <section class="card stack"><span class="eyebrow">Progression flags</span>
          <div class="row between"><span>Flag a lift after this many sessions without change</span>
            <div class="stepper"><button data-act="window" data-d="-1" aria-label="Fewer">−</button><b>${settings.flag_window}</b><button data-act="window" data-d="1" aria-label="More">+</button></div></div>
          <p class="meta">Applies to "ready to go up", "stalled" and "slipping". GainLab only flags; you always choose the weight.</p>
        </section>

        <div class="sec-h"><span class="eyebrow">Gyms</span><a class="linkish" href="#/gym/new">${icon("plus")} Add gym</a></div>
        <div class="card flush list">${gyms.map((g) => html`
          <div class="li" style="grid-template-columns:auto 1fr auto">
            <button class="check ${g.id === settings.active_gym_id ? "on" : ""}" data-act="active" data-id="${g.id}" aria-label="Train at ${g.name}">${g.id === settings.active_gym_id ? icon("check") : icon("pin")}</button>
            <span><b>${g.name}</b><span class="meta">${g.id === settings.active_gym_id ? "Where you train now" : "Tap the pin to train here"}</span></span>
            <a class="btn sm" href="#/gym/${g.id}">Edit</a>
          </div>`)}</div>
        <p class="meta">Swaps suggest exercises your current gym has the equipment for, and the weight buttons step by what its plates and stacks allow.</p>

        <section class="card stack"><span class="eyebrow">About</span>
          <p class="meta">Exercise library from free-exercise-db (public domain). Fonts: Archivo and JetBrains Mono (SIL Open Font License).</p>
        </section>
      </div>`,
      nav: false,
    };
  },

  actions: {
    theme(ds, ctx) {
      try {
        if (ds.v === "system") localStorage.removeItem("theme"); else localStorage.setItem("theme", ds.v);
      } catch { /* storage unavailable: applies for this session only */ }
      if (ds.v === "system") delete document.documentElement.dataset.theme;
      else document.documentElement.dataset.theme = ds.v;
      ctx.rerender();
    },
    async window(ds, ctx) {
      const n = Math.min(6, Math.max(2, ctx.data.settings.flag_window + Number(ds.d)));
      await api.setFlagWindow(n);
      ctx.data.settings.flag_window = n;
      ctx.rerender();
    },
    async active(ds, ctx) {
      await api.setActiveGym(ds.id);
      toast(`Training at ${ctx.data.gyms.find((g) => g.id === ds.id)?.name}.`);
      await ctx.refresh();
    },
  },
};
