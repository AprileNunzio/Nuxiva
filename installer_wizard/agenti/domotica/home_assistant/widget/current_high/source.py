from agenti.desktop.family import build

source = build({'kind': 'range', 'domain': 'sensor', 'classes': ['current'], 'unit': 'A', 'units': {'A': 1, 'mA': 0.001}, 'high': 16, 'crit_high': 20})
