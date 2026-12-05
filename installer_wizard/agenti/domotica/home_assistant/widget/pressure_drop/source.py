from agenti.desktop.family import build

source = build({'kind': 'range', 'domain': 'sensor', 'classes': ['atmospheric_pressure'], 'unit': 'hPa', 'units': {'hPa': 1, 'mbar': 1, 'kPa': 10, 'inHg': 33.8639}, 'low': 1005, 'crit_low': 985, 'sea_level': True})
