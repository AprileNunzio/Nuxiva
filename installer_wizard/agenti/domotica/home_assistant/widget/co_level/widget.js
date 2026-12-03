(() => {
  const f = NuxivaFamily.list({ icon: "alert" });
  NuxivaDesk.register("co_level", { headline: f.headline, render: f.render });
})();
