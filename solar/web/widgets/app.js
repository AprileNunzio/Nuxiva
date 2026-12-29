(function () {
  const SUPPORTED = ["it", "en", "fr", "es"];
  const POLL_MS = 1000;
  const $ = (id) => document.getElementById(id);
  const state = { lang: "en", dict: {}, session: null, timer: null, snapshot: null, data: null, tab: "widgets", me: null, invite: null };

  function t(key) {
    return Object.prototype.hasOwnProperty.call(state.dict, key) ? state.dict[key] : key;
  }

  function pickLanguage() {
    const saved = window.localStorage.getItem("solar.lang");
    const wanted = saved || (navigator.language || "en").slice(0, 2).toLowerCase();
    return SUPPORTED.includes(wanted) ? wanted : "en";
  }

  async function loadLanguage(lang) {
    const response = await fetch("/i18n/" + lang + ".json");
    if (!response.ok) throw new Error("i18n");
    state.dict = await response.json();
    state.lang = lang;
    window.localStorage.setItem("solar.lang", lang);
    document.documentElement.lang = lang;
    $("lang").value = lang;
    for (const node of document.querySelectorAll("[data-i18n]")) {
      node.textContent = t(node.dataset.i18n);
    }
    if (state.snapshot) paint();
    if (state.session && state.tab !== "widgets") renderPanel(true);
  }

  function show(id, visible) {
    $(id).hidden = !visible;
  }

  function setStatus(key) {
    const status = $("status");
    status.hidden = !key;
    status.textContent = key ? t(key) : "";
  }

  function paint() {
    window.SolarRender.sync($("stage"), state.snapshot, { t, locale: state.lang, data: state.data });
  }

  async function poll() {
    try {
      const headers = { "X-Session": state.session };
      const [layout, data] = await Promise.all([fetch("/api/widgets", { headers }), fetch("/api/data", { headers })]);
      if (layout.status === 401 || data.status === 401) return logout();
      if (!layout.ok || !data.ok) throw new Error("http");
      const snapshot = await layout.json();
      if (snapshot.error) {
        window.SolarRender.reset($("stage"));
        state.snapshot = null;
        return setStatus("apps.widgets_stopped");
      }
      state.snapshot = snapshot;
      state.data = await data.json();
      setStatus("");
      paint();
    } catch (error) {
      setStatus("status.offline");
    }
  }

  function inviteFromUrl() {
    const match = /^#invite=([0-9a-f]{48})$/.exec(window.location.hash);
    return match ? match[1] : null;
  }

  async function enter(session) {
    state.session = session;
    window.sessionStorage.setItem("solar.session", session);
    window.history.replaceState(null, "", window.location.pathname);
    show("login", false);
    show("logout", true);
    show("add-device", true);
    try {
      state.me = await window.SolarPanel.request("GET", "/api/users/me", session);
    } catch (failure) {
      return logout();
    }
    const can = (permission) => state.me.role === "admin" || state.me.permissions.includes(permission);
    $("tabs").querySelector('[data-tab="users"]').hidden = !can("users.manage");
    $("tabs").querySelector('[data-tab="security"]').hidden = !can("audit.read") && !can("metrics.read") && !can("backup.run");
    show("tabs", true);
    selectTab("widgets");
    poll();
    state.timer = window.setInterval(poll, POLL_MS);
  }

  function selectTab(tab) {
    state.tab = tab;
    for (const node of $("tabs").querySelectorAll("button")) {
      node.setAttribute("aria-pressed", String(node.dataset.tab === tab));
    }
    show("stage", tab === "widgets");
    show("panel", tab !== "widgets");
    if (tab !== "widgets") renderPanel(true);
  }

  async function renderPanel(full) {
    const ctx = {
      t,
      session: state.session,
      admin: state.me && state.me.role === "admin",
      locale: state.lang,
      notice: (key) => setStatus(key),
      fail: (failure) => setStatus(failure.status === 429 ? "login.limited" : failure.name === "NotAllowedError" ? "login.cancelled" : "login.denied"),
      refresh: () => renderPanel(true),
      softRefresh: () => undefined,
    };
    try {
      const tab = state.tab;
      const host = document.createElement("div");
      if (state.tab === "apps") await window.SolarPanel.renderApps(host, ctx);
      if (state.tab === "users") await window.SolarPanel.renderUsers(host, ctx);
      if (state.tab === "security") await window.SolarSecurity.render(host, ctx);
      if (tab === state.tab) $("panel").replaceChildren(...host.childNodes);
      setStatus("");
    } catch (failure) {
      if (failure.status === 401) return logout();
      setStatus("status.offline");
    }
  }

  function logout() {
    window.clearInterval(state.timer);
    window.sessionStorage.removeItem("solar.session");
    state.session = null;
    state.snapshot = null;
    state.data = null;
    state.me = null;
    window.SolarRender.reset($("stage"));
    for (const id of ["stage", "panel", "tabs", "logout", "add-device"]) show(id, false);
    show("login", true);
    refreshLogin();
    setStatus("");
  }

  function showError(key) {
    const error = $("login-error");
    error.textContent = t(key);
    error.hidden = false;
  }

  function errorKey(failure) {
    if (failure && failure.status === 429) return "login.limited";
    if (failure && failure.name === "NotAllowedError") return "login.cancelled";
    return "login.denied";
  }

  async function login() {
    $("login-error").hidden = true;
    try {
      const body = await window.SolarWebAuthn.login();
      enter(body.session);
    } catch (failure) {
      showError(errorKey(failure));
    }
  }

  async function bootstrap() {
    $("login-error").hidden = true;
    try {
      const body = await window.SolarWebAuthn.bootstrap($("admin-name").value);
      enter(body.session);
    } catch (failure) {
      showError(errorKey(failure));
      refreshLogin();
    }
  }

  async function acceptInvite() {
    $("login-error").hidden = true;
    try {
      const body = await window.SolarWebAuthn.register({ "X-Invite": state.invite });
      enter(body.session);
    } catch (failure) {
      showError(errorKey(failure));
    }
  }

  async function addDevice() {
    try {
      await window.SolarWebAuthn.register({ "X-Session": state.session });
      setStatus("status.device_added");
    } catch (failure) {
      setStatus("login.denied");
    }
  }

  async function refreshLogin() {
    for (const id of ["passkey-login", "bootstrap", "invite", "closed"]) show(id, false);
    if (!window.SolarWebAuthn.supported) return showError("login.unsupported");
    try {
      state.invite = inviteFromUrl();
      if (state.invite) {
        const who = await window.SolarWebAuthn.inviteCheck(state.invite);
        $("invite-hello").textContent = t("invite.hello").replace("{name}", who.name);
        return show("invite", true);
      }
    } catch (failure) {
      showError("invite.invalid");
    }
    try {
      const info = await window.SolarWebAuthn.status();
      show("passkey-login", info.enrolled);
      show("bootstrap", info.bootstrap);
      show("closed", !info.enrolled && !info.bootstrap);
    } catch (failure) {
      showError("status.offline");
    }
  }

  function toggleFullscreen() {
    if (document.fullscreenElement) {
      document.exitFullscreen();
    } else {
      document.documentElement.requestFullscreen().catch(() => setStatus("status.fullscreen_denied"));
    }
  }

  document.addEventListener("fullscreenchange", () => {
    document.body.classList.toggle("full", Boolean(document.fullscreenElement));
  });

  document.addEventListener("DOMContentLoaded", async () => {
    $("passkey-login").addEventListener("click", login);
    $("bootstrap-go").addEventListener("click", bootstrap);
    $("invite-go").addEventListener("click", acceptInvite);
    for (const node of document.querySelectorAll("#tabs button")) {
      node.addEventListener("click", () => selectTab(node.dataset.tab));
    }
    $("add-device").addEventListener("click", addDevice);
    $("logout").addEventListener("click", logout);
    $("fullscreen").addEventListener("click", toggleFullscreen);
    $("lang").addEventListener("change", (e) => loadLanguage(e.target.value));
    await loadLanguage(pickLanguage());
    const saved = window.sessionStorage.getItem("solar.session");
    if (saved) enter(saved);
    else await refreshLogin();
  });
})();
