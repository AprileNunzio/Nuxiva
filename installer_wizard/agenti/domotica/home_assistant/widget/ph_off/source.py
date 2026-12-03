from agenti.desktop.family import build

source = build({'kind': 'range', 'domain': 'sensor', 'classes': ['ph'], 'unit': 'pH', 'low': 6.5, 'high': 7.8, 'crit_low': 6.0, 'crit_high': 8.4})
