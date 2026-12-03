(() => {
  const f = NuxivaFamily.list({ icon: "home" });
  NuxivaDesk.register("mower_status", { headline: f.headline, render: f.render });
})();
