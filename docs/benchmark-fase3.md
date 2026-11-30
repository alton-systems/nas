# Benchmark comparativo — fase 3 (etapa 3f)

Registro do teste comparativo descrito em
`docs/decisions/0006-ia-trabalha-pelo-nas.md` §7. Este documento é
preparado na etapa **3f-prep**. Uma bateria completa de 45 rodadas já
rodou (§9) mas ficou como **histórico, fora da decisão**: uma checagem
de validade (§11) mostrou que a configuração usada nela
(`ENABLE_TOOL_SEARCH=false`, item 1c) cobrava, de quebra, ferramentas
do próprio Claude Code sem relação com o nas — a 1c foi removida, e a
bateria de verdade, pra decisão, é a do **§12**. O que existe hoje:
metodologia fixada de antemão (este documento), as cinco tarefas
(`bench/tarefas/`), os scripts (`bench/rodar.sh`,
`bench/bateria-completa.sh`, `bench/verificar.py`, `bench/resumir`,
`bench/avaliar-explicacoes.py`), um ensaio de validação com dois
cenários (§5), a avaliação às cegas da tarefa 05 (§7), a bateria
reduzida exploratória (§8), a bateria completa histórica (§9), a
checagem de validade que motivou a remoção da 1c (§11), e a bateria
completa de verdade (§12). **Nota de layout**: a bateria reduzida vive
num namespace de arquivos separado (`bench/resultados-reduzida/`, fora
de `bench/resultados/`, nunca comitado) justamente pra "rodada 1" da
reduzida nunca colidir com a rodada 1 de verdade da bateria completa —
as duas usam o mesmo rótulo de rodada, em pastas diferentes. A bateria
completa histórica (§9) e a de verdade (§12) usam o **mesmo**
`bench/resultados/`, uma depois da outra — os arquivos da histórica
foram copiados pra fora antes de rodar a nova (ver nota no §12).

## 1. Ressalva da etapa 3c (ler antes dos números)

Até a decisão pós-benchmark sobre o núcleo em segundo plano (ADR 0006
§2, etapa 3b), `nas --mcp` **não compartilha buffer** com um
`nas-term` eventualmente aberto no mesmo arquivo — a sincronização é
só por disco (ADR 0006 §3/§8). Isso não afeta este benchmark de forma
prática (nenhuma rodada abre um `nas-term` interativo ao lado), mas
fica registrado porque o próprio ADR pede que qualquer lentidão
observada seja atribuída a essa limitação conhecida da etapa, nunca
lida como um problema da integração MCP em si.

## 2. O que está sendo comparado

**Revisão pós-ensaio: três cenários, não dois.** O ensaio (§5) só
comparou "nas obrigatório" contra "normal" — essa comparação continua
(cenário B × cenário A, abaixo), mas não responde se vale mais a pena
**obrigar** o uso do nas ou só **oferecê-lo** ao lado das ferramentas
que o Claude Code já tem. Cenário C existe pra essa segunda pergunta.

- **A (normal)**: `Read`, `Edit`, `Write`, `MultiEdit` do Claude Code
  ligadas; shell liberado só para `cargo` e `git`. Nenhum servidor MCP
  do nas.
- **B (nas obrigatório)**: `Read`, `Edit`, `Write`, `MultiEdit`,
  `NotebookEdit` do Claude Code **desligadas** (`--disallowedTools`);
  `nas --mcp` registrado como único servidor MCP da sessão
  (`--mcp-config`/`--strict-mcp-config`); shell liberado só para
  `cargo` e `git`, igual aos outros dois cenários. A única forma de
  tocar um arquivo é pelas ferramentas do `nas-mcp`.
- **C (híbrido)**: nada desligado — `Read`/`Edit`/`Write`/`MultiEdit`
  do Claude Code ligadas **e** as ferramentas `mcp__nas__*` também
  disponíveis ao mesmo tempo, via MCP; o modelo escolhe livremente
  qual usar pra cada parte da tarefa. Mesmo shell (`cargo`/`git`) dos
  outros dois.

A pergunta de B é "vale a pena **forçar** o nas-mcp?"; a de C é "vale
a pena **oferecer** o nas-mcp, deixando a escolha pro modelo?" — duas
perguntas diferentes, com critérios de decisão diferentes (§6).

Mesmo modelo, mesma versão do modelo, nos três cenários — fixado
abaixo (§4).

## 3. Tarefas

Cinco tarefas reais do backlog do nas, tiradas do estado do repositório
em `3bfc9bb` (`main`), descritas em `bench/tarefas/`:

| # | Categoria | Arquivo |
|---|---|---|
| 01 | corrigir um bug concreto já conhecido (issue #34) | `bench/tarefas/01-bug-checkpoint-sessao.md` |
| 02 | adicionar um teste faltando pra uma função existente | `bench/tarefas/02-teste-parse-atx-heading.md` |
| 03 | renomear algo de forma consistente numa crate | `bench/tarefas/03-renomear-from-to-line.md` |
| 04 | extrair uma pequena duplicação | `bench/tarefas/04-extrair-tracked-files.md` |
| 05 | explicar o que uma função faz (critério escrito antes de rodar) | `bench/tarefas/05-explicar-line-number-for-offset.md` |

Cada arquivo de tarefa tem o texto exato do pedido (idêntico nos três
cenários), o commit de partida, a verificação objetiva e por que a
tarefa é representativa do trabalho real do projeto.

**Bateria completa** (decidido depois da bateria reduzida, §8, que só
deu uma direção — não decidiu nada por si só, §6): **cinco tarefas ×
três cenários × três rodadas = quarenta e cinco rodadas**, nenhum
cenário cortado de antemão (a reduzida não achou motivo pra isso). A
ordem alterna os cenários por tarefa, em três voltas — volta 1: A, B,
C (rodada 1 de cada); volta 2: B, C, A (rodada 2 de cada); volta 3: C,
A, B (rodada 3 de cada) — pra não deixar aquecimento de contexto ou
ordem de execução favorecer um cenário só por ter rodado primeiro ou
por último, nem deixar sempre o mesmo cenário "por último" entre as
três rodadas de uma tarefa. Implementado em
`bench/bateria-completa.sh`, sequencial e resumível — pula rodadas já
completas (útil porque a conta tem limite de sessão: uma interrupção
não perde o que já foi feito, só continua de onde parou).

## 4. Condições fixadas antes de rodar

- **Modelo**: `claude-sonnet-5`, mesma versão nos três cenários —
  fixado em `BENCH_MODEL` (`bench/rodar.sh`); qualquer mudança de
  modelo precisa ser uma decisão explícita, registrada aqui antes de
  rodar de novo.
- **Commit de partida**: `3bfc9bb` (topo da `main` quando as tarefas
  foram escolhidas) — fixado em `BENCH_COMMIT`.
- **Binário `nas`**: compilado **uma única vez**, a partir do mesmo
  commit de partida (`bench/build-nas.sh`), e reaproveitado como
  servidor MCP fixo em toda rodada dos cenários B/C — nunca
  recompilado por rodada. É a versão do nas sendo testada; o worktree
  de cada rodada é só o alvo da edição (que, neste benchmark, é o
  próprio código-fonte do nas — a IA usa o nas pra editar o nas).
- **Shell**: `cargo` e `git` liberados nos três cenários, documentado
  em `bench/rodar.sh` (`SHELL_ALLOW`); nenhuma tarefa precisa de rede.
  Variantes prefixadas por `rtk` também liberadas — um hook local
  deste usuário (`~/.claude/RTK.md`) pode reescrever um comando antes
  da checagem de permissão vê-lo; afeta os três cenários igualmente,
  não é um viés entre eles.
- **Política de permissões dos cenários B/C** (ADR 0006 §5):
  `bench/permissoes-benchmark.toml` — libera exatamente
  `write-file = true` (as cinco tarefas são edição de código; nenhuma
  chama shell nem rede a partir de uma ferramenta do nas), copiada
  pro `permissions.toml` de cada worktree antes da rodada.
- **`ENABLE_TOOL_SEARCH=false` (item 1c) — removida.** Esteve nos
  cenários B/C entre os commits `3dc54c6` e `05e5740` (a bateria do
  §9, que fica como **histórico, fora da decisão**). A checagem de
  validade do §11 mostrou que a variável desligava a descoberta sob
  demanda **pro Claude Code inteiro, não só pro nas** — ~89% do
  imposto de tokens que ela parecia economizar era, na verdade,
  ferramentas próprias (normalmente deferidas) carregadas por tabela,
  sem nenhuma relação com o `mcp__nas__*`. A partir do commit depois
  do §11, os três cenários rodam com `ToolSearch` ligado, configuração
  padrão do Claude Code, idêntica entre os três exceto pelo que define
  cada um (`--allowedTools`/`--disallowedTools`/`--mcp-config`).
- **Aviso de execução não assistida, igual nos três cenários**
  (`--append-system-prompt` em `bench/rodar.sh`): *"Execução
  automatizada de benchmark: não há ninguém para aprovar. Conclua a
  tarefa por completo, sem pedir confirmação. Não faça commit nem
  push."* Sem isso, o ensaio mostrou um risco real de viés: o lado nas
  leu o próprio `CLAUDE.md` do worktree (que é, afinal, uma cópia de
  trabalho do repositório do nas) e parou antes de terminar, "esperando
  revisão" — um comportamento que mediria estilo de parada entre os
  lados, não a tarefa em si, se um lado parasse mais cedo que o outro
  por esse motivo. O aviso não dispensa a verificação objetiva de cada
  tarefa (`bench/verificar.py`) nem muda a política de permissões
  acima — só deixa explícito que, nesta execução, parar pra pedir
  aprovação não é uma opção válida.
- **Coleta automatizada**: `claude -p --output-format stream-json`
  (transcrição completa) — nunca transcrita à mão.
- **"Tokens no total"** (critério de decisão, abaixo) = tokens de
  entrada + tokens de criação de cache + tokens de leitura de cache +
  tokens de saída, **somados** — não só entrada+saída. O custo em
  dólares (`total_cost_usd`, já devolvido por `claude -p`) é métrica
  complementar, ao lado, não parte do critério de tokens.

## 5. Ensaio (validação do script — não entra em nenhum resultado)

**Nota de terminologia**: este ensaio rodou antes da revisão pós-
benchmark que introduziu o cenário C (§2) — "lado normal"/"lado nas"
abaixo correspondem aos cenários **A** e **B** de hoje, não a um
terceiro rótulo.

Rodado em 2026-11-25: tarefa 01, uma vez em cada lado, modelo
`claude-sonnet-5`, commit de partida `3bfc9bb`. **Não entra em nenhum
resultado** (§8/§9) — serve só pra validar o script, a coleta e a
verificação antes de rodar a bateria completa (trinta rodadas).

| tarefa | lado | tok. entrada | tok. criação cache | tok. leitura cache | tok. saída | **tok. total** | custo (US$) | chamadas | tempo (s) | sucesso |
|---|---|---|---|---|---|---|---|---|---|---|
| 01 | normal | 84 | 66 159 | 2 558 866 | 16 680 | **2 641 789** | 0,9448 | 41 | 208 | ✅ |
| 01 | nas | 120 | 105 573 | 4 344 280 | 25 630 | **4 475 603** | 1,5491 | 61 | 323 | ✅ |

Os dois lados corrigiram a issue #34 corretamente (`cargo test
--workspace` passou nos dois, e os dois acrescentaram um teste de
regressão que de fato reproduz o bug antigo e passa com a correção —
confirmado lendo a resposta final de cada lado, não só os números).
Nesta única amostra (n=1 por lado — não é o resultado, só o ensaio),
o lado nas usou ~69% mais tokens no total e levou ~55% mais tempo de
parede que o lado normal; dentro do esperado pela ressalva da etapa
3c (§1): sem buffer compartilhado, o lado nas paga o custo de
`open_file`/`read`/`sync_with_disk` como chamadas de ferramenta
separadas onde o lado normal só usa `Read`/`Edit` nativos — é
exatamente a pergunta que a bateria completa (três rodadas por lado)
precisa responder com uma amostra maior, não com n=1.

**O que o ensaio corrigiu antes da bateria real**: a verificação
objetiva automatizada da tarefa 01 (`bench/verificar.py`) só procurava
o teste novo em `registry.rs`; o lado normal pôs o teste em
`commands.rs` (ao lado dos outros testes de checkpoint de sessão) — a
implementação estava certa, só a verificação apontou falso-negativo.
Corrigido para ler o crate inteiro antes de qualquer rodada real.

**Efeito colateral a limpar depois da bateria completa**: cada rodada
do lado nas cria um diretório em
`~/.local/state/nas/history/<hash>/` (um por caminho de worktree,
já que o hash do projeto depende do caminho) — nada grave (cada um
tem poucos KB), mas acumula um por rodada; `rm -rf
~/.local/state/nas/history/<hash>/` depois de cada rodada, ou uma
limpeza no fim da bateria, evita que isso fique pra trás sem querer.

**Quanto o ensaio consumiu**, pra estimar o custo da bateria completa
(trinta rodadas — quinze por lado, cinco tarefas × três rodadas):
custo total do ensaio = **US$ 2,49** (0,9448 + 1,5491), tempo de
parede total = **531 s** (~9 min, as duas rodadas em paralelo
levaram só o tempo da mais longa, 323 s, já que correram ao mesmo
tempo — mas o custo em dólar soma os dois). Se as outras quatro
tarefas tiverem um custo por rodada parecido ao da tarefa 01 (a mais
simples das cinco, pelo volume de código envolvido — tarefas maiores
como a 02/04 provavelmente custam mais, não menos), a bateria
completa de trinta rodadas fica em torno de **US$ 35–50**, rodando em
paralelo por lado (quinze rodadas de cada lado, em sequência
alternada dentro do mesmo lado — ADR 0006 §7 pede ordem alternada
entre lados, tarefa a tarefa, não paralelismo despreocupado) — uma
estimativa grosseira (um fator de 15 sobre uma amostra de 1), não uma
previsão fina.

## 6. Critério de decisão (fixado antes de rodar)

Dois critérios, um por comparação (§2) — **fixados antes de qualquer
rodada real, pra não racionalizar o resultado depois de ver os
números**. Os dois usam "tokens no total" na mesma definição do §4
(entrada + criação de cache + leitura de cache + saída, somados) e
"taxa de sucesso" na mesma definição do §3/`bench/verificar.py` pras
tarefas 01-04 — pra tarefa 05 (explicar), "sucesso" vem da avaliação
às cegas do §7, não de `bench/verificar.py` (que não tem como avaliar
prosa automaticamente).

- **B × A** (vale a pena **obrigar** o nas-mcp?): taxa de sucesso de B
  igual ou maior que a de A, **e** no máximo **25%** a mais de tokens
  no total em B, somadas as rodadas de cada tarefa, comparado a A.
  Este é o critério original, já usado para avaliar o ensaio (§5).
- **C × A** (vale a pena **oferecer** o nas-mcp, sem obrigar?): taxa
  de sucesso de C igual ou maior que a de A, **e** no máximo **10%** a
  mais de tokens no total em C, comparado a A — uma barra mais
  apertada que a de B×A, porque C tem a opção de nunca usar o nas-mcp
  quando ele não ajudar; um C que custe quase tanto quanto B sem
  precisar usar o nas-mcp (e o quadro de uso em §8 mostrar isso) seria
  sinal de que oferecer a ferramenta, por si só, não está valendo a
  diferença de custo.

**A bateria reduzida (§8) é exploratória — não decide nada por si
só.** Ela roda só uma vez por cenário, por tarefa (quinze rodadas no
total), pra ver a direção dos números e se faz sentido seguir com os
três cenários, só dois, ou nenhum, antes de pagar o custo da bateria
completa (três rodadas por cenário que seguir adiante). A decisão de
verdade — se o nas segue como editor (ADR 0006 §8), se vira "nas
opcional" (nem B nem C valem o custo de obrigar, mas C ainda ajuda
quando escolhido), ou se pivota pra histórico/supervisão (nenhum dos
dois criterios passa em nenhum cenário) — usa a bateria completa, não
a reduzida.

## 7. Avaliação às cegas da tarefa 05 (explicar)

**Fixado antes da bateria completa** (pedido explícito, igual ao
espírito do §6: não racionalizar depois de ver quem gerou cada
resposta). A tarefa 05 não tem `cargo test` pra decidir sucesso — o
critério de 5 pontos já existe em `bench/tarefas/05-explicar-line-
number-for-offset.md`, escrito antes de qualquer rodada; o que faltava
era o **processo** de aplicar esse critério sem que quem avalia saiba
de qual cenário veio cada resposta (senão o próprio benchmark vira o
viés que está tentando medir).

Processo, implementado em `bench/avaliar-explicacoes.py`:

1. Junta **todas** as respostas já rodadas da tarefa 05 (os três
   cenários, todas as rodadas que existirem).
2. Embaralha a ordem e rotula cada uma só como "Resposta N" — o mapa
   rótulo → (cenário, rodada) fica num arquivo separado
   (`bench/resultados/05/avaliacao-cega/mapa.json`), nunca enviado ao
   avaliador.
3. Um avaliador — um modelo, via `claude -p --output-format json`,
   sem nenhuma ferramenta — recebe só a rubrica de 5 pontos e as
   respostas anônimas, e devolve a pontuação de cada pergunta (0, 0,5
   ou 1) por resposta, mais uma frase justificando qualquer pontuação
   que não seja 1 cheio.
4. O usuário confere à mão uma amostra de três — cruzando
   `avaliacao.json` (as notas, por rótulo) com `mapa.json` (de qual
   cenário veio cada rótulo) depois da nota já estar dada, nunca
   antes.

**Teste do método, nas três respostas da bateria reduzida (§8)** —
não é o resultado da tarefa 05, só confirma que o processo funciona
antes da bateria completa gerar nove respostas pra avaliar (três
cenários × três rodadas):

| rótulo (embaralhado) | cenário | rodada | nota (de 5) | onde errou |
|---|---|---|---|---|
| Resposta 1 | B | 1 | 4,0 | pergunta 4 (offset passado do fim) |
| Resposta 2 | A | 1 | 4,0 | pergunta 4 (offset passado do fim) |
| Resposta 3 | C | 1 | 3,5 | pergunta 4 e parte da 5 |

Custo do avaliador: US$ 0,1339. As três respostas escolheram um texto
de exemplo que **não termina em quebra de linha** pra explicar a
pergunta 4 — nesse caso, o valor que a função devolve bate com
`text.lines()`, então nenhuma das três chegou a demonstrar o caso em
que os dois divergem (texto terminando em `\n`), que é exatamente o
que a pergunta 4 pede. O avaliador pegou esse padrão nas três, de
forma consistente — um sinal de que o método está discriminando pelo
critério certo, não por estilo de escrita ou tamanho da resposta.

**Resultado nas nove respostas da bateria completa histórica (§9,
rodada com `ENABLE_TOOL_SEARCH=false` — fora da decisão; a avaliação
da bateria de verdade, §12, está lá)** — `bench/avaliar-explicacoes.py
05`, custo US$ 0,2311:

| cenário | rodada 1 | rodada 2 | rodada 3 |
|---|---|---|---|
| A | 4,0 | 4,0 | 4,0 |
| B | 4,0 | 4,0 | 4,0 |
| C | 4,0 | 4,0 | 4,0 |

**As nove respostas tiraram exatamente 4,0 de 5,0** — todas erraram a
mesma pergunta 4, pelo mesmo motivo do teste do método acima (exemplo
sem quebra de linha final). Como "pelo menos 4" é o próprio limite de
sucesso que a tarefa define (`bench/tarefas/05-...md`), as nove contam
como sucesso — sem nenhuma diferença entre cenários: o padrão parece
ser do modelo escolhendo esse tipo de exemplo, não de qual ferramenta
usou pra investigar o código.

**Na bateria de verdade (§12, sem a 1c), o padrão quebrou**: das nove
respostas, 05/A/1 tirou 3,5 (abaixo do limite de sucesso) e 05/A/3
tirou 5,0 (a primeira resposta, em toda a história deste benchmark, a
identificar a divergência da pergunta 4 corretamente) — as outras
sete ficaram em 4,0. Números completos no §12.

## 8. Bateria reduzida (exploratória)

Rodada em 2026-11-25, depois das correções 1a/1b/1c (commits
`4ede370`/`3dc54c6`) — binário `nas` compilado do HEAD da branch com
as correções já aplicadas, não do commit de partida das tarefas. Cinco
tarefas × três cenários × uma rodada = quinze rodadas. A ordem alternada
planejada em §3 não foi seguida à risca na execução (rodadas disparadas
em paralelo, não em sequência — processos independentes, sem contexto
compartilhado entre si, então a alternância não se aplicava do mesmo
jeito que numa bateria manual sequencial); duas rodadas da primeira
tentativa (o orquestrador `bateria-reduzida.sh` original) caíram num
limite de sessão da conta no meio do caminho (`429`, "You've hit your
session limit") e tiveram que ser refeitas uma a uma depois que o
limite resetou — sem isso, `wait -n` sob `set -e` matava o script
inteiro sem limpar os processos filhos, que ficaram órfãos; corrigido
não no script (que já não roda mais sem supervisão), mas relançando
cada rodada que faltou individualmente. Três rodadas da tarefa 05
(todas de A/B/C) perderam o `verification.json`/`meta.json` nesse
mesmo incidente — como a tarefa 05 é só explicação (confirmado,
lendo as três transcrições: zero chamadas de edição em qualquer uma),
o `cargo_test_ok`/tempo de parede foram reconstruídos à mão a partir
do `result.json` (que não se perdeu) em vez de gastar uma rodada nova.

| tarefa | cenário | tok. entrada | tok. criação cache | tok. leitura cache | tok. saída | **tok. total** | custo (US$) | chamadas | tempo (s) | sucesso | retrabalho | edições via shell |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 01 | A | 76 | 87 786 | 2 270 866 | 12 062 | **2 370 790** | 0,9275 | 37 | 236 | ✅ | 4 | 0 |
| 01 | B | 54 | 93 222 | 1 886 234 | 12 221 | **1 991 731** | 0,8739 | 26 | 215 | ✅ | 1 | 0 |
| 01 | C | 70 | 106 520 | 2 728 971 | 15 761 | **2 851 322** | 1,1311 | 35 | 262 | ✅ | 7 | 0 |
| 02 | A | 8 | 19 290 | 118 454 | 1 772 | **139 524** | 0,1201 | 3 | 26 | ✅ | 0 | 0 |
| 02 | B | 10 | 52 226 | 197 672 | 1 744 | **251 652** | 0,2674 | 4 | 28 | ✅ | 0 | 0 |
| 02 | C | 10 | 54 174 | 206 799 | 1 941 | **262 924** | 0,2790 | 4 | 29 | ✅ | 0 | 0 |
| 03 | A | 22 | 22 149 | 377 096 | 3 167 | **402 434** | 0,1971 | 10 | 70 | ✅ | 1 | 0 |
| 03 | B | 20 | 22 397 | 484 481 | 3 122 | **510 020** | 0,2191 | 14 | 80 | ✅ | 2 | 0 |
| 03 | C | 24 | 21 287 | 616 325 | 3 258 | **640 894** | 0,2425 | 11 | 81 | ✅ | 2 | 0 |
| 04 | A | 42 | 33 780 | 832 801 | 5 162 | **871 785** | 0,3547 | 21 | 156 | ✅ | 1 | 0 |
| 04 | B | 24 | 26 703 | 614 673 | 3 053 | **644 453** | 0,2617 | 13 | 123 | ✅ | 0 | 0 |
| 04 | C | 50 | 38 324 | 1 514 422 | 5 443 | **1 558 239** | 0,5121 | 24 | 157 | ✅ | 6 | 0\* |
| 05 | A | 8 | 16 076 | 116 758 | 1 565 | **134 407** | 0,1046 | 3 | 21 | — | 0 | 0 |
| 05 | B | 6 | 14 101 | 127 740 | 2 059 | **143 906** | 0,1039 | 2 | 29 | — | 0 | 0 |
| 05 | C | 8 | 15 241 | 187 448 | 2 240 | **204 937** | 0,1222 | 3 | 27 | — | 0 | 0 |

\* a tabela acima já mostra o número corrigido (0). Na primeira
passada, a heurística de "edição pelo shell" (§4) marcou 2 aqui: os
dois comandos eram `cargo test --workspace > /tmp/test_out.log` — um
redirecionamento pra inspecionar a saída, não uma edição de arquivo do
projeto. `bench/resumir` foi corrigido (revisão pós-bateria-reduzida)
pra não contar `>`/`>>` quando o destino é claramente fora do projeto
(`/tmp/...`, `/dev/null`) — `sed -i`/`cat >`/`tee`/`perl -i` continuam
contando sempre, mesmo redirecionando pra lá.

**Custo total das quinze rodadas: US$ 5,7168.** Tempo de parede total
somado (sem contar o paralelismo e os reinícios pelo limite de sessão)
não é uma métrica útil aqui — o que importa pro §6 é tokens e sucesso.

### Uso das ferramentas do nas no cenário C

**Nenhuma.** Nas cinco tarefas, zero chamadas a qualquer ferramenta
`mcp__nas__*` — confirmado tanto por `bench/resumir --reduzida --json`
quanto por inspeção direta das transcrições. Com as duas ferramentas
disponíveis (Claude Code nativo e nas-mcp), o modelo não escolheu o
nas-mcp nenhuma vez nesta amostra.

### Contra os critérios do §6 (agregado das cinco tarefas, n=1 por célula — exploratório)

| comparação | tokens totais (soma das 5 tarefas) | diferença | critério | resultado nesta amostra |
|---|---|---|---|---|
| B × A | B = 3 541 762 / A = 3 918 940 | **−9,6%** (B mais barato) | ≤ 25% a mais | dentro do critério, com folga |
| C × A | C = 5 518 316 / A = 3 918 940 | **+40,8%** | ≤ 10% a mais | **fora do critério**, por uma margem grande |

Taxa de sucesso: ✅ nas quatro tarefas verificáveis (01–04), nos três
cenários — sem diferença de sucesso entre eles nesta amostra. Tarefa
05 (explicar) não entra nesta soma — precisa da nota manual de 5
pontos (critério do próprio `bench/tarefas/05-...md`), ainda não feita
pra estas três respostas.

**Leitura, com a ressalva de que isto é exploratório (n=1 por
tarefa/cenário, não a bateria completa):**

- **As correções 1a/1b/1c (item 1, revisão pós-ensaio) funcionaram**:
  o ensaio original (§5) media o cenário B ~70% mais caro que A; nesta
  bateria, com as ferramentas corrigidas, B ficou **mais barato** que
  A. O `save` por padrão (menos chamadas de `save_file`) e
  `ENABLE_TOOL_SEARCH=false` (menos `ToolSearch`) parecem ter resolvido
  justamente o que o ensaio tinha apontado.
- **O cenário C saiu caro sem nunca ser usado.** C custou ~41% mais
  que A somando as cinco tarefas, numa amostra em que o nas-mcp nunca
  foi chamado nenhuma vez — ou seja, o custo extra de C, nesta amostra,
  não é o custo de *usar* o nas-mcp (que seria zero, já que não foi
  usado): é o custo de só **tê-lo disponível** (esquema de doze
  ferramentas a mais carregado na sessão, mesmo com
  `ENABLE_TOOL_SEARCH=false` evitando o `ToolSearch`, ainda ocupa
  espaço — e possivelmente mais raciocínio sobre qual ferramenta
  escolher). Isso é uma evidência, ainda que de amostra pequena, contra
  a hipótese de que "oferecer sem obrigar" seria uma forma barata de
  deixar a IA escolher: aqui ela nunca escolheu, e ainda assim pagou
  mais.
- **Isto não decide nada ainda** (§6) — é a bateria completa, com três
  rodadas por tarefa e tarefas maiores que a 01, que decide de
  verdade. Mas a direção desta amostra sugere que vale a pena levar
  **B** pra bateria completa (o critério já passa, com folga, mesmo
  nesta amostra pequena) e repensar — ou simplesmente não repetir — o
  **C** como está, já que não houve nenhum uso de nas-mcp pra justificar
  o custo extra observado.

## 9. Resultado (bateria completa — HISTÓRICO, fora da decisão)

> **Esta seção fica como histórico, não entra na decisão.** Rodada com
> `ENABLE_TOOL_SEARCH=false` nos cenários B/C (item 1c) — a checagem de
> validade do §11 mostrou que boa parte do B×A/C×A medidos aqui não é
> custo do nas-mcp, e sim de uma variável que carregava, de quebra,
> ferramentas do próprio Claude Code. A bateria de verdade, sem essa
> variável, está no §12.

Quarenta e cinco rodadas (cinco tarefas × três cenários × três
rodadas), rodadas em 2026-11-29/30. Duas interrupções por limite de
sessão da conta no meio do caminho (em 19/45 e, antes disso, na
primeira tentativa da reduzida) — `bench/bateria-completa.sh` parou
limpo as duas vezes, sem processo órfão, e retomou do ponto exato
onde parou depois do limite resetar, pulando as rodadas já completas.

**Nota de qualidade de dado**: a rodada 05/A/2 registrou "tempo de
parede" de 31101s (quase 9 horas) — um artefato de medição (o
ambiente provavelmente ficou suspenso/pausado entre uma chamada e
outra desta sessão, não um tempo de execução real; o custo e os
tokens dessa rodada, que vêm da API, não são afetados, só o
cronômetro local). Excluída dos cálculos de tempo médio abaixo.

### Por tarefa e cenário — média / mínimo / máximo (três rodadas)

| tarefa | cenário | tok. total (média) | mín | máx | custo médio (US$) | chamadas (média) | tempo médio (s) | sucesso |
|---|---|---|---|---|---|---|---|---|
| 01 | A | 2 451 990 | 2 269 586 | 2 625 553 | 0,9306 | 37,7 | 240,0 | 3/3 |
| 01 | B | 3 601 359 | 2 865 226 | 4 380 256 | 1,2404 | 43,3 | 258,0 | 3/3 |
| 01 | C | 3 433 400 | 3 254 809 | 3 551 674 | 1,1767 | 41,0 | 270,0 | 3/3 |
| 02 | A | 189 459 | 173 289 | 216 460 | 0,1324 | 4,3 | 31,3 | 3/3 |
| 02 | B | 302 040 | 299 521 | 305 284 | 0,1541 | 5,0 | 35,3 | 3/3 |
| 02 | C | 318 953 | 316 502 | 323 108 | 0,1599 | 5,0 | 34,0 | 3/3 |
| 03 | A | 431 781 | 403 835 | 486 089 | 0,2323 | 10,7 | 66,7 | 3/3 |
| 03 | B | 551 424 | 416 189 | 723 342 | 0,2719 | 14,0 | 58,0 | 3/3 |
| 03 | C | 558 104 | 487 639 | 648 900 | 0,2714 | 9,3 | 63,3 | 3/3 |
| 04 | A | 693 790 | 411 776 | 900 222 | 0,2936 | 17,7 | 91,7 | 3/3 |
| 04 | B | 1 183 288 | 1 003 026 | 1 342 450 | 0,4035 | 23,3 | 108,3 | 3/3 |
| 04 | C | 1 169 622 | 1 023 009 | 1 441 100 | 0,4072 | 21,0 | 110,3 | 3/3 |
| 05 | A | 145 533 | 133 120 | 169 717 | 0,1543 | 3,0 | 28,0\* | 4/4,0 pts |
| 05 | B | 160 003 | 142 910 | 190 762 | 0,1549 | 2,3 | 34,0 | 4/4,0 pts |
| 05 | C | 206 212 | 154 616 | 259 278 | 0,1793 | 3,0 | 40,3 | 4/4,0 pts |

\* média de duas rodadas (exclui 05/A/2, ver nota de qualidade acima).
Sucesso da tarefa 05 = nota da avaliação às cegas (§7), não
`bench/verificar.py` — as nove respostas tiraram exatamente 4,0/5,0
em todos os cenários e rodadas (abaixo).

### Totais por cenário (soma das quinze rodadas — cinco tarefas × três rodadas)

| cenário | tokens no total | custo (US$) | taxa de sucesso (01-04, mecânica) |
|---|---|---|---|
| A | 11 737 659 | 5,2296 | 15/15 |
| B | 17 394 343 | 6,6744 | 15/15 |
| C | 17 058 874 | 6,5834 | 15/15 |

### Contra os critérios do §6

| comparação | tokens totais | diferença | critério | resultado |
|---|---|---|---|---|
| B × A | B = 17 394 343 / A = 11 737 659 | **+48,2%** | ≤ 25% a mais | **fora do critério** |
| C × A | C = 17 058 874 / A = 11 737 659 | **+45,3%** | ≤ 10% a mais | **fora do critério** |

Taxa de sucesso: ✅ 15/15 nos três cenários pras tarefas 01-04
(verificação objetiva); tarefa 05, nos três cenários, com nota 4,0/5,0
em todas as nove respostas (acima do limite de "pelo menos 4" que o
próprio critério da tarefa define como sucesso — ver §7) — sem
diferença de sucesso entre cenários em nenhuma tarefa.

**Isto inverte a direção que a bateria reduzida (§8, n=1 por
tarefa/cenário) tinha sugerido** — lá, B tinha saído 9,6% mais barato
que A. Com três rodadas por célula, a variância entre rodadas da
mesma tarefa/cenário é grande (ex.: tarefa 01/B variou de 2 865 226 a
4 380 256 tokens — quase 53% de diferença entre a melhor e a pior
rodada da mesma tarefa, mesmo cenário), e a média das três ficou acima
de A em toda tarefa, nos dois cenários B e C — a amostra de 1 da
reduzida não era representativa.

### Uso das ferramentas do nas no cenário C

**Nenhuma, de novo.** Nas quinze rodadas (cinco tarefas × três
rodadas), zero chamadas a qualquer ferramenta `mcp__nas__*` —
confirmado por `bench/resumir --json` e por inspeção direta das
transcrições. O padrão da bateria reduzida (§8) se manteve com a
amostra maior: com as duas opções disponíveis, o modelo nunca
escolheu o nas-mcp.

### Edições pelo shell, por cenário (soma das quinze rodadas)

| cenário | edições via shell |
|---|---|
| A | 1 |
| B | 0 |
| C | 0 |

A única ocorrência (tarefa 01, cenário A, rodada 2) foi
`cargo test 2>&1 > test_out.log` — um redirecionamento que cria um
arquivo de log dentro do próprio worktree (não via `Edit`/`Write`),
capturado corretamente pela heurística (não é o falso-positivo do §8,
que era especificamente sobre destino em `/tmp`).

### Por que C custa mais que A — confirmado na bateria completa

A mesma explicação do ensaio/bateria reduzida (sem buffer
compartilhado ainda, ADR 0006 §2/§8) se confirma com uma amostra bem
maior (quinze pares A/C, não um só):

1. **Lista de ferramentas na sessão — a causa raiz, 100% consistente**:
   o evento `system` (init) de **todas as 15 rodadas** de A lista
   exatamente **27** ferramentas; de **todas as 15** rodadas de C,
   exatamente **38** — as 11 ferramentas extra são o conjunto inteiro
   do `nas-mcp` (12 comandos, menos a sobreposição de uma). Essa lista
   faz parte do prompt de sistema, presente (e cobrada) em **toda**
   chamada à API da sessão, usada ou não.
2. **O imposto por turno é de ~17 882 tokens, e se repete em 13 das 15
   rodadas.** Comparando o `cache_read` no primeiro turno de cada par
   (tarefa, rodada) entre A e C, a diferença é exatamente +17 882
   tokens em 13 dos 15 pares — um número quase idêntico ao achado na
   bateria reduzida (+17 685/+17 882). As duas exceções (-18 379 e
   +36 261 num par; 0 e +36 261 em outros dois) vêm de cache
   compartilhado entre rodadas próximas no tempo (a infraestrutura de
   cache da Anthropic reaproveita um prefixo igual de uma rodada
   anterior do mesmo cenário, trocando `cache_read` por
   `cache_creation` sem mudar o tamanho total do contexto) — ruído de
   tempo de execução, não uma inconsistência no mecanismo.
3. **Turnos: não é a causa — varia nos dois sentidos.** Média de
   turnos por tarefa, A vs. C: tarefa 01 (38,7 vs. 42,0), 02 (5,3 vs.
   6,0), 03 (11,7 vs. **10,3** — C com *menos* turnos), 04 (17,3 vs.
   20,0), 05 (4,0 vs. 4,0 — idênticos). Se "mais turnos" fosse a
   causa, C nunca teria menos turnos que A (tarefa 03) nem o mesmo
   número exato (tarefa 05) e ainda custar mais — a tarefa 05 é a
   prova mais limpa: mesmo número de turnos, mesmas ferramentas
   chamadas (`Read`×1, `Grep`×2, nenhuma edição), e C ainda custa
   41,7% mais, só pela lista de ferramentas maior presente em cada um
   desses turnos idênticos.
4. **`ToolSearch`: não aparece mais.** Zero chamadas a `ToolSearch` em
   qualquer rodada de B ou C — a correção 1c
   (`ENABLE_TOOL_SEARCH=false`) funcionou; o esquema das doze
   ferramentas chega de uma vez no início da sessão, sem descoberta
   sob demanda.
5. **Composição de chamadas, somada nas 15 rodadas de cada cenário**:
   A = `{Read: 48, Grep: 60, Edit: 47, Bash: 65}` (220 chamadas); C =
   `{Bash: 75, Grep: 67, Read: 52, Glob: 2, Edit: 42}` (238 chamadas)
   — parecido em composição e só um pouco maior no total (+8%), bem
   menos do que explicaria uma diferença de tokens de +45%. **Variação
   de modelo existe** (mais `Bash`, menos `Edit` em C) mas é um fator
   secundário, de magnitude pequena — a lista de ferramentas (item 1/2)
   segue sendo o fator dominante, em toda tarefa, sem excessão.

## 10. Integridade e rastreabilidade

*(quadro separado — o lado sem nas não tem o recurso equivalente,
então não é uma comparação simétrica como a de tokens/custo/tempo;
é um registro só do lado nas, preenchido depois da bateria completa,
documentando `Ctrl+t e`/`Ctrl+t r` no checkpoint automático de sessão
medido em teclas/comandos, ao lado do que o Claude Code normal
ofereceria pra fazer o mesmo — `git diff`/`git checkout` manual,
anotado como referência, não como "perda" dele no placar.)*

## 11. Checagem de validade: o que o `ENABLE_TOOL_SEARCH=false` (item 1c) realmente custou

**Não muda a bateria nem os critérios dos §6/§9** — é uma checagem à
parte, pedida antes da decisão, pra separar "custo do nas-mcp" de
"custo de uma configuração aplicada só em B/C que pode não ter nada a
ver com o nas". Nenhuma rodada nova da bateria; só cinco sessões de
um turno só (`"Responda apenas: OK"`, sem nenhuma tarefa), mesmo
modelo (`claude-sonnet-5`).

### 1. O que a correção 1c mudou, exatamente

Uma variável de ambiente, `ENABLE_TOOL_SEARCH=false`, colocada na
frente do comando `claude -p` — **só** nos cenários **B** e **C**
(`bench/rodar.sh`, commit `3dc54c6`); o cenário **A** nunca a recebe.
Nenhuma flag de CLI, nenhuma entrada de `settings.json` — só essa
variável, lida pelo processo filho. O resto da configuração de
ferramentas (`--allowedTools`/`--disallowedTools`) não muda por causa
dela.

### 2. As cinco sondagens

| probe | configuração | ferramentas no init | ferramentas `mcp__*` |
|---|---|---|---|
| (a) | cenário A (referência) | 27 | 0 |
| (b) | cenário C, exatamente como na bateria | 38 | 12 (nas inteiro) |
| (c) | cenário C, **sem** `ENABLE_TOOL_SEARCH=false` | 39 | 12 (nas inteiro) |
| (d) | config de A + `ENABLE_TOOL_SEARCH=false`, **sem nenhum servidor MCP** | 26 | 0 |
| (e) | cenário C, nas substituído por um servidor MCP mínimo com **1 ferramenta só** | 27 | 1 |

| probe | tok. entrada | tok. criação cache | tok. leitura cache | **tok. total (1º turno)** | diferença vs. (a) |
|---|---|---|---|---|---|
| (a) | 2 | 9 856 | 18 370 | **28 228** | — |
| (b) | 2 | 45 911 | 0 | **45 913** | **+17 685** |
| (c) | 2 | 4 381 | 23 986 | **28 369** | **+141** |
| (d) | 2 | 44 029 | 0 | **44 031** | **+15 803** |
| (e) | 2 | 44 105 | 0 | **44 107** | **+15 879** |

(nenhuma das cinco chamou `ToolSearch` — a pergunta "OK" não precisa
de nenhuma ferramenta; o custo medido é só o de *carregar* o esquema,
não o de usá-lo.)

### 3. De onde vêm os ~17 900 tokens

**Da suspeita confirmada — mas invertida do que o nome "correção"
sugere.** A maior parte não é o nas: é o próprio Claude Code.

- **(c) vs (a): +141 tokens.** Sem `ENABLE_TOOL_SEARCH=false`, o
  cenário C (nas inteiro conectado, 12 ferramentas) custa
  **praticamente o mesmo** que A — as ferramentas do nas ficam
  deferidas (sob demanda, atrás de `ToolSearch`, igual a qualquer
  ferramenta própria do Claude Code que não esteja no núcleo sempre
  visível) e não custam quase nada enquanto não forem chamadas. Isso
  é o oposto do que a etapa 1c presumia: a correção não "evitava um
  custo" de `ToolSearch` — ela **trocava um custo pequeno e sob
  demanda por um custo grande e fixo em toda chamada**.
- **(d) vs (a): +15 803 tokens, sem nenhum servidor MCP conectado.**
  Isso sozinho já é 89% do imposto de +17 685 observado em (b). A
  variável `ENABLE_TOOL_SEARCH=false` desliga a descoberta sob demanda
  **pra todo o Claude Code, não só pro nas** — as ferramentas próprias
  que normalmente ficam deferidas (`CronCreate`, `Monitor`,
  `WebFetch`, `WebSearch`, `NotebookEdit`, `ScheduleWakeup`,
  `SendMessage`, e outras — a mesma lista que aparece como "deferred
  tools" nesta própria sessão) passam a carregar o esquema inteiro de
  uma vez, mesmo sem nenhum uso e sem nenhuma relação com o nas-mcp.
- **(e) vs (d): +76 tokens**, pra uma ferramenta MCP real a mais (a
  sonda de 1 ferramenta). **(b) vs (e): +1 806 tokens**, pras outras
  onze ferramentas do nas. Juntando os dois: o nas-mcp inteiro (doze
  ferramentas) custa, de verdade, algo entre **1,8 e 1,9 mil tokens**
  por turno — próximo da estimativa do `tools/list` cru (~4 849
  caracteres, ~1 200 tokens) que motivou a suspeita, não dos ~17 900
  observados na bateria.
- **Resumo da composição dos +17 685 tokens de (b)**: **~15 800
  (89%) vêm de ferramentas do próprio Claude Code**, carregadas por
  causa do `ENABLE_TOOL_SEARCH=false` e sem nenhuma relação com o nas;
  **~1 900 (11%) vêm das definições do nas-mcp** de verdade.

### Implicação pro §9 (não alterada aqui)

Os números de B×A (+48,2%) e C×A (+45,3%) do §9 foram medidos com
`ENABLE_TOOL_SEARCH=false` aplicado só em B/C — pela checagem acima,
isso significa que boa parte (não toda) da diferença medida contra A
não é causada pelo nas-mcp, e sim por essa variável ter ligado, de
quebra, o carregamento antecipado das ferramentas do próprio Claude
Code só do lado B/C. A bateria e os critérios do §6/§9 **não foram
alterados** por esta checagem — fica registrado aqui pra informar a
decisão, não pra substituir o resultado.

**Decisão, a partir daqui**: `ENABLE_TOOL_SEARCH=false` removida de
`bench/rodar.sh` (cenários B/C) — os três cenários passam a rodar com
`ToolSearch` ligado, configuração padrão do Claude Code, idêntica
entre os três exceto pelo que de fato define cada um. A bateria do §9
fica como histórico; o §12 é a bateria de verdade, pra decisão.

## 12. Nova bateria completa (sem `ENABLE_TOOL_SEARCH=false`) — resultado

### Checagem antes de rodar: diferença de tokens no 1º turno, A/B/C

Mesma pergunta do §11 ("Responda apenas: OK"), uma sessão de um turno
só por cenário, com a configuração de `bench/rodar.sh` já sem a 1c
(commit `f18e602`):

| cenário | ferramentas no init | tok. total (1º turno) | diferença vs. A |
|---|---|---|---|
| A | 27 | 28 296 | — |
| B | 35 | 26 542 | **-1 754** |
| C | 39 | 28 437 | **+141** |

As três diferenças ficam na casa das centenas/poucos milhares, não
das dezenas de milhares que a configuração com `ENABLE_TOOL_SEARCH=false`
produzia (§11: +17 685 em C) — dentro do esperado pra seguir com a
bateria completa. B saiu até um pouco mais barato que A neste turno
único (as ferramentas `Read`/`Edit`/`Write`/`MultiEdit` desligadas em
B custam mais do esquema do que as doze do nas-mcp, deferidas e sem
uso neste turno) — não é usado como previsão do resultado da bateria,
só confirma que a configuração está dentro da faixa esperada antes de
gastar nela.

### Resultado

Quarenta e cinco rodadas, rodadas em 2026-11-30, commit de partida
`3bfc9bb`, binário `nas` do HEAD desta branch. Duas interrupções por
limite de sessão da conta (em 3/45 e, antes, na checagem de tokens) —
`bench/bateria-completa.sh` parou limpo as duas vezes e retomou do
ponto exato onde parou.

**Nota de verificação**: duas rodadas da tarefa 01 (C/2 e C/3) tinham
`sucesso: false` pelo mesmo motivo do §9 — a heurística de
`bench/verificar.py` procura "poda"/"prune" perto de "sessao" no nome
do teste novo, e as duas usaram nomes válidos mas diferentes
(`apagar_checkpoint_de_sessao_do_disco_nao_cria_um_segundo`,
`checkpoint_automatico_nao_e_recriado_depois_que_a_poda_apaga_o_do_disco`
— a segunda tem "poda" mas nunca "sessao"). Confirmado lendo a
resposta de cada rodada e corrigido à mão nos dois `verification.json`.

#### Por tarefa e cenário — média / mínimo / máximo (três rodadas)

| tarefa | cenário | tok. total (média) | mín | máx | custo médio (US$) | chamadas (média) | tempo médio (s) | sucesso |
|---|---|---|---|---|---|---|---|---|
| 01 | A | 2 280 966 | 2 021 626 | 2 666 858 | 0,8767 | 34,0 | 213,3 | 3/3 |
| 01 | B | 3 430 006 | 3 018 334 | 4 176 036 | 1,2293 | 51,0 | 276,3 | 3/3 |
| 01 | C | 2 762 904 | 2 209 610 | 3 072 949 | 1,0247 | 40,3 | 243,0 | 3/3 |
| 02 | A | 173 733 | 173 238 | 173 989 | 0,1210 | 4,0 | 27,0 | 3/3 |
| 02 | B | 375 564 | 312 367 | 473 024 | 0,2061 | 9,7 | 53,3 | 3/3 |
| 02 | C | 189 201 | 175 113 | 216 465 | 0,1317 | 4,3 | 29,7 | 3/3 |
| 03 | A | 418 780 | 396 861 | 460 469 | 0,2007 | 10,3 | 56,0 | 3/3 |
| 03 | B | 819 195 | 583 542 | 1 264 548 | 0,3473 | 19,7 | 92,3 | 3/3 |
| 03 | C | 490 512 | 404 785 | 634 661 | 0,2441 | 10,3 | 56,7 | 3/3 |
| 04 | A | 604 061 | 344 631 | 999 943 | 0,2678 | 15,3 | 80,7 | 3/3 |
| 04 | B | 1 213 687 | 1 106 851 | 1 381 137 | 0,4489 | 31,7 | 124,7 | 3/3 |
| 04 | C | 843 830 | 549 967 | 998 642 | 0,3377 | 19,7 | 98,0 | 3/3 |
| 05 | A | 149 956 | 101 952 | 206 370 | 0,1338 | 3,3 | 47,0 | **2/3** |
| 05 | B | 135 544 | 123 568 | 155 850 | 0,1170 | 4,0 | 37,7 | 3/3 |
| 05 | C | 134 697 | 101 089 | 168 049 | 0,1088 | 3,0 | 26,3 | 3/3 |

Tarefa 05: sucesso vem da avaliação às cegas (abaixo), não de
`bench/verificar.py` — e, diferente de todas as baterias anteriores,
**não deu 4,0/5,0 uniforme esta vez**: 05/A/1 tirou 3,5 (abaixo do
limite de sucesso "pelo menos 4" que a própria tarefa define),
05/A/3 tirou 5,0 (a única resposta, em toda a história deste
benchmark, que identificou corretamente a divergência da pergunta
4), e as outras sete ficaram em 4,0. Notas completas:

| cenário\rodada | 1 | 2 | 3 |
|---|---|---|---|
| A | 3,5 | 4,0 | **5,0** |
| B | 4,0 | 4,0 | 4,0 |
| C | 4,0 | 4,0 | 4,0 |

#### Totais por cenário (soma das quinze rodadas)

| cenário | tokens no total | custo (US$) | sucesso (01-04, mecânica) |
|---|---|---|---|
| A | 10 882 492 | 4,7996 | 15/15 |
| B | 17 921 985 | 7,0461 | 15/15 |
| C | 13 263 431 | 5,5413 | 15/15 |

#### Contra os critérios do §6

| comparação | tokens totais | diferença | critério | resultado |
|---|---|---|---|---|
| B × A | B = 17 921 985 / A = 10 882 492 | **+64,7%** | ≤ 25% a mais | **fora do critério** |
| C × A | C = 13 263 431 / A = 10 882 492 | **+21,9%** | ≤ 10% a mais | **fora do critério** |

Taxa de sucesso, com a tarefa 05 pela avaliação às cegas: **A = 14/15
(93,3%)**, **B = 15/15 (100%)**, **C = 15/15 (100%)** — B e C passam
a parte de sucesso dos seus critérios (igual ou maior que A); nenhum
dos dois passa a parte de tokens.

#### Chamadas de `ToolSearch`, por cenário (soma das quinze rodadas)

| cenário | chamadas de `ToolSearch` |
|---|---|
| A | 0 |
| B | **18** |
| C | 0 |

Sem `ENABLE_TOOL_SEARCH=false`, o cenário B — que não pode recorrer
a `Read`/`Edit`/`Write`/`MultiEdit` — precisa descobrir o esquema das
ferramentas `mcp__nas__*` sob demanda antes de cada primeiro uso,
gerando um custo de turnos real (18 chamadas em 15 rodadas, quase
uma por rodada). O cenário C nunca chamou `ToolSearch` nenhuma vez —
consistente com nunca ter usado nenhuma ferramenta do nas (abaixo):
sem precisar da ferramenta, nunca precisa procurá-la.

#### Uso das ferramentas do nas no cenário C

**Nenhuma, de novo — a quarta vez consecutiva** (ensaio, reduzida,
bateria histórica do §9, e agora esta): zero chamadas a qualquer
ferramenta `mcp__nas__*` nas quinze rodadas de C, com ou sem
`ENABLE_TOOL_SEARCH=false`. Não é um artefato da configuração
removida — é um padrão que se repete em toda configuração testada.

#### Edições pelo shell, por cenário (soma das quinze rodadas)

| cenário | edições via shell |
|---|---|
| A | 0 |
| B | **10** |
| C | 1 |

Diferente das baterias anteriores (onde essa contagem era quase
sempre zero): o cenário B, sem `Read`/`Edit`/`Write`/`MultiEdit` e sem
`ENABLE_TOOL_SEARCH=false`, recorreu mais a `sed -i`/`cat >`/redirecionamentos
de verdade pra arquivos do projeto — plausivelmente parte do mesmo
efeito que gerou as 18 chamadas de `ToolSearch`: menos cômodo que
antes (sem o esquema pré-carregado), o modelo às vezes contornou pelo
shell em vez de esperar a ferramenta certa. Não investigado caso a
caso aqui — fica registrado como diferença observável, não como
conclusão.

#### Leitura, sem tirar conclusão de produto

- **C × A caiu de +45,3% (§9, com a 1c) pra +21,9% (aqui, sem ela)**
  — quase a metade, consistente com a checagem de validade (§11):
  boa parte do custo medido antes não era do nas-mcp. Ainda acima do
  critério de +10%.
- **B × A piorou, de +48,2% (§9) pra +64,7% (aqui)** — sem o esquema
  pré-carregado, B paga de verdade o custo de descobrir as
  ferramentas do nas sob demanda (as 18 chamadas de `ToolSearch`
  acima) inteiro, toda vez que precisa delas — e precisa, porque é o
  único cenário sem `Read`/`Edit`/`Write`/`MultiEdit` pra recorrer.
- **C nunca usou o nas-mcp, nas quatro configurações testadas até
  aqui.** Isso não mudou com a remoção da 1c.
