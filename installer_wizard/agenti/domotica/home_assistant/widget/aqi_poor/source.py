from agenti.desktop.family import build

source = build({'kind': 'range', 'domain': 'sensor', 'classes': ['aqi'], 'unit': '', 'high': 100, 'crit_high': 150})
