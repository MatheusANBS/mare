<div align="center">

# Maré

**Veja a memória do seu PC como um líquido e recupere o que está parado, sem fechar nada.**

[![CI](https://github.com/MatheusANBS/mare/actions/workflows/ci.yml/badge.svg)](https://github.com/MatheusANBS/mare/actions/workflows/ci.yml)
[![Versão](https://img.shields.io/github/v/release/MatheusANBS/mare?label=vers%C3%A3o&color=34d6bc)](https://github.com/MatheusANBS/mare/releases/latest)
[![Licença MIT](https://img.shields.io/badge/licen%C3%A7a-MIT-34d6bc)](LICENSE)

[**Baixar para Windows**](https://github.com/MatheusANBS/mare/releases/latest) · [English](README.en.md) · [Relatar problema](https://github.com/MatheusANBS/mare/issues/new/choose) · [Conversar](https://github.com/MatheusANBS/mare/discussions)

<img src="docs/midia/limpeza.webp" width="860" alt="O orbe de líquido âmbar mostra 85% de uso. Depois do clique em Limpar memória, ele gira, fica verde-água e desce para 56%, com o texto 4,7 GB liberados.">

</div>

O Maré é um limpador de memória para Windows, nativo e escrito em Rust. O nível do orbe é o uso real da sua RAM, e o resultado de cada limpeza é medido antes e depois.

## Instalar

1. Baixe `Instalar-Mare-x.y.z.exe` na [página de versões](https://github.com/MatheusANBS/mare/releases/latest).
2. Abra o arquivo e clique em **Instalar**.

Funciona no Windows 10 e 11 de 64 bits. Instala só para o seu usuário, sem pedir administrador.

> [!NOTE]
> O instalador ainda não tem assinatura digital, então o Windows pode mostrar "O Windows protegeu o computador". Compare o SHA-256 do arquivo com o publicado na página da versão antes de escolher **Mais informações > Executar assim mesmo**.

<div align="center">
<img src="docs/midia/instalador.webp" width="720" alt="O instalador do Maré: o orbe enche conforme a instalação avança e termina com um sinal de concluído.">
</div>

## O que ele faz

| | |
| --- | --- |
| **Limpeza rápida** | Recolhe a memória ociosa dos programas abertos. Não pede administrador. |
| **Limpeza profunda** | Também esvazia o cache em espera do Windows. Pede administrador só nessa hora. |
| **Processos** | Mostra o consumo por aplicativo e limpa um de cada vez. |
| **Proteção** | O escudo deixa um aplicativo fora de todas as limpezas. |
| **Automático** | Limpa ao passar de um limite de uso ou de tempos em tempos, e poupa o programa que você está usando. |
| **Bandeja** | Com a janela fechada, usa cerca de 2 MB e mostra o nível no ícone. |
| **Histórico** | Guarda o antes e o depois de cada limpeza. |

<div align="center">
<img src="docs/midia/telas.webp" width="860" alt="Passeio pelas telas: busca em Processos, proteção de um aplicativo, limite da limpeza automática, histórico e ajustes.">
</div>

<details>
<summary><b>Ver as telas paradas</b></summary>
<br>

| Início | Resultado |
| --- | --- |
| ![Início](docs/midia/inicio.webp) | ![Resultado de uma limpeza](docs/midia/resultado.webp) |
| **Processos** | **Automático** |
| ![Processos](docs/midia/processos.webp) | ![Automático](docs/midia/automatico.webp) |
| **Histórico** | **Ajustes** |
| ![Histórico](docs/midia/historico.webp) | ![Ajustes](docs/midia/ajustes.webp) |

</details>

As imagens usam dados de exemplo.

## O que esperar de um limpador de memória

O Windows já administra bem a memória, e RAM ocupada não é um problema por si só. Limpar ajuda quando o uso está perto do limite: antes de abrir um jogo ou um projeto pesado, por exemplo.

- Parte da memória volta conforme você usa os programas. Isso é normal.
- Logo depois da limpeza, um programa pode levar um instante a mais para responder.
- Limpar não deixa um PC folgado mais rápido.

## Privacidade

O Maré não usa a internet e não coleta nada. Ajustes e histórico ficam em `%APPDATA%\Mare`, no seu computador.

## Dúvidas comuns

<details>
<summary><b>Ele fecha meus programas?</b></summary>
<br>

Não. O Maré pede que o Windows recolha páginas de memória paradas. Os programas continuam abertos, com tudo o que estava neles.
</details>

<details>
<summary><b>Por que alguns processos não podem ser limpos?</b></summary>
<br>

O Windows protege serviços do sistema e antivírus. A limpeza profunda alcança mais processos, porque roda como administrador.
</details>

<details>
<summary><b>As animações me incomodam. Dá para desligar?</b></summary>
<br>

Sim, em **Ajustes > Reduzir animações**. O Maré também respeita os efeitos de animação desligados no Windows.
</details>

<details>
<summary><b>Como desinstalo?</b></summary>
<br>

Em **Configurações > Aplicativos > Aplicativos instalados > Maré**. O desinstalador pergunta se você também quer apagar ajustes e histórico.
</details>

## Compilar

Precisa do [Rust](https://rustup.rs) 1.95 ou mais novo e das ferramentas de C++ do Visual Studio.

```powershell
git clone https://github.com/MatheusANBS/mare.git
cd mare
cargo run --release
```

Para gerar o instalador em `dist\`:

```powershell
powershell -ExecutionPolicy Bypass -File scripts\gerar-instalador.ps1
```

A [arquitetura](docs/ARQUITETURA.md) explica como o app funciona por dentro, do shader do orbe à limpeza profunda.

## Participar

Relatos de problemas, ideias e pull requests são bem-vindos. Comece pelo [guia de contribuição](CONTRIBUTING.md). Para falhas de segurança, siga a [política de segurança](SECURITY.md).

## Licença

[MIT](LICENSE). As bibliotecas incluídas estão em [licenças de terceiros](LICENCAS-TERCEIROS.md).
