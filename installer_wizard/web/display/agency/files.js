(() => {
  const T = (key, params) => window.PageText.t("web/display", key, params);
  const CATS = [
    { id: "all", key: "agency_files_all" },
    { id: "document", key: "agency_files_documents" },
    { id: "image", key: "agency_files_images" },
    { id: "model3d", key: "agency_files_3d" },
    { id: "web", key: "agency_files_web" },
    { id: "code", key: "agency_files_code" },
  ];
  const BADGE = { document: "DOC", image: "IMG", model3d: "3D", web: "WEB", code: "CODE" };

  function make(tag, cls, key, params) {
    const node = document.createElement(tag);
    if (cls) node.className = cls;
    if (key) window.PageText.bind(node, key, params);
    return node;
  }

  function formatSize(bytes) {
    const n = Number(bytes) || 0;
    if (n < 1024) return `${n} B`;
    if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} KB`;
    return `${(n / (1024 * 1024)).toFixed(2)} MB`;
  }

  function renderCsv(text) {
    const table = make("table", "ag-csv-table");
    const lines = String(text || "").split(/\r?\n/).filter((l) => l.trim()).slice(0, 120);
    lines.forEach((line, idx) => {
      const tr = document.createElement("tr");
      const cells = line.split(/,(?=(?:[^"]*"[^"]*")*[^"]*$)/);
      cells.slice(0, 12).forEach((raw) => {
        const cell = document.createElement(idx === 0 ? "th" : "td");
        cell.textContent = raw.trim().replace(/^"|"$/g, "");
        tr.appendChild(cell);
      });
      table.appendChild(tr);
    });
    return table;
  }

  function renderMarkdown(text) {
    const wrap = make("div", "ag-doc-body");
    const lines = String(text || "").split(/\r?\n/);
    let inCode = false;
    let codeBuf = [];
    const flushCode = () => {
      if (!codeBuf.length) return;
      const pre = make("pre", "ag-code-pre");
      pre.textContent = codeBuf.join("\n");
      wrap.appendChild(pre);
      codeBuf = [];
    };
    lines.forEach((line) => {
      if (line.trim().startsWith("```")) {
        if (inCode) flushCode();
        inCode = !inCode;
        return;
      }
      if (inCode) { codeBuf.push(line); return; }
      const trimmed = line.trim();
      if (!trimmed) return;
      const h = trimmed.match(/^(#{1,3})\s+(.*)$/);
      if (h) {
        const el = make("h4", `ag-doc-h ag-doc-h${h[1].length}`);
        el.textContent = h[2];
        wrap.appendChild(el);
        return;
      }
      if (/^[-*]\s+/.test(trimmed)) {
        const li = make("p", "ag-doc-li");
        li.textContent = `• ${trimmed.replace(/^[-*]\s+/, "")}`;
        wrap.appendChild(li);
        return;
      }
      const p = make("p", "ag-doc-p");
      p.textContent = trimmed;
      wrap.appendChild(p);
    });
    flushCode();
    return wrap;
  }

  function create(workspace, actions) {
    const modal = make("section", "ag-file-modal");
    modal.hidden = true;
    const head = make("div", "ag-drawer-head");
    const titles = make("div", "ag-drawer-titles");
    const mTitle = make("h3");
    const mMeta = make("p");
    titles.append(mTitle, mMeta);
    const closeBtn = make("button", "ag-btn ag-btn-sm", "agency_close");
    closeBtn.type = "button";
    head.append(titles, closeBtn);
    const body = make("div", "ag-file-preview");
    modal.append(head, body);
    workspace.appendChild(modal);

    let activeProjectId = null;
    let activeFilePath = "";
    let activeCat = "all";

    closeBtn.addEventListener("click", () => { modal.hidden = true; body.replaceChildren(); });

    async function launch3d(btn) {
      if (!activeProjectId) return;
      if (btn) btn.disabled = true;
      let ok = false;
      try {
        if (actions && typeof actions.open3d === "function") {
          ok = await actions.open3d(activeProjectId, activeFilePath);
        } else {
          const res = await fetch(`/api/agency/board/${encodeURIComponent(activeProjectId)}/open-3d`, {
            method: "POST",
            credentials: "same-origin",
            cache: "no-store",
            headers: { "Content-Type": "application/json", "X-Nuxiva-Request": "1" },
            body: JSON.stringify({ path: String(activeFilePath || "") }),
          });
          const data = res.ok ? await res.json() : null;
          ok = Boolean(data && data.ok);
          if (ok) {
            const closeBoard = document.querySelector("#agency-board .ag-close");
            if (closeBoard) closeBoard.click();
          }
        }
      } catch (err) {
        ok = false;
      }
      if (btn) btn.disabled = false;
      if (ok) modal.hidden = true;
    }

    async function previewFile(projectId, file) {
      activeProjectId = projectId;
      activeFilePath = file.path || "";
      mTitle.textContent = file.name;
      mMeta.textContent = `${file.path} · ${formatSize(file.size)}`;
      modal.hidden = false;
      body.replaceChildren(make("p", "ag-muted", "agency_files_loading"));

      const encId = encodeURIComponent(projectId);
      const encPath = encodeURIComponent(file.path);

      if (file.kind === "image") {
        const img = make("img", "ag-preview-img");
        img.alt = file.name;
        img.src = `/api/agency/board/${encId}/file?path=${encPath}&mode=raw`;
        body.replaceChildren(img);
        return;
      }

      if (file.kind === "web") {
        const frame = make("iframe", "ag-preview-frame");
        frame.setAttribute("sandbox", "allow-scripts allow-forms");
        frame.setAttribute("referrerpolicy", "no-referrer");
        frame.title = file.name;
        frame.src = `/api/agency/board/${encId}/site/${file.path.split("/").map(encodeURIComponent).join("/")}`;
        body.replaceChildren(frame);
        return;
      }

      if (file.kind === "model3d") {
        const box = make("div", "ag-preview-3d-card");
        box.append(make("p", "ag-thought-text", "agency_files_3d_hint"));
        const launch = make("button", "ag-btn ag-btn-brain", "agency_files_open_3d");
        launch.type = "button";
        launch.addEventListener("click", () => launch3d(launch));
        box.appendChild(launch);
        body.replaceChildren(box);
        return;
      }

      if (file.ext === "pdf") {
        const frame = make("iframe", "ag-preview-frame");
        frame.title = file.name;
        frame.src = `/api/agency/board/${encId}/file?path=${encPath}&mode=raw`;
        body.replaceChildren(frame);
        return;
      }

      try {
        const res = await fetch(`/api/agency/board/${encId}/file?path=${encPath}&mode=json`, {
          credentials: "same-origin",
          cache: "no-store",
        });
        if (!res.ok) throw new Error(String(res.status));
        const data = await res.json();
        body.replaceChildren();
        if (file.ext === "csv") {
          body.appendChild(renderCsv(data.text || ""));
        } else if (file.ext === "md") {
          body.appendChild(renderMarkdown(data.text || ""));
        } else {
          const pre = make("pre", "ag-code-pre");
          pre.textContent = data.text || "";
          body.appendChild(pre);
        }
        if (data.truncated) body.appendChild(make("p", "ag-muted", "agency_files_truncated"));
      } catch (err) {
        body.replaceChildren(make("p", "ag-muted", "agency_files_error"));
      }
    }

    function renderDrawer(drawer, project, onClose) {
      activeProjectId = project.id;
      const files = Array.isArray(project.files) ? project.files : [];
      const counts = project.file_counts || { total: files.length, document: 0, image: 0, model3d: 0, web: 0, code: 0 };
      drawer.replaceChildren();

      const head = make("div", "ag-drawer-head");
      const badge = make("span", "ag-avatar-badge is-brain");
      badge.textContent = String(counts.total || files.length);
      const hgroup = make("div", "ag-drawer-titles");
      hgroup.append(make("h3", "", "agency_files_title"), make("p", "", "agency_files_sub"));
      const close = make("button", "ag-btn ag-btn-sm", "agency_close");
      close.type = "button";
      close.addEventListener("click", onClose);
      head.append(badge, hgroup, close);

      const filterBar = make("div", "ag-file-cats");
      const listBox = make("div", "ag-file-list");

      function drawList() {
        listBox.replaceChildren();
        const visible = activeCat === "all" ? files : files.filter((f) => f.kind === activeCat);
        if (!visible.length) {
          listBox.appendChild(make("p", "ag-muted", "agency_files_empty"));
          return;
        }
        visible.forEach((file) => {
          const row = make("button", "ag-file-row");
          row.type = "button";
          const kindBadge = make("span", `ag-file-kind ag-kind-${file.kind}`);
          kindBadge.textContent = BADGE[file.kind] || "FILE";
          const info = make("div", "ag-file-info");
          const name = make("b"); name.textContent = file.name;
          const meta = make("small"); meta.textContent = `${file.path} · ${formatSize(file.size)}`;
          info.append(name, meta);
          const cta = make("span", "ag-file-cta", file.kind === "model3d" ? "agency_files_open_3d" : "agency_files_preview");
          row.append(kindBadge, info, cta);
          row.addEventListener("click", () => previewFile(project.id, file));
          listBox.appendChild(row);
        });
      }

      CATS.forEach((cat) => {
        const n = cat.id === "all" ? files.length : Number(counts[cat.id] || 0);
        const btn = make("button", `ag-tab${activeCat === cat.id ? " is-active" : ""}`);
        btn.type = "button";
        const lbl = make("span", "", cat.key);
        const cnt = make("small", "ag-tab-count"); cnt.textContent = String(n);
        btn.append(lbl, cnt);
        btn.addEventListener("click", () => {
          activeCat = cat.id;
          Array.from(filterBar.children).forEach((el, idx) => el.classList.toggle("is-active", CATS[idx].id === activeCat));
          drawList();
        });
        filterBar.appendChild(btn);
      });

      drawList();
      drawer.append(head, filterBar, listBox);
    }

    function hide() {
      modal.hidden = true;
      body.replaceChildren();
    }

    return { renderDrawer, previewFile, hide };
  }

  window.NuxivaAgencyFiles = { create, T };
})();
