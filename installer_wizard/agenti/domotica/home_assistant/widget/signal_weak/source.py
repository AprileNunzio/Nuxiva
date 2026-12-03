from agenti.desktop.family import build

source = build({'kind': 'range', 'domain': 'sensor', 'classes': ['signal_strength'], 'unit': 'dBm', 'units': {'dBm': 1, 'dB': 1}, 'low': -80, 'crit_low': -90})
