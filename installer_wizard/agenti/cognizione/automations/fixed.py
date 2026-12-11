FIXED = [
    {
        "id": "sys-task-failed",
        "name": "Avviso lavoro in background non riuscito",
        "description": "Quando un lavoro lungo che nessuno sta seguendo fallisce o si interrompe, Nuxiva lo dice e propone di riprovare.",
        "tags": ["sistema", "lavori"],
        "enabled": True,
        "triggers": [{"type": "event", "name": "task_finished", "filter": "data.state == 'error' and not data.watched"}],
        "actions": [{"type": "notify", "title": "Lavoro non riuscito",
                     "text": "«{{ data.title }}» non è andato a buon fine. Se vuole, lo riprovo.", "channels": ["display"]}],
    },
    {
        "id": "sys-component-broken",
        "name": "Avviso componente guasto",
        "description": "Quando un componente di Nuxiva smette di funzionare compare un avviso sul display.",
        "tags": ["sistema", "salute"],
        "enabled": False,
        "cooldown": 600,
        "triggers": [{"type": "event", "name": "component_broken"}],
        "actions": [{"type": "notify", "title": "Componente guasto",
                     "text": "{{ data.label }} non risponde ({{ data.status }}).", "channels": ["display"]}],
    },
]
