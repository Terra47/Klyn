# Klyn 0.12.0

Novidades de acompanhamento de jogos e de desempenho. O Klyn segue gratuito, roda no seu computador, sem conta e sem telemetria.

## O que mudou

- **Relatório de sessão de jogo**: ao detectar um jogo (tela cheia ou programa configurado), registra CPU, memória, GPU e temperaturas e, ao fim da sessão, resume o que mais limitou o desempenho. Desligado por padrão. A detecção por tela cheia pode pegar vídeo ou F11 no navegador, e o nome do programa aparece no relatório.
- **Overlay de desempenho**: janela própria do Klyn, sempre no topo, sem foco e com o clique atravessando, desligada por padrão. Configurável em Configurações: métricas, canto, margem, tamanho do texto, opacidade, intervalo e layout compacto ou detalhado, com prévia. Não injeta nada em outros programas; a tela cheia exclusiva pode escondê-lo.
- **Alertas em segundo plano**: notificação quando CPU ou GPU ficam acima do limite por 1 minuto ou um disco pede atenção. Desligado por padrão.
- **GPU e memória de vídeo por processo** no Windows, pelos contadores do próprio sistema.
- **FPS pelo RTSS**: leitura opcional e somente leitura, apenas se o RivaTuner já estiver aberto. Sem ele, o campo mostra "-".

## Limitações conhecidas

- Nada disso foi validado em um Windows real com jogo; o leiaute da memória compartilhada do RTSS precisa de teste manual.

Licença: PolyForm Noncommercial 1.0.0. Veja o README.
