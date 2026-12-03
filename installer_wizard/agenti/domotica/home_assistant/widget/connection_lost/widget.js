(() => {
  const f = NuxivaFamily.list({ icon: "network" });
  NuxivaDesk.register("connection_lost", { headline: f.headline, render: f.render });
})();
