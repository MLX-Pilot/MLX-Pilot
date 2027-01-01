<p align="center">
  <img src="apps/desktop-ui/ui/assets/mlxpilot-banner.svg" alt="MLX Pilot — Orbital Command" width="720" />
</p>

# MLX Pilot (Arquitetura Multi-Provider)

[English](README.md) · Português (Brasil)

Projeto em Rust para execucao local de LLMs com roteamento multi-provider:
- MLX (Apple Silicon)
- llama.cpp embutido (cross-platform via `llama-server` gerenciado pelo daemon)
- Ollama (opcional)

Tambem oferece descoberta/download de modelos e interface desktop (Tauri).

A [identidade visual Orbital Command](docs/brand-identity.pt-BR.md) documenta a marca,
as fontes locais e a geração dos ícones do aplicativo.

## Idioma da interface

O aplicativo abre em inglês por padrão. Use **Language / Idioma** na barra superior para alternar entre inglês e português do Brasil. A preferência é mantida após reiniciar. A interface recarrega ao trocar o idioma e o trabalho salvo continua disponível.

## Executar um GGUF sem Ollama

Ao abrir o MLX Pilot, o daemon local inicia. Você pode consultar biblioteca, configurações e histórico com os motores ociosos. Selecionar um modelo ou reabrir uma conversa não dispara o carregamento dos pesos.

1. Baixe um GGUF compatível ou coloque o arquivo em `APP_MODELS_DIR` (normalmente `~/mlx-pilot-models` ou `MLX-Pilot-Data/models` no Windows portátil).
2. Abra **Modelos → Instalados**. Localize o GGUF principal, escolha **llama.cpp** em **Motor de inferência** se necessário e clique em **Chat**.
3. Envie uma pergunta. O primeiro pedido inicia o `llama-server` privado e carrega o modelo. A resposta aparece aos poucos. **Interromper geração** ou **Ctrl+.** cancela o pedido. O chat salva o texto recebido como resposta incompleta. O ícone ao lado das métricas copia a resposta em Markdown.

**O Ollama é opcional.** Use **Modelos → Motores → Conectar Ollama** para conectar antes do primeiro envio. Se precisar da instalação gerenciada, confira a versão, o tamanho do download e o destino antes de confirmar **Instalar Ollama**. Um perfil salvo do Ollama mantém o endereço e o modelo. Se a conexão falhar, tente novamente nesse provedor ou escolha outro modelo.

O [guia de desenvolvimento](README_DEV.pt-BR.md#provedores-sob-demanda) mostra exemplos da API e do empacotamento para Windows.

## Executar um modelo com o Strata

[Benchmark independente da RTX 5070](docs/integration/rtx5070-synthetic.pt-BR.md) · [Resultados sintéticos](docs/benchmarks/strata-rtx5070-2026-12-31/README.pt-BR.md) · [Medições históricas](docs/integration/rtx5070-prefill.pt-BR.md) · [Histórico de alterações](changelog.pt-BR.md)

1. Abra **Configurações → Strata** e instale o motor. O MLX Pilot baixa e verifica a versão fixada do Strata sob demanda.
2. Em **Modelos → Instalados**, abra as opções de motor de um modelo local. A verificação do Strata inspeciona o conjunto de arquivos GGUF ou o pacote nativo instalado e informa se o reconhece.
3. Selecione **Strata** para o modelo e inicie o motor. Use o mesmo modelo no Chat ou no Agente. Os controles e a telemetria ficam em Configurações.

O Strata usa os artefatos compatíveis no local em que já estão armazenados. Mantenha as partes do modelo e os arquivos auxiliares obrigatórios juntos. Consulte o [guia de integração e testes de hardware](docs/strata-integration.pt-BR.md) para os requisitos e as plataformas validadas.

## Raciocínio no chat

Selecione **Raciocínio** na caixa de mensagem. O MLX Pilot lembra a escolha por modelo e motor neste dispositivo. **Padrão** remove a preferência. O Qwen4-35B-A3B no Strata usa **Alto** por padrão e também aceita **Desativado**, **Baixo** e **Muito alto**. Você pode mudar o nível entre mensagens sem recarregar o modelo.

O menu aparece nas combinações locais reconhecidas pelo catálogo. Alguns modelos só permitem ligar ou desligar o raciocínio. O chat mostra o bloco expansível quando o motor envia raciocínio separado. O nível escolhido não fixa a quantidade de tokens.

## Presentation Studio e plugins WASM

A aba **Plugins** é a central de ferramentas: cada plugin pode ter backend WASM,
frontend HTML/CSS/JS e ferramentas disponíveis para a IA. O **Presentation Studio**
vem incluído e abre na aba **Apresentações**.

Para conhecer a arquitetura e ver o sistema funcionando, abra a
[apresentação para sala de aula](docs/apresentacao-plugins/index.html). Copie a
pasta [`docs/apresentacao-plugins/`](docs/apresentacao-plugins/) inteira e abra
`index.html` no navegador: os 12 slides, capturas e três vídeos funcionam offline,
sem instalação. O [guia de apresentação](docs/apresentacao-plugins/README.md)
inclui atalhos, roteiro de fala e exemplos exportados pelo Studio em JSON, PDF,
PPTX e HTML. As gravações mostram o Reading Notes 1.1.0 criando um caderno de
leitura com cinco slides e, em um projeto separado, a edição e exportação de um
exemplo editorial com duas imagens ilustrativas geradas.

A [apresentação final do TCC](docs/apresentacao-tcc/index.html) resume o trabalho
anterior e demonstra a evolução do Agente, dos workflows e da distribuição do
aplicativo. O [guia](docs/apresentacao-tcc/README.pt-BR.md) explica como abrir os
slides e os vídeos offline.

### Adicionar, ativar, desativar e remover

| Ação | Como fazer na interface |
| --- | --- |
| Adicionar | Abra **Plugins → Adicionar plugin**, selecione um arquivo `.mlxplugin.json`, revise as permissões, marque as que deseja conceder e clique em **Instalar plugin**. Para ativar, todas as permissões declaradas são necessárias. |
| Abrir | Clique em **Abrir** no cartão do plugin. O frontend próprio abre na central; o Presentation Studio abre em **Apresentações**. |
| Configurar | No cartão de um plugin de terceiros, clique em **Configurar** para conceder/revogar permissões, autorizar serviços, cadastrar credenciais e selecionar documentos. Funciona também com o plugin desativado. |
| Desativar | Clique em **Desativar**. A interface é fechada/bloqueada e novas chamadas às ferramentas são recusadas. A instalação e os documentos permanecem salvos. |
| Ativar | Clique em **Ativar** para liberar novamente a interface e as ferramentas autorizadas. |
| Remover | Clique em **Remover** e confirme. O pacote é desinstalado; documentos e revisões são preservados. A remoção continua valendo após reiniciar o aplicativo. |
| Reinstalar o Studio | Use **Reinstalar Presentation Studio**, disponível na central após removê-lo. Os projetos anteriores voltam a ficar acessíveis. |

Instale somente pacotes cuja origem você conhece. A revisão de permissões acontece
antes da instalação e mostra os destinos, métodos HTTP e cabeçalhos de credenciais
declarados. Plugins executam ferramentas em WASM; seus frontends ficam em um iframe
isolado, sem acesso ao DOM principal, shell ou filesystem arbitrário. A ponte do
SDK permite chamar ferramentas do próprio plugin, serviços HTTP autorizados e
documentos selecionados. O daemon valida cada acesso e injeta credenciais sem
entregar seus valores ao plugin.

### Autorizar serviços, credenciais e documentos

Abra **Plugins → Configurar** no plugin desejado:

1. Revise as **Permissões**. Todas as permissões declaradas são necessárias para
   executar o plugin; revogar qualquer uma bloqueia sua execução até nova concessão.
2. Em **Serviços autorizados**, confira a URL e marque **Autorizar serviço**.
   Serviços começam desautorizados. Use HTTPS para serviços externos. Para um
   serviço local, autorize explicitamente **Permitir acesso à rede local**;
   HTTP é aceito somente para endereços locais autorizados.
3. Se houver credencial, preencha o campo de senha. Deixe vazio para manter a chave
   existente, digite outra para substituí-la ou marque **Remover credencial
   cadastrada**. O valor salvo não é exibido nem retornado ao plugin.
4. Selecione os projetos do **Presentation Studio** que o plugin pode acessar e,
   se necessário, marque **Permitir criar novas apresentações**. Ler um projeto
   não autoriza editar: são necessárias também as permissões correspondentes.
5. Clique em **Salvar configuração**. A interface aberta é recarregada com as
   autorizações atuais, ou fechada quando uma permissão necessária foi revogada.

As permissões gerais pertencem à instalação do plugin. Serviços, documentos e
credenciais são configurados por workspace; as chaves ficam no cofre criptografado
local. Atualizações que mudam os serviços ou as permissões declaradas zeram as
autorizações de serviços/documentos, exigindo revisão. Reutilizar o mesmo ID de
serviço/credencial pode manter a chave cadastrada, mas não reautoriza suas chamadas.

### Criar apresentações e exportar PDF/PPTX

1. Abra **Plugins → Presentation Studio → Abrir** e clique em **+ Nova**.
2. Escolha layouts, defina o briefing e a paleta em **Design**. Use **＋ Imagens**
   para enviar PNG/JPEG/WebP; em **Imagens**, descreva cada referência, insira-a no
   slide ou extraia uma cor com **Paleta**. Também é possível importar uma paleta.
3. Em **Chat**, selecione um modelo instalado e **Criar apresentação completa**.
   Basta escrever “Uma apresentação sobre jardins urbanos”. A IA define público,
   roteiro e direção de arte, escreve cada slide e faz uma revisão editorial.
   São 5 slides por padrão, ou até 12 por pedido. O progresso mostra cada etapa;
   a criação pode levar alguns minutos e pode ser cancelada.
   **Acrescentar slides** preserva o projeto atual. **Refinar apresentação atual**
   permite pedir ajustes específicos. Criar em um projeto já preenchido salva uma
   nova apresentação, preservando a anterior.
4. Edite com o mouse (arrastar, redimensionar, texto e propriedades) ou abra
   **Código e validação** para editar HTML, CSS, JavaScript ou o documento JSON.
   Há desfazer/refazer, salvamento automático e histórico de revisões.
5. Escolha **PDF**, **PPTX editável**, **HTML animado** ou **Projeto JSON** e clique
   em **Exportar**. Use **Apresentar** para testar a reprodução.

A direção visual combina sete composições (capa, divisão em colunas, cartões,
processo, afirmação, encerramento e gráfico) com estilos editorial, minimalista ou
marcante. A paleta escolhida é mantida, salvo pedido explícito para alterá-la. Peça,
por exemplo, “estilo editorial, animações suaves, sem estatísticas inventadas”.
Imagens enviadas são usadas pelos IDs e descrições; sem imagens, o editor compõe
com tipografia e formas. As premissas inferidas ficam nas notas do apresentador.

Antes de salvar, todos os slides são renderizados e verificados quanto a cortes,
sobreposição de textos e contraste em fundos sólidos. O modelo recebe uma rodada
de reparo para problemas visuais. Se o problema persistir, o projeto anterior é
preservado. PDF/PPTX bloqueiam exportações com erros detectados; avisos de densidade
ou contraste não verificável aparecem em **Código e validação → Validar**.
CSS personalizado e imagens de fundo ainda exigem conferência visual humana.
Essas verificações reduzem defeitos mensuráveis; não substituem revisão editorial.

O PDF é exportado em 2560 × 1440 pixels por página e preserva o visual como imagens.
O PPTX contém elementos nativos editáveis
(textos, imagens, gráficos e tabelas); a opção **PPTX como imagens** preserva CSS
personalizado. Animações e transições são reproduzidas no HTML, enquanto PDF e
PPTX são estáticos. A exportação usa o documento estruturado original; não depende
de extrair elementos de um PDF já rasterizado.

### Criar com um template

A [atualização da Galeria de Templates](https://github.com/MLX-Pilot/MLX-Pilot/pull/77) adiciona comparações lado a lado e um player HTML que ajusta o palco fixo de 1280 × 720 à tela. Em **Plugins → Galeria de Templates → Abrir**, confira as prévias, escolha um template e um modelo local instalado e informe o assunto e a quantidade de slides. A paleta, os layouts, a densidade e o movimento do template orientam a criação. O resultado abre como um novo projeto editável no Presentation Studio.

A galeria local adapta o fluxo de prévia e seleção do [Presenton](https://github.com/presenton/presenton). O palco fixo e o carregamento progressivo se baseiam no [Frontend Slides](https://github.com/zarazhangrui/frontend-slides). A densidade do conteúdo e as notas do apresentador seguem a abordagem do [HTML Slides](https://github.com/bluedusk/html-slides).

### Modelo local recomendado para Mac M4 com 24 GB

O perfil de referência para o chat local é **Qwen 3.5 9B**, com contexto de **8192 tokens**
e raciocínio estendido desativado no chat do Studio. O modelo padrão ocupa cerca de
6,6 GB, deixando espaço para macOS, editor e exportação. O consumo total varia
com contexto, imagens e concorrência. Consulte o [modelo oficial](https://ollama.com/library/qwen3.5).
Os vídeos da apresentação documentam plugins, edição e exportação; não mostram
uma nova inferência desse modelo. O exemplo editorial do terceiro vídeo foi
preparado por direção de arte assistida e tem procedência registrada no material.

Para reproduzir esse perfil, conecte o Ollama em **Modelos → Motores**. Com o cliente `ollama` no PATH e o servidor gerenciado em execução na porta padrão, baixe o modelo.

```bash
OLLAMA_HOST=http://127.0.0.1:11438 ollama pull qwen3.5:9b
```

Para um servidor externo, ajuste `OLLAMA_HOST` ao perfil antes do download. Atualize a lista em cache com `POST /runtime/startup/retry` e `{"provider":"ollama"}`. Depois clique em **Chat → Atualizar modelos** no Studio.

### Desenvolver um plugin com backend e frontend

Um plugin reúne ferramentas de computação em WASM e, opcionalmente, uma interface
HTML/CSS/JavaScript. O mesmo backend atende aos botões da interface e às chamadas
da IA. O SDK gera o manifesto e empacota tudo em um `.mlxplugin.json`; instalar
esse arquivo conecta o plugin ao MLX-Pilot, sem um servidor separado por plugin.

#### 1. Gerar o projeto

Para desenvolver, use Node.js 20+, npm,
[Extism JavaScript PDK](https://github.com/extism/js-pdk) (`extism-js`) e
[Binaryen](https://github.com/WebAssembly/binaryen) (`wasm-opt` e `wasm-merge`) no
PATH. Quem apenas instala um pacote pronto não precisa dessas ferramentas.

Execute a partir da raiz deste repositório:

```bash
npm ci --prefix packages/plugin-sdk
node packages/plugin-sdk/src/cli.mjs init meu_plugin
cd meu_plugin
npm install
```

O scaffold já vem com uma ferramenta funcional de soma e uma tela para usá-la:

```text
meu_plugin/
├── package.json       # scripts de build/pack e dependência do SDK local
└── src/
    ├── index.ts       # definição do plugin e ferramentas compiladas para WASM
    ├── index.html     # estrutura da interface
    ├── frontend.css   # aparência da interface
    └── frontend.ts    # eventos da tela e chamadas ao backend
```

O SDK é referenciado por uma dependência `file:` deste checkout. Não é necessário
buscar `@mlx-pilot/plugin-sdk` em um registro npm; ao mover o projeto para outro
computador, ajuste essa dependência para o checkout correspondente.

#### 2. Definir ferramentas, entradas e permissões

Edite `src/index.ts`. Este exemplo mantém os nomes usados pelo scaffold:

```ts
import { definePlugin, defineTool } from '@mlx-pilot/plugin-sdk';

export default definePlugin({
  id: 'meu_plugin',
  name: 'Meu plugin',
  version: '1.0.0',
  permissions: ['compute'],
  frontend: {
    html: 'src/index.html',
    script: 'src/frontend.ts',
    style: 'src/frontend.css',
  },
  tools: [defineTool({
    name: 'summarize_numbers',
    description: 'Calcule a quantidade e a soma dos números fornecidos pelo usuário.',
    parameters: {
      type: 'object',
      properties: {
        values: { type: 'array', items: { type: 'number' }, maxItems: 1000 },
      },
      required: ['values'],
      additionalProperties: false,
    },
    mutating: false,
    execute({ values }: { values: number[] }) {
      return { count: values.length, sum: values.reduce((a, b) => a + b, 0) };
    },
  })],
});
```

O `id` do plugin e os nomes das ferramentas usam `snake_case`, com 1–30 caracteres.
A `description` explica à IA quando usar a ferramenta; `parameters` declara as
entradas em JSON Schema, validadas pelo host. `execute` recebe esse objeto e retorna
JSON de forma síncrona. Marque `mutating: true` em ferramentas que alterem estado;
o agente usa essa informação para bloquear mutações nos modos ReadOnly/DryRun.

| Permissão | Capacidade pelo host |
| --- | --- |
| `compute` | Cálculo e transformação dentro do WASM. |
| `network:request` | Requisições aos serviços declarados e autorizados. |
| `credentials:use` | Consultar se uma credencial está cadastrada e permitir sua injeção pelo host. |
| `documents:read` | Listar/ler apresentações autorizadas no workspace. |
| `documents:write` | Criar apresentações quando permitido e editar projetos autorizados por operações versionadas. |

Declarar a permissão não autoriza todos os serviços ou documentos: o usuário
escolhe esses acessos em **Configurar**. O guest WASM usa `createHostClient()`;
não recebe Node.js, DOM, `fetch`, shell, filesystem arbitrário ou valores secretos.

#### 3. Conectar a interface ao backend

O `frontend` acima faz o build incluir os três assets no pacote. O HTML contém os
elementos da tela; o CSS define o visual; o TypeScript trata eventos e usa a ponte
do SDK. Dentro de um evento, por exemplo:

```ts
import { createFrontendClient } from '@mlx-pilot/plugin-sdk';

const host = createFrontendClient();
document.getElementById('calculate')!.onclick = async () => {
  const output = document.getElementById('result')!;
  try {
    const result = await host.invoke('summarize_numbers', { values: [10, 20, 30] });
    output.textContent = JSON.stringify(result); // {"count":3,"sum":60}
  } catch (error) {
    output.textContent = String(error);
  }
};
```

Os IDs `calculate` e `result` já existem no HTML gerado. O scaffold também mostra
como ler os valores do campo de entrada. `host.invoke` retorna uma Promise; o host
confere ativação, permissões e schema antes de executar o WASM. Use `host.dispose()`
ao encerrar um cliente que você gerencie para liberar listeners e chamadas pendentes.

O fluxo é **interface → ponte do SDK → daemon → ferramenta WASM ou recurso
autorizado → resultado**. O frontend usa `host.invoke` para suas ferramentas e
também dispõe de `host.http`, `host.credentials` e `host.documents`.
Não configure uma URL de backend na tela: o aplicativo encaminha a chamada para
seu daemon local. Inclua os assets no pacote; CDNs e `fetch` direto ficam bloqueados
pela CSP. Navegar o iframe para outro documento invalida sua ponte, vinculada a um
token por abertura. Abrir `index.html` diretamente no navegador não fornece a ponte
do host; teste a conexão abrindo o plugin dentro do MLX-Pilot.

#### 4. Testar, compilar e empacotar

Na pasta `meu_plugin`, crie `fixtures.json` com entradas e resultados esperados:

```json
[
  {
    "tool": "summarize_numbers",
    "input": { "values": [10, 20, 30] },
    "expected": { "count": 3, "sum": 60 }
  }
]
```

Depois execute, ainda nessa pasta:

```bash
npx --no-install mlx-plugin test fixtures.json
npm run build
npm run pack
```

O teste de fixtures verifica a lógica JavaScript local. O build gera
`dist/plugin.json` e `dist/plugin.wasm`, incluindo o frontend no manifesto; o pack
gera **`meu_plugin-1.0.0.mlxplugin.json` na raiz do plugin**. Para conferir também
a execução WASM e a integração da tela, instale o pacote e teste pelo aplicativo.

#### 5. Instalar, conectar à IA e atualizar

1. Com o MLX-Pilot aberto, vá a **Plugins → Adicionar plugin** e selecione
   `meu_plugin-1.0.0.mlxplugin.json`.
2. Revise e conceda as permissões declaradas; clique em **Instalar plugin**.
   A instalação valida o pacote e o deixa ativo.
3. Clique em **Abrir** no cartão do plugin e teste **Calcular**. Para os números
   `10, 20, 30`, o resultado esperado é `{"count":3,"sum":60}`.
4. Para a IA usar a ferramenta, abra o **Agent**, selecione um modelo com suporte
   a ferramentas, use o toolset `general` ou `full` e o perfil de ferramentas
   `coding` ou `full`. O catálogo da execução registra
   automaticamente **`meu_plugin__summarize_numbers`**, com a descrição e o schema
   definidos no código. Se houver seleção explícita de ferramentas, inclua esse
   nome. As políticas e o modo de execução do agente continuam valendo.
5. Peça, por exemplo: “Use `meu_plugin__summarize_numbers` para calcular a quantidade
   e a soma de 10, 20 e 30”. Não é preciso manter a interface do plugin aberta para
   o agente chamar suas ferramentas; o plugin precisa estar instalado, ativo e
   autorizado. A disponibilidade no agente não adiciona chamadas de ferramentas
   automaticamente a todo chat comum.

Para atualizar, mantenha o mesmo `id`, aumente `version`, repita build/pack e
instale o novo arquivo pelo mesmo fluxo de permissões. Não há recarga automática
dos fontes: alterações em `.ts`, `.html` ou `.css` precisam ser recompiladas e
reinstaladas. Os botões **Desativar**, **Ativar** e **Remover** controlam o ciclo de
vida descrito acima. O ID `presentation` é reservado para o Studio embarcado.
Recompile também frontends que empacotaram uma versão antiga do SDK: a ponte atual
exige o token do documento isolado, fornecido automaticamente pelo SDK atualizado.

#### 6. Usar serviços e documentos

Para chamar uma API com Bearer token, declare o serviço em `definePlugin`.
`api.exemplo.com` é um destino ilustrativo: substitua-o pelo seu serviço real.

```ts
permissions: ['network:request', 'credentials:use'],
services: [{
  id: 'research_api', name: 'Minha API',
  base_url: 'https://api.exemplo.com/', methods: ['GET', 'POST'],
  credential: { id: 'api_token', header: 'Authorization', prefix: 'Bearer ' },
}],
```

Dentro de `execute`, o cliente WASM é **síncrono**:

```ts
import { createHostClient } from '@mlx-pilot/plugin-sdk';
const host = createHostClient();
// Chame consultar() dentro de execute; não faça chamadas durante o build.
function consultar() {
  if (!host.credentials.status('research_api').configured)
    throw new Error('Cadastre a chave em Plugins → Configurar.');
  const response = host.http.request({
    service: 'research_api', path: '/v1/search?q=design', method: 'GET',
  });
  if (response.status !== 200) throw new Error('A consulta não foi concluída.');
  return response.body; // O host injeta Authorization.
}
```

No frontend, `createFrontendClient()` oferece as mesmas capacidades com Promises.
Este exemplo edita o primeiro documento autorizado, usando sua revisão atual:

```ts
import { createFrontendClient } from '@mlx-pilot/plugin-sdk';
const host = createFrontendClient();
// Chame a partir de um botão da interface.
async function atualizarBriefing() {
  const projects = await host.documents.list();
  if (!projects.length) throw new Error('Autorize um projeto em Configurar.');
  const project = await host.documents.get(projects[0].id);
  return host.documents.edit({
    id: project.id, base_revision: project.revision,
    operations: [{ type: 'set_brief', text: 'Briefing informado pelo usuário.' }],
  });
}
```

`documents.get` retorna metadados das imagens, sem seus bytes. `documents.create({
title })` exige autorização de criação e inclui o projeto criado no acesso daquele
plugin. `documents.edit` aplica operações pelo WASM e rejeita revisões desatualizadas.
Ferramentas WASM que gravam documentos ou usam POST/PUT/PATCH/DELETE HTTP precisam
de `mutating: true`; quando chamadas pelo agente, exigem execução **Full**.
O SDK não oferece `credentials.get` ou `credentials.set`: chaves são administradas
somente na configuração, e o plugin consulta apenas `credentials.status(service)`.

Para integrar outro cliente local diretamente ao daemon, uma ferramenta instalada
também pode ser chamada por HTTP. Exemplo com o endereço padrão:

```bash
curl --fail-with-body http://127.0.0.1:11435/agent/wasm-plugins/meu_plugin/tools/summarize_numbers \
  -H 'Content-Type: application/json' \
  -d '{"values":[10,20,30]}'
```

O corpo é a entrada da ferramenta, sem um campo `input` adicional. Use o endereço
configurado do daemon caso tenha alterado a porta; a rota revalida ativação,
grants e schema. No frontend de um plugin, use a ponte do SDK em vez dessa rota.

O exemplo [`plugins/number-lab`](plugins/number-lab) reúne cálculo WASM e frontend.
O [`Reading Notes 1.1.0`](plugins/reading-notes) consulta o catálogo público da Open
Library, sem credenciais, e cria um **caderno de leitura editável**: capa,
referências bibliográficas e próximos passos, com fontes no briefing e nas notas.
Compile e empacote com `npm ci --prefix plugins/reading-notes`, `npm run build --prefix
plugins/reading-notes` e `npm run pack --prefix plugins/reading-notes`. Depois de
instalar, autorize o serviço **Open Library** e a criação de documentos em
**Configurar**. No frontend, use **Pesquisar livros** e **Criar caderno de leitura**.
A criação consulta o catálogo novamente e compõe entre três e sete slides para
uma a cinco obras, sem depender de um modelo. A captura de `urban gardens` mostra
cinco slides reais. Título, autoria e ano são metadados de catálogo; não há leitura
integral nem resumo inventado das obras. O projeto criado pode ser editado pelo
mouse, pelo código ou pelo chat com um modelo disponível e exportado no
[`Presentation Studio`](plugins/presentation-studio).

Consulte o [guia de arquitetura, SDK, permissões e API](docs/plugin-platform.pt-BR.md).

---

## Conceitos principais

### O que e um daemon?

Um daemon e um programa que roda em segundo plano (sem janela), esperando requisicoes.
Neste projeto, o daemon e um servidor HTTP local (por padrao `127.0.0.1:11435`) que expoe endpoints como `/health`, `/models`, `/chat` e `/catalog/...`.

### Camadas do projeto

1. Backend (Rust)
- Servidor HTTP com endpoints de saude, modelos, chat e catalogo.
- Roteamento dinamico para providers de inferencia.

2. Catalogo remoto
- Integracao com Hugging Face para busca, detalhes e downloads.

3. Interface desktop (Tauri)
- App nativo com abas de Chat e Modelos.

### Workspace Cargo

O repositorio e um workspace Rust com multiplas crates (core, providers e daemon), alem do app desktop.

---

## O que esta fase entrega

- Daemon HTTP em Rust com endpoints:
- `GET /health`
- `GET /models`
- `POST /chat`
- `POST /chat/stream`
- `GET /catalog/sources`
- `GET /catalog/models`
- `POST /catalog/downloads`
- `GET /catalog/downloads`
- `GET /catalog/downloads/{job_id}`
- Provedor MLX para modelos locais via CLI (`mlx_lm.generate` por padrão).
- Provider llama.cpp embutido com `llama-server` gerenciado pelo daemon.
- Provedor opcional do Ollama, ativado sob demanda.
- UI desktop (Tauri + frontend estatico).

---

## Agent

O [agente do MLX-Pilot](docs/agent_architecture.pt-BR.md) roda no daemon em Rust e usa o modelo e as ferramentas que você escolher.

### Recursos

- Agent loop completo em Rust com iteracao multi-turn e tool-calling.
- Loader de skills compativel com `SKILL.md` (sem injetar corpo integral no prompt).
- Prompt engineering adaptativo para modelos locais/remotos.
- Relatório de compatibilidade de skills, ferramentas e endpoints.

O agente tem uma API própria.

- `POST /agent/run`
- `POST /agent/gateway/events`
- `POST /agent/stream` (respostas, chamadas de ferramentas e aprovações em NDJSON)
- `GET /agent/providers`
- `GET/POST /agent/config`
- `GET /agent/skills`
- `POST /agent/skills/reload`
- `GET /agent/tools`
- `GET /agent/compat/report`
- `GET /agent/audit`
- `POST /agent/approve`

### Multi-provider

- Modelos locais via `mlx`, `llamacpp`, `strata` ou `ollama`.
- Providers remotos: `openai`, `anthropic`, `groq`, `openrouter`, `deepseek`.
- Endpoint customizavel (`custom`) com `base_url` e headers.
- Fallback opcional entre provider primario e secundario por configuracao.

### Seguranca

- `PolicyEngine` com allow/deny por glob, bloqueio de paths sensiveis e controle de egress.
- `ApprovalService` com modos `auto`, `ask` e `deny`.
- `AuditLog` estruturado em JSONL para trilha de execucao.
- Modo enterprise/paranoid com:
- capabilities declarativas por skill (`fs_read`, `fs_write`, `network`, `exec`, `secrets_access`)
- integridade de skill (SHA256 + pin opcional)
- cofre local criptografado para API keys
- airgapped mode e owner-only mode

### UI

- Aba **Agent** no desktop com configuracao de provider, modelo, execucao e seguranca.
- Controle de skills/tools ativos direto na UI.
- Control Plane completo para channels, plugins, skills, tools/policies, context/memory e runtime/health.
- Chat do agente integrado ao fluxo principal do MLX-Pilot.
- Aba **Workflows** com editor visual e motor de execucao nativo (`mlx-flow`), sem servico externo nem chave de API, documentado no [guia de workflows](docs/workflows.pt-BR.md).

### Validacao do Agente

- Estado atual validado por `GET /agent/compat/report`.
- UI smoke validations:

```bash
cd apps/desktop-ui
npm run test:e2e:channels-smoke
npm run test:e2e:skills-smoke
npm run test:e2e:agent-control-plane
npm run test:e2e:agent-workspace-ui
```

---

## Estrutura do repositorio

```text
mlx-ollama-pilot/
|-- Cargo.toml
|-- crates/
|   |-- core/
|   |-- agent-core/
|   |-- agent-tools/
|   |-- agent-skills/
|   |-- providers/
|   |   |-- mlx/
|   |   |-- llamacpp/
|   |   |-- ollama/
|   |   '-- http_llm_provider/
|   |-- bench_agent/
|   '-- daemon/
|-- apps/
|   '-- desktop-ui/
|       |-- ui/
|       '-- src-tauri/
'-- scripts/
```

| Pasta | Papel |
|---|---|
| `crates/core` | Contratos de dominio (tipos, erros, trait `ModelProvider`). |
| `crates/agent-core` | Agent loop, prompt builder, policy/approval/audit e runtime de skills. |
| `crates/agent-tools` | Ferramentas (read/write/edit/list/exec) e sandbox de IO. |
| `crates/agent-skills` | Parser/loader de skills e metadados de compatibilidade. |
| `crates/providers/mlx` | Provider MLX. |
| `crates/providers/llamacpp` | Provider llama.cpp embutido. |
| `crates/providers/ollama` | Provider Ollama. |
| `crates/providers/http_llm_provider` | Provider HTTP generico (OpenAI-compatible/Anthropic). |
| `crates/daemon` | Servidor HTTP principal. |
| `apps/desktop-ui` | App desktop Tauri e frontend. |
| `scripts` | Scripts de conveniencia (`run-desktop.sh`, `stop-daemon.sh`) para macOS/Linux. |

---

## Requisitos

### Requisitos gerais

- Rust 1.100.1 via `rustup` (versão usada na compilação da 0.1.5)
- Python com `mlx-lm` no ambiente usado pelo daemon (quando for usar MLX)
- Modelos locais

### Windows

Instale Rust e Build Tools:

```powershell
winget install -e --id Rustlang.Rustup
winget install -e --id Microsoft.VisualStudio.2022.BuildTools
```

No instalador do Visual Studio Build Tools, selecione:
- `Desktop development with C++`
- `MSVC v143`
- `Windows 10/11 SDK`

Validacao:

```powershell
rustup --version
cargo --version
```

Se `cargo` nao estiver no PATH:

```powershell
$env:Path += ";$env:USERPROFILE\.cargo\bin"
cargo --version
```

Instale a CLI do Tauri:

```powershell
cargo install tauri-cli --locked
```

### macOS/Linux

- Rust 1.100.1 via `rustup` (versão usada na compilação da 0.1.5)
- Ferramentas de build nativas do sistema

---

## Como rodar (desenvolvimento)

### Opcao A: somente daemon (API)

```bash
cargo run -p mlx-ollama-daemon
```

### Desktop com daemon integrado

Na raiz do repositório, execute o Tauri em um único terminal.

```sh
cd apps/desktop-ui/src-tauri
cargo tauri dev
```

O próprio desktop inicia o daemon, normalmente na porta 11435. Para usar um daemon separado, defina `MLX_PILOT_DISABLE_EMBEDDED_DAEMON=1` antes de abrir o Tauri. Para testar a inicialização sob demanda, use o comando acima. O script legado `scripts/run-desktop.sh` pode instalar dependências e reiniciar o daemon.

---

## Build de release

### Daemon

```bash
cargo build -p mlx-ollama-daemon --release
```

### Desktop (Tauri)

No Windows, prepare o motor antes do build. Consulte o [Guia do pacote Windows](README_DEV.pt-BR.md#motor-do-windows).

```bash
cd apps/desktop-ui/src-tauri
cargo tauri build
```

Artefatos esperados:
- Daemon (Windows): `target\release\mlx-ollama-daemon.exe`
- Daemon (Unix): `target/release/mlx-ollama-daemon`
- Bundle desktop: `apps/desktop-ui/src-tauri/target/release/bundle/...` (ex.: `.msi`, `.exe`, `.dmg`, `.deb`, `.AppImage`)

---

## Instalar o MLX Pilot

Baixe o instalador ou o pacote portátil da [versão mais recente](https://github.com/MLX-Pilot/MLX-Pilot/releases/latest) para o seu sistema.

| Sistema | Instalador | Portátil |
| --- | --- | --- |
| macOS com Apple Silicon | `MLX-Pilot-<version>-macos-arm64.dmg` | `MLX-Pilot-<version>-macos-arm64-portable.zip` |
| Windows x64 | `MLX-Pilot-<version>-windows-x64-setup.exe` | `MLX-Pilot-<version>-windows-x64-portable.zip` |
| Debian ou Ubuntu x64 | `MLX-Pilot-<version>-linux-amd64.deb` | `MLX-Pilot-<version>-linux-amd64-portable.tar.gz` |
| Debian ou Ubuntu ARM64 | `MLX-Pilot-<version>-linux-arm64.deb` | `MLX-Pilot-<version>-linux-arm64-portable.tar.gz` |

Confira o arquivo baixado com `SHA256SUMS.txt`. Extraia todo o pacote portátil antes de abrir o aplicativo. No Windows, preserve a pasta `MLX-Pilot-Data` ao atualizar. Consulte o [guia de desenvolvimento](README_DEV.pt-BR.md) para compilar o aplicativo.

---

## Configuracao via variaveis de ambiente (daemon)

| Variavel | Padrao | Descricao |
|---|---|---|
| `APP_BIND_ADDR` | `127.0.0.1:11435` | Endereco e porta do daemon |
| `APP_LOCAL_PROVIDER` | `auto` | `auto`, `mlx`, `llamacpp` ou `ollama` |
| `APP_MODELS_DIR` | `~/mlx-pilot-models` | Diretório local dos modelos |
| `APP_MLX_COMMAND` | `mlx_lm.generate` | Comando do MLX, priorizando o ambiente `~/mlx-env` |
| `APP_MLX_PREFIX_ARGS` | vazio | Argumentos antes do modelo e do prompt |
| `APP_MLX_SUFFIX_ARGS` | vazio | Args apos o prompt |
| `APP_MLX_TIMEOUT_SECS` | `900` | Timeout da inferencia |
| `APP_MLX_AIRLLM_ENABLED` | `true` | Ativa fallback de memoria para modelos grandes (orquestrado no Rust) |
| `APP_MLX_AIRLLM_THRESHOLD_PERCENT` | `70` | Percentual RAM fisica para ativar o fallback |
| `APP_MLX_AIRLLM_PYTHON_COMMAND` | `~/mlx-env/bin/python` (`python` no Windows) | Python usado pelo bridge do fallback |
| `APP_MLX_AIRLLM_RUNNER` | `scripts/mlx_airllm_bridge.py` | Script bridge executado no fallback |
| `APP_MLX_AIRLLM_BACKEND` | `auto` | Backend do bridge: `auto`, `original` (AirLLM) ou `legacy` (mlx_lm) |
| `APP_LLAMACPP_SERVER_BINARY` | `llama-server` | Binario do llama.cpp |
| `APP_LLAMACPP_BASE_URL` | `http://127.0.0.1:11439` | URL do servidor llama.cpp |
| `APP_LLAMACPP_AUTO_START` | `true` | Permite iniciar `llama-server` ao solicitar inferência |
| `APP_LLAMACPP_AUTO_INSTALL` | `true` | Permite obter o motor sob demanda. O desktop desativa essa opção por padrão ao encontrar o binário privado |
| `APP_LLAMACPP_CONTEXT_SIZE` | `16384` | Context window |
| `APP_LLAMACPP_GPU_LAYERS` | `999` | Camadas na GPU |
| `APP_LLAMACPP_EXTRA_ARGS` | vazio | No Windows com uma única GPU NVIDIA via Vulkan, o motor gerenciado usa lotes de 64 e desativa CoopMat2 para agilizar o cancelamento. Isso pode reduzir a velocidade de leitura de prompts. Definir lote ou dispositivo manualmente desativa esse ajuste. Exemplo de lote padrão do b9601 com `-b 2048 -ub 512` |
| `APP_OLLAMA_BASE_URL` | `http://127.0.0.1:11438` | Endpoint gerenciado. Perfis existentes preservam o endereço configurado |
| `APP_OLLAMA_AUTO_START` | `true` | Permite iniciar o Ollama gerenciado sob demanda. Use `false` para um servidor externo |
| `APP_OLLAMA_AUTO_INSTALL` | `true` | Permite oferecer instalação gerenciada mediante confirmação |
| `APP_REMOTE_DOWNLOADS_DIR` | `APP_MODELS_DIR` | Destino dos downloads do catálogo |
| `APP_HF_API_BASE` | `https://huggingface.co` | Base da API Hugging Face |
| `APP_HF_PYTHON` | venv ou `python3` | Python para ferramentas HF |
| `APP_HF_TOKEN` | vazio | Token HF (modelos privados/gated) |
| `APP_CATALOG_SEARCH_LIMIT` | `18` | Limite da busca |
| `APP_CATALOG_DOWNLOAD_TIMEOUT_SECS` | `21600` | Timeout de download |

---

## Testar API rapidamente

Com o daemon rodando:

```bash
curl http://127.0.0.1:11435/health
curl http://127.0.0.1:11435/models
```

Exemplo de chat:

```bash
curl -X POST http://127.0.0.1:11435/chat \
  -H 'Content-Type: application/json' \
  -d '{
    "model_id": "Qwen3-Coder-30B-A3B-Instruct-MLX-4bit",
    "messages": [{"role":"user", "content":"Explique recursao em uma frase."}],
    "options": {"temperature":0.2, "max_tokens":128}
  }'
```

---

## Resumo rapido

- Backend: `crates/daemon`
- Providers: `crates/providers/*`
- UI desktop: `apps/desktop-ui`
- Execucao dev no Windows: dois terminais (`cargo run` + `cargo tauri dev`)
- Distribuicao final: `cargo tauri build` + publicacao dos instaladores

## Licença

O MLX Pilot está disponível sob a [licença MIT](LICENSE). Os componentes de terceiros distribuídos com o app mantêm seus próprios avisos de licença.
