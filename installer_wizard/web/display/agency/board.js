(() => {
  const D = window.NuxivaDisplay;
  const T = (key, params) => window.PageText.t("web/display", key, params);
  const POLL_MS = 3000, IDLE_POLL_MS = 15000;
  const st = { open: false, focus: null, timer: 0, data: null, offline: false, seq: 0, filter: "all" };
  const TABS = [
    { id: "all", key: "agency_tab_all", match: () => true },
    { id: "active", key: "agency_tab_active", match: (p) => !p.archived && ["running", "planning", "waiting_user"].includes(p.status) },
    { id: "completed", key: "agency_tab_completed", match: (p) => !p.archived && ["completed", "done"].includes(p.status) },
    { id: "paused", key: "agency_tab_paused", match: (p) => !p.archived && p.status === "paused" },
    { id: "closed", key: "agency_tab_closed", match: (p) => p.archived || ["cancelled", "failed"].includes(p.status) },
  ];
  const root = document.getElementById("agency-board");
  if (!D || !root) return;

  const make = (tag, cls, key, params) => {
    const node = document.createElement(tag);
    if (cls) node.className = cls;
    if (key) window.PageText.bind(node, key, params);
    return node;
  };

  const sky = make("canvas", "ag-sky");
  const galaxyBox = make("div", "ag-galaxy");
  const head = make("header", "ag-head");
  const titles = make("div", "ag-titles");
  titles.append(make("h2", "ag-title", "agency_title"), make("p", "ag-sub", "agency_sub"));
  const agents = make("span", "ag-chip ag-agents");
  const tools = make("span", "ag-chip ag-tools");
  const close = make("button", "ag-btn ag-close", "agency_close"); close.type = "button";
  head.append(titles, agents, tools, close);
  const tabsBar = make("nav", "ag-tabs");
  tabsBar.setAttribute("role", "tablist");
  const tabButtons = {};
  TABS.forEach((tab) => {
    const btn = make("button", `ag-tab${tab.id === st.filter ? " is-active" : ""}`);
    btn.type = "button";
    btn.setAttribute("role", "tab");
    btn.setAttribute("aria-selected", String(tab.id === st.filter));
    const label = make("span", "", tab.key);
    const count = make("small", "ag-tab-count");
    count.textContent = "0";
    btn.append(label, count);
    btn.addEventListener("click", () => {
      st.filter = tab.id;
      Object.entries(tabButtons).forEach(([id, entry]) => {
        const active = id === st.filter;
        entry.btn.classList.toggle("is-active", active);
        entry.btn.setAttribute("aria-selected", String(active));
      });
      if (st.data) renderOverview(st.data);
    });
    tabsBar.appendChild(btn);
    tabButtons[tab.id] = { btn, count, match: tab.match };
  });
  const planets = make("div", "ag-planets");
  const notice = make("p", "ag-notice");
  const hint = make("p", "ag-hint", "agency_hint");
  galaxyBox.append(head, tabsBar, planets, notice, hint);
  const viewRoot = make("section", "ag-view"); viewRoot.hidden = true;
  root.append(sky, galaxyBox, viewRoot);

  const galaxy = window.NuxivaAgencyGalaxy.create(sky, planets, (id) => openProject(id));
  const view = window.NuxivaAgencyView.create(viewRoot, {
    back: () => backToGalaxy(),
    control: (id, action) => control(id, action),
    remove: (id) => removeProject(id),
    open3d: (id, path) => open3d(id, path),
    taskAction: (projectId, taskId, action, payload) => taskAction(projectId, taskId, action, payload),
    answerQuestion: (projectId, questionId, answer) => answerQuestion(projectId, questionId, answer),
  });

  async function request(path, options = {}) {
    const res = await fetch(path, { credentials: "same-origin", cache: "no-store", ...options,
      headers: { "Content-Type": "application/json", "X-Nuxiva-Request": "1", ...(options.headers || {}) } });
    if (!res.ok) throw new Error(String(res.status));
    return res.json();
  }

  function renderOverview(data) {
    st.data = data;
    const all = Array.isArray(data.projects) ? data.projects : [];
    window.PageText.bind(agents, "agency_agents", { running: data.agents.running, parallel: data.agents.parallel });
    window.PageText.bind(tools, "agency_tools", { n: data.tools });
    Object.values(tabButtons).forEach((entry) => {
      entry.count.textContent = String(all.filter(entry.match).length);
    });
    const activeTab = tabButtons[st.filter] || tabButtons.all;
    const visible = all.filter(activeTab.match);
    galaxy.update(visible);
    notice.hidden = visible.length > 0 && !st.offline;
    if (st.offline) window.PageText.bind(notice, "agency_offline");
    else if (!all.length) window.PageText.bind(notice, "agency_empty");
    else if (!visible.length) window.PageText.bind(notice, "agency_tab_empty");
  }

  async function refresh() {
    try {
      if (st.focus) view.render(await request(`/api/agency/board/${encodeURIComponent(st.focus)}`));
      else { st.offline = false; renderOverview(await request("/api/agency/board")); }
    } catch (err) {
      if (!st.focus) { st.offline = true; renderOverview(st.data || { agents: { running: 0, parallel: 0 }, tools: 0, projects: [] }); }
    }
  }

  function schedule() {
    clearTimeout(st.timer);
    if (!st.open) return;
    st.timer = setTimeout(async () => { await refresh(); schedule(); }, document.hidden ? IDLE_POLL_MS : POLL_MS);
  }

  function open() {
    if (st.open) return;
    st.open = true;
    root.hidden = false;
    document.body.classList.add("agency-open");
    galaxy.start();
    refresh().then(schedule);
    close.focus({ preventScroll: true });
  }

  function shut() {
    st.open = false; st.focus = null;
    clearTimeout(st.timer);
    galaxy.stop();
    galaxy.calm(false);
    root.hidden = true; viewRoot.hidden = true; galaxyBox.hidden = false;
    document.body.classList.remove("agency-open");
  }

  async function openProject(id) {
    if (!id) return;
    open();
    st.focus = id;
    galaxy.calm(true);
    galaxyBox.hidden = true; viewRoot.hidden = false;
    await refresh();
    schedule();
  }

  function backToGalaxy() {
    st.focus = null;
    galaxy.calm(false);
    viewRoot.hidden = true; galaxyBox.hidden = false;
    refresh().then(schedule);
  }

  async function control(id, action) {
    try { view.render(await request(`/api/agency/board/${encodeURIComponent(id)}/${action}`, { method: "POST", body: "{}" })); return true; }
    catch (err) { return false; }
  }

  async function removeProject(id) {
    try {
      const overview = await request(`/api/agency/board/${encodeURIComponent(id)}`, { method: "DELETE" });
      backToGalaxy();
      renderOverview(overview);
      return true;
    } catch (err) {
      return false;
    }
  }

  async function open3d(id, path = "") {
    try {
      const res = await request(`/api/agency/board/${encodeURIComponent(id)}/open-3d`, {
        method: "POST",
        body: JSON.stringify({ path: String(path || "") }),
      });
      if (res && res.ok) shut();
      return Boolean(res && res.ok);
    } catch (err) {
      return false;
    }
  }

  async function taskAction(projectId, taskId, action, payload = {}) {
    try {
      const path = `/api/agency/board/${encodeURIComponent(projectId)}/tasks/${encodeURIComponent(taskId)}/${encodeURIComponent(action)}`;
      view.render(await request(path, { method: "POST", body: JSON.stringify(payload || {}) }));
      return true;
    } catch (err) { return false; }
  }

  async function answerQuestion(projectId, questionId, answer) {
    try {
      const path = `/api/agency/board/${encodeURIComponent(projectId)}/questions/${encodeURIComponent(questionId)}/answer`;
      view.render(await request(path, { method: "POST", body: JSON.stringify({ answer: String(answer || "") }) }));
      return true;
    } catch (err) { return false; }
  }

  function plain(text) {
    return String(text || "").normalize("NFD").replace(/[̀-ͯ]/g, "").toLowerCase();
  }

  function find(name) {
    const words = plain(name).split(/[^a-z0-9]+/).filter((w) => w.length > 2);
    const projects = (st.data && st.data.projects) || [];
    let best = null, score = 0;
    projects.forEach((p) => {
      const hay = plain(p.title);
      const s = words.filter((w) => hay.includes(w)).length;
      if (s > score) { best = p; score = s; }
    });
    return best;
  }

  function pattern(key) {
    const source = T(key);
    if (!source) return null;
    try { return new RegExp(source, "iu"); } catch (err) { return null; }
  }

  function say(key, params, lang) {
    const text = T(key, params);
    if (!text) return;
    D.$("you").textContent = "";
    D.typeInto(D.$("say"), text);
    if (D.speak) D.speak(text, lang);
  }

  async function voice(text, lang) {
    const create = pattern("agency_cmd_create");
    const made = create && create.exec(text);
    if (made && made.groups && made.groups.goal && made.groups.goal.trim().length >= 8) {
      try {
        await request("/api/agency/board/projects", { method: "POST", body: JSON.stringify({ goal: text.trim().slice(0, 2000) }) });
        open(); say("agency_started", {}, lang);
      } catch (err) { say("agency_offline", {}, lang); }
      return true;
    }
    const opened = pattern("agency_cmd_open");
    const hit = opened && opened.exec(text);
    if (hit && hit.groups && hit.groups.name) {
      if (!st.data) await request("/api/agency/board").then((d) => { st.data = d; }).catch(() => {});
      const project = find(hit.groups.name);
      if (project) { await openProject(project.id); say("agency_opened", { title: project.title }, lang); }
      else say("agency_not_found_say", {}, lang);
      return true;
    }
    const showing = pattern("agency_cmd_show");
    if (showing && showing.test(text)) { open(); if (st.focus) backToGalaxy(); say("agency_shown", {}, lang); return true; }
    if (!st.open) return false;
    const closing = pattern("agency_cmd_close");
    if (closing && closing.test(text)) { run("close"); return true; }
    const current = view.current;
    for (const action of ["pause", "resume"]) {
      const re = pattern(`agency_cmd_${action}`);
      if (st.focus && current && re && re.test(text)) {
        if (await control(current.id, action)) say(`agency_${action}d_say`, {}, lang);
        return true;
      }
    }
    for (const [key, delta] of [["agency_cmd_next", 1], ["agency_cmd_prev", -1]]) {
      const re = pattern(key);
      if (re && re.test(text)) { run(delta > 0 ? "next" : "prev"); return true; }
    }
    return false;
  }

  const ask = D.ask;
  D.ask = async (text, lang, heard = {}) => {
    D.lastInteraction = Date.now();
    if (typeof text === "string" && text.length <= 600 && await voice(text, lang)) return;
    return ask(text, lang, heard);
  };

  const setMode = D.setMode;
  D.setMode = (mode) => { if (st.open && mode !== "face") shut(); return setMode(mode); };

  function run(action) {
    if (action === "next" || action === "prev") {
      const id = galaxy.step(action === "next" ? 1 : -1);
      if (st.focus && id) openProject(id);
    } else if (action === "open") openProject(galaxy.selected);
    else if (action === "back") backToGalaxy();
    else if (action === "close") shut();
    else if (action === "toggle") {
      const cur = view.current;
      if (st.focus && cur && ["running", "paused"].includes(cur.status)) {
        control(cur.id, cur.status === "paused" ? "resume" : "pause");
      }
    }
  }

  window.addEventListener("nuxiva-hand-gesture", (event) => {
    if (!st.open || !event.detail) return;
    const action = window.NuxivaAgencyInput.fromGesture(event.detail.gesture, Boolean(st.focus));
    if (action) run(action);
  });

  window.addEventListener("keydown", (event) => {
    if (!st.open) return;
    const action = window.NuxivaAgencyInput.fromKey(event, Boolean(st.focus));
    if (!action) return;
    event.preventDefault();
    run(action);
  });

  close.addEventListener("click", shut);
  const button = document.getElementById("btn-agency");
  if (button) button.addEventListener("click", () => { D.lastInteraction = Date.now(); if (st.open) shut(); else open(); });
  document.addEventListener("visibilitychange", () => { if (st.open && !document.hidden) refresh(); });

  const ID = /^[a-z0-9][a-z0-9_-]{0,63}$/;

  function sync(intent) {
    if (!intent || typeof intent !== "object" || !Number.isInteger(intent.seq) || intent.seq <= st.seq) return;
    st.seq = intent.seq;
    D.lastInteraction = Date.now();
    if (intent.view === "close") shut();
    else if (intent.view === "project" && ID.test(intent.id || "")) openProject(intent.id);
    else if (intent.view === "galaxy") { open(); if (st.focus) backToGalaxy(); }
  }

  D.agency = { open, close: shut, openProject, sync, run };
})();
