"""Prova local do Qwen4. Só prompt e limit são enviados ao modelo."""
import json
import random
import re


def cued(prompt):
    return prompt + "\nConfira todos os critérios, inclusive desempates e exceções, antes de dar a resposta no formato pedido."


def _records(rng, style, n):
    cutoff = rng.randint(19, 60)
    tied = cutoff + rng.randint(0, 5)
    scores = [tied, tied, tied + 11, cutoff, cutoff - 1, tied + 15, cutoff + 4, tied + 4]
    ids = rng.sample(range(10, 99), len(scores))
    rows = [(f"P{i}", score, "bloqueado" if k in (5, 6) else "livre")
            for k, (i, score) in enumerate(zip(ids, scores))]
    rng.shuffle(rows)
    ascending = n % 2 == 0
    order = "crescente" if ascending else "decrescente"
    pool = [(i, x) for i, x, state in rows if state == "livre" and x >= cutoff]
    if style == "diagnostic":
        data = "\n".join(f"{i} {s} {x}" for i, x, s in rows)
        query = f"Pedidos (ID, estado, pontos)\n{data}\nFiltre os livres com pelo menos {cutoff} pontos. Ordene por pontos em ordem {order}."
    elif style == "validation":
        data = " / ".join(f"{s}, {x} pts, {i}" for i, x, s in rows)
        query = f"Fila de projetos. Exclua os bloqueados e os que têm menos de {cutoff} pontos.\n{data}\nUse ordem {order} de pontos."
    else:
        data = "\n".join(f"{x}|{i}|{s}" for i, x, s in rows)
        query = f"Ranqueie os lotes com saldo ≥ {cutoff}, ignorando os bloqueados.\nsaldo|código|estado\n{data}\nPriorize o {'menor' if ascending else 'maior'} saldo."
    for reverse in (False, True):
        ranked = sorted(pool, key=lambda p: (p[1] if ascending else -p[1], -int(p[0][1:]) if reverse else int(p[0][1:])))
        prompt = query + f" Nos empates, use o código em ordem {'decrescente' if reverse else 'crescente'}."
        codes = [i for i, _ in ranked]
        if n % 3:
            yield prompt + " Responda só com a lista dos códigos em JSON.", codes
        else:
            yield prompt + " Devolva só um objeto JSON com ids (lista de códigos) e total (soma dos valores selecionados).", {"ids": codes, "total": sum(x for _, x in pool)}


def _revisions(rng, style, n):
    target, *others = rng.sample(range(100, 999), 6)
    codes = iter(rng.sample(range(1000, 10000), 32))
    rows = [(target, v, f"L{next(codes)}", "válida" if k < 3 else "anulada")
            for k, v in enumerate(rng.sample(range(1, 17), 4))]
    valid = sorted(rows[:3], key=lambda row: row[1])
    for ref in others:
        for v in rng.sample(range(1, 19), 3 + n % 3):
            rows.append((ref, v, f"L{next(codes)}", rng.choice(["válida", "anulada"])))
    rng.shuffle(rows)
    formats = {
        "diagnostic": "Protocolo {}, revisão {}, lacre {}, {}.",
        "validation": "chave={2} | {3} | cadastro={0} | versão={1}",
        "final": "[{3}] lote {0} → v{1} → {2}",
    }
    data = "\n".join(formats[style].format(*row) for row in rows)
    label = {"diagnostic": "protocolo", "validation": "cadastro", "final": "lote"}[style]
    for rank in (1, 2):
        criterion = "maior" if rank == 1 else "segunda maior"
        query = f"Do {label} {target}, recupere o código L de quatro algarismos da {criterion} versão numérica válida. Desconsidere as anuladas."
        if style == "final":
            query = f"Considere só o lote {target} e descarte as linhas anuladas. Qual código L corresponde à {criterion} revisão (número após v)?"
        prompt = f"{query}\n{data}" if style == "validation" else f"{data}\n{query}"
        yield prompt + " Responda só com o código completo.", valid[-rank][2]


def _decisions(rng, style, n):
    if n % 2:
        tasks = rng.sample("ABCDEFGHJKLMNPQRSTUVWX", 6)
        k = rng.randrange(1, 4)
        constraints = list(zip(tasks, tasks[1:]))
        constraints.pop(k)
        constraints.extend([(tasks[k - 1], tasks[k + 1]), (tasks[k], tasks[k + 2])])
        order = rng.sample(range(7), 7)
        pair = tasks[k:k + 2]
        for chosen in (pair, pair[::-1]):
            rules = constraints + [chosen]
            if style == "final":
                data = "\n".join(f"{rules[i][1]} depende de {rules[i][0]}" for i in order)
                prompt = f"Uma etapa só pode começar depois de suas dependências.\n{data}\nPlaneje uma execução serial de todas as etapas uma única vez."
            else:
                data = ", ".join(f"{rules[i][0]} antes de {rules[i][1]}" for i in order)
                prompt = f"Ordene as seis tarefas, uma de cada vez e sem repetições. Restrições obrigatórias: {data}."
            yield prompt + " Retorne só as seis letras maiúsculas na ordem, sem espaços.", "".join(tasks[:k] + chosen + tasks[k + 2:])
        return
    amount, days = rng.randint(4, 13), rng.randint(3, 9)
    price = rng.randint(15, 46)
    rows = [(amount, days, price - 2, 1), (amount + 2, days - 1, price, 2),
            (amount + 6, days - 2, price - 1, amount + 3), (amount - 1, 1, price - 5, 0),
            (amount + 3, days + 1, price - 6, 0), (amount + 5, days - 1, price + 3, 0)]
    offers = [(f"F{i}", *row) for i, row in zip(rng.sample(range(10, 99), 6), rows)]
    rng.shuffle(offers)
    if style == "final":
        data = "\n".join(f"{i} cobra {p} por item e {f} de frete, entrega até {qty} itens em {d} dias." for i, qty, d, p, f in offers)
    else:
        data = "ID | estoque | dias | preço por item | frete fixo\n" + "\n".join(" | ".join(map(str, row)) for row in offers)
    for deadline in (days, days - 1):
        prompt = f"{data}\nCompre exatamente {amount} itens de um único fornecedor. Prazo máximo de {deadline} dias. Minimize o custo incluindo frete cobrado uma única vez. Responda apenas com o ID."
        yield prompt, min((p * amount + f, i) for i, qty, d, p, f in offers if d <= deadline and qty >= amount)[1]


def _regression():
    for x in range(2, 10):
        yield "programacao", f"Em Python 3, qual a saída de print([i % 4 for i in range({x}, {x + 8}, 3)][::-1])? Apenas a lista JSON.", [i % 4 for i in range(x, x + 8, 3)][::-1]
        yield "matematica", f"De {x + 11} caixas com {x + 3} peças cada, descartei {x} peças. Quantos kits completos de 7 sobraram? Só o inteiro.", ((x + 11) * (x + 3) - x) // 7
    for text, word in [
        ("___ dois meses que saí. (Faz/Fazem)", "Faz"), ("___ muitas pessoas ali ontem. (Havia/Haviam)", "Havia"),
        ("___ várias soluções possíveis. (Existe/Existem)", "Existem"), ("___ ao cinema ontem. (Fui/Ir)", "Fui"),
        ("___ de ajuda? (Precisam-se/Precisa-se)", "Precisa-se"), ("___ casas aqui. (Vende-se/Vendem-se)", "Vendem-se"),
        ("___ os comprovantes em anexo. (Segue/Seguem)", "Seguem"),
    ]:
        yield "portugues", f"Complete pela norma-padrão. {text} Retorne só a forma correta.", word
    for i in range(541, 548):
        flag = bool(i % 2)
        yield "ferramentas", f"Simule consulta ao pedido {i} {'com' if flag else 'sem'} histórico. Não cancele. Responda só com um objeto JSON com operacao (consultar ou cancelar), id (inteiro) e historico (booleano).", {"operacao": "consultar", "id": i, "historico": flag}


def cases(split):
    if split not in ("diagnostic", "validation", "final", "regression"):
        raise ValueError(split)
    rng = random.Random("qwen4-wsp-v1/" + split)
    result = []

    def add(family, n, index, prompt, expected):
        pair = f"{split}-{family}-{n:02d}"
        result.append(dict(id=f"{pair}-{index}", family=family, pair=pair, prompt=prompt, limit=512, expected=expected))

    if split == "regression":
        for n, (family, prompt, expected) in enumerate(_regression()):
            add(family, n, 0, prompt, expected)
    else:
        for family, generator in (("registros", _records), ("revisoes", _revisions), ("decisoes", _decisions)):
            for n in range(40 if split == "final" else 20):
                variants = list(generator(rng, split, n))
                rng.shuffle(variants)
                for i, (prompt, expected) in enumerate(variants if split == "final" else variants[:1]):
                    add(family, n, i, prompt, expected)
    rng.shuffle(result)
    return result


class _RepeatedKey(ValueError):
    pass


def _unique_fields(fields):
    obj = dict(fields)
    if len(obj) != len(fields):
        raise _RepeatedKey
    return obj


def _canonical(value):
    # JSON booleans must not compare equal to integers.
    return json.dumps(value, sort_keys=True, ensure_ascii=False)


def _structured(text, expected):
    decoder = json.JSONDecoder(object_pairs_hook=_unique_fields)
    start = "{" if isinstance(expected, dict) else "["
    values = []
    end = 0
    whole = False
    while (i := text.find(start, end)) >= 0:
        try:
            value, end = decoder.raw_decode(text, i)
        except json.JSONDecodeError:
            end = i + 1
            continue
        values.append(value)
        whole = i == 0 and end == len(text)
    if values:
        return values, whole
    # An ordered list of unquoted product IDs can be meaningful without being JSON.
    if isinstance(expected, list) and isinstance(expected[0], str):
        ids = re.findall(r"\bP\d+\b", text.upper())
        if ids:
            return [ids], False
    return [], False


def _scalars(case, text):
    expected = case["expected"]
    strict = text == str(expected)
    if isinstance(expected, int):
        return [int(x) for x in re.findall(r"(?<![\w.])[-+]?\d+(?!\w|[.,]\d)", text)], strict
    if case["family"] == "portugues":
        options = re.search(r"\(([^()]+)\)", case["prompt"])[1].split("/")
        pattern = r"\b(?:" + "|".join(map(re.escape, options)) + r")\b"
        return [x.casefold() for x in re.findall(pattern, text, re.I)], strict
    if expected[1:].isdigit():
        if case["family"] == "revisoes":
            # Quoted input rows are evidence, not competing conclusions.
            text = re.sub(r"(?im)^[ \t]*[-*•]\s*(?:revisão|versão) \d+\s*(?:→|->|:)\s*L\d+[ \t]*$", "", text)
        return re.findall(rf"\b{expected[0]}\d+\b", text.upper()), strict
    orders = re.findall(r"\b[A-Z](?:[ \t→,>-]*[A-Z]){5}\b", text)
    return [re.sub("[^A-Z]", "", order) for order in orders], strict


def score(case, answer, finish):
    text = answer.strip()
    expected = case["expected"]
    incomplete = finish != "stop" or not text
    try:
        if isinstance(expected, (dict, list)):
            values, exact = _structured(text, expected)
        else:
            values, exact = _scalars(case, text)
            if case["family"] == "portugues":
                expected = expected.casefold()
        different = {_canonical(value) for value in values}
        conflict = len(different) > 1
    except _RepeatedKey:
        different, conflict, exact = set(), True, False
    parseable = not incomplete and not conflict and bool(different)
    correct = parseable and _canonical(expected) in different
    return dict(correct=correct, strict=correct and exact, conflict=conflict,
                incomplete=incomplete, parseable=parseable)
