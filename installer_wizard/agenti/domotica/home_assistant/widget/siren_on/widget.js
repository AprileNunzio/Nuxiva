(() => {
  const f = NuxivaFamily.list({ icon: "alert" });
  NuxivaDesk.register("siren_on", { headline: f.headline, render: f.render });
})();
