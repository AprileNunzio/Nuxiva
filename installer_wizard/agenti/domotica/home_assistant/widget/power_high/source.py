from agenti.desktop.family import build

source = build({'kind': 'range', 'domain': 'sensor', 'classes': ['power'], 'unit': 'W', 'units': {'W': 1, 'kW': 1000}, 'high': 3000, 'crit_high': 4500})
