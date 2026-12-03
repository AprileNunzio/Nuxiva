from agenti.desktop.family import build

source = build({'kind': 'range', 'domain': 'sensor', 'classes': ['wind_speed'], 'unit': 'km/h', 'units': {'km/h': 1, 'm/s': 3.6, 'mph': 1.609, 'kn': 1.852}, 'high': 50, 'crit_high': 80})
