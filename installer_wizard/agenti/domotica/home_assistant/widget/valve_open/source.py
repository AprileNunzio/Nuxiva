from agenti.desktop.family import build

source = build({'kind': 'state', 'states': ['open', 'opening'], 'domain': 'valve', 'grace': 3600})
