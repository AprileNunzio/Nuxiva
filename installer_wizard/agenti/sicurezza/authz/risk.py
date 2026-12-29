from enum import IntEnum

import native_core


class Risk(IntEnum):
    INFO = 0
    HOME = 1
    PERSONAL = 2
    FILES = 3
    CRITICAL = 4


NAMES = {r.name.lower(): r for r in Risk}

TOOLS: dict[str, Risk] = {
    "now": Risk.INFO, "calculate": Risk.INFO, "mech_check": Risk.INFO, "elec_power_check": Risk.INFO, "thermal_check": Risk.INFO, "wire_check": Risk.INFO, "fluid_check": Risk.INFO, "mcu_check": Risk.INFO, "joint_check": Risk.INFO, "body_check": Risk.INFO, "meeting_run": Risk.INFO, "meeting_hold": Risk.INFO, "meeting_minutes": Risk.INFO, "project_build": Risk.INFO, "holo_bom": Risk.INFO, "holo_show": Risk.HOME, "holo_view": Risk.HOME, "holo_mode": Risk.HOME, "holo_export_3mf": Risk.HOME, "holo_export_step": Risk.HOME, "holo_look": Risk.PERSONAL, "holo_recreate": Risk.HOME, "list_widgets": Risk.INFO, "avatar_catalog": Risk.INFO, "list_models": Risk.INFO, "cloud_catalog": Risk.INFO,
    "team_roster": Risk.INFO, "agent_info": Risk.INFO, "agent_inbox": Risk.INFO, "agent_valuta": Risk.INFO, "ceo_overview": Risk.INFO, "list_automations": Risk.INFO,
    "list_tasks": Risk.INFO, "list_custom_tools": Risk.INFO, "music_now": Risk.INFO, "music_search": Risk.INFO,
    "music_outputs": Risk.INFO, "list_timers": Risk.INFO, "set_timer": Risk.HOME, "cancel_timer": Risk.HOME,
    "list_reminders": Risk.PERSONAL, "set_reminder": Risk.PERSONAL, "cancel_reminder": Risk.PERSONAL,
    "what_i_am_doing": Risk.HOME, "team_health": Risk.HOME, "nuxiva_ideas": Risk.HOME, "nuxiva_proactive": Risk.HOME,
    "what_i_learned": Risk.PERSONAL, "show_map": Risk.HOME,
    "show_widget": Risk.HOME, "show_image": Risk.HOME, "show_gallery": Risk.HOME, "show_web": Risk.HOME, "show_feed": Risk.HOME, "hide_widget": Risk.HOME, "move_widget": Risk.HOME, "avatar": Risk.HOME,
    "show_model": Risk.HOME, "run_automation": Risk.FILES, "toggle_automation": Risk.FILES, "emit_event": Risk.FILES,
    "agent_tell": Risk.FILES, "agent_ask": Risk.HOME, "ceo_delegate": Risk.FILES, "close_camera": Risk.HOME, "music_control": Risk.HOME,
    "music_play": Risk.HOME,
    "ha_get_state": Risk.HOME, "ha_call_service": Risk.HOME, "ha_list_entities": Risk.PERSONAL,
    "ha_ask_assist": Risk.PERSONAL, "ha_energy_consumption": Risk.HOME, "ha_devices_by_room": Risk.HOME,
    "tv_list_channels": Risk.INFO, "tv_get_epg": Risk.INFO, "tv_list_tuners": Risk.INFO,
    "tv_play_channel": Risk.HOME, "tv_scan_tuner": Risk.HOME,
    "tv_add_tuner": Risk.CRITICAL, "tv_set_vpn_policy": Risk.CRITICAL,
    "sport_list_events": Risk.INFO, "sport_get_live_scores": Risk.INFO,
    "sport_get_standings": Risk.INFO, "sport_get_tv_channels": Risk.INFO,
    "brain_list_models": Risk.INFO, "brain_test_prompt": Risk.HOME,
    "brain_assign_agent_model": Risk.CRITICAL, "brain_assign_device_model": Risk.CRITICAL,
    **{f"board_{n}": Risk.HOME for n in ("callout", "chart", "chemistry", "clear", "close", "draw", "formula", "image",
                                         "language", "lesson", "look", "mark", "new_page", "open", "physics", "plot",
                                         "solve", "table", "write")},
    "find_contact": Risk.PERSONAL, "list_dir": Risk.PERSONAL, "read_file": Risk.PERSONAL, "find_files": Risk.PERSONAL,
    "file_info": Risk.PERSONAL, "camera_events": Risk.PERSONAL, "camera_overview": Risk.PERSONAL,
    "list_cameras": Risk.PERSONAL, "open_camera": Risk.PERSONAL, "firewall_status": Risk.PERSONAL, "firewall_trusted": Risk.PERSONAL, "firewall_incidents": Risk.PERSONAL, "firewall_show_view": Risk.PERSONAL, "firewall_hide_view": Risk.PERSONAL, "vpn_status": Risk.PERSONAL, "proxmox_status": Risk.PERSONAL,
    "who_is": Risk.PERSONAL, "person_profile": Risk.PERSONAL, "person_learn": Risk.PERSONAL, "person_mood": Risk.PERSONAL,
    "medico_parametri": Risk.PERSONAL,
    "stop_red_alert": Risk.HOME, "red_alert": Risk.CRITICAL, "studio_voices": Risk.INFO, "transcribe_audio": Risk.PERSONAL, "studio_design_voice": Risk.HOME, "speak_to_file": Risk.FILES,
    "write_file": Risk.FILES, "make_dir": Risk.FILES, "copy": Risk.FILES, "move": Risk.FILES, "zip": Risk.FILES,
    "create_site": Risk.FILES, "create_3d": Risk.FILES, "create_document": Risk.FILES, "copy_to_share": Risk.FILES,
    "camera_photo": Risk.FILES, "create_widget": Risk.FILES, "delete_widget": Risk.FILES,
    "send_email": Risk.CRITICAL, "share_folder": Risk.CRITICAL, "delete": Risk.CRITICAL, "packages": Risk.CRITICAL,
    "rpa_run": Risk.CRITICAL, "run_command": Risk.CRITICAL, "http_get": Risk.CRITICAL,
    "create_automation": Risk.CRITICAL, "schedule_task": Risk.CRITICAL, "cancel_task": Risk.CRITICAL,
    "run_task_now": Risk.CRITICAL, "agent_set": Risk.CRITICAL,
    "camera_motion": Risk.CRITICAL, "create_feature": Risk.CRITICAL, "agent_nuovo": Risk.CRITICAL, "delete_feature": Risk.CRITICAL,
    "create_tool": Risk.CRITICAL, "delete_tool": Risk.CRITICAL, "firewall_block": Risk.CRITICAL, "firewall_trust": Risk.CRITICAL, "firewall_defend": Risk.CRITICAL, "firewall_defense_revoke": Risk.CRITICAL, "firewall_untrust": Risk.CRITICAL,
    "firewall_unblock": Risk.CRITICAL, "vpn_connect": Risk.CRITICAL, "vpn_disconnect": Risk.CRITICAL, "proxmox_power": Risk.CRITICAL,
    "football_scores": Risk.INFO, "football_table": Risk.INFO, "football_team": Risk.INFO, "apt_upgradable": Risk.INFO,
    "sport_query": Risk.HOME, "web_research": Risk.HOME, "software_connect_mcp": Risk.FILES, "bom_quote": Risk.HOME, "software_discover": Risk.FILES, "openscad_run": Risk.FILES, "octave_run": Risk.FILES, "libreoffice_run": Risk.FILES, "kicad_run": Risk.FILES, "inkscape_run": Risk.FILES, "graphviz_run": Risk.FILES, "freecad_run": Risk.FILES, "ffmpeg_run": Risk.FILES, "calculix_run": Risk.FILES, "blender_run": Risk.FILES, "software_list": Risk.INFO, "software_plan": Risk.INFO, "software_install": Risk.FILES, "software_guide": Risk.INFO, "software_remove": Risk.FILES, "software_history": Risk.INFO, "software_run": Risk.FILES, "consulenza_profili": Risk.INFO, "processi_advise": Risk.HOME, "ricerca_advise": Risk.HOME, "didattica_advise": Risk.HOME, "tutor_add_cards": Risk.PERSONAL, "tutor_next": Risk.PERSONAL, "tutor_answer": Risk.PERSONAL, "tutor_rate": Risk.PERSONAL, "tutor_progress": Risk.PERSONAL, "agenda_add_calendar": Risk.PERSONAL, "agenda_list": Risk.PERSONAL, "agenda_free_slots": Risk.PERSONAL, "agenda_invite": Risk.PERSONAL, "social_prepare": Risk.INFO, "social_plan": Risk.INFO, "social_publish": Risk.HOME, "mission_start": Risk.HOME, "mission_status": Risk.INFO, "mission_control": Risk.HOME, "artigianato_advise": Risk.HOME, "moda_advise": Risk.HOME, "video_advise": Risk.HOME, "suono_advise": Risk.HOME, "grafica_advise": Risk.HOME, "scrittura_advise": Risk.HOME, "marketing_advise": Risk.HOME, "finanza_advise": Risk.HOME, "strategia_advise": Risk.HOME, "legale_advise": Risk.HOME, "qualita_advise": Risk.HOME, "conformita_advise": Risk.HOME, "agronomia_advise": Risk.HOME, "dati_advise": Risk.HOME, "servizi_cloud_advise": Risk.HOME, "interfacce_advise": Risk.HOME, "architettura_software_advise": Risk.HOME, "plc_advise": Risk.HOME, "design_industriale_advise": Risk.HOME, "fabbricazione_advise": Risk.HOME, "simulazione_advise": Risk.HOME, "interni_advise": Risk.HOME, "urbanistica_advise": Risk.HOME, "architettura_advise": Risk.HOME, "circuit_check": Risk.INFO, "link_check": Risk.INFO, "pcb_check": Risk.INFO, "pcb_export": Risk.FILES, "chem_check": Risk.INFO, "pack_check": Risk.INFO, "civil_check": Risk.INFO, "cost_check": Risk.INFO, "hvac_check": Risk.INFO, "energy_check": Risk.INFO, "schedule_check": Risk.INFO, "part_sourcing": Risk.HOME, "structure_check": Risk.INFO, "control_check": Risk.INFO, "weld_check": Risk.INFO, "harness_check": Risk.INFO, "fleet_find": Risk.INFO, "dev_new": Risk.FILES, "dev_write": Risk.FILES, "nvr_status": Risk.INFO, "nvr_cerca_eventi": Risk.PERSONAL, "camera_ptz": Risk.HOME, "camera_recording": Risk.HOME, "camera_retention": Risk.HOME, "camera_look": Risk.PERSONAL, "camera_privacy": Risk.HOME, "camera_arm": Risk.HOME, "camera_preset": Risk.HOME, "camera_zone": Risk.HOME, "camera_mask": Risk.HOME, "camera_tune": Risk.FILES, "camera_config": Risk.HOME, "camera_diary": Risk.PERSONAL, "camera_alert": Risk.HOME, "camsense_list": Risk.PERSONAL, "camsense_state": Risk.PERSONAL, "camsense_create": Risk.FILES, "camsense_learn": Risk.PERSONAL, "dev_plan": Risk.FILES, "dev_build": Risk.FILES, "dev_status": Risk.INFO, "dev_publish": Risk.FILES, "dev_tree": Risk.INFO, "dev_read": Risk.INFO, "dev_run": Risk.CRITICAL, "fleet_create": Risk.FILES, "fleet_attach": Risk.FILES, "fleet_retire": Risk.FILES,
    "expert_list": Risk.INFO, "expert_ask": Risk.HOME, "expert_create": Risk.FILES,
    "debian_status": Risk.PERSONAL, "debian_logs": Risk.PERSONAL, "debian_service": Risk.PERSONAL,
    "debian_processes": Risk.PERSONAL, "debian_network": Risk.PERSONAL, "apt_search": Risk.INFO, "ssh_public_key": Risk.PERSONAL,
    "serverops_describe": Risk.INFO, "serverops_credentials": Risk.PERSONAL, "serverops_hosts": Risk.PERSONAL, "serverops_pending": Risk.PERSONAL, "serverops_audit": Risk.PERSONAL, "serverops_scan": Risk.PERSONAL, "serverops_revoke": Risk.PERSONAL, "serverops_exec": Risk.CRITICAL, "serverops_transfer": Risk.CRITICAL, "serverops_forge": Risk.FILES, "serverops_deliver": Risk.CRITICAL, "serverops_verify": Risk.PERSONAL, "serverops_probe": Risk.PERSONAL, "serverops_api": Risk.CRITICAL, "serverops_runbook": Risk.CRITICAL, "serverops_runbook_status": Risk.PERSONAL, "serverops_dns": Risk.PERSONAL, "serverops_cert": Risk.PERSONAL, "serverops_tls_script": Risk.FILES, "serverops_backup": Risk.CRITICAL, "serverops_study": Risk.PERSONAL, "serverops_playbooks": Risk.PERSONAL, "serverops_ask_team": Risk.HOME,
    "system_file_read": Risk.PERSONAL, "system_file_write": Risk.CRITICAL, "apt_install": Risk.CRITICAL, "gpu_drivers": Risk.CRITICAL, "apt_remove": Risk.CRITICAL,
    "apt_maintain": Risk.CRITICAL, "service_control": Risk.CRITICAL, "power_control": Risk.CRITICAL, "ssh_exec": Risk.CRITICAL,
    "debian_shell": Risk.CRITICAL, "process_kill": Risk.CRITICAL, "collaudo_describe": Risk.INFO,
    "spatial_hud_status": Risk.INFO, "spatial_hud_set_mode": Risk.HOME, "spatial_hud_set_shape": Risk.HOME,
    "spatial_hud_generate_object": Risk.HOME, "spatial_hud_set_fidelity": Risk.HOME,
    "spatial_hud_bind_gesture_action": Risk.HOME,
}

CONNECTORS: dict[str, Risk] = {
    "vault": Risk.PERSONAL, "documents": Risk.PERSONAL, "gservices": Risk.PERSONAL, "maps": Risk.PERSONAL,
    "vision": Risk.PERSONAL, "livecam": Risk.PERSONAL, "people": Risk.PERSONAL, "person_info": Risk.PERSONAL,
    "selftest": Risk.HOME, "sounds": Risk.HOME, "whiteboard": Risk.HOME, "screens": Risk.HOME, "models3d": Risk.HOME,
    "music": Risk.HOME, "home": Risk.HOME, "camera": Risk.PERSONAL, "experts": Risk.HOME,
}


COMPOSED: dict[str, tuple[str, ...]] = {}


_table: dict = {"engine": None, "table": None}


def _native_table():
    engine = native_core.symbol("RustRiskTable")
    if engine is None:
        native_core.python_fallback("authz")
        return None
    if _table["engine"] is not engine:
        table = engine({name: int(level) for name, level in TOOLS.items()})
        for composed, steps in COMPOSED.items():
            table.compose(composed, list(steps))
        _table.update(engine=engine, table=table)
    return _table["table"]


def of_tool(name: str, seen: frozenset[str] = frozenset()) -> Risk:
    table = _native_table() if not seen else None
    if table is not None:
        return Risk(table.of_tool(str(name)))
    return _py_of_tool(name, seen)


def _py_of_tool(name: str, seen: frozenset[str] = frozenset()) -> Risk:
    if name in TOOLS:
        return TOOLS[name]
    steps = COMPOSED.get(name)
    if not steps or name in seen:
        return Risk.CRITICAL
    return max(_py_of_tool(step, seen | {name}) for step in steps)


def compose(name: str, steps: list[str]) -> None:
    COMPOSED[name] = tuple(steps)
    table = _table["table"]
    if table is not None and not table.compose(name, [str(step) for step in steps]):
        _table.update(engine=None, table=None)


def forget(name: str) -> None:
    COMPOSED.pop(name, None)
    if _table["table"] is not None:
        _table["table"].forget(name)


def of_connector(name: str) -> Risk:
    return CONNECTORS.get(name, Risk.INFO)


def parse(name: str) -> Risk | None:
    return NAMES.get(str(name or "").strip().lower())
