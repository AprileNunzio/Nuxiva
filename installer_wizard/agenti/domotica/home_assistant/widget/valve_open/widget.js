(() => {
  const f = NuxivaFamily.list({ icon: "drop" });
  NuxivaDesk.register("valve_open", { headline: f.headline, render: f.render });
})();
