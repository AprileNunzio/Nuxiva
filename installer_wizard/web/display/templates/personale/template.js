(() => {
  const P = window.NuxivaPersonale;
  const mount = () => P.engine.start();
  const unmount = () => P.engine.stop();
  window.NuxivaTemplates.register("personale", { mount, unmount });
})();
