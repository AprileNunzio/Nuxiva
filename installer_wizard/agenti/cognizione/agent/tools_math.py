import asyncio
import re

from agenti.agent.registry import tool

MAX_LENGTH = 240
ALLOWED_NAMES = {"sqrt", "sin", "cos", "tan", "asin", "acos", "atan", "log", "ln", "exp", "abs", "pi", "e", "factorial",
                 "gcd", "lcm", "binomial", "floor", "ceiling"}
SAFE_TEXT = re.compile(r"^[0-9a-zA-Z_+\-*/^().,=<>\s]+$")
WORDS = re.compile(r"[a-zA-Z_]+")


def _clean(expression: str) -> str:
    text = str(expression).strip().replace("×", "*").replace("÷", "/").replace("−", "-").replace(",", ".")
    if not text or len(text) > MAX_LENGTH:
        raise ValueError("espressione vuota o troppo lunga")
    if not SAFE_TEXT.match(text) or "__" in text:
        raise ValueError("l'espressione contiene caratteri non consentiti")
    for word in WORDS.findall(text):
        if len(word) > 1 and word not in ALLOWED_NAMES:
            raise ValueError(f"parola non riconosciuta nell'espressione: {word}")
    return text


def _namespace():
    import sympy
    plain = ("sqrt", "sin", "cos", "tan", "asin", "acos", "atan", "log", "exp", "factorial", "gcd", "lcm", "binomial")
    names = {n: getattr(sympy, n) for n in plain}
    names.update({"ln": sympy.log, "abs": sympy.Abs, "e": sympy.E, "pi": sympy.pi, "ceiling": sympy.ceiling,
                  "floor": sympy.floor})
    return names


def _globals() -> dict:
    import sympy
    base = {n: getattr(sympy, n) for n in ("Integer", "Float", "Rational", "Symbol", "Function", "Mul", "Pow", "Add")}
    base["__builtins__"] = {}
    return base


def _parse(text: str, names: dict):
    from sympy.parsing.sympy_parser import convert_xor, implicit_multiplication_application, parse_expr, standard_transformations
    transformations = standard_transformations + (implicit_multiplication_application, convert_xor)
    return parse_expr(text, local_dict=names, global_dict=_globals(), transformations=transformations)


def _show(value) -> str:
    import sympy
    value = sympy.nsimplify(value) if getattr(value, "is_Float", False) else value
    exact = sympy.simplify(value)
    if exact in (sympy.zoo, sympy.nan, sympy.oo, -sympy.oo):
        raise ValueError("risultato non definito, per esempio divisione per zero")
    text = sympy.sstr(exact)
    if getattr(exact, "is_number", False) and not getattr(exact, "is_Integer", False) and not getattr(exact, "is_Rational", False):
        text += f" ≈ {sympy.N(exact, 12)}"
    elif getattr(exact, "is_Rational", False) and not exact.is_Integer:
        text += f" ≈ {sympy.N(exact, 12)}"
    return text


def _solve(text: str) -> str:
    import sympy
    names = _namespace()
    sides = text.split("=")
    if len(sides) > 2 or not all(s.strip() for s in sides):
        raise ValueError("equazione non valida")
    left = _parse(sides[0], names)
    right = _parse(sides[1], names)
    equation = sympy.Eq(left, right)
    unknowns = sorted(equation.free_symbols, key=lambda s: s.name)
    if not unknowns:
        return "vera" if bool(equation) else "falsa"
    target = unknowns[0]
    steps = sympy.solveset(equation, target, domain=sympy.S.Complexes)
    lines = [f"{target} ∈ {sympy.sstr(steps)}"]
    poly = sympy.Poly(sympy.expand(left - right), target) if len(unknowns) == 1 else None
    if poly is not None and poly.degree() == 2:
        a, b, c = poly.all_coeffs()
        lines.insert(0, f"a={a}, b={b}, c={c}, discriminante={b * b - 4 * a * c}")
    return "; ".join(lines)


def _evaluate(expression: str) -> str:
    text = _clean(expression)
    if "=" in text:
        return _solve(text)
    return _show(_parse(text, _namespace()))


@tool("calculate", "calcola con precisione esatta espressioni matematiche e risolve equazioni, anche di secondo grado: "
      "usalo SEMPRE per ogni calcolo o equazione invece di calcolare a mente; accetta 2x^2-5x+3=0, sqrt(2)*pi, 15% si scrive 15/100",
      {"expression": "espressione o equazione in simboli, per esempio 2*x^2-5*x+3=0 oppure (12+8)/5"})
async def calculate(expression: str) -> str:
    try:
        return await asyncio.wait_for(asyncio.to_thread(_evaluate, expression), timeout=8)
    except asyncio.TimeoutError:
        return "ERRORE: calcolo troppo lungo, semplifica l'espressione"
    except (ValueError, TypeError, SyntaxError, ArithmeticError) as exc:
        return f"ERRORE: {str(exc)[:200]}"
