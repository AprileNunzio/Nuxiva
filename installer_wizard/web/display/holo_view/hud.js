(() => {
  const STYLES = ["solid", "hologram", "blueprint"];
  const EDGE_ANGLE = 28;
  const LOOK = {
    hologram: { edge: 0x5ef2ff, fill: 0.13, ring: 0x5ef2ff, background: 0x020a14 },
    blueprint: { edge: 0x66ff9e, fill: 0, ring: 0x66ff9e, background: 0x02110a },
  };
  const FLOOR = -1.18;

  function create(THREE, scene, holders, restyle, assetPieces, restyleAsset) {
    const st = { style: "solid", rings: null, background: scene.background };

    function rings() {
      const group = new THREE.Group();
      [[0.9, 0.93], [1.35, 1.37], [1.9, 1.93]].forEach(([inner, outer], index) => {
        const mesh = new THREE.Mesh(
          new THREE.RingGeometry(inner, outer, 128),
          new THREE.MeshBasicMaterial({ color: 0x5ef2ff, transparent: true, opacity: 0.5 - index * 0.12, side: THREE.DoubleSide, depthWrite: false, blending: THREE.AdditiveBlending }),
        );
        mesh.rotation.x = -Math.PI / 2;
        mesh.userData.speed = (index % 2 ? -1 : 1) * (0.25 + index * 0.1);
        group.add(mesh);
      });
      group.position.y = FLOOR;
      scene.add(group);
      return group;
    }

    function edgesFor(mesh, store, look) {
      let lines = store.edges;
      if (!lines) {
        lines = new THREE.LineSegments(
          new THREE.EdgesGeometry(mesh.geometry, EDGE_ANGLE),
          new THREE.LineBasicMaterial({ color: look.edge, transparent: true, opacity: 0.92, depthWrite: false, blending: THREE.AdditiveBlending }),
        );
        mesh.add(lines);
        store.edges = lines;
      }
      lines.material.color.set(look.edge);
      lines.visible = true;
      return lines;
    }

    function restore(holder) {
      const { mesh, edges } = holder.userData;
      if (edges) edges.visible = false;
      mesh.visible = true;
      mesh.material.blending = THREE.NormalBlending;
      restyle(holder);
    }

    function refreshAsset(look) {
      const pieces = assetPieces ? assetPieces() : [];
      if (!pieces.length) return;
      for (const piece of pieces) {
        const mesh = piece.mesh;
        if (!look) {
          if (piece.edges) piece.edges.visible = false;
          mesh.visible = true;
          continue;
        }
        edgesFor(mesh, piece, look);
        mesh.visible = look.fill > 0;
        for (const m of piece.materials) {
          if (!m) continue;
          if (m.userData.holoOpacity === undefined) {
            m.userData.holoOpacity = { t: m.transparent, o: m.opacity, d: m.depthWrite, b: m.blending };
          }
          Object.assign(m, { transparent: true, opacity: look.fill, depthWrite: false, blending: THREE.AdditiveBlending });
          m.needsUpdate = true;
        }
      }
      if (!look && restyleAsset) restyleAsset();
    }

    function refresh() {
      const look = LOOK[st.style];
      for (const holder of holders()) {
        if (!look) {
          restore(holder);
          continue;
        }
        const { mesh } = holder.userData;
        edgesFor(mesh, holder.userData, look);
        mesh.visible = look.fill > 0;
        Object.assign(mesh.material, { transparent: true, opacity: look.fill, depthWrite: false, blending: THREE.AdditiveBlending });
        mesh.material.needsUpdate = true;
      }
      refreshAsset(look);
      if (look && !st.rings) st.rings = rings();
      if (st.rings) {
        st.rings.visible = Boolean(look);
        if (look) st.rings.children.forEach((ring) => ring.material.color.set(look.ring));
      }
      scene.background = look ? new THREE.Color(look.background) : st.background;
    }

    function set(name) {
      st.style = STYLES.includes(name) ? name : "solid";
      refresh();
      return st.style;
    }

    function next() {
      return set(STYLES[(STYLES.indexOf(st.style) + 1) % STYLES.length]);
    }

    function tick(dt) {
      if (!st.rings || !st.rings.visible) return;
      for (const ring of st.rings.children) ring.rotation.z += ring.userData.speed * dt;
    }

    function drop() {
      for (const holder of holders()) {
        const { edges } = holder.userData;
        if (!edges) continue;
        edges.geometry.dispose();
        edges.material.dispose();
        holder.userData.mesh.remove(edges);
        holder.userData.edges = null;
      }
      for (const piece of (assetPieces ? assetPieces() : [])) {
        if (!piece.edges) continue;
        piece.edges.geometry.dispose();
        piece.edges.material.dispose();
        piece.mesh.remove(piece.edges);
        piece.edges = null;
      }
    }

    return Object.freeze({ set, next, refresh, tick, drop, style: () => st.style });
  }

  window.NuxivaHoloHud = Object.freeze({ create, STYLES });
})();
