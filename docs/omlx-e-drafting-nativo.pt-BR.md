# oMLX e comparação de drafting no desktop

[English](omlx-e-drafting-nativo.md)

## Plano e escopo

1. Auditar a seleção de modelos, as restrições da API do oMLX e a política do Strata antes de mudar o roteamento.
2. Reusar o cliente HTTP Rust para um servidor oMLX opcional no computador do usuário. Separar os IDs dos modelos do MLX tradicional e preservar perfis, streaming e ferramentas do Agente.
3. Levar a medição de drafting ao serviço Rust do painel **Motores de inferência**. Exigir início e aplicação explícitos, proteger perfis manuais e manter um caminho de restauração.
4. Retirar os scripts de calibração Node do pacote e compilar o Tauri pela CLI Rust. Verificar os contratos, rodar na RTX 5070 e abrir o portátil com ambiente isolado.

| Recurso | Situação verificada e decisão |
|---|---|
| MLX e oMLX | O MLX tradicional já existe. O novo cliente de oMLX é independente e vem desligado. O servidor do oMLX é administrado pelo usuário. |
| DFlash2 | O Strata já sabe selecionar o drafter, detectar o pacote local e verificar o modo efetivo. A comparação nativa usa essa mesma decisão. O oMLX controla seu próprio drafter. |
| MTP | O Strata já usa a camada MTP do Qwen4. Lightning MTP designa a implementação do oMLX. O cliente não presume equivalência entre as duas implementações. |
| Metal e PLE | O Strata e o oMLX têm implementações próprias. O Pilot agora reconhece também os nomes n-gram Q8 e BF16 nos perfis. Nenhum kernel CUDA é oferecido como binário Metal. Não há novo kernel Metal ou gerenciador de SSD no Pilot. |
| Seleção adaptativa | Antes, a escolha automática de drafting no Strata podia ler medições geradas por scripts. A nova campanha em Rust calcula a recomendação, grava os resultados no histórico e só altera a preferência após um clique separado. |

## oMLX local

No Mac que executa o servidor, abra as configurações do desktop, habilite **oMLX**, confira o endereço, aplique as configurações e use **Testar conexão**. O padrão é `http://127.0.0.1:8000/v1`. O servidor deve estar ativo no mesmo computador. Para autenticação, inicie o Pilot com `OMLX_API_KEY` no ambiente. Se mudar a porta com uma chave definida, salve e reinicie o Pilot para vincular a chave ao novo destino. Nunca cole a chave no endereço.

O daemon aceita HTTP em 127.0.0.1, localhost normalizado para IPv4 ou [::1], porta explícita e caminho /v1. Não usa proxy nem segue redirecionamentos. O endereço e a ativação são persistidos. A variável de ambiente não é gravada como parte dessa configuração. O catálogo tem limite de 1 MiB e prazo de 1,5 s. O Pilot consulta o catálogo antes de enviar a solicitação. Desative o fallback de modelo no próprio servidor para evitar substituições internas se um modelo sair do catálogo durante uma chamada.

Selecione um modelo identificado como oMLX no Chat ou no Agente. IDs como `omlx::qwen:fast` preservam o alias e o perfil publicado pelo servidor. A integração é de texto, com streaming e chamadas de ferramentas quando o servidor e o modelo suportam. A configuração do drafter, da memória e do modelo permanece no servidor. O painel Strata não altera um perfil do oMLX. A integração não instala um interpretador, um servidor ou pesos.

O [README do oMLX](https://github.com/jundot/omlx/blob/v0.8.6rc1/README.md) e o [código do catálogo](https://github.com/jundot/omlx/blob/v0.8.6rc1/omlx/server.py#L3869-L4050) descrevem a interface. No [anúncio de 0.8.6rc1](https://github.com/jundot/omlx/releases/tag/v0.8.6rc1), os 258,7 e 354,4 tokens/s são do M3 Ultra com oQ4e, respectivamente para uma solicitação e duas somadas. A publicação escolheu as duas melhores de três medições de 512 tokens. A temperatura foi 1,0. O resultado não estabelece uma meta para o M4 de 24 GB ou para Q3_K no Windows. A [PR 2140 do MLX-LM](https://github.com/ml-explore/mlx-lm/pull/2140) estava em rascunho na consulta. Não substituí o modelo pelo [REAP192](https://huggingface.co/mchen04/Qwen4-35B-A3B-REAP192-4bit-MLX), que altera o conjunto de especialistas. Não validei os números citados para o M4.

## Strata no painel Motores de inferência

Escolha o Qwen4 GSQ-RCO Q3_K previamente preparado com PLE Q8 e MTP. Em **Conjunto de testes**, selecione **Comparar drafting · 8K**. Pare uma sessão Strata ativa e clique em **Comparar drafting**. O serviço usa o motor oficial e dispensa o kit de compilação CUDA. A primeira execução apenas mede. A comparação exige um perfil limpo de 8K e não altera o perfil de 4K. Os prompts são fixos e não vêm do histórico do usuário.

- Cada modo usa uma sessão própria com KV INT8, uma sequência, temperatura zero e um aquecimento. São cinco pares alternados de limites de saída de 512 e 2.048 tokens. A janela de contexto é 8.192. A entrada não ocupa toda a janela.
- O serviço começa sem drafting, mede MTP e inclui DFlash2 somente se o Control e o inventário indicarem um candidato local. Não há download automático do drafter. Para o Qwen4, o [auxiliar RadixArk](https://huggingface.co/RadixArk/Qwen4-35B-A3B-Dflash2) exige preparação no formato do backend.
- O Control pode declarar drafting desligado mesmo quando o motor propõe repetições do texto por busca de sufixo. A comparação desabilita essa busca nos três modos com `--suffix-draft 0`. O perfil temporário também desliga o cache de conversas estacionadas. A política de sufixo é repetida quando o usuário aplica a escolha. O cache normal do Chat permanece disponível.
- A recomendação exige aumento de pelo menos 5% nas duas medianas de geração contra o modo desligado, aumento de até 10% no tempo até o primeiro token e na latência total, respostas estáveis e idênticas, contadores válidos e mesma identificação da sessão em cada ensaio. O controle precisa ter zero propostas. Há verificação de residência de especialistas em CUDA. O critério ordena os elegíveis pela média geométrica das razões. Não compara com o perfil manual MTP 4K.
- **Aplicar drafting** grava uma preferência para a combinação medida. **Remover preferência de drafting** restaura a política anterior. Um perfil manual ou override tem prioridade. Uma alteração de hardware, driver, modelo, arquivos do drafter ou contexto pode impedir o reuso. A aplicação de um motor especializado e a de uma preferência de drafting ficam separadas. Não há alteração automática por navegação ou reinicialização.

## Implementação

Se um modelo oMLX estiver disponível, uma falha do catálogo de outro backend não o oculta. A chave opcional do oMLX é removida do ambiente herdado por ferramentas, instalações de skills e processos MCP. As permissões de leitura e execução de programas continuam importantes para proteger os demais dados do usuário.

O daemon consulta a identidade atual ao iniciar o Strata. Um resultado de outra GPU, driver ou conjunto de arquivos permanece no histórico, mas não determina o modo de execução. Remova a preferência salva antes de aplicar um motor CUDA. Se o Control falhar na partida ou informar um modo diferente do aplicado pelo painel, o daemon tenta uma vez o perfil original antes da primeira mensagem. Essa repetição não vale para escolhas manuais nem para os ensaios. O campo `engine_fallback` registra o motivo na sessão recuperada.

O adaptador está em [omlx.rs](../crates/daemon/src/omlx.rs). O daemon reusa o [cliente HTTP](../crates/providers/http_llm_provider/src/lib.rs). A [campanha](../crates/daemon/src/engines/drafting.rs) reusa o serviço, limite de tempo, reserva de runtime, cancelamento, registros, IPC Tauri e [medições Rust](../crates/engine-builder/src/bench.rs). A tabela `drafting` em `engines/engines.sqlite` é separada das autorizações de artefatos CUDA. As chamadas de Chat e Agente não compilam nem iniciam medições.

O desktop continua Tauri com interface WebView. O código de interface é executado pela WebView. As funções novas do aplicativo não exigem Node.js. Os utilitários .mjs de calibração ficam apenas no checkout de desenvolvimento. A CLI de distribuição é `cargo tauri`. O Control que já acompanha o Strata usa seu próprio Python. A ponte opcional de WhatsApp ainda depende de Node e a suíte de regressão de interface usa Node no ambiente de desenvolvimento. Nenhuma dessas rotinas fornece o novo cliente HTTP ou o algoritmo de seleção.

## Medição física na RTX 5070

A tentativa inicial `58813229-5599-477c-bb98-0da15f8fea56` detectou 35 propostas e sete aceitações na primeira resposta de 512 tokens do controle, embora a sessão informasse `off`. O avaliador recusou o resultado. A busca de sufixo é uma fonte independente de propostas no [executor Strata](https://github.com/Niko1221/Strata/blob/5b5df5c206da229f3b68069034b8f85d7eff482b/engine/src/program/generate.cpp#L1330-L1347). A correção desabilitou essa busca e passou a conferir a opção no comando efetivo e os contadores a cada requisição.

Na campanha corrigida `d8d6e8fb-79d4-495d-89f5-1539cde64c5f`, executei o serviço Rust sem WebView, sem kit de kernels ao lado do executável e com apenas diretórios do Windows no PATH. A instalação original não tinha o pacote DFlash2. Foram 396 segundos com o modelo local, MTP e controle. A medição inclui cinco amostras por tamanho em cada modo e exclui aquecimentos das medianas.

| Modo | Decode 512 | Decode 2.048 | TTFT em ms, 512 / 2.048 | Aceitação, 512 / 2.048 | Pico RSS / VRAM total em MiB |
|---|---:|---:|---:|---:|---:|
| Desligado | 84,0 | 87,2 | 519 / 464 | sem propostas | 8.817 / 10.864 |
| MTP | 96,2 | 92,6 | 505 / 443 | 47,9% / 52,6% | 9.145 / 10.888 |

As medianas de decode, em tokens/s, cresceram 14,5% e 6,2%. A média geométrica dos ganhos foi +10,3%. Os textos variaram tanto no controle quanto no MTP. O serviço registrou `no_gain` por falta de estabilidade e não recomendou a troca. Isso não demonstra perda de qualidade semântica nem ganho frente ao perfil manual de 4K.

### Portátil Windows com interface aberta

Na execução `9ceea761-3fbe-4d64-8a8f-707f560bf02c` de 19/12/2026 usei o Qwen4-35B-A3B GSQ-RCO Q3_K em uma cópia privada do desktop. A RTX 5070 de 12 GB usava o driver 621.01 com o i5-11400F e 32 GB de RAM. O Control preparou o pacote temporário do RadixArk com 222.655.488 bytes. Conferi o SHA-256 `5998c27230a728413d0011a3f9522ea9f856b1ccd8d7f078c4a3335b62ff008b`.

Em 574 segundos o aplicativo executou os três modos, com um aquecimento e dez gerações medidas em cada um. O processo confirmou `--prefill 4096 --vram-reserve-mib 960 --kv int8 --max-context 8192 --suffix-draft 0 --conversation-cache-mib 0`. O MTP usou `--spec 3 --spec-min-p 0.5`. O DFlash2 usou `--draft dflash2 --draft-fallback none --spec 6 --draft-conf 0.35 --draft-tap block-input` e o auxiliar Q4_0. O modelo alvo continuou Q3_K. Os três relatórios têm a mesma identidade de ambiente e o modo efetivo solicitado. Os contadores de cache permaneceram zerados.

| Modo | Limite de saída | Decode em tok/s | Variação contra desligado | Ponta a ponta em tok/s | Prefill em tok/s | TTFT em ms | Total em s | Aceitação |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Desligado | 512 | 92,3 | — | 86,0 | 125,7 | 422 | 5,95 | sem propostas |
| MTP | 512 | 103,2 | +11,8% | 95,4 | 138,2 | 386 | 5,36 | 47,9% |
| DFlash2 | 512 | 85,3 | −7,6% | 81,2 | 174,6 | 313 | 6,30 | 37,9% |
| Desligado | 2.048 | 93,4 | — | 92,1 | 159,0 | 331 | 22,24 | sem propostas |
| MTP | 2.048 | 107,7 | +15,3% | 105,7 | 160,2 | 326 | 19,37 | 53,8% |
| DFlash2 | 2.048 | 84,1 | −10,0% | 83,3 | 209,6 | 255 | 24,59 | 41,0% |

| Modo | Inicialização do modelo | Pico RSS em MiB | Pico total de VRAM em MiB | RAM livre mínima em MiB | Especialistas residentes em GiB |
|---|---:|---:|---:|---:|---:|
| Desligado | 41,65 s | 7.891 | 10.986 | 8.485 | 6,48 |
| MTP | 37,93 s | 8.128 | 10.950 | 8.101 | 6,70 |
| DFlash2 | 40,14 s | 8.199 | 10.858 | 7.431 | 6,69 |

O MTP ficou 13,5% acima do controle na média geométrica de decode. O DFlash2 adiantou o primeiro token e ficou 8,8% abaixo do controle e 19,7% abaixo do MTP em decode combinado. A latência total do DFlash2 cresceu 10,5% na saída longa frente ao controle. A menor aceitação e a maior quantidade de propostas são compatíveis com mais trabalho de verificação. Isolar a causa exige profiling adicional.

**Decisão do painel** — `no_gain`, sem candidato elegível. Todos os pares de respostas diferiram do controle por hash e o próprio controle variou entre repetições. Esta suíte mede equivalência textual e não atribui nota semântica. A ordem dos modos foi fixa, com os dois comprimentos alternados. A residência dos especialistas variou. Houve uma campanha com os três modos, sem segunda rodada independente de DFlash2. Por isso, as medianas são descritivas. Não inferir ganho sobre o perfil MTP 4K, sobre o ensaio CUDA de especialização ou sobre o Apple Silicon.

### Verificações e distribuição local

- Passaram `cargo fmt`, `cargo clippy` com avisos como erros, 732 testes do workspace e o teste Tauri em release. Quatro testes eram optativos. Executei também `local_hardware_fingerprint` na RTX. O OCR que exige download e os dois testes físicos da campanha de especialização anterior ficaram fora desta rodada.
- Passaram 135 testes de interface e 29 de distribuição. Uma falha da suíte de retomada do Ollama revelou gravações assíncronas pendentes quando uma conexão cai. O downloader Rust agora faz flush antes de devolver a interrupção. A suíte final passou.
- O ZIP `MLX-Pilot-0.1.7-Windows-x64-oMLX-local.zip` tem 518.814.520 bytes e SHA-256 `558c770d39b71a603284355af58e66d56e0f8b4bfe4036c094f6e867ee661481`. Contém o kit CUDA do laboratório, sem pesos, perfis, bancos pessoais ou scripts .mjs. O executável extraído corresponde ao binário release compilado com `cargo tauri build --no-bundle -- --locked`.
- No portátil real, habilitei o oMLX em um perfil isolado, validei a conexão, excluí um modelo de embeddings do catálogo de texto, conferi o retorno de streaming de `omlx::pilot:fast` e desativei a conexão. Usei um servidor local de teste para o contrato da API. Nenhum desempenho de inferência Apple foi medido. O servidor oMLX real e o Metal ainda exigem validação no Mac.
- A navegação em Chat, Agente e Motores de inferência preservou o andamento da campanha. A reabertura exibiu o histórico, manteve a aplicação desabilitada e não começou outra medição. As janelas fecharam com código zero. O SHA-256 original e final do perfil manual de 4K foi `3244fa6bcc23aa2e4cae071b7edd5389b473326d8d0b032c6b9efffaedc8e004`. Nenhum motor ou preferência foi ativado.

- Depois da verificação removi 18.740.443.310 bytes de pesos temporários da cópia de ensaio, incluindo o DFlash2. Mantive a instalação original do Q3_K. O painel só inclui DFlash2 se o pacote estiver preparado localmente.
