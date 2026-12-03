(() => {
  const f = NuxivaFamily.list({ icon: "drop" });
  NuxivaDesk.register("ph_off", { headline: f.headline, render: f.render });
})();
