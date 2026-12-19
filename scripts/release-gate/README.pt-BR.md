# Auditoria de segurança de plugins

[English](README.md) · Português (Brasil)

O [guia de migração de 0.1.5 para 0.1.6](migration-015-016.md) mostra como testar os dois daemons em perfis isolados, injetar falhas e validar a restauração no Windows e no macOS.

## Experiência desktop

Depois de preparar o daemon e o Playwright como na CI, execute
`node scripts/release-gate/desktop-experience.mjs`. A suíte usa um perfil
temporário, o daemon real sem instalação automática de motores e o Chromium.
Para usar o Chrome instalado, defina `RELEASE_GATE_BROWSER_CHANNEL=chrome`.
O subdiretório `desktop-experience` de `RELEASE_GATE_OUTPUT_DIR` recebe
capturas, quadros de transição e medições de memória JavaScript após a
coleta de lixo. A suíte cobre navegação, teclado, preferências, movimento
reduzido, retorno sem Canvas, dimensionamento e os dois idiomas.

O teste do pacote Windows exige o executável extraído com os recursos ao
lado, WebView2, Python 3.12+, Playwright, psutil, Ollama e o modelo local
`qwen3:0.6b`. Execute uma vez com o pacote de referência e novamente com
o novo, passando `--before` apenas na segunda execução. Para testar o
llama.cpp sem Ollama, indique um GGUF local do Qwen3. O teste confere o
catálogo em repouso, ativa apenas o provedor escolhido e exige vários
trechos de resposta e atualizações visíveis no aplicativo instalado.

```powershell
python scripts/release-gate/desktop-inference.py $exeAnterior $saidaAnterior $ollama $modelos
python scripts/release-gate/desktop-inference.py $exeNovo $saidaNova $ollama $modelos --before "$saidaAnterior/report.json"
python scripts/release-gate/desktop-inference.py $exeNovo $saidaLlama --llamacpp --gguf $gguf
```

Em `$ollama`, informe o executável do Ollama. Em `$modelos`, informe a pasta
que contém `manifests` e `blobs`. A terceira execução é opcional e usa o
GGUF da cópia temporária com o llama.cpp do pacote. Ela verifica uma resposta
real separadamente da comparação de desempenho. O teste com `--before`
aceita a variante com prefixo `ollama::` da referência, verifica o provedor
e exige que o novo seletor ofereça uma única entrada para o modelo.

Use diretórios de saída novos. O script inicia a própria instância com
perfil isolado e depuração local temporária. O perfil temporário contém
uma cópia do modelo e é removido ao finalizar. Confira as
medianas e os casos de regressão em `investigate` antes de aprovar o pacote.
Estes testes complementam os blocos de `run-all.mjs`.

A auditoria da issue #60 usa um daemon real com estado temporário, dois plugins
de teste e um servidor HTTP local. As fixtures WASM são compiladas a partir de
WAT pelo exemplo Rust `plugin_security_fixture`, usando as dependências do
`Cargo.lock`. Nenhum modelo de IA ou serviço externo é necessário para executar
os cenários.

Prepare as dependências na raiz do repositório:

```sh
cargo build --locked -p mlx-ollama-daemon
npm ci --prefix apps/desktop-ui
npm ci --prefix packages/plugin-sdk
```

Execute a auditoria isolada:

```sh
node scripts/release-gate/plugin-security-smoke.mjs
```

`RELEASE_GATE_DAEMON_BIN` permite indicar um daemon já compilado;
`RELEASE_GATE_OUTPUT_DIR` define onde salvar as evidências. A seleção automática
do binário reconhece `.exe` no Windows. O processo de teste usa diretórios e
portas locais próprios, com instalação e inicialização automática de runtimes
desativadas.

## Evidências e limites

Os casos do broker atravessam as rotas HTTP do daemon e verificam autorização
por plugin, workspace e documento, revogação, credenciais, políticas de rede,
conflitos de revisão e limites de execução WASM. As respostas de rejeição são
conferidas junto com o estado final e, nos casos de rede, as requisições
observadas pelo servidor local.

O contrato da ponte executa as suítes existentes da interface e do SDK em
subprocessos. A suíte da interface usa **DOM simulado com jsdom**, incluindo o
evento de navegação que invalida a ponte. O relatório identifica essa modalidade;
ela não comprova navegação em um navegador real. A automação completa do percurso
com navegador e daemon reais pertence à issue #59.

Cada caso obrigatório deve aparecer uma única vez e passar. Falhas, testes
ignorados, ausência de casos, saída vazia ou erro de infraestrutura impedem a
aprovação. O relatório e os logs dos testes ficam no diretório de evidências.
Não são evidências de uma auditoria completa do produto nem de validação de
serviços externos pela Internet.

## Resultado no release gate

Para registrar apenas este bloco no relatório de release:

```sh
node scripts/release-gate/run-all.mjs --only plugin_security_smoke --output-dir temp/plugin-security-evidence
```

Esse comando retorna **código 1 e NO-GO**, mesmo quando o bloco de plugins passa,
porque os demais blocos ficam explicitamente como não executados. O relatório
JSON/Markdown distingue a aprovação do bloco da aprovação do release inteiro.

O gate completo mantém o comando:

```sh
node scripts/release-gate/run-all.mjs
```

Todos os blocos obrigatórios precisam passar. Uma exceção em um bloco é
registrada como falha e os demais blocos ainda produzem seus resultados. A CLI
retorna código diferente de zero para qualquer decisão NO-GO.

O resultado original de março foi preservado em
[`docs/release-gate/history/2026-03-07.md`](../../docs/release-gate/history/2026-03-07.md).
Seu GO é histórico e não aprova revisões posteriores.

O [relatório atual](../../docs/release-gate-report.md) registra a revisão e os
casos efetivamente executados. Os logs TAP, as respostas sanitizadas e o hash da
fixture permitem conferir a evidência sem publicar configurações ou credenciais
do daemon de teste.

## Regressões e CI

```sh
node --test scripts/tests/release-gate.test.mjs scripts/tests/plugin-bridge-security.test.mjs
```

O CI roda essas regressões, compila o daemon, executa a auditoria de plugins e
publica o artefato `plugin-security-audit`, inclusive quando a auditoria falha.
Os demais blocos do release gate continuam exigindo sua própria execução.

## Reading Notes no navegador

O bloco `plugin_browser_smoke` abre o frontend distribuído e usa o daemon local
com estado temporário. A pesquisa usa uma resposta de catálogo em loopback para
que os livros e os documentos tenham o mesmo conteúdo em todas as execuções.

Com Extism JS PDK e Binaryen no PATH (o workflow fixa as versões e verifica os
downloads), prepare o pacote e o navegador na raiz do projeto.

```sh
cargo build --locked -p mlx-ollama-daemon
npm ci --prefix apps/desktop-ui
npm ci --prefix packages/plugin-sdk
npm ci --prefix plugins/reading-notes
npm run build --prefix plugins/reading-notes
npm run pack --prefix plugins/reading-notes
npm exec --prefix apps/desktop-ui -- playwright install chromium
RELEASE_GATE_OUTPUT_DIR=output/playwright/plugins node scripts/release-gate/plugin-browser-smoke.mjs
```

O diretório de saída reúne a gravação da interface, os arquivos exportados e
os resultados do percurso. Com Google Chrome instalado, a variável
`RELEASE_GATE_BROWSER_CHANNEL=chrome` seleciona esse navegador. A execução
completa por `run-all.mjs` exige o bloco e todos os seus casos.

Para verificar também o serviço externo com o pacote compilado, execute
`node scripts/release-gate/reading-notes-live.mjs`. Esse resultado depende da
disponibilidade da Open Library no momento da consulta.
