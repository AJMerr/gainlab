// Gym editor: bars, plates, dumbbell and stack steps, and what equipment it has.

import { api } from "../api.js";
import { html, icon, lb, toast } from "../dom.js";
import { subheader } from "../parts.js";

const PLATES = [55, 45, 35, 25, 15, 10, 5, 2.5, 1.25];
const EQUIPMENT = [
  ["barbell", "Barbell"], ["ez_bar", "EZ bar"], ["dumbbell", "Dumbbells"], ["kettlebell", "Kettlebells"],
  ["cable", "Cable"], ["machine", "Machines"], ["bands", "Bands"], ["medicine_ball", "Medicine ball"],
  ["exercise_ball", "Exercise ball"], ["other", "Other"],
];

let gym = null;

function blank() {
  return {
    id: "", name: "", bar_lb: 45, ez_bar_lb: 25, plates_lb: [45, 35, 25, 10, 5, 2.5],
    dumbbell_step_lb: 5, kettlebell_step_lb: 9, machine_step_lb: 10,
    equipment: ["barbell", "ez_bar", "dumbbell", "cable", "machine", "body_only"],
  };
}

const numField = (key, label) => html`<label class="lbl">${label}
  <input class="field num" inputmode="decimal" value="${lb(gym[key])}" data-in="num" data-k="${key}"></label>`;

export default {
  tab: null,

  async load([id]) {
    if (id === "new") gym = blank();
    else {
      const found = (await api.gyms()).find((g) => g.id === id);
      if (!found) throw new Error("That gym doesn't exist any more.");
      gym = structuredClone(found);
    }
    return gym;
  },

  render(g) {
    return {
      top: subheader("#/settings", g.id ? "Edit gym" : "New gym", g.name || "Gym"),
      body: html`<div class="stack" style="margin-top:12px">
        <label class="lbl">Name<input class="field" value="${g.name}" placeholder="e.g. Hotel gym" data-in="name"></label>
        <section class="card stack"><span class="eyebrow">Equipment</span>
          <div class="checks">${EQUIPMENT.map(([k, l]) => html`<button class="check ${g.equipment.includes(k) ? "on" : ""}" data-act="equip" data-k="${k}">${g.equipment.includes(k) ? icon("check") : ""}${l}</button>`)}</div>
        </section>
        <section class="card stack"><span class="eyebrow">Plates (pounds, pairs)</span>
          <div class="checks">${PLATES.map((p) => html`<button class="check ${g.plates_lb.includes(p) ? "on" : ""}" data-act="plate" data-p="${p}">${lb(p)}</button>`)}</div>
          <div class="form2">${numField("bar_lb", "Barbell (lb)")}${numField("ez_bar_lb", "EZ bar (lb)")}</div>
        </section>
        <section class="card stack"><span class="eyebrow">Steps</span>
          <div class="form3">${numField("dumbbell_step_lb", "Dumbbells")}${numField("kettlebell_step_lb", "Kettlebells")}${numField("machine_step_lb", "Stacks")}</div>
          <p class="meta">How far apart the dumbbells, kettlebells and machine stack plates are, in pounds.</p>
        </section>
        <div class="savebar stack">
          <button class="btn primary block xl" data-act="save">Save gym</button>
          ${g.id ? html`<button class="btn block danger" data-act="delete">Delete gym</button>` : ""}
        </div>
      </div>`,
      nav: false,
    };
  },

  actions: {
    equip(ds, ctx) {
      const list = gym.equipment;
      const i = list.indexOf(ds.k);
      if (i >= 0) list.splice(i, 1); else list.push(ds.k);
      ctx.rerender();
    },
    plate(ds, ctx) {
      const p = Number(ds.p);
      const i = gym.plates_lb.indexOf(p);
      if (i >= 0) gym.plates_lb.splice(i, 1); else gym.plates_lb.push(p);
      gym.plates_lb.sort((a, b) => b - a);
      ctx.rerender();
    },
    async save(_ds, ctx) {
      if (!gym.equipment.includes("body_only")) gym.equipment.push("body_only");
      const saved = await api.saveGym(gym);
      toast(`Saved ${saved.name}.`);
      ctx.go("#/settings");
    },
    async delete(_ds, ctx) {
      await api.deleteGym(gym.id);
      toast("Gym deleted.");
      ctx.go("#/settings");
    },
  },

  inputs: {
    name(el) { gym.name = el.value; },
    num(el) { gym[el.dataset.k] = parseFloat(el.value) || 0; },
  },
};
