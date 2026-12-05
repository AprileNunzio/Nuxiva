from agenti.desktop.family import build

# "supply": only sensors that report a missing supply, not appliances that are simply off.
source = build({'kind': 'on', 'classes': ['power'], 'states': ['off'], 'critical': True, 'supply': True})
