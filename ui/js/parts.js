// Pieces several screens share: headers, flags and missed-day banners.

import { html, icon } from "./dom.js";

export function topbar(title, eyebrow) {
  return html`<header class="top gx">
    <div class="row between"><span class="wm">Gain<b>Lab</b></span>
      <a class="avatar" href="#/settings" aria-label="Settings">${icon("gear")}</a></div>
    <div><div class="eyebrow">${eyebrow}</div><h1 class="title">${title}</h1></div>
  </header>`;
}

export function subheader(back, eyebrow, title, right = "") {
  return html`<header class="subh gx">
    <a class="icbtn" href="${back}" aria-label="Back">${icon("left")}</a>
    <div><div class="eyebrow">${eyebrow}</div><div class="subh-t">${title}</div></div>
    <span>${right}</span>
  </header>`;
}

export function flagCard(flag) {
  if (!flag) return "";
  return html`<div class="flag k-${flag.kind}"><div class="fh">${icon("flag")} ${flag.title}</div><p>${flag.detail}</p></div>`;
}

export function signal(title, detail, kind, href) {
  return html`<a class="sig k-${kind}" href="${href}" style="text-decoration:none;color:inherit">
    <span class="stripe"></span><span><b>${title}</b><span>${detail}</span></span></a>`;
}

export function missedBanners(missed) {
  return missed.map((m) => html`<div class="banner">
    <p>Missed ${m.weekday_name}'s ${m.day_name}. Do it today instead?</p>
    <div class="row"><button class="btn sm" data-act="skip" data-date="${m.date}">Skip it</button>
      <button class="btn sm primary" data-act="start" data-day="${m.day_id}" data-makeup="${m.date}">Do ${m.day_name} today</button></div>
  </div>`);
}

export function lineup(exercises) {
  return html`<div class="card flush list">${exercises.map((e) => html`
    <a class="li" href="#/exercise/${encodeURIComponent(e.exercise_id)}">
      <b>${e.flag ? html`<span class="fdot k-${e.flag.kind}"></span>` : ""}${e.name}</b>
      <span class="num">${e.sets} × ${e.rep_lo}–${e.rep_hi}</span>
      <span class="meta">${e.equipment_label}</span>
      <span class="num">${e.last ? `last ${e.last.summary}` : "no history yet"}</span>
    </a>`)}</div>`;
}

export function dateLabel(iso) {
  const [y, m, d] = iso.split("-").map(Number);
  return new Date(y, m - 1, d).toLocaleDateString("en-US", { month: "short", day: "numeric" });
}
