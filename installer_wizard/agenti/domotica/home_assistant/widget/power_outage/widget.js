(() => {
  const f = NuxivaFamily.list({ icon: "bolt" });
  NuxivaDesk.register("power_outage", { headline: f.headline, render: f.render });
})();
