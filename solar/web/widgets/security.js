(function () {
  const { request, el, button } = window.SolarPanel;

  function section(title, ...nodes) {
    const box = el("section", "row column");
    box.appendChild(el("strong", "", title));
    for (const node of nodes) box.appendChild(node);
    return box;
  }

  function kv(label, value) {
    const node = el("div", "kv");
    node.append(el("span", "k", label), el("span", "v", String(value)));
    return node;
  }

  function when(ms, locale) {
    return new Date(ms).toLocaleString(locale);
  }

  async function audit(ctx) {
    const { t, session } = ctx;
    const data = await request("GET", "/api/audit", session);
    const badge = el("span", data.verdict.ok ? "pill on" : "pill bad", t(data.verdict.ok ? "audit.intact" : "audit.broken"));
    const list = el("div", "log");
    for (const entry of data.entries.slice().reverse()) {
      list.appendChild(kv(when(entry.ts_ms, ctx.locale) + " · " + entry.action, entry.target));
    }
    return section(t("audit.title"), kv(t("audit.entries"), data.verdict.count), badge, list);
  }

  async function certificate(ctx) {
    const { t, session } = ctx;
    const info = await request("GET", "/api/tls", session);
    const nodes = [kv(t("tls.expires"), when(info.not_after_ms, ctx.locale)), kv(t("tls.days"), info.days_left), kv(t("tls.generation"), info.generation)];
    if (info.expiring) nodes.push(el("p", "error", t("tls.expiring")));
    nodes.push(button(t("tls.rotate"), async () => {
      try {
        await request("POST", "/api/tls/rotate", session, {});
        ctx.refresh();
      } catch (failure) {
        ctx.fail(failure);
      }
    }));
    return section(t("tls.title"), ...nodes);
  }

  async function metrics(ctx) {
    const { t, session } = ctx;
    const m = await request("GET", "/api/metrics", session);
    return section(
      t("metrics.title"),
      kv(t("metrics.uptime"), m.uptime_s + " s"),
      kv(t("metrics.requests"), m.requests),
      kv(t("metrics.errors"), m.status.client_error + " / " + m.status.server_error),
      kv(t("metrics.latency"), m.latency_ms.average + " ms"),
      kv(t("metrics.p95"), m.latency_ms.p95_bucket + " ms"),
    );
  }

  function download(name, text) {
    const link = document.createElement("a");
    link.href = URL.createObjectURL(new Blob([text], { type: "application/octet-stream" }));
    link.download = name;
    link.click();
    URL.revokeObjectURL(link.href);
  }

  async function backups(ctx) {
    const { t, session } = ctx;
    const { backups: names } = await request("GET", "/api/backups", session);
    const out = el("div");
    const nodes = [out];
    nodes.push(button(t("backup.create"), async () => {
      try {
        const made = await request("POST", "/api/backups/create", session, {});
        const warn = el("div", "invite");
        warn.appendChild(el("p", "sub", t("backup.key_hint")));
        const field = el("input");
        field.readOnly = true;
        field.value = made.recovery_key;
        field.setAttribute("aria-label", t("backup.key"));
        warn.append(field, button(t("backup.download"), () => download(made.name, made.blob)));
        out.replaceChildren(warn);
        field.select();
      } catch (failure) {
        ctx.fail(failure);
      }
    }));
    const key = el("input");
    key.placeholder = t("backup.key");
    key.autocomplete = "off";
    key.setAttribute("aria-label", t("backup.key"));
    nodes.push(key);
    for (const name of names.slice().reverse()) {
      nodes.push(button(t("backup.restore") + " " + new Date(Number(name.replace(".nxb", ""))).toLocaleString(ctx.locale), async () => {
        if (!window.confirm(t("backup.confirm"))) return;
        try {
          await request("POST", "/api/backups/restore", session, { name, key: key.value });
          ctx.refresh();
          ctx.notice("backup.restored");
        } catch (failure) {
          ctx.fail(failure);
        }
      }));
    }
    return section(t("backup.title"), ...nodes);
  }

  async function render(host, ctx) {
    const parts = [];
    for (const build of [metrics, audit, certificate, backups]) {
      try {
        parts.push(await build(ctx));
      } catch (failure) {
        if (failure.status === 401) throw failure;
      }
    }
    host.replaceChildren(...parts);
  }

  window.SolarSecurity = { render };
})();
