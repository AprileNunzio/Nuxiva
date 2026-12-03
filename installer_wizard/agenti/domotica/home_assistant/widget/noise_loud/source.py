from agenti.desktop.family import build

source = build({'kind': 'range', 'domain': 'sensor', 'classes': ['sound_pressure'], 'unit': 'dB', 'units': {'dB': 1, 'dBA': 1}, 'high': 70, 'crit_high': 85})
