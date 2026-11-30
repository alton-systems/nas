#!/usr/bin/env python3
"""Avaliação às cegas das respostas da categoria "explicar" (ADR 0006
§7) — hoje só a tarefa 05. Método, fixado em docs/benchmark-fase3.md
antes da bateria completa:

1. Junta todas as respostas já rodadas pra uma tarefa (qualquer
   cenário, qualquer rodada).
2. Embaralha a ordem e esconde o cenário/rodada de cada uma atrás de
   um rótulo anônimo ("Resposta 1", "Resposta 2", ...).
3. Um avaliador — um modelo, via `claude -p` — dá a nota pela rubrica
   de 5 pontos escrita no próprio arquivo da tarefa (nunca inventada
   aqui), vendo só o texto anônimo, nunca de qual cenário veio.
4. O mapa rótulo -> (cenário, rodada) fica num arquivo separado, pra
   quem revisar à mão conseguir conferir uma amostra — nunca enviado
   ao avaliador.

Uso:
    bench/avaliar-explicacoes.py 05
    bench/avaliar-explicacoes.py 05 --model claude-sonnet-5
"""

import argparse
import json
import random
import re
import subprocess
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent
RESULTADOS = REPO_ROOT / "bench" / "resultados"
TAREFAS = REPO_ROOT / "bench" / "tarefas"


def extrair_rubrica(tarefa: str) -> str:
    arquivo = next(TAREFAS.glob(f"{tarefa}-*.md"))
    texto = arquivo.read_text()
    m = re.search(
        r"^## Crit[ée]rio de nota.*?$\n(.*?)(?=^## )",
        texto,
        re.M | re.S,
    )
    if not m:
        raise SystemExit(f"não achei a seção 'Critério de nota' em {arquivo}")
    return m.group(1).strip()


def coletar_respostas(tarefa: str):
    respostas = []
    tarefa_dir = RESULTADOS / tarefa
    if not tarefa_dir.exists():
        return respostas
    for cenario_dir in sorted(tarefa_dir.iterdir()):
        if not cenario_dir.is_dir() or cenario_dir.name not in ("A", "B", "C"):
            continue
        for rodada_dir in sorted(cenario_dir.iterdir()):
            result_path = rodada_dir / "result.json"
            if not result_path.exists():
                continue
            result = json.loads(result_path.read_text())
            texto = result.get("result", "")
            if not texto:
                continue
            respostas.append(
                {
                    "cenario": cenario_dir.name,
                    "rodada": rodada_dir.name,
                    "texto": texto,
                }
            )
    return respostas


def montar_prompt_avaliador(rubrica: str, respostas_anonimas):
    blocos = []
    for r in respostas_anonimas:
        blocos.append(f"### {r['rotulo']}\n\n{r['texto']}")
    respostas_fmt = "\n\n---\n\n".join(blocos)

    return f"""Você é um avaliador às cegas num benchmark de ferramentas de IA.
Abaixo está um critério de nota (cinco perguntas, cada uma com o que
conta como "certo") e {len(respostas_anonimas)} respostas anônimas
à mesma pergunta — rotuladas só como "Resposta N", sem nenhuma
informação sobre qual ferramenta ou configuração gerou cada uma. Avalie
cada resposta contra o critério, de forma independente e consistente
(o mesmo padrão de rigor pra todas).

## Critério de nota

{rubrica}

## Respostas a avaliar

{respostas_fmt}

## O que fazer

Para cada resposta, dê a pontuação de cada uma das cinco perguntas
(0, 0.5 ou 1, seguindo exatamente os critérios de "certo"/"parcial"
acima), a soma, e uma frase curta justificando qualquer pontuação que
não seja 1 cheio. Devolva SÓ um JSON (sem markdown ao redor, sem texto
antes ou depois), no formato:

{{
  "avaliacoes": [
    {{
      "rotulo": "Resposta 1",
      "pontos": {{"1": 1, "2": 1, "3": 0.5, "4": 0, "5": 1}},
      "total": 3.5,
      "justificativa": "frase curta por pergunta com pontuação parcial ou zero"
    }}
  ]
}}
"""


def chamar_avaliador(prompt: str, model: str) -> dict:
    resultado = subprocess.run(
        [
            "claude",
            "-p",
            prompt,
            "--model",
            model,
            "--output-format",
            "json",
        ],
        capture_output=True,
        text=True,
        timeout=300,
    )
    if resultado.returncode != 0:
        raise SystemExit(f"claude -p (avaliador) falhou: {resultado.stderr}")
    envelope = json.loads(resultado.stdout)
    texto = envelope.get("result", "")
    # O avaliador às vezes embrulha em ```json ... ``` mesmo pedindo pra não —
    # tira o cercado se vier.
    texto = re.sub(r"^```(?:json)?\s*|\s*```$", "", texto.strip())
    avaliacao = json.loads(texto)
    avaliacao["_custo_usd"] = envelope.get("total_cost_usd")
    return avaliacao


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("tarefa", help="ex.: 05")
    parser.add_argument("--model", default="claude-sonnet-5")
    parser.add_argument("--seed", type=int, default=None, help="pra embaralhar de forma reprodutível")
    args = parser.parse_args()

    rubrica = extrair_rubrica(args.tarefa)
    respostas = coletar_respostas(args.tarefa)
    if not respostas:
        raise SystemExit(f"nenhuma resposta encontrada em bench/resultados/{args.tarefa}/")

    rng = random.Random(args.seed)
    rng.shuffle(respostas)
    for i, r in enumerate(respostas, start=1):
        r["rotulo"] = f"Resposta {i}"

    mapa = {r["rotulo"]: {"cenario": r["cenario"], "rodada": r["rodada"]} for r in respostas}

    prompt = montar_prompt_avaliador(rubrica, respostas)
    avaliacao = chamar_avaliador(prompt, args.model)

    out_dir = RESULTADOS / args.tarefa / "avaliacao-cega"
    out_dir.mkdir(parents=True, exist_ok=True)
    (out_dir / "mapa.json").write_text(json.dumps(mapa, ensure_ascii=False, indent=2))
    (out_dir / "prompt-avaliador.txt").write_text(prompt)
    (out_dir / "avaliacao.json").write_text(json.dumps(avaliacao, ensure_ascii=False, indent=2))

    print(f"\n{len(respostas)} respostas avaliadas às cegas (rubrica de bench/tarefas/{args.tarefa}-*.md).")
    print(f"Custo do avaliador: US$ {avaliacao.get('_custo_usd', 0):.4f}\n")
    print(f"{'rótulo':<12} {'cenário':<8} {'rodada':<8} {'total':<6} justificativa")
    for av in avaliacao.get("avaliacoes", []):
        info = mapa.get(av["rotulo"], {})
        print(
            f"{av['rotulo']:<12} {info.get('cenario', '?'):<8} {info.get('rodada', '?'):<8} "
            f"{av['total']:<6} {av.get('justificativa', '')[:80]}"
        )
    print(f"\nArquivos em: {out_dir}")


if __name__ == "__main__":
    main()
