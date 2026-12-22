# Arquitetura

```mermaid
flowchart LR
    UI[Interface<br>src/ui] -- pedidos --> Motor[Motor<br>src/core/engine.rs]
    Bandeja[Bandeja<br>src/platform/tray.rs] -- pedidos --> Motor
    Motor -- estado --> UI
    Motor -- estado --> Bandeja
    Motor --> Limpeza[Limpeza<br>src/core/cleaner.rs]
    Limpeza -- UAC --> Auxiliar[Auxiliar elevado<br>mare.exe --deep-helper]
    Instalador[installer/] --> Setup[src/setup]
    Setup --> UI
```

| Pasta | Papel |
| --- | --- |
| `src/core` | Medição, limpeza, regras do automático, histórico. Não conhece a interface. |
| `src/platform` | Bandeja, instância única, início com o Windows, ícones, janela. |
| `src/ui` | Telas, componentes, molas e o shader do orbe. |
| `src/setup` | Instalação e desinstalação. |
| `installer` | Executável que embute o app comprimido e chama `src/setup`. |

## Limpeza

**Rápida.** Chama `EmptyWorkingSet` em cada processo acessível, menos os protegidos. O Windows move as páginas para o cache em espera, de onde voltam se forem necessárias.

**Profunda.** O próprio executável é iniciado como administrador com `--deep-helper`. Ele repete a limpeza em todos os processos, grava a lista modificada e esvazia o cache em espera com `NtSetSystemInformation`. A resposta é só o código de saída: a etiqueta de sucesso nos 4 bits altos e os MB esvaziados nos outros 28. Assim o processo com privilégio não grava nenhum arquivo.

**Medição.** O resultado é a diferença de memória em uso antes e depois, lida com `GlobalMemoryStatusEx` após 700 ms de acomodação. O cache é informado à parte, porque já contava como memória disponível.

## Automático

A decisão fica em `src/core/policy.rs`, uma função pura e testada. Depois de uma limpeza por uso, espera 5 minutos; se ela não bastou para sair do limite, espera 20. Nunca usa o modo profundo, para não abrir um pedido de administrador sem aviso.

## Janela e bandeja

O driver de vídeo retém mais de 100 MB enquanto o processo vive, mesmo sem janela. Por isso, fechar a janela inicia um processo sucessor só com motor e bandeja (`--tray --succeed=<segundos>`), e o original termina.

A instância única usa dois eventos do Windows, um para abrir e outro para sair. O instalador usa o segundo para fechar o app antes de atualizar.

## Movimento

`src/ui/anim.rs` tem três molas: `SNAPPY` para toque e cursor, `SOFT` para deslocamentos e `LIQUID`, que passa do ponto e volta. Elas são interrompíveis e param de pedir quadros ao repousar.

O orbe é um único fragment shader (`src/ui/orb.frag`): superfície em elipse, corpo com ruído distorcido, bolhas, vidro e brilho. Sem OpenGL 3.3, a tela mostra um disco simples.

O ritmo é de 60 quadros por segundo no Início, 30 nas outras telas, 24 sem foco e zero minimizado. Com as animações reduzidas, só há redesenho quando algo muda.

## Argumentos

| Argumento | Uso |
| --- | --- |
| `--tray` | Abre direto na bandeja. |
| `--uninstall` | Abre o desinstalador. Com `--silent`, remove sem janela. |
| `--deep-helper`, `--succeed=`, `--uninstall-now` | Internos. |

O instalador aceita `--silent`. A variável `MARE_DATA_DIR` usa outra pasta de dados, como instância separada.

## Imagens da documentação

`scripts\gravar-midia.ps1` regrava tudo o que está em `docs/midia`. Um roteiro move um cursor pela interface, com relógio próprio e dados de exemplo (`src/ui/tour.rs`). Precisa do ffmpeg.
