(() => {
  const f = NuxivaFamily.list({ icon: "gauge" });
  NuxivaDesk.register("pressure_drop", { headline: f.headline, render: f.render });
})();
