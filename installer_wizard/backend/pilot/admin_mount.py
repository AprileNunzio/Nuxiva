def mount_admin_extras(app, log) -> None:
    try:
        from server.web.features.computer_control.api import router as computer_control_router
    except ImportError as exc:
        log.error("Router computer_control non caricato: %s", exc)
    else:
        app.include_router(computer_control_router)

    try:
        from server.core.games_scanner.api import router as games_scanner_router
        app.include_router(games_scanner_router)
    except Exception as exc:
        log.warning("Router games_scanner non caricato: %s", exc)

    try:
        try:
            from pilot import router as pilot_router
        except ImportError:
            from installer_wizard.backend.pilot import router as pilot_router
        app.include_router(pilot_router)
    except Exception as exc:
        log.warning("Router pilot non caricato: %s", exc)
