# Migração de perfis do MLX Pilot 0.1.5 para 0.1.6

Este teste de integração acompanha a [PR #82](https://github.com/MLX-Pilot/MLX-Pilot/pull/82) e complementa [local-organization.test.mjs](../tests/local-organization.test.mjs). Usa os dois daemons Rust reais, o harness de [_lib.mjs](./_lib.mjs), perfis sintéticos em diretórios temporários e portas de loopback. Dispensa o aplicativo desktop, pesos reais, contas, GPU e npm.

## Escopo

O [construtor](./migration-build.mjs) exporta os commits locais de [v0.1.5](https://github.com/MLX-Pilot/MLX-Pilot/commit/5ef94d7ed8e6744725fdaf46a30ad40299526ff3) e [v0.1.6](https://github.com/MLX-Pilot/MLX-Pilot/commit/38ba14052c7232429b3c5b9bed982c8631344c64) com `git archive`. Confere a versão no Cargo.toml e compila com `--locked` em uma pasta temporária. Salva só os dois executáveis e o manifesto com plataforma, arquitetura, commits e SHA-256. O teste confere o manifesto e exige binários distintos. Use apenas uma compilação própria de confiança. O hash identifica os arquivos, sem autenticar sua origem.

A execução aceita um diretório de binários e um arquivo de evidência novo. Não há argumento para apontar para um perfil existente. Cada caso cria sua própria pasta temporária de dados, home, configurações, cache, modelos, downloads, espaços de trabalho, cofre e banco. O daemon recebe um ambiente restrito e inicia no perfil sintético. A execução desativa instalação e inicialização automática. Um servidor local responde 503 às sondagens e registra as requisições. Só são aceitos GET sem corpo para `/api/version` na 0.1.5 e `/props` na 0.1.6. A segunda consulta ocorre ao listar capacidades dos GGUFs.

Os testes cobrem dados do daemon. Ficam fora do escopo o instalador, a atualização de binários do desktop, dados exclusivos do WebView, inferência, execução do código do plugin e recuperação de pesos corrompidos. A restauração é feita pelo teste a partir do backup. Não há promessa de downgrade automático.

## Executar

Na raiz do checkout com os patches aplicados, use Node.js 22.22, Git, tar e uma ferramenta Rust compatível com os dois Cargo.lock. No Windows, use o toolchain MSVC e o Windows SDK. No Mac, use as ferramentas de linha de comando do Xcode. `node:sqlite` pode emitir o aviso de recurso experimental. Os dois commits precisam estar disponíveis localmente. O procedimento não usa checkout, pull, push ou publicação. Cargo pode obter dependências de compilação. Se elas já estiverem em cache, defina `CARGO_NET_OFFLINE=true` para trabalhar offline.

### Windows x64 · PowerShell 7

```powershell
$ErrorActionPreference = 'Stop'
$out = Join-Path $env:TEMP ("mlx-migration-" + [guid]::NewGuid())
New-Item -ItemType Directory -Path $out | Out-Null
$pair = Join-Path $out 'bin'
node scripts/release-gate/migration-build.mjs $pair
if ($LASTEXITCODE -ne 0) { throw 'Falha na compilação' }
node scripts/release-gate/migration-015-016.mjs $pair "$out/migration.json"
if ($LASTEXITCODE -ne 0) { throw 'Migração reprovada' }
Get-Content -Raw "$out/migration.json"
```

Para incluir os dois cenários no executor de testes e repetir a suíte de organização local com o daemon 0.1.6, use a mesma sessão do PowerShell.

```powershell
$previousPair = $env:RELEASE_GATE_MIGRATION_BIN_DIR
$previousDaemon = $env:RELEASE_GATE_DAEMON_BIN
try {
    $env:RELEASE_GATE_MIGRATION_BIN_DIR = $pair
    $env:RELEASE_GATE_DAEMON_BIN = Join-Path $pair 'daemon-016.exe'
    node --test scripts/tests/migration-015-016.test.mjs scripts/tests/local-organization.test.mjs scripts/tests/release-gate.test.mjs
    if ($LASTEXITCODE -ne 0) { throw 'Falha nos testes' }
} finally {
    $env:RELEASE_GATE_MIGRATION_BIN_DIR = $previousPair
    $env:RELEASE_GATE_DAEMON_BIN = $previousDaemon
}
```

### macOS Apple Silicon · zsh

```sh
out=$(mktemp -d "${TMPDIR:-/tmp}/mlx-migration.XXXXXXXX")
pair="$out/bin"
node scripts/release-gate/migration-build.mjs "$pair" &&
  node scripts/release-gate/migration-015-016.mjs "$pair" "$out/migration.json" &&
  RELEASE_GATE_MIGRATION_BIN_DIR="$pair" RELEASE_GATE_DAEMON_BIN="$pair/daemon-016" \
    node --test scripts/tests/migration-015-016.test.mjs scripts/tests/local-organization.test.mjs scripts/tests/release-gate.test.mjs
```

Em ambas as plataformas, `out` contém os binários e o JSON. Para repetir a migração basta reutilizar `pair` com um nome de relatório novo. Os perfis e os backups históricos temporários são removidos ao fim de cada cenário. Sem `RELEASE_GATE_MIGRATION_BIN_DIR`, o arquivo `migration-015-016.test.mjs` exercita somente os controles negativos e o isolamento. Use o comando dedicado com o par compilado para validar a migração real.

## O que precisa passar

O [executor](./migration-015-016.mjs) roda dois casos completos, `clean` e `interrupted`. Cada um parte de um perfil novo gravado pela 0.1.5. O resultado exige saída 0, `status` igual a `pass` nos dois casos e `blockers` vazio. Um erro de compilação, de manifesto ou de escrita também encerra o comando com código diferente de zero. Só considere um JSON da execução atual.

| Verificação | Critério |
|---|---|
| Histórico | As duas sessões legadas, de origem `local` e `fork`, mantêm IDs, vínculo, títulos, pasta, fixação, arquivamento, ordem, cinco mensagens, texto Unicode e metadados de interrupção. |
| Configurações | `settings.json` continua no esquema 3. Ao salvar na 0.1.6, só os dois aliases legados do runtime passam a `internal`. O perfil OODA e as demais preferências persistem. |
| Modelos e workspaces | Os dois GGUFs sintéticos, arquivo de skill e arquivos de trabalho mantêm os hashes. O catálogo da 0.1.6 descobre também o download. O documento do workspace A e sua autorização não aparecem em B. |
| Plugins | O plugin interno de memória mantém a configuração. O pacote WASM instalado continua desativado e preserva hash, permissões e autorização para o documento correto. |
| Organização | Uma nova sessão Chat e outra Agente mantêm origem, nome e mensagens. A nota editada e fixada mantém seu checklist. A tarefa antiga continua desativada. O lembrete novo continua pausado, sem execução adicional. |
| SQLite | A sequência de migrações passa de 1–2 a 1–5. Colunas de agendamento, histórico de tarefas, Monitor e notas existem. A integridade e as chaves estrangeiras são conferidas com o daemon parado. Reinícios preservam os registros de aplicação das migrações. |
| Runtimes | A 0.1.6 mantém a aplicação pronta, os três provedores ociosos, sem PID ativo nem bytes baixados. |
| Recuperação | Em `interrupted`, um gatilho SQLite aborta o registro da migração 5 após a criação da tabela de notas. O processo deve falhar pelo motivo injetado e deixar registros 1–4. O teste remove só o gatilho e exige que o daemon complete a migração. Depois das novas gravações força o encerramento do processo e verifica tudo novamente. |
| Rollback | Com o daemon parado, o teste confere o SHA-256 da árvore completa, incluindo diretórios vazios e eventuais arquivos auxiliares do SQLite. Restaura uma cópia verificada no caminho original, reabre com 0.1.5 e atualiza de novo. Nenhuma nota, tarefa ou sessão posterior ao backup pode reaparecer. |

O encerramento forçado acontece depois da confirmação das gravações. A interrupção durante a migração é determinística e independente desse encerramento. Os controles negativos ainda verificam que um backup adulterado, incompleto ou com arquivos extras, um manifesto inválido ou alterações nas conversas impedem a aprovação.

## Integração com o release gate

Com as duas variáveis `RELEASE_GATE_*` definidas como nos testes, o bloco existente `migration_upgrade_rollback` executa também o par histórico. A verificação original de compatibilidade continua ativa. A evidência adicional fica em `results.migration_upgrade_rollback.validation.migration_015_016` no relatório do gate.

Para inspecionar somente esse bloco, rode o comando abaixo no ambiente configurado. No PowerShell, insira-o dentro de `try`. No Mac, prefixe-o com as mesmas duas atribuições de ambiente do comando de testes.

```sh
node scripts/release-gate/run-all.mjs --only migration_upgrade_rollback --output-dir "$out/gate"
```

Um gate parcial emite `NO-GO` global e código 1 por desenho. Confira o status do bloco e dos dois casos no JSON. A aprovação isolada da migração não equivale à aprovação de uma release.
