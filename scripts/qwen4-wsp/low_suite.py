"""Fresh counterfactual data tasks for Qwen4 with low reasoning."""
import random

import suite


def _table(split, fields, rows):
    if split == "validation":
        return "\n".join(",".join(map(str, row[1:] + row[:1])) for row in [fields, *rows])
    if split == "final":
        return "\n".join(" / ".join(map(str, row[::-1])) for row in [fields, *rows])
    return "\n".join("|".join(map(str, row)) for row in [fields, *rows])


def _records(rng, split, n):
    floor = rng.randint(18, 54)
    age = rng.randint(2, 8)
    rows = []
    ids = rng.sample(range(10, 100), 9)
    for k, (extra, wait) in enumerate(((9, 1), (4, age), (4, age), (4, age + 1),
                                       (0, 4), (-1, 6), (13, 9), (4, age), (2, 3))):
        faults = rng.randint(1, 5)
        rows.append((f"P{ids[k]}", floor + extra + 2 * faults, faults, wait,
                     "bloq" if k in (6, 7) else "livre"))
    rng.shuffle(rows)
    data = _table(split, ("ID", "pontos", "falhas", "espera", "estado"), rows)
    pool = [(code, points - 2 * faults, wait) for code, points, faults, wait, status in rows
            if status == "livre" and points - 2 * faults >= floor]
    for sign in (1, -1):
        order = sorted(pool, key=lambda x: (-x[1], x[2] if n % 2 else -x[2], sign * int(x[0][1:])))
        chosen = order[:4]
        prompt = (f"{data}\nSaldo = pontos menos 2 por falha. Só livres com saldo ≥ {floor}. "
                  f"Selecione os 4 maiores saldos, do maior ao menor. Empates: primeiro "
                  f"{'menor' if n % 2 else 'maior'} espera, depois ID {'crescente' if sign > 0 else 'decrescente'}. "
                  "Só JSON com ids (lista ordenada) e total (soma dos 4 saldos).")
        yield prompt, {"ids": [code for code, _, _ in chosen], "total": sum(x[1] for x in chosen)}


def _revisions(rng, split, n):
    target, other = rng.sample(range(10, 99), 2)
    versions = sorted(rng.sample(range(3, 33), 6))
    codes = iter(rng.sample(range(1000, 10000), 12))
    rows = [(target, v, "ok", f"L{next(codes)}") for v in versions]
    for v in rng.sample([v for v in range(1, versions[4]) if v not in versions], 2):
        rows.append((target, v, "anulada", f"L{next(codes)}"))
    for v in versions[1:5]:
        rows.append((other, v, "ok", f"L{next(codes)}"))
    rng.shuffle(rows)
    data = _table(split, ("lote", "versão", "estado", "lacre"), rows)
    rank = 2 + n % 2
    for limit in versions[3:5]:
        pool = [(v, code) for lot, v, status, code in rows
                if lot == target and status == "ok" and v <= limit]
        prompt = (f"{data}\nNo lote {target}, ignore versões anuladas ou acima de {limit}. "
                  f"Qual o lacre da {rank}ª maior versão numérica restante? Retorne só o código L completo.")
        yield prompt, sorted(pool, reverse=True)[rank - 1][1]


def _decisions(rng, split, n):
    amount, days = rng.randint(5, 14), rng.randint(3, 8)
    price, fee = rng.randint(16, 42), rng.randint(2, 9)
    offers = []
    # The two best fast offers are tied or one unit of currency apart.
    costs = [(amount, days, price - 1, fee - 1), (amount + 2, days - 1, price, fee),
             (amount + 4, days - 2, price - 1, fee + amount + n % 3 - 1),
             (amount + 1, days - 1, price + 1, fee), (amount - 1, 1, price - 3, 0),
             (amount + 3, days + 1, price - 4, 0)]
    for i, (qty, time, net, freight) in zip(rng.sample(range(10, 100), len(costs)), costs):
        threshold = amount + rng.randint(-1, 1)
        unit = net + (2 if amount >= threshold else 0)
        offers.append((f"F{i}", qty, time, unit, freight, threshold))
    rng.shuffle(offers)
    data = _table(split, ("ID", "estoque", "dias", "preço", "frete", "mínimo"), offers)
    for deadline in (days, days - 1):
        options = [(amount * (unit - (2 if amount >= threshold else 0)) + freight, code)
                   for code, qty, time, unit, freight, threshold in offers
                   if qty >= amount and time <= deadline]
        prompt = (f"{data}\nCompre exatamente {amount} itens de um fornecedor em até {deadline} dias. "
                  "Se a quantidade comprada atingir o mínimo, desconte 2 do preço de cada item. "
                  "O mínimo só vale para o desconto. Some o frete uma vez. "
                  "Menor custo total vence, depois menor ID. Responda só com o ID.")
        yield prompt, min(options)[1]


def cued(prompt):
    if "Saldo =" in prompt:
        hint = "Elimine bloqueados, calcule saldos líquidos linha a linha, ordene pelos três critérios e some apenas os selecionados."
    elif "lacre da" in prompt:
        hint = "Filtre lote, estado e limite inclusivo antes de numerar as versões válidas da maior para a menor. Confira o lacre na linha."
    else:
        hint = "Elimine estoque insuficiente e atrasos. Compare a compra com cada mínimo. Multiplique o preço líquido pela quantidade e some o frete antes de desempatar."
    return prompt + "\nConfira internamente. " + hint + " Preserve o formato pedido."


def cases(split):
    if split == "regression":
        return suite.cases(split)
    if split not in ("diagnostic", "validation", "final"):
        raise ValueError(split)
    rng = random.Random("qwen4-low-wsp-v2/" + split)
    result = []
    for family, generate in (("registros", _records), ("revisoes", _revisions), ("decisoes", _decisions)):
        for n in range(40 if split == "final" else 20):
            variants = list(generate(rng, split, n))
            if split != "final":
                variants = [rng.choice(variants)]
            pair = f"low-{split}-{family}-{n:02d}"
            for i, (prompt, expected) in enumerate(variants):
                result.append(dict(id=f"{pair}-{i}", family=family, pair=pair, prompt=prompt,
                                   expected=expected, limit=512))
    rng.shuffle(result)
    return result
