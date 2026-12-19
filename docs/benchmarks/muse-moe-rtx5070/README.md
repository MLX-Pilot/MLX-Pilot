# Evidências do Muse convertido na RTX 5070

O [relatório completo](../../muse-moe-rtx5070.md) discute o experimento de 19/12/2026. A comparação cobre 25 pares de requisições com um aquecimento por modelo. O [cliente Rust](../../../scripts/muse-rtx5070/runner/README.md) recebeu a mesma suíte. Para conferir os hashes de prompts, limites, métricas e roteamento offline, execute na raiz do Pilot com PowerShell 7.4 ou posterior.

```powershell
./scripts/muse-rtx5070/moe/verify.ps1 -Published
```

| Arquivo | Interpretação |
|---|---|
| [results.csv](results.csv) | Medianas e picos. Valores decimais com vírgula. Tempos em ms e memória em MiB. |
| [dense-main](dense-main/) e [pair-stable-main](pair-stable-main/) | JSONL com métricas e SHA-256 da resposta visível, telemetria de GPU e RAM, argumentos sem caminhos locais, tempo até o endpoint de saúde e trechos de carga. |
| [eval](eval/) e [holdout](holdout/) | Saídas do avaliador de perplexidade e KL sem caminhos locais. O segundo corpus foi reservado à conferência. |
| [train](train/) | Erros, seleção de hiperparâmetros e métricas por camada. O diretório check-propagated mede o modelo recomposto usando a coluna relative_l2_before. |
| [student](student/), [flex-z](flex-z/), [pair-z](pair-z/), [final-z](final-z/) | Contagens dos IDs selecionados no modelo sem correção de 13 especialistas, flexível, compartilhado inicial e compartilhado final. As colunas após expert_1 são zero no último layout. |
| [manifest-first.json](manifest-first.json), [manifest.json](manifest.json) e [hashes.sha256](hashes.sha256) | Compilações e hashes do laboratório. Alguns arquivos identificados pelos hashes só existem na máquina de origem. |

A execução incompleta do denso com erro de transporte foi excluída. O [protocolo original](../../../scripts/muse-rtx5070/mac/suite.json) permite refazer a coleta. O hash de resposta não permite refazer a correção por conteúdo. As saídas textuais do modelo, pesos e vetores de ativação não foram publicados.
