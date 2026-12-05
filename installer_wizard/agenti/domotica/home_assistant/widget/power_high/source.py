from agenti.desktop.family import build

# "skip": limits and available power (e.g. "potenza contrattuale disponibile") are not consumption.
source = build({'kind': 'range', 'domain': 'sensor', 'classes': ['power'], 'unit': 'W', 'units': {'W': 1, 'kW': 1000},
                'high': 3000, 'crit_high': 4500,
                'skip': r'contratt|disponibil|limit|massim|\bmax|soglia|available|contract|capacit|prelevabil|impegnat'})
