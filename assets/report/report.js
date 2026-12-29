// The SiteVet report. Draws the JSON in #data. Report text only ever goes in through textContent,
// never as HTML. The tab, filters and open item live in the address after "#".
(() => {
  "use strict";
  const { report: R, categories: CATS } = JSON.parse(document.getElementById("data").textContent);
  const $ = (id) => document.getElementById(id);
  const root = document.documentElement;
  const narrow = matchMedia("(max-width: 1099px)");

  // ---------- small helpers ----------

  /** h("a", { class: "x", href: "#", onclick: f }, child, "text"). Empty children are skipped. */
  const h = (tag, attrs, ...kids) => {
    const el = document.createElement(tag);
    for (const [k, v] of Object.entries(attrs || {})) {
      if (v === false || v === null || v === undefined) continue;
      if (typeof v === "function") el[k] = v;
      else el.setAttribute(k, v === true ? "" : v);
    }
    el.append(...kids.flat(2).filter((c) => c !== null && c !== undefined && c !== false && c !== ""));
    return el;
  };
  const icon = (name) => {
    const svg = $("icons").content.querySelector(`[data-icon="${name}"]`).cloneNode(true);
    svg.setAttribute("aria-hidden", "true");
    return svg;
  };
  const num = (n) => n.toLocaleString("en-US");
  const count = (n, one, many = `${one}s`) => `${num(n)} ${n === 1 ? one : many}`;
  const list = (names) => (names.length < 2 ? names.join("") : `${names.slice(0, -1).join(", ")} and ${names.at(-1)}`);
  const sum = (xs, f) => xs.reduce((n, x) => n + f(x), 0);

  const MONTHS = "Jan Feb Mar Apr May Jun Jul Aug Sep Oct Nov Dec".split(" ");
  const date = (s) => {
    const d = new Date(s);
    return isNaN(d) ? s : `${d.getDate()} ${MONTHS[d.getMonth()]} ${d.getFullYear()}`;
  };
  const time = (s) => {
    const d = new Date(s);
    return isNaN(d) ? "" : `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
  };
  const duration = (ms) => {
    const s = Math.round(ms / 1000);
    if (s < 60) return `${s} s`;
    const m = Math.floor(s / 60);
    return m < 60 ? `${m} min ${s % 60} s` : `${Math.floor(m / 60)} h ${m % 60} min`;
  };

  /** The URL when it is a web address, so a link can never run a script. */
  const web = (s) => {
    try {
      const u = new URL(s);
      return u.protocol === "http:" || u.protocol === "https:" ? u : null;
    } catch {
      return null;
    }
  };
  const start = web(R.final_url) || web(R.start_url);
  const host = start ? start.host : R.start_url;
  /** "/work/vouch" for a page on this site, the full address for any other. */
  const short = (url) => (start && url.startsWith(`${start.origin}/`) ? url.slice(start.origin.length) : url);
  const readable = (url) => {
    try {
      return decodeURI(short(url));
    } catch {
      return short(url);
    }
  };
  const external = (url, label, cls) =>
    web(url) ? h("a", { class: cls, href: url, target: "_blank", rel: "noopener noreferrer" }, label) : label;
  /** Text with its web addresses turned into links. */
  const linked = (text) => text.split(/(https?:\/\/[^\s<>"]*[^\s<>".,;:)])/).map((t, i) => (i % 2 ? external(t, t, "link") : t));

  // ---------- the report, grouped ----------

  const RANK = { fail: 0, warn: 1, info: 2, pass: 3 };
  const catName = (id) => CATS.find((c) => c.id === id)?.name || id;
  const bandOf = (n) => (n >= 90 ? "good" : n >= 50 ? "fair" : "poor");
  const only = R.options.only || [];
  const skip = R.options.skip || [];
  const ran = CATS.filter((c) => (!only.length || only.includes(c.id)) && !skip.includes(c.id));
  const partial = ran.length < CATS.length;
  const scored = [...R.categories].sort((a, b) => b.fail - a.fail || b.warn - a.warn);
  const measuredOnly = ran.filter((c) => !R.categories.some((s) => s.category === c.id));
  const totals = { fail: sum(R.categories, (c) => c.fail), warn: sum(R.categories, (c) => c.warn), pass: sum(R.categories, (c) => c.pass) };

  const pages = R.pages.map((p) => {
    const at = (status) => p.findings.filter((f) => f.status === status);
    const fail = at("fail"), warn = at("warn"), info = at("info");
    return {
      ...p, key: short(p.url), path: readable(p.url), fail, warn, info, passed: at("pass"),
      // No answer, or an error status with nothing checked.
      failed: p.error !== null || p.status === 0 || (p.status >= 400 && !p.findings.length),
      // Chrome opened other pages in this run, but gave nothing back for this one.
      timed: p.metrics.some((m) => m.id === "performance/load-time"),
    };
  });
  const byKey = new Map(pages.map((p) => [p.key, p]));
  const byUrl = new Map(pages.map((p) => [p.url, p]));
  const unrendered = R.options.browser && pages.some((p) => p.timed) ? pages.filter((p) => !p.timed && !p.failed) : [];
  const isUnrendered = new Set(unrendered);

  /** One entry per rule: its worst status, and every place that has that problem. */
  const issues = (() => {
    const map = new Map();
    const add = (f, page, urls) => {
      if (f.status === "pass") return;
      let i = map.get(f.rule_id);
      if (!i) map.set(f.rule_id, (i = { id: f.rule_id, title: f.title, category: f.category, status: f.status, site: !page, hits: [] }));
      if (RANK[f.status] < RANK[i.status]) i.status = f.status;
      i.hits.push({ f, page, urls });
    };
    for (const p of pages) for (const f of p.findings) add(f, p, [p.url]);
    for (const f of R.site.findings) add(f, null, f.urls);
    for (const i of map.values()) {
      // "Not measured" on some pages is not the problem that other pages have.
      if (i.status !== "info") i.hits = i.hits.filter((x) => x.f.status !== "info");
      i.urls = [...new Set(i.hits.flatMap((x) => x.urls))];
      i.fix = i.hits.find((x) => x.f.fix)?.f.fix;
    }
    return [...map.values()].sort((a, b) => RANK[a.status] - RANK[b.status] || b.urls.length - a.urls.length || a.title.localeCompare(b.title));
  })();
  const issueById = new Map(issues.map((i) => [i.id, i]));
  const problems = issues.filter((i) => i.status !== "info");
  const where = (i) => (!i.urls.length ? "Whole site" : i.urls.every((u) => byUrl.has(u)) ? count(i.urls.length, "page") : count(i.urls.length, "URL"));

  /** "3 elements" is in the message of the rules that check elements, and nowhere else. */
  const elements = (f) => {
    const m = /\((\d+) elements?\b/.exec(f.message);
    return m ? Number(m[1]) : null;
  };
  const plain = (f) => f.message.replace(/\s*\([^()]*\)\s*$/, "").replace(/\.$/, "");
  const summary = (i) => {
    const said = new Map();
    for (const { f, urls } of i.hits) said.set(plain(f), (said.get(plain(f)) || 0) + urls.length);
    const found = i.hits.map((x) => elements(x.f));
    const total = found.length && found.every((n) => n !== null) ? `, ${count(sum(found, (n) => n), "element")} in total` : "";
    const note = i.status === "info" ? " Info does not change the score." : "";
    if (i.site) return `${i.hits.map((x) => x.f.message.replace(/\.$/, "")).slice(0, 3).join(". ")}.${i.hits.length > 3 ? ` And ${i.hits.length - 3} more like this.` : ""}${note}`;
    if (said.size === 1) return `${[...said.keys()][0]}. Found on ${where(i)}${total}.${note}`;
    if (said.size <= 3) return `${[...said].map(([m, n]) => `${m}, on ${count(n, "page")}`).join(". ")}.${note}`;
    return `Found on ${where(i)}${total}.${note}`;
  };

  // ---------- plain text for copying ----------

  const findingText = (f, urls) =>
    [`[${f.status.toUpperCase()}] ${f.title} (${f.rule_id})`, f.message, f.details, f.evidence, f.fix && `Fix: ${f.fix}`,
      urls.length === 1 && `Page: ${urls[0]}`, urls.length > 1 && `Pages:\n${urls.map((u) => `- ${u}`).join("\n")}`]
      .filter(Boolean).join("\n");
  const ticket = (i) =>
    [`[${i.status.toUpperCase()}] ${i.title}`, `Rule: ${i.id}`, summary(i), i.fix && `Fix: ${i.fix}`,
      i.urls.length > 0 && `\n${where(i)}:\n${i.urls.map((u) => `- ${u}`).join("\n")}`]
      .filter(Boolean).join("\n");

  const copy = async (text, button) => {
    try {
      await navigator.clipboard.writeText(text);
    } catch {
      const box = $("copy-box"), area = box.querySelector("textarea");
      area.value = text;
      box.showModal();
      area.focus();
      area.select();
      return;
    }
    const label = button.textContent;
    if (label === "Copied") return;
    button.style.minWidth = `${button.offsetWidth}px`;
    button.textContent = "Copied";
    $("live").textContent = "Copied";
    setTimeout(() => { button.textContent = label; $("live").textContent = ""; }, 1500);
  };
  const copyButton = (label, text, attrs) =>
    h("button", { type: "button", class: "button", ...attrs, onclick: (e) => copy(text(), e.currentTarget) }, label);

  // ---------- the address ----------

  const TABS = ["overview", "issues", "pages", "site", ...(R.changes ? ["changes"] : [])];
  const href = (tab, params = {}) => {
    const q = new URLSearchParams(Object.entries(params).filter(([, v]) => v)).toString().replaceAll("%2F", "/");
    return `#${tab}${q ? `?${q}` : ""}`;
  };
  const read = () => {
    const [tab, q] = location.hash.slice(1).split(/\?(.*)/s);
    return { tab: TABS.includes(tab) ? tab : "overview", p: Object.fromEntries(new URLSearchParams(q)) };
  };
  let at = read();
  /** Changes some of the address. Filters replace the current entry, so Back leaves the tab. */
  const change = (patch) => location.replace(href(at.tab, { ...at.p, ...patch }));

  // ---------- shared pieces ----------

  const badge = (s) => h("span", { class: `badge ${s}` }, s.toUpperCase());
  const chip = (n) => h("span", { class: `chip ${bandOf(n)}` }, n, h("span", { class: "sr" }, " out of 100"));
  const keyValue = (k, v) => h("div", { class: "kv" }, h("dt", {}, k), h("dd", {}, v));
  const empty = (title, text, action) => h("div", { class: "empty" }, h("h2", { class: "title" }, title), h("p", { class: "muted" }, text), action);
  const banner = (kind, title, ...text) => h("section", { class: `banner ${kind}` }, h("h2", { class: "strong" }, title), h("p", { class: "small muted" }, text));
  const cardHead = (title, text, action, mark) =>
    h("div", { class: "card-head" }, mark && h("span", { class: `mark ${mark}` }),
      h("div", { class: "grow" }, h("h2", { class: "title" }, title), text && h("p", { class: "small muted" }, text)), action);
  const textButton = (label, onclick) => h("button", { type: "button", class: "link", onclick }, label);
  const filters = (label, items, active, pick) =>
    h("div", { class: "filters", role: "group", "aria-label": label }, items.map(([id, name, n]) =>
      h("button", { type: "button", class: "filter", "data-key": `filter-${id}`, "aria-pressed": String(id === active), onclick: () => pick(id) },
        name, h("span", { class: "muted regular" }, num(n)))));

  /** Puts the first `n` items in `box`, then a "Show 13 more pages" button that adds the rest. */
  const showSome = (box, items, n, make, one, many) => {
    box.append(...items.slice(0, n).map(make));
    if (items.length <= n) return box;
    const button = textButton(`Show ${count(items.length - n, `more ${one}`, `more ${many || `${one}s`}`)}`, () => {
      const rest = items.slice(n).map(make);
      row.replaceWith(...rest);
      // The button is gone, so the keyboard moves on to the first new row.
      const next = rest[0].matches("a") ? rest[0] : rest[0].querySelector("a") || rest[0];
      if (next === rest[0] && !next.matches("a")) next.tabIndex = -1;
      next.focus({ preventScroll: true });
    });
    const row = box.matches("tbody") ? h("tr", {}, h("td", { colspan: 9, class: "more" }, button)) : h("div", { class: "more" }, button);
    box.append(row);
    return box;
  };

  const MENU = (options, value, label, pick, key) => {
    const select = h("select", { "aria-label": label, "data-key": key, onchange: () => pick(select.value) },
      // Browsers that can style a select use this button. The others ignore it.
      h("button", { type: "button" }, h("selectedcontent")),
      options.map(([id, name, note]) =>
        h("option", { value: id, selected: id === value }, h("span", { class: "option-name" }, name),
          note !== undefined && [h("span", { class: "option-gap" }, ", "), h("span", { class: "option-note" }, note)])));
    return select;
  };
  /** Every category with its counts, for the list on the left. */
  const categoryMenu = () =>
    MENU([["", "All categories"], ...CATS.map((c) => {
      const s = R.categories.find((x) => x.category === c.id);
      return [c.id, c.name, !ran.includes(c) ? "Not checked" : !s ? "Values only" : s.fail ? `${num(s.fail)} fail` : s.warn ? `${num(s.warn)} warn` : "0"];
    })], at.p.cat || "", "Category", (cat) => change({ cat, status: "", open: "", all: "" }), "category");

  const searchBox = (label, value, onchange, slash) => {
    let wait;
    const input = h("input", { type: "search", placeholder: label, "aria-label": label, autocomplete: "off", spellcheck: "false", oninput: () => {
      clearTimeout(wait);
      wait = setTimeout(() => onchange(input.value), 120);
    } });
    input.value = value;
    return h("label", { class: "search" }, icon("search"), input, slash && h("kbd", { "aria-hidden": "true" }, "/"));
  };

  const issueRow = (i, link, selected) =>
    h("a", { class: "row", href: link, "data-key": i.id, "aria-current": selected && "true" }, badge(i.status),
      h("span", { class: "grow" }, h("span", { class: "strong", dir: "auto" }, i.title), h("span", { class: "small muted" }, `${catName(i.category)}${i.site ? ", site-wide" : ""}`)),
      h("span", { class: "small strong nowrap" }, where(i)), icon("chevron-right"));

  const findingCard = (f, { page, urls = [], also } = {}) => {
    const issue = issueById.get(f.rule_id);
    const others = page && issue && (f.status !== "info" || issue.status === "info") ? issue.urls.length - 1 : 0;
    return h("article", { class: "card finding" },
      h("div", { class: "finding-head" }, badge(f.status), h("h3", { class: "title grow", dir: "auto" }, f.title), h("code", { class: "rule-id" }, f.rule_id),
        copyButton("Copy", () => findingText(f, page ? [page.url] : urls), { "aria-label": `Copy ${f.title}` })),
      h("p", { dir: "auto" }, linked(f.message)),
      f.details && h("p", { class: "small muted", dir: "auto" }, linked(f.details)),
      f.evidence && h("pre", { class: "evidence", dir: "auto" }, f.evidence),
      f.fix && h("p", { class: "fix small" }, h("span", { class: "accent strong" }, "How to fix"), h("span", { dir: "auto" }, linked(f.fix))),
      others > 0 && h("p", { class: "also small muted" }, `Also on ${count(others, "other page")}. `, h("a", { class: "link", href: href("issues", { open: f.rule_id }) }, "See the issue")),
      also && urls.length > 0 && h("p", { class: "also small muted" }, `On ${urls.every((u) => byUrl.has(u)) ? count(urls.length, "page") : count(urls.length, "address", "addresses")}. `, h("a", { class: "link", href: href("issues", { open: f.rule_id }) }, "See the issue")));
  };
  const passedRow = (f) =>
    h("li", { class: "passed" }, badge("pass"), h("div", { class: "grow" }, h("p", { class: "strong", dir: "auto" }, f.title), h("p", { class: "small muted", dir: "auto" }, f.message)), h("code", { class: "rule-id" }, f.rule_id));

  // ---------- measurements ----------

  const WORDS = /^(yes|no|passed|needs work|does not apply|not measured|present|missing|allowed|blocked|not linked)$/;
  const cell = (v) => {
    if (typeof v === "number") return v.toLocaleString("en-US", { maximumFractionDigits: 3 });
    if (/^\d{4}-\d\d-\d\dT[\d:.]+(Z|[+-]\d\d:?\d\d)$/.test(v)) return date(v);
    if (WORDS.test(v)) return v[0].toUpperCase() + v.slice(1);
    const parts = v.split(" ");
    if (parts.length > 1 && parts.every(web)) return `${readable(parts[0])} and ${parts.length - 1} more`;
    const page = byUrl.get(v);
    if (page) return h("a", { href: href("pages", { open: page.key }) }, page.path);
    return web(v) ? readable(v) : v;
  };
  const isTable = (m) => m.body.kind === "table";
  const needsLook = (m) => m.status === "warn" || m.status === "bad";
  const measure = (m) => {
    const { value, unit } = m.body;
    const none = value === null || value === undefined || value === "";
    return h("li", { class: "measure" }, h("span", { class: `mark ${m.status || "unset"}` }, h("span", { class: "sr" }, needsLook(m) ? "Needs a look. " : "")),
      h("div", { class: "grow" }, h("p", { class: "small strong" }, m.label), m.note && h("p", { class: "small muted", dir: "auto" }, m.note)),
      h("span", { class: "mono value", dir: "auto" }, none ? "None" : cell(value), !none && unit && ` ${unit}`));
  };
  const valuesCard = (title, values) =>
    h("section", { class: "card" }, h("div", { class: "values-head" }, h("h3", { class: "title grow" }, title), h("span", { class: "small muted" }, count(values.length, "value"))),
      h("ul", { class: "lines" }, values.map(measure)));
  const tableCard = (m, limit) => {
    const { columns, rows, total } = m.body;
    const numeric = columns.map((_, c) => rows.length > 0 && rows.every((r) => typeof r[c] === "number"));
    const body = showSome(h("tbody"), rows, limit, (r) => h("tr", {}, r.map((v, c) => h("td", { class: `${c ? "small" : "mono"}${numeric[c] ? " number" : ""}${String(v).length < 16 ? " nowrap" : ""}`, dir: "auto" }, cell(v)))), "row");
    return h("section", { class: "card table" }, h("div", { class: "table-head" }, h("h3", { class: "strong" }, m.label), m.note && h("p", { class: "small muted" }, m.note)),
      h("div", { class: "lines" },
        h("table", {}, h("thead", {}, h("tr", {}, columns.map((c, i) => h("th", { scope: "col", class: numeric[i] && "number" }, c)))), body),
        !rows.length && h("p", { class: "none small muted" }, "None found."),
        total > rows.length && h("p", { class: "none small muted" }, `The report keeps the first ${num(rows.length)} of ${num(total)}.`)));
  };
  /** Two columns, each with values first and tables under them. `size` is a rough height. */
  const twoColumns = (...groups) => {
    const left = h("div", { class: "stack" }), right = h("div", { class: "stack" });
    for (const cards of groups) {
      const half = sum(cards, (c) => c.size) / 2;
      let used = 0;
      for (const c of cards) {
        (used + c.size / 2 <= half || !used ? left : right).append(c.el);
        used += c.size;
      }
    }
    return h("div", { class: "columns" }, left, right);
  };

  // ---------- overview ----------

  const run = R.changes?.baseline;
  const since = run && date(run.generated_at);

  const scoreCard = () => {
    const band = bandOf(R.score), checks = totals.fail + totals.warn + totals.pass, up = R.changes?.score_change;
    const word = !R.categories.length ? "No scored checks" : { good: "Good", fair: "Needs work", poor: "Poor" }[band];
    const versus = !run ? "Not compared with an earlier run" : up ? `${count(Math.abs(up), "point")} ${up > 0 ? "up" : "down"} since ${since}` : `Same score as ${since}`;
    const stat = (n, name, cls) => h("div", {}, h("dd", { class: `h2 ${n ? cls : ""}` }, num(n)), h("dt", { class: "small muted" }, name));
    return h("section", { class: "card score", "aria-label": "Score" },
      h("div", { class: "score-line" }, h("p", { class: "score-xl" }, R.score, h("span", { class: "sr" }, " out of 100")),
        h("div", {}, h("p", { class: `title ${band}` }, partial ? `${word}, partial run` : word), h("p", { class: "small muted" }, versus))),
      h("div", { class: "scale small muted" }, [["poor", "0 poor"], ["fair", "50 fair"], ["good", "90 good"]].map(([b, t]) => h("div", { class: `${b}${b === band ? " on" : ""}` }, t))),
      h("dl", { class: "counts" }, stat(totals.fail, totals.fail === 1 ? "failure" : "failures", "poor"), stat(totals.warn, totals.warn === 1 ? "warning" : "warnings", "fair"), stat(totals.pass, "passed", "")),
      band === "good" && totals.fail > 0 && h("p", { class: "small muted" },
        `Most of the ${num(checks)} checks passed, so ${count(totals.fail, "failure")} ${totals.fail === 1 ? "moves" : "move"} the score very little. Read both.`),
      h("dl", {}, keyValue("Checks run", num(checks)), keyValue("Pages checked", num(pages.length)), keyValue("Time taken", duration(R.duration_ms))));
  };

  const fixFirst = () => {
    if (!R.categories.length) return h("section", { class: "card" }, cardHead("Nothing was scored"), empty("Measurements only", "The categories in this run take measurements. They have no checks that pass or fail."));
    if (!problems.length) {
      const fixed = R.changes?.fixed.length;
      return h("section", { class: "card" }, cardHead("Nothing to fix", "No failures and no warnings."),
        empty("Every check passed", `${count(totals.pass, "check")} passed on ${count(pages.length, "page")}.${fixed ? ` ${count(fixed, "problem")} from ${since} ${fixed === 1 ? "is" : "are"} gone.` : ""}`,
          fixed > 0 && h("a", { class: "button", href: href("changes") }, "See what was fixed")));
    }
    const failing = issues.filter((i) => i.status === "fail").length, warning = problems.length - failing;
    const come = (n) => (n === 1 ? "comes" : "come");
    const text = !failing ? `No failures. ${count(totals.warn, "warning")} ${come(totals.warn)} from ${count(warning, "issue")}.`
      : failing > 3 ? `${count(totals.fail, "failure")} come from ${count(failing, "issue")}. Start with the ones on the most pages.`
      : `${totals.fail === 1 ? "The only failure comes" : `All ${num(totals.fail)} failures come`} from ${count(failing, "issue")}. Fix ${["", "it", "those two", "those three"][failing]} and no failures are left.`;
    return h("section", { class: "card fix-first" }, cardHead("Fix these first", text, h("a", { class: "button", href: href("issues") }, issues.length === 1 ? "See the issue" : `See all ${num(issues.length)} issues`)),
      problems.slice(0, 5).map((i) => issueRow(i, href("issues", { open: i.id }))));
  };

  const categoriesCard = () => {
    if (!scored.length) return null;
    const todo = scored.some((c) => c.fail || c.warn);
    const box = h("div", { class: "lines" });
    const extra = scored.length - 9;
    const n = (v, cls) => h("span", { class: `mono number ${v ? cls : "muted"}` }, num(v));
    box.append(h("div", { class: "category head small strong muted", "aria-hidden": "true" }, h("span", {}, "Category"), ["Fail", "Warn", "Passed"].map((t) => h("span", { class: "number" }, t)), h("span", { class: "number" }, "Score"), h("span")),
      ...scored.map((c, i) => h("a", { class: `category${i > 8 ? " extra" : ""}`, href: href("issues", { cat: c.category }) },
        h("span", { class: "name" }, catName(c.category), h("span", { class: "narrow small muted" }, [c.fail && `${num(c.fail)} fail`, c.warn && `${num(c.warn)} warn`].filter(Boolean).join(", ") || "Nothing to fix")),
        n(c.fail, "poor"), n(c.warn, "fair"), n(c.pass, "muted"), h("span", { class: "number" }, chip(c.score)), icon("chevron-right"))));
    if (extra > 0) {
      box.append(h("div", { class: "more narrow" }, textButton(`Show ${count(extra, "more category", "more categories")}`, (e) => {
        box.classList.add("all");
        e.currentTarget.parentElement.remove();
        box.querySelector(".extra").focus();
      })));
    }
    const missing = CATS.length - ran.length;
    const names = measuredOnly.map((c) => c.name);
    const foot = [names.length && `${list(names)} ${names.length === 1 ? "has" : "have"} measurements only in this run.`, missing && `${count(missing, "category was", "categories were")} not checked in this run.`].filter(Boolean).join(" ");
    if (foot) box.append(h("div", { class: "category-foot small muted" }, h("span", { class: "grow" }, foot), names.length > 0 && pages.length > 0 && h("a", { class: "link", href: href("pages", { tab: "measurements" }) }, "See measurements")));
    return h("section", { class: "card" }, cardHead("Categories", partial ? "Only the categories picked for this run." : todo ? "Most failures first, then most warnings." : `All ${scored.length} scored categories passed.`), box);
  };

  const pathList = (items, more) => showSome(h("div", { class: "paths" }), items, 5, more, "address", "addresses");
  const overview = () => {
    const names = ran.map((c) => c.name);
    const checklist = R.site.metrics.find((m) => m.id === "agentic-browsing/checklist");
    const agentScore = /^(\d+) of (\d+)$/.exec(R.site.metrics.find((m) => m.id === "agentic-browsing/checks-passed")?.body.value || "");
    const skipped = new Map();
    for (const s of R.skipped_rules) skipped.set(s.reason, (skipped.get(s.reason) || 0) + 1);
    const site = /^[\w:/.-]+$/.test(R.start_url) ? R.start_url : start?.origin;
    return h("div", { class: "with-side scroll" },
      h("div", { class: "stack main" },
        partial && banner("info", `This run checked ${ran.length} of ${CATS.length} categories`,
          `The score covers ${names.length > 4 ? "those categories" : list(names)} only, so do not compare it with a run of all categories.`),
        !run && banner("info", "Nothing to compare with yet", "Audit the site again after you fix something, to see what improved. ",
          site && ["On the command line: ", h("code", {}, `sitevet audit ${site} --baseline last --out report.html`)]),
        fixFirst(), categoriesCard()),
      h("div", { class: "stack side" },
        scoreCard(),
        run && h("section", { class: "card" }, cardHead(`Since ${since}`, `The score was ${run.score} then.`, h("a", { class: "button", href: href("changes") }, "See changes")),
          h("dl", { class: "lines" }, keyValue("Fixed", count(R.changes.fixed.length, "finding")), keyValue("New", count(R.changes.new_failures.length, "finding")), keyValue("Pages added", num(R.changes.pages_added.length)))),
        checklist && h("section", { class: "card" }, cardHead("Ready for AI agents", agentScore ? `${agentScore[1]} of ${agentScore[2]} checks passed` : "Nothing to check in this run"),
          h("dl", { class: "lines" }, checklist.body.rows.map(([name, result, note]) => keyValue(name, result === "does not apply" && note.length < 28 ? `${note}, not scored` : cell(result))))),
        unrendered.length > 0 && h("section", { class: "card padded" }, h("h2", { class: "title" }, `Not measured on ${count(unrendered.length, "page")}`),
          h("p", { class: "small muted" }, unrendered.length === 1 ? "Chrome could not render it, so it has no speed or accessibility results." : "Chrome could not render them, so they have no speed or accessibility results."),
          pathList(unrendered, (p) => h("a", { class: "mono", href: href("pages", { open: p.key }) }, p.path))),
        R.blocked.length > 0 && h("section", { class: "card padded" }, h("h2", { class: "title" }, "Left out by robots.txt"),
          h("p", { class: "small muted" }, `${count(R.blocked.length, "address", "addresses")} the site asks crawlers to skip.`),
          pathList(R.blocked, (b) => h("p", { class: "blocked" }, h("span", { class: "mono" }, readable(b.url)), b.rule && h("code", { class: "rule-id" }, b.rule)))),
        h("footer", { class: "small muted" },
          [...skipped].map(([reason, n]) => h("p", {}, `${count(n, "check")} did not run: ${reason}.`)),
          R.final_url.replace(/\/$/, "") !== R.start_url.replace(/\/$/, "") && h("p", {}, `Started at ${R.start_url}, which leads to ${R.final_url}.`),
          h("p", {}, `Made with sitevet ${R.sitevet_version}, report format ${R.schema_version}. This file works offline.`),
          h("p", { class: "screen" }, "Print it to save a PDF."))));
  };

  // ---------- list on the left, details on the right ----------

  /**
   * The shared frame of Issues and Pages. The search box and the category menu stay in place
   * while the rest is redrawn, so typing is never interrupted.
   */
  const split = ({ noun, label, find, detail, sort }) => {
    const filterBar = h("div", { class: "filter-bar" }), notice = h("div"), rows = h("div", { class: "rows" }), pane = h("section", { class: "detail", "aria-label": `${label} details` });
    const search = searchBox(`Search ${noun}s`, at.p.q || "", (q) => change({ q }), true);
    const tools = h("div", { class: "search-row" }, search);
    const view = h("div", { class: "split" }, h("section", { class: "list", "aria-label": `${label} list` }, h("div", { class: "tools" }, filterBar, tools), notice, rows), pane);
    let drawn, cat;

    // Up and Down move through the rows. Tab leaves the list and goes to the details.
    rows.onkeydown = (e) => {
      const all = [...rows.querySelectorAll("a.row")], i = all.indexOf(document.activeElement);
      const to = { ArrowDown: i + 1, ArrowUp: i - 1, Home: 0, End: all.length - 1 }[e.key];
      if (i < 0 || !all[to]) return;
      e.preventDefault();
      all.forEach((a) => { a.tabIndex = a === all[to] ? 0 : -1; });
      all[to].focus();
    };

    view.update = () => {
      const p = at.p, q = (p.q || "").trim();
      const input = search.querySelector("input");
      if (document.activeElement !== input) input.value = p.q || "";
      if (cat !== (p.cat || "")) {
        cat = p.cat || "";
        tools.replaceChildren(search, categoryMenu());
      }
      const found = find(p, q.toLowerCase());
      filterBar.replaceChildren(filters("Status", found.filters, p.status || "", (status) => change({ status, open: "" })), ...(sort ? [sort()] : []));
      notice.replaceChildren(...(p.cat ? [h("div", { class: "active-filter small strong" }, h("span", { class: "grow" }, `Showing ${catName(p.cat)} only`), textButton("Clear filter", () => change({ cat: "", status: "", open: "", all: "" })))] : []));

      const open = found.shown.find((x) => x.key === p.open) || (!q && p.open && found.get(p.open)) || found.shown[0];
      const picked = Boolean(open && open.key === p.open);
      const scroll = rows.scrollTop;
      rows.replaceChildren(...found.shown.map((x) => found.row(x, x === open)));
      const links = [...rows.querySelectorAll("a.row")];
      const stop = links.find((a) => a.hasAttribute("aria-current")) || links[0];
      links.forEach((a) => { a.tabIndex = a === stop ? 0 : -1; });
      if (found.foot) rows.append(found.foot);
      if (!found.shown.length) {
        rows.append(q ? empty(`No ${noun} matches "${q}"`, `${count(found.hidden, `${noun} is`, `${noun}s are`)} hidden by this search.`,
          h("button", { type: "button", class: "button", onclick: () => { input.value = ""; change({ q: "" }); input.focus(); } }, "Clear search"))
          : empty(`No ${noun}s here`, p.status || p.cat ? `Nothing matches these filters.` : `This run has no ${noun}s.`,
            (p.status || p.cat) && h("button", { type: "button", class: "button", onclick: () => change({ status: "", cat: "", open: "", all: "" }) }, "Clear filters")));
      }
      rows.scrollTop = scroll;
      view.classList.toggle("open", picked);

      const now = JSON.stringify([open?.key, p.cat, p.tab, p.m, p.mcat]);
      if (now !== drawn) {
        drawn = now;
        const back = h("a", { class: "link back", href: href(at.tab, { ...p, open: "", tab: "", m: "", mcat: "", pq: "", pcat: "" }) }, `Back to all ${noun}s`);
        pane.replaceChildren(...(open ? [back, ...detail(open)] : [empty(noun === "page" ? "No page selected" : "Nothing selected", noun === "page" ? "Pick a page to see what to fix on it." : "Pick an issue to see how to fix it and where it happens.")]));
      } else if (open) {
        pane.querySelector(".back").href = href(at.tab, { ...p, open: "", tab: "", m: "", mcat: "", pq: "", pcat: "" });
      }
      pane.dataset.open = open?.key || "";
    };
    return view;
  };

  // ---------- issues ----------

  const STATUS = { fail: "Fail", warn: "Warn", info: "Info" };
  const issuesView = () => split({
    noun: "issue", label: "Issue",
    find: (p, q) => {
      const pool = issues.filter((i) => (!p.cat || i.category === p.cat) && (!q || `${i.title} ${i.id} ${catName(i.category)}`.toLowerCase().includes(q)));
      return {
        filters: [["", "All", pool.length], ...Object.entries(STATUS).map(([s, name]) => [s, name, pool.filter((i) => i.status === s).length])],
        shown: pool.filter((i) => !p.status || i.status === p.status).map((i) => ({ key: i.id, i })),
        hidden: issues.length,
        get: (key) => issueById.has(key) && { key, i: issueById.get(key) },
        row: (x, on) => issueRow(x.i, href("issues", { ...p, open: x.key }), on),
      };
    },
    detail: ({ i }) => issueDetail(i),
  });

  /** Hits with the same evidence together, biggest group first. Evidence seen once shares a group. */
  const groupHits = (i) => {
    if (i.site) return i.hits.map((x) => ({ title: x.f.evidence || x.f.message, code: Boolean(x.f.evidence), hits: x.urls.map((url) => ({ url, page: byUrl.get(url) })) }));
    const map = new Map();
    for (const x of i.hits) {
      const key = x.f.evidence || "";
      if (!map.has(key)) map.set(key, []);
      map.get(key).push(x);
    }
    const groups = [], single = [];
    for (const [evidence, hits] of map) {
      const rows = hits.map((x) => ({ url: x.page.url, page: x.page, f: x.f }));
      const same = hits.every((x) => x.f.message === hits[0].f.message);
      if (evidence && hits.length === 1) single.push(...rows);
      else if (evidence) groups.push({ title: evidence, code: true, shared: true, hits: rows });
      else groups.push({ title: same ? hits[0].f.message : "Different on each page", hits: rows, say: same ? null : "message" });
    }
    if (single.length === 1) groups.push({ title: single[0].f.evidence, code: true, hits: single });
    else if (single.length) groups.push({ title: "Different on each page", hits: single, say: "evidence" });
    for (const g of groups) g.hits.sort((a, b) => RANK[a.f.status] - RANK[b.f.status] || a.page.score - b.page.score || a.url.localeCompare(b.url));
    return groups.sort((a, b) => b.hits.length - a.hits.length);
  };

  const issueDetail = (i) => {
    const groups = groupHits(i);
    const top = groups.find((g) => g.shared);
    const thing = (g) => (g.title.startsWith("<") ? "element" : "text");
    const hint = top && top.hits.length > 2 && top.hits.length >= i.urls.length / 2
      ? `${top.hits.length === i.urls.length ? `All ${num(i.urls.length)}` : `${num(top.hits.length)} of the ${num(i.urls.length)}`} pages have the same ${thing(top)}. One change in the shared template should clear them.` : null;

    const body = (g) => {
      const counted = g.hits.some((x) => x.f && elements(x.f) !== null);
      const table = h("div", { class: "lines hits" }, h("div", { class: "hit head small strong muted", "aria-hidden": "true" }, h("span", {}, "Page"), h("span", { class: "number" }, counted ? "Elements" : ""), h("span", { class: "number" }, "Page score"), h("span")));
      return showSome(table, g.hits, 5, (x) => {
        const n = x.f && elements(x.f);
        const inside = [h("span", { class: "grow" }, h("span", { class: "mono path" }, readable(x.url)), g.say && h("span", { class: `small muted ${g.say === "evidence" ? "clip" : ""}`, dir: "auto" }, g.say === "evidence" ? x.f.evidence : x.f.message)),
          h("span", { class: "small muted number" }, n !== null && n !== undefined && [n, h("span", { class: "narrow-inline" }, n === 1 ? " element" : " elements")]),
          h("span", { class: "number" }, x.page && chip(x.page.score))];
        return x.page ? h("a", { class: "hit", href: href("pages", { open: x.page.key }) }, inside, icon("chevron-right")) : h("div", { class: "hit" }, inside, h("span"));
      }, i.urls.every((u) => byUrl.has(u)) ? "page" : "address", i.urls.every((u) => byUrl.has(u)) ? "pages" : "addresses");
    };
    const head = (g) => h("div", { class: "grow" }, h("p", { class: `${g.code ? "mono" : "strong"} clip`, dir: "auto" }, g.title),
      h("p", { class: "small muted" }, `${g.shared ? `Same ${thing(g)} on ` : ""}${count(g.hits.length, "page")}`));
    const copyPages = (g) => copyButton("Copy pages", () => g.hits.map((x) => x.url).join("\n"));
    const card = (g, n) => {
      if (!n) return h("section", { class: "card" }, h("div", { class: "card-head" }, head(g), g.hits.length > 0 && copyPages(g)), g.hits.length > 0 && body(g));
      const box = h("details", { class: "card", ontoggle: () => { if (box.open && box.children.length === 1) box.append(body(g), h("div", { class: "card-foot" }, copyPages(g))); } },
        h("summary", { class: "card-head" }, head(g), icon("chevron-down")));
      return box;
    };
    return [
      h("div", { class: "detail-head" },
        h("div", { class: "title-row" }, badge(i.status), h("h2", { class: "h2 grow", tabindex: "-1", dir: "auto" }, i.title), copyButton("Copy for a ticket", () => ticket(i))),
        h("p", { dir: "auto" }, summary(i)), h("code", { class: "rule-id" }, i.id)),
      i.fix && h("section", { class: "how" }, h("h3", { class: "strong" }, "How to fix"), h("p", { dir: "auto" }, linked(i.fix)), hint && h("p", { class: "small" }, hint)),
      h("section", { class: "stack tight" }, h("h3", { class: "title" }, "Where it happens"), showSome(h("div", { class: "stack tight" }), groups, 20, (g) => card(g, groups.indexOf(g)), "group")),
    ].filter(Boolean);
  };

  // ---------- pages ----------

  const kind = (p) => (p.fail.length || p.failed ? "fail" : p.warn.length ? "warn" : "clean");
  const tally = (p) => {
    if (p.failed) return `${p.status ? `Status ${p.status}` : "No response"}, ${count(p.findings.length, "check")}`;
    const parts = [p.fail.length && `${p.fail.length} fail`, p.warn.length && `${p.warn.length} warn`, isUnrendered.has(p) && "not rendered"].filter(Boolean);
    return !p.fail.length && !p.warn.length ? ["Nothing to fix", ...parts].join(", ") : parts.join(", ");
  };
  const siteIn = (cat) => R.site.findings.filter((f) => f.category === cat && f.status !== "pass").sort((a, b) => RANK[a.status] - RANK[b.status]);

  const pagesView = () => split({
    noun: "page", label: "Page",
    sort: () => MENU([["", "Lowest score"], ["path", "Path, A to Z"]], at.p.sort || "", "Sort pages", (sort) => change({ sort }), "sort"),
    find: (p, q) => {
      const cat = p.cat;
      const inCat = (page) => [...page.fail, ...page.warn, ...page.info].filter((f) => f.category === cat);
      const worst = (page) => inCat(page).reduce((s, f) => (RANK[f.status] < RANK[s] ? f.status : s), "pass");
      const match = pages.filter((x) => !q || x.path.toLowerCase().includes(q) || x.url.toLowerCase().includes(q) || (x.title || "").toLowerCase().includes(q));
      const has = new Map(match.map((x) => [x, cat ? worst(x) : kind(x)]));
      const pool = cat && !p.all ? match.filter((x) => has.get(x) !== "pass") : match;
      const site = cat && !q ? siteIn(cat) : [];
      const siteIs = (s) => site.length > 0 && site[0].status === s;
      const kinds = cat ? STATUS : { fail: "Fail", warn: "Warn", clean: "Clean" };
      const shown = pool.filter((x) => !p.status || has.get(x) === p.status)
        .sort((a, b) => (p.sort !== "path" && a.score - b.score) || a.path.localeCompare(b.path));
      const items = shown.map((page) => ({ key: page.key, page }));
      if (site.length && (!p.status || siteIs(p.status))) items.unshift({ key: "site-wide", site });
      const rest = cat && match.length - match.filter((x) => has.get(x) !== "pass").length;
      return {
        filters: [["", "All", pool.length + (site.length ? 1 : 0)], ...Object.entries(kinds).map(([s, name]) => [s, name, pool.filter((x) => has.get(x) === s).length + siteIs(s)])],
        shown: items, hidden: pages.length,
        get: (key) => byKey.has(key) && { key, page: byKey.get(key) },
        row: (x, on) => {
          const attrs = { class: "row", href: href("pages", { ...p, pq: "", pcat: "", open: x.key }), "data-key": x.key, "aria-current": on && "true" };
          if (x.site) return h("a", attrs, badge(x.site[0].status), h("span", { class: "grow" }, h("span", { class: "strong" }, "Site-wide"), h("span", { class: "small muted" }, "Findings about the whole site")), h("span", { class: "small strong nowrap" }, count(x.site.length, "issue")), icon("chevron-right"));
          const f = cat && inCat(x.page);
          const text = !cat ? tally(x.page) : `${["fail", "warn", "info"].map((s) => [f.filter((y) => y.status === s).length, s]).filter(([n]) => n).map(([n, s]) => `${n} ${s}`).join(", ") || "Nothing to fix"} in ${catName(cat)}`;
          return h("a", attrs, h("span", { class: "grow" }, h("span", { class: "mono path" }, x.page.path), h("span", { class: "small muted" }, text)), chip(x.page.score));
        },
        foot: rest > 0 && !p.status && !q && h("div", { class: "hidden-pages small" }, h("span", { class: "grow muted" }, `${count(rest, "page has", "pages have")} nothing to fix in ${catName(cat)}`), textButton(p.all ? "Hide them" : "Show them", () => change({ all: p.all ? "" : "1" }))),
      };
    },
    detail: (x) => (x.site ? siteFindings(x.site) : pageDetail(x.page)),
  });

  const siteFindings = (found) => [
    h("div", { class: "detail-head" }, h("h2", { class: "h2", tabindex: "-1" }, "Site-wide"), h("p", { class: "muted" }, "These findings are about how the pages fit together, so they belong to the site and not to one page.")),
    ...found.map((f) => findingCard(f, { urls: f.urls, also: true }))];

  const pageDetail = (p) => {
    const p0 = at.p, todo = [...p.fail, ...p.warn];
    const tab = ["measurements", "passed"].includes(p0.tab) ? p0.tab : "fix";
    const tabs = [["fix", "To fix", todo.length], ["measurements", "Measurements", p.metrics.length], ["passed", "Passed", p.passed.length]];
    const fact = (k, v) => h("div", {}, h("dt", {}, k), h("dd", {}, v));
    const headBlock = h("div", { class: "detail-head" },
      h("div", { class: "title-row" }, chip(p.score), h("h2", { class: "h2 grow", tabindex: "-1" }, p.path),
        todo.length > 0 && copyButton(todo.length === 1 ? "Copy it" : `Copy all ${todo.length}`, () => todo.map((f) => findingText(f, [p.url])).join("\n\n"), { "aria-label": "Copy everything to fix on this page" }),
        web(p.url) && external(p.url, "Open page", "button")),
      p.title && h("p", { class: "muted", dir: "auto" }, p.title),
      h("dl", { class: "facts small" }, fact("Status", p.status || "None"), fact("Clicks from home", p.depth), fact("Response", `${num(p.response_ms)} ms`), fact("Size", `${num(Math.round(p.html_bytes / 1024))} KB${p.truncated ? ", cut at 10 MB" : ""}`)),
      p.redirect_chain.length > 0 && h("p", { class: "small muted" }, `Redirected ${count(p.redirect_chain.length, "time")} to ${readable(p.final_url)}`));
    if (p.failed) {
      return [headBlock, banner("fail", p.status ? `This page answered with status ${p.status}` : "This page did not answer",
        p.error && `${p.error.replace(/\.$/, "")}. `, "Nothing on it was checked. Open it in your browser to see if it works there.")];
    }
    const bar = h("div", { class: "tabs inner", role: "tablist", "aria-label": "Page details" }, tabs.map(([id, name, n]) =>
      h("a", { role: "tab", id: `page-tab-${id}`, "data-key": `page-tab-${id}`, href: href("pages", { ...p0, open: p.key, tab: id === "fix" ? "" : id }), "aria-selected": String(id === tab), "aria-controls": "page-panel", tabindex: id === tab ? "0" : "-1" }, name, h("span", { class: "small regular muted" }, num(n)))));
    bar.onkeydown = tabKeys;
    const body = { fix: toFix, measurements: measurements, passed: passedList }[tab](p, todo);
    return [headBlock, bar, h("div", { role: "tabpanel", id: "page-panel", "aria-labelledby": `page-tab-${tab}`, class: "stack tight" }, body)];
  };

  const toFix = (p, todo) => {
    const cat = at.p.cat, mine = (f) => !cat || f.category === cat;
    const show = todo.filter(mine), notes = p.info.filter(mine), other = todo.length - show.length;
    return [
      isUnrendered.has(p) && banner("warn", "Chrome could not render this page", "It has no speed or accessibility results in this run."),
      show.map((f) => findingCard(f, { page: p })),
      !show.length && empty("Nothing to fix", cat ? `This page has no failures or warnings in ${catName(cat)}.` : "This page has no failures and no warnings."),
      other > 0 && h("p", { class: "small muted" }, `${count(other, "more thing")} to fix on this page in other categories. `, h("a", { class: "link", href: href("pages", { open: p.key }) }, "Show all")),
      notes.length > 0 && h("details", { class: "notes", open: !show.length && Boolean(cat) }, h("summary", {}, icon("chevron-right"), count(notes.length, "note"), h("span", { class: "small muted regular" }, "They do not change the score.")),
        h("div", { class: "stack tight" }, notes.map((f) => findingCard(f, { page: p }))))];
  };

  const measurements = (p) => {
    const mode = at.p.m || "", test = { "": () => true, look: needsLook, values: (m) => !isTable(m), tables: isTable };
    const pool = p.metrics.filter(test[mode] || test[""]);
    const cats = CATS.filter((c) => pool.some((m) => m.category === c.id));
    const mcat = cats.some((c) => c.id === at.p.mcat) ? at.p.mcat : "";
    const values = [], tables = [];
    for (const c of cats.filter((c) => !mcat || c.id === mcat)) {
      const mine = pool.filter((m) => m.category === c.id), numbers = mine.filter((m) => !isTable(m));
      if (numbers.length) values.push({ el: valuesCard(c.name, numbers), size: 60 + sum(numbers, (m) => (m.note ? 54 : 36)) });
      tables.push(...mine.filter(isTable).map((m) => ({ el: tableCard(m, 5), size: 100 + 32 * Math.min(6, m.body.rows.length || 1) })));
    }
    const n = (f) => p.metrics.filter(f).length;
    return [h("div", { class: "filter-bar" },
      filters("Measurements", [["", "All", p.metrics.length], ["look", "Needs a look", n(needsLook)], ["values", "Values", n(test.values)], ["tables", "Tables", n(isTable)]], mode, (m) => change({ open: p.key, m, mcat: "" })),
      MENU([["", "All categories", num(pool.length)], ...cats.map((c) => [c.id, c.name, num(pool.filter((m) => m.category === c.id).length)])], mcat, "Measurement category", (c) => change({ open: p.key, mcat: c }), "measurement-category")),
      pool.length ? twoColumns(values, tables) : empty("No measurements here", mode === "look" ? "No value on this page is outside the good range." : "This page has none in this run.")];
  };

  const passedList = (p) => {
    const box = h("div");
    const draw = () => {
      const q = (at.p.pq || "").trim().toLowerCase(), cat = at.p.pcat;
      const show = p.passed.filter((f) => (!cat || f.category === cat) && (!q || `${f.title} ${f.message} ${f.rule_id}`.toLowerCase().includes(q)));
      box.replaceChildren(show.length ? h("ul", { class: "card" }, show.map(passedRow)) : empty(q ? `No passed check matches "${at.p.pq.trim()}"` : "No passed checks here", `${count(p.passed.length, "check")} passed on this page.`));
    };
    const cats = CATS.filter((c) => p.passed.some((f) => f.category === c.id));
    draw();
    onUpdate = draw;
    return [h("div", { class: "search-row" }, searchBox("Search passed checks", at.p.pq || "", (pq) => change({ open: p.key, pq })),
      MENU([["", "All categories", num(p.passed.length)], ...cats.map((c) => [c.id, c.name, num(p.passed.filter((f) => f.category === c.id).length)])], at.p.pcat || "", "Passed category", (pcat) => change({ open: p.key, pcat }), "passed-category")), box];
  };
  /** Redraws the passed list when only its own search or category changed. */
  let onUpdate = null;

  // ---------- site-wide ----------

  const siteView = () => {
    const box = h("div", { class: "scroll stack tight" });
    const found = R.site.findings.filter((f) => f.status !== "pass").sort((a, b) => RANK[a.status] - RANK[b.status]);
    const passed = R.site.findings.filter((f) => f.status === "pass"), metrics = R.site.metrics;
    const wide = (m) => m.body.columns.length > 3 || ["site/near-duplicates", "site/redirect-map"].includes(m.id);
    const heading = (title, text) => h("div", { class: "heading" }, h("h2", { class: "h2" }, title), h("p", { class: "small muted" }, text));
    box.update = () => {
      if (!R.site.findings.length && !metrics.length) {
        box.replaceChildren(empty("No site-wide checks in this run", "They need the whole site, so runs that skip Core SEO, Content, Links and Crawlability leave them out."));
        return;
      }
      const show = at.p.show || "", on = (s) => !show || show === s;
      const values = metrics.filter((m) => !isTable(m)), tables = metrics.filter(isTable);
      const side = on("measurements") ? tables.filter((m) => !wide(m)) : [];
      box.replaceChildren(
        filters("Site-wide", [["", "All", found.length + metrics.length + passed.length], ["fix", "To fix", found.length], ["measurements", "Measurements", metrics.length], ["passed", "Passed", passed.length]], show, (s) => change({ show: s })),
        h("div", { class: "with-side" },
          h("div", { class: "stack tight main" },
            on("fix") && [heading("To fix", "Findings about how pages fit together. They are on the Issues tab too."), found.length ? found.map((f) => findingCard(f, { urls: f.urls, also: true })) : h("section", { class: "card" }, empty("Nothing to fix", "Every site-wide check passed."))],
            on("measurements") && metrics.length > 0 && [heading("Measurements", "Numbers about the whole site. They never change the score."), values.length > 0 && valuesCard("Values", values), tables.filter(wide).map((m) => tableCard(m, 8))],
            on("passed") && passed.length > 0 && [heading("Passed", count(passed.length, "site-wide check")), h("ul", { class: "card" }, passed.map(passedRow))]),
          side.length > 0 && h("div", { class: "stack tight side" }, side.map((m) => tableCard(m, 8)))));
    };
    return box;
  };

  // ---------- changes ----------

  const changesView = () => {
    const c = R.changes, up = c.score_change;
    const card = (items, title, text, mark) => {
      if (!items.length) return null;
      const rules = new Map();
      for (const f of items) {
        if (!rules.has(f.rule_id)) rules.set(f.rule_id, []);
        rules.get(f.rule_id).push(f);
      }
      const rows = [...rules].sort((a, b) => RANK[a[1][0].status] - RANK[b[1][0].status] || b[1].length - a[1].length);
      return h("section", { class: "card" }, cardHead(title, text, null, mark), showSome(h("div", { class: "lines" }), rows, 12, ([id, all]) => {
        const urls = [...new Set(all.map((f) => f.url))], page = urls.length === 1 && byUrl.get(urls[0]);
        const link = page ? href("pages", { open: page.key }) : issueById.has(id) && href("issues", { open: id });
        const inside = [h("span", { class: "grow" }, h("span", { class: "strong", dir: "auto" }, all[0].title), h("code", { class: "rule-id" }, id)), h("span", { class: "small muted" }, urls.length === 1 ? readable(urls[0]) : count(urls.length, "page"))];
        return link ? h("a", { class: "change", href: link }, inside, icon("chevron-right")) : h("div", { class: "change" }, inside, h("span", { class: "gap" }));
      }, "issue"));
    };
    const same = !c.new_failures.length && !c.fixed.length;
    return h("div", { class: "with-side scroll" },
      h("div", { class: "stack main" },
        c.not_compared > 0 && banner("info", "These runs did not check the same things",
          `${count(c.not_compared, "issue was", "issues were")} left out here because the check ran in only one of the two runs. The score change still includes ${c.not_compared === 1 ? "it" : "them"}.`),
        card(c.new_failures, `${num(c.new_failures.length)} new`, `These were not there on ${since}. Look at them first.`, "bad"),
        card(c.fixed, `${num(c.fixed.length)} fixed`, `Gone since ${since}.`, "ok"),
        same && h("section", { class: "card" }, empty(`Same issues as ${since}`, "Nothing was fixed and nothing new came up."))),
      h("div", { class: "stack side" },
        h("section", { class: "card score-line padded-row" }, h("p", { class: `score-xl ${up > 0 ? "good" : up < 0 ? "poor" : ""}` }, up > 0 ? `+${up}` : String(up)),
          h("div", {}, h("p", { class: "title" }, `${run.score} to ${R.score}`), h("p", { class: "small muted" }, `${since} to ${date(R.generated_at)}`))),
        h("section", { class: "card" }, cardHead("Pages"), h("dl", { class: "lines" }, keyValue("Added", num(c.pages_added.length)), keyValue("Removed", num(c.pages_removed.length)), keyValue("In both runs", num(pages.length - c.pages_added.length))))));
  };

  // ---------- header, tabs and drawing ----------

  const where0 = `${count(pages.length, "page")} in ${duration(R.duration_ms)}`;
  const ranNames = ran.map((c) => c.name);
  const cover = !partial ? "" : `${ranNames.length > 3 ? `${ranNames.length} of ${CATS.length} categories` : `${list(ranNames)} only`}, `;
  $("site").append(chip(R.score), h("div", {}, h("h1", { class: "title" }, host),
    h("p", { class: "small muted" }, h("span", { class: "wide" }, `${date(R.generated_at)} at ${time(R.generated_at)}. ${cover}${where0}`), h("span", { class: "narrow-inline" }, `${date(R.generated_at)}. ${count(pages.length, "page")}`))));
  document.title = `${host}, SiteVet report, ${date(R.generated_at)}`;

  const TAB = {
    overview: ["Overview", 0, overview],
    issues: ["Issues", issues.length, issuesView],
    pages: ["Pages", pages.length, pagesView],
    site: ["Site-wide", R.site.findings.filter((f) => f.status !== "pass").length, siteView],
    changes: ["Changes", R.changes ? R.changes.new_failures.length + R.changes.fixed.length : 0, changesView],
  };
  const last = {};
  function tabKeys(e) {
    const all = [...e.currentTarget.children], i = all.indexOf(document.activeElement);
    const to = { ArrowRight: (i + 1) % all.length, ArrowLeft: (i - 1 + all.length) % all.length, Home: 0, End: all.length - 1 }[e.key];
    if (i < 0 || to === undefined) return;
    e.preventDefault();
    all[to].focus();
    all[to].click();
  }
  $("tabs").append(...TABS.map((id) => h("a", { role: "tab", id: `tab-${id}`, "data-key": `tab-${id}`, "aria-controls": "panel" }, TAB[id][0], TAB[id][1] > 0 && h("span", { class: "small regular muted" }, num(TAB[id][1])))));
  $("tabs").onkeydown = tabKeys;

  let view, shownTab, listAt = 0;
  const draw = () => {
    const before = at, wasOpen = view?.classList.contains("open");
    const focus = document.activeElement?.dataset?.key;
    at = read();
    last[at.tab] = location.hash;
    // On a small screen the list and the open item are two screens: remember where the list was.
    if (narrow.matches && before.tab === at.tab && !wasOpen) listAt = scrollY;
    if (shownTab !== at.tab) {
      shownTab = at.tab;
      onUpdate = null;
      view = TAB[at.tab][2]();
      $("panel").replaceChildren(view);
      $("panel").setAttribute("aria-labelledby", `tab-${at.tab}`);
      for (const id of TABS) {
        const a = $(`tab-${id}`), on = id === at.tab;
        a.setAttribute("aria-selected", String(on));
        a.tabIndex = on ? 0 : -1;
        if (on) {
          const bar = $("tabs");
          bar.scrollLeft = a.offsetLeft - bar.offsetLeft - (bar.clientWidth - a.offsetWidth) / 2;
        }
      }
      scrollTo(0, 0);
    }
    for (const id of TABS) $(`tab-${id}`).href = id === at.tab ? `#${id}` : last[id] || `#${id}`;
    const shown = view.querySelector(".detail")?.dataset.open;
    view.update?.();
    onUpdate?.();
    const detail = view.querySelector(".detail"), isOpen = view.classList.contains("open");
    if (detail && detail.dataset.open !== shown) detail.scrollTop = 0;
    if (focus && document.activeElement === document.body) document.querySelector(`[data-key="${CSS.escape(focus)}"]`)?.focus({ preventScroll: true });
    if (narrow.matches && before.tab === at.tab && detail && isOpen !== wasOpen) {
      if (isOpen) {
        scrollTo(0, 0);
        detail.querySelector("h2")?.focus({ preventScroll: true });
      } else {
        scrollTo(0, listAt);
        if (before.p.open) view.querySelector(`.rows [data-key="${CSS.escape(before.p.open)}"]`)?.focus({ preventScroll: true });
      }
    } else if (!narrow.matches && shown === undefined && at.p.open) {
      view.querySelector(".rows [aria-current]")?.scrollIntoView({ block: "center" });
    }
  };
  history.scrollRestoration = "manual";
  addEventListener("hashchange", draw);
  draw();

  // "/" goes to the search, C opens the category menu.
  addEventListener("keydown", (e) => {
    if (e.metaKey || e.ctrlKey || e.altKey || $("copy-box").open || /^(INPUT|TEXTAREA|SELECT|OPTION)$/.test(e.target.tagName)) return;
    const box = e.key === "/" ? view.querySelector(".list input") : e.key.toLowerCase() === "c" ? view.querySelector(".tools .search-row select") : null;
    if (!box || !box.offsetParent) return;
    e.preventDefault();
    box.focus();
    if (box.matches("select")) try { box.showPicker(); } catch { /* It has the focus, so Space opens it. */ }
  });

  // ---------- theme ----------

  const stored = (v) => {
    try {
      return v ? localStorage.setItem("sitevet-theme", v) : localStorage.getItem("sitevet-theme");
    } catch {
      return null;
    }
  };
  const saved = stored();
  if (saved === "dark" || saved === "light") root.dataset.theme = saved;
  $("theme").onclick = () => {
    const dark = root.dataset.theme ? root.dataset.theme === "dark" : matchMedia("(prefers-color-scheme: dark)").matches;
    root.dataset.theme = dark ? "light" : "dark";
    stored(root.dataset.theme);
  };

  // ---------- print ----------

  // Whatever tab is open, the paper gets the overview and then every issue with its fix.
  addEventListener("beforeprint", () => {
    const sheet = overview();
    sheet.classList.remove("scroll");
    $("print").replaceChildren(
      h("header", {}, h("h1", { class: "h2" }, host), h("p", { class: "small muted" }, `SiteVet report, ${date(R.generated_at)} at ${time(R.generated_at)}. ${cover}${where0}`)),
      sheet,
      problems.length ? h("section", { class: "stack tight" }, h("h2", { class: "h2" }, "What to fix"), problems.map((i) =>
        h("article", { class: "card finding" }, h("div", { class: "finding-head" }, badge(i.status), h("h3", { class: "title grow", dir: "auto" }, i.title), h("code", { class: "rule-id" }, i.id)),
          h("p", { dir: "auto" }, summary(i)), i.fix && h("p", { class: "fix small" }, h("span", { class: "accent strong" }, "How to fix"), h("span", { dir: "auto" }, i.fix)),
          i.urls.length > 0 && h("p", { class: "mono" }, i.urls.slice(0, 15).map(readable).join(", "), i.urls.length > 15 && `, and ${num(i.urls.length - 15)} more`)))) : "");
  });
  addEventListener("afterprint", () => $("print").replaceChildren());
})();
