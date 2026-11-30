#!/usr/bin/env bash
# Bateria completa (ADR 0006 §7, revisão pós-benchmark, item 3): cinco
# tarefas × três cenários (A/B/C) × três rodadas = 45 rodadas. As
# quinze rodadas da bateria reduzida (exploratória) não contam aqui —
# cada rodada é nova, começando de um worktree limpo.
#
# Sequencial, de propósito — não em paralelo como a reduzida: a
# primeira tentativa da reduzida, em paralelo, bateu num limite de
# sessão da conta no meio do caminho e deixou processos órfãos (o
# `wait -n` sob `set -e` matava o orquestrador sem matar os filhos).
# Rodando uma rodada por vez, um limite de sessão vira uma falha
# limpa de UM comando (`rodar.sh` já detecta e devolve erro, sem gerar
# meta.json — ver lá), sem nada órfão.
#
# Resumível: cada rodada só roda se bench/resultados/<tarefa>/
# <cenario>/<rodada>/meta.json ainda não existir — meta.json é escrito
# por último em rodar.sh, só numa rodada que terminou de verdade (sem
# erro de API). Rodar este script de novo depois de uma interrupção
# (limite de sessão, Ctrl-C, queda de energia) continua de onde parou,
# sem repetir rodadas já completas nem gastar tokens de novo nelas.
#
# Ordem dos cenários, alternando — por tarefa, três "voltas" nas três
# rotações de (A,B,C): volta 1 = A,B,C (rodada 1 de cada); volta 2 =
# B,C,A (rodada 2 de cada); volta 3 = C,A,B (rodada 3 de cada). Isso
# alterna qual cenário "vai primeiro" a cada rodada, em vez de rodar
# as três rodadas de A, depois as três de B, depois as três de C.
#
# Uso: bench/bateria-completa.sh
# Variáveis de ambiente: as mesmas de bench/rodar.sh.
set -uo pipefail
# (sem -e aqui: o controle de erro é explícito, rodada por rodada —
# um `set -e` pegaria a primeira falha e abortaria antes de imprimir
# "quantas faltam", que é justamente o que se precisa nesse caso.)

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

if [[ -z "${BENCH_NAS_BIN:-}" ]]; then
    echo "BENCH_NAS_BIN não definido — exporte o caminho do binário nas já compilado" >&2
    echo "(com as correções 1a/1b/1c, construído do HEAD desta branch; ver bench/build-nas.sh pra um a partir de um commit)" >&2
    exit 1
fi
echo "BENCH_NAS_BIN=$BENCH_NAS_BIN" >&2

TAREFAS=(01 02 03 04 05)
ROTACOES=("A B C" "B C A" "C A B")

# Monta a lista completa de 45 (tarefa, cenario, rodada), na ordem
# documentada acima.
SLOTS=()
for tarefa in "${TAREFAS[@]}"; do
    for rodada in 1 2 3; do
        ordem="${ROTACOES[$((rodada - 1))]}"
        for cenario in $ordem; do
            SLOTS+=("$tarefa $cenario $rodada")
        done
    done
done

TOTAL=${#SLOTS[@]}
FEITAS=0
FALTAM=()

for slot in "${SLOTS[@]}"; do
    read -r tarefa cenario rodada <<< "$slot"
    META="$REPO_ROOT/bench/resultados/$tarefa/$cenario/$rodada/meta.json"
    if [[ -f "$META" ]]; then
        FEITAS=$((FEITAS + 1))
        continue
    fi
    FALTAM+=("$tarefa $cenario $rodada")
done

echo "$FEITAS/$TOTAL rodadas já completas; ${#FALTAM[@]} faltam." >&2

for slot in "${FALTAM[@]}"; do
    read -r tarefa cenario rodada <<< "$slot"
    echo "== rodando: tarefa $tarefa, cenário $cenario, rodada $rodada ==" >&2
    if bash "$REPO_ROOT/bench/rodar.sh" "$tarefa" "$cenario" "$rodada"; then
        FEITAS=$((FEITAS + 1))
        echo "-- ok ($FEITAS/$TOTAL) --" >&2
    else
        RESTANTES=$((TOTAL - FEITAS))
        echo "" >&2
        echo "PAROU numa falha (provavelmente limite de sessão — ver a mensagem 'FALHOU' acima)." >&2
        echo "$FEITAS/$TOTAL rodadas completas; $RESTANTES faltam." >&2
        echo "Rode bench/bateria-completa.sh de novo depois que o limite resetar — ele" >&2
        echo "pula as rodadas já completas e continua de onde parou." >&2
        exit 1
    fi
done

echo "" >&2
echo "bateria completa terminada: $FEITAS/$TOTAL rodadas." >&2
