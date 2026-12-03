from agenti.desktop.family import build

source = build({'kind': 'range', 'domain': 'sensor', 'classes': ['precipitation_intensity'], 'unit': 'mm/h', 'units': {'mm/h': 1, 'in/h': 25.4}, 'high': 10, 'crit_high': 30})
