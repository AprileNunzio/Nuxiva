from agenti.desktop.family import build

source = build({'kind': 'range', 'domain': 'sensor', 'classes': ['volatile_organic_compounds'], 'unit': 'µg/m³', 'units': {'µg/m³': 1, 'ug/m3': 1, 'μg/m³': 1}, 'high': 500, 'crit_high': 3000})
