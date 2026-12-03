from agenti.desktop.family import build

source = build({'kind': 'range', 'domain': 'sensor', 'classes': ['pm10'], 'unit': 'µg/m³', 'units': {'µg/m³': 1, 'ug/m3': 1, 'μg/m³': 1}, 'high': 50, 'crit_high': 100})
