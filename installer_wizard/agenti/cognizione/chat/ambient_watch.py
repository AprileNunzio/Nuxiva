def ambient_diorama(text: str, reply: str) -> None:
    """Let the ambient scene and the particle show notice a finished exchange."""
    from agenti.diorama import ambient
    ambient.watch(text, reply)
    from agenti.particles import show as particles_show
    particles_show.watch(text, reply)
