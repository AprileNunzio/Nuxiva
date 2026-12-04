(() => {
  const GLOW = 0.55;

  function create(THREE, camera, host, holders, T) {
    const caster = new THREE.Raycaster();
    const point = new THREE.Vector2();
    const world = new THREE.Vector3();
    const st = { holder: null, glow: null, isolated: false, card: null, button: null, name: null, info: null, group: null, tag: null };

    function buildCard() {
      const card = document.createElement("div");
      card.className = "holo-callout";
      const name = document.createElement("b");
      const info = document.createElement("span");
      const group = document.createElement("small");
      group.className = "holo-callout-group";
      const tag = document.createElement("em");
      tag.className = "holo-callout-tag";
      const button = document.createElement("button");
      button.type = "button";
      button.className = "holo-callout-action";
      button.addEventListener("click", (event) => {
        event.stopPropagation();
        toggleIsolate();
      });
      card.append(group, name, tag, info, button);
      host.appendChild(card);
      Object.assign(st, { card, name, info, button, group, tag });
    }

    function paint() {
      if (!st.holder) return;
      const { part } = st.holder.userData;
      st.name.textContent = part.label || part.name || "";
      st.info.textContent = part.info || "";
      st.info.hidden = !part.info;
      st.group.textContent = part.group || "";
      st.group.hidden = !part.group;
      st.tag.textContent = part.hypothesis ? T("holo_hypothesis") : "";
      st.tag.hidden = !part.hypothesis;
      st.button.textContent = T(st.isolated ? "holo_restore" : "holo_isolate");
      st.card.hidden = false;
    }

    function glow(holder, on) {
      const { material } = holder.userData.mesh;
      if (on) {
        st.glow = { holder, color: material.emissive.clone(), intensity: material.emissiveIntensity };
        material.emissive.set(0x5ef2ff);
        material.emissiveIntensity = GLOW;
      } else if (st.glow && st.glow.holder === holder) {
        material.emissive.copy(st.glow.color);
        material.emissiveIntensity = st.glow.intensity;
        st.glow = null;
      }
    }

    function showAll() {
      for (const holder of holders()) holder.visible = true;
      st.isolated = false;
    }

    function clear() {
      if (st.holder) glow(st.holder, false);
      showAll();
      st.holder = null;
      if (st.card) st.card.hidden = true;
    }

    function select(holder) {
      if (!holder) return clear();
      if (st.holder === holder) return;
      const keepIsolation = st.isolated;
      if (st.holder) glow(st.holder, false);
      st.holder = holder;
      glow(holder, true);
      if (keepIsolation) isolate(holder);
      paint();
    }

    function sameSet(target, holder) {
      const group = target.userData.part.group;
      return holder === target || (Boolean(group) && holder.userData.part.group === group);
    }

    function isolate(target) {
      for (const holder of holders()) holder.visible = sameSet(target, holder);
      st.isolated = true;
    }

    function toggleIsolate() {
      if (!st.holder) return;
      if (st.isolated) showAll();
      else isolate(st.holder);
      paint();
    }

    function pick(x, y, width, height) {
      point.set((x / width) * 2 - 1, -(y / height) * 2 + 1);
      caster.setFromCamera(point, camera);
      const meshes = holders().filter((h) => h.visible).map((h) => h.userData.mesh);
      const hit = caster.intersectObjects(meshes, false)[0];
      if (!hit) return null;
      return holders().find((h) => h.userData.mesh === hit.object) || null;
    }

    function tap(x, y, width, height) {
      if (!st.card) buildCard();
      const hit = pick(x, y, width, height);
      if (hit) select(hit);
      else clear();
      return hit;
    }

    function place(width, height) {
      if (!st.holder || !st.card || st.card.hidden) return;
      st.holder.getWorldPosition(world);
      world.project(camera);
      const hidden = world.z > 1;
      st.card.style.display = hidden ? "none" : "";
      const x = Math.max(8, Math.min(width - 8, ((world.x + 1) / 2) * width));
      const y = Math.max(8, Math.min(height - 8, ((1 - world.y) / 2) * height));
      st.card.style.transform = `translate(${x}px, ${y}px)`;
    }

    return Object.freeze({
      tap, clear, place, toggleIsolate,
      selected: () => st.holder,
      isolated: () => st.isolated,
    });
  }

  window.NuxivaHoloSelect = Object.freeze({ create });
})();
