(function () {
  async function request(method, path, session, body, retried) {
    const response = await fetch(path, {
      method,
      headers: { "X-Session": session, "Content-Type": "application/json" },
      body: body === undefined ? undefined : JSON.stringify(body),
    });
    const payload = await response.json().catch(() => ({}));
    if (response.status === 403 && payload.error === "solar.error.reauth" && !retried) {
      await window.SolarWebAuthn.reauth(session);
      return request(method, path, session, body, true);
    }
    if (!response.ok) {
      const error = new Error(payload.error || "http");
      error.status = response.status;
      error.key = payload.error;
      throw error;
    }
    return payload;
  }

  function el(tag, className, text) {
    const node = document.createElement(tag);
    if (className) node.className = className;
    if (text !== undefined) node.textContent = text;
    return node;
  }

  function button(label, handler, className) {
    const node = el("button", className, label);
    node.type = "button";
    node.addEventListener("click", handler);
    return node;
  }

  function row(...parts) {
    const node = el("div", "row");
    for (const part of parts) node.appendChild(part);
    return node;
  }

  function inviteLink(token) {
    return window.location.origin + "/#invite=" + token;
  }

  function showInvite(host, t, token) {
    const box = el("div", "invite");
    box.appendChild(el("p", "sub", t("users.invite_hint")));
    const field = el("input");
    field.readOnly = true;
    field.value = inviteLink(token);
    field.setAttribute("aria-label", t("users.invite_link"));
    box.appendChild(field);
    host.replaceChildren(box);
    field.select();
  }

  const PERMISSIONS = ["users.manage", "apps.control", "audit.read", "backup.run", "metrics.read", "tls.rotate"];

  function showPermissions(host, ctx, user) {
    const { t, session } = ctx;
    const box = el("div", "invite");
    box.appendChild(el("strong", "", user.name));
    const boxes = [];
    for (const permission of PERMISSIONS) {
      const label = el("label", "check");
      const input = el("input");
      input.type = "checkbox";
      input.checked = user.permissions.includes(permission);
      input.value = permission;
      boxes.push(input);
      label.append(input, document.createTextNode(" " + t("perm." + permission)));
      box.appendChild(label);
    }
    box.appendChild(button(t("users.save"), async () => {
      try {
        const permissions = boxes.filter((b) => b.checked).map((b) => b.value);
        await request("POST", "/api/users/permissions", session, { id: user.id, permissions });
        ctx.refresh();
      } catch (failure) {
        ctx.fail(failure);
      }
    }));
    host.replaceChildren(box);
  }

  async function renderApps(host, ctx) {
    const { t, session, admin } = ctx;
    const { apps } = await request("GET", "/api/apps", session);
    const list = el("div", "list");
    for (const app of apps) {
      const running = app.state === "running";
      const info = el("div", "grow");
      info.appendChild(el("strong", "", t(app.name_key)));
      info.appendChild(el("span", "sub", " v" + app.version + " · " + t("apps.kind." + app.kind)));
      info.appendChild(el("div", "sub", app.capabilities.map((c) => t("cap." + c)).join(", ")));
      const state = el("span", running ? "pill on" : "pill", t(running ? "apps.running" : "apps.stopped"));
      const items = [info, state];
      if (admin) {
        items.push(button(t(running ? "apps.stop" : "apps.start"), async () => {
          await request("POST", "/api/apps/" + (running ? "stop" : "start"), session, { id: app.id }).catch((e) => ctx.fail(e));
          ctx.refresh();
        }));
      }
      list.appendChild(row(...items));
    }
    host.replaceChildren(list);
  }

  async function renderUsers(host, ctx) {
    const { t, session } = ctx;
    const { me, users } = await request("GET", "/api/users", session);
    const form = el("form", "row");
    const name = el("input");
    name.required = true;
    name.maxLength = 48;
    name.placeholder = t("users.name");
    name.setAttribute("aria-label", t("users.name"));
    const role = el("select");
    for (const value of ["user", "admin"]) {
      const option = el("option", "", t("users.role." + value));
      option.value = value;
      role.appendChild(option);
    }
    const out = el("div");
    const submit = el("button", "", t("users.create"));
    submit.type = "submit";
    form.append(name, role, submit);
    form.addEventListener("submit", async (event) => {
      event.preventDefault();
      try {
        const created = await request("POST", "/api/users", session, { name: name.value, role: role.value });
        showInvite(out, t, created.invite);
        name.value = "";
        ctx.softRefresh();
      } catch (failure) {
        ctx.fail(failure);
      }
    });
    const list = el("div", "list");
    for (const user of users) {
      const info = el("div", "grow");
      info.appendChild(el("strong", "", user.name));
      info.appendChild(el("span", "sub", " · " + t("users.role." + user.role) + " · " + user.identity));
      info.appendChild(el("div", "sub", t("users.devices") + ": " + user.devices + (user.invite_pending ? " · " + t("users.invite_pending") : "")));
      const items = [info, button(t("users.new_invite"), async () => {
        try {
          const invite = await request("POST", "/api/users/invite", session, { id: user.id });
          showInvite(out, t, invite.invite);
          ctx.softRefresh();
        } catch (failure) {
          ctx.fail(failure);
        }
      })];
      if (user.role !== "admin") {
        items.push(button(t("users.permissions"), () => showPermissions(out, ctx, user)));
      }
      if (user.id !== me) {
        items.push(button(t("users.delete"), async () => {
          if (!window.confirm(t("users.confirm_delete"))) return;
          try {
            await request("POST", "/api/users/delete", session, { id: user.id });
            ctx.refresh();
          } catch (failure) {
            ctx.fail(failure);
          }
        }, "danger"));
      }
      list.appendChild(row(...items));
    }
    host.replaceChildren(form, out, list);
  }

  window.SolarPanel = { request, el, button, row, renderApps, renderUsers };
})();
