from agenti.desktop.family import build

source = build({'kind': 'state', 'states': ['mowing', 'error', 'returning'], 'domain': 'lawn_mower', 'critical_states': ['error']})
