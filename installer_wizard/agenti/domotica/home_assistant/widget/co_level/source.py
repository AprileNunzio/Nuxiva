from agenti.desktop.family import build

source = build({'kind': 'range', 'domain': 'sensor', 'classes': ['carbon_monoxide'], 'unit': 'ppm', 'units': {'ppm': 1}, 'high': 35, 'crit_high': 100})
