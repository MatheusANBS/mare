# Como contribuir

Obrigado pelo interesse. Issues e pull requests podem ser em português ou inglês.

## Relatar um problema

Procure antes nas [issues abertas](https://github.com/MatheusANBS/mare/issues). Se for novo, use o formulário de problema. Antes de anexar uma captura da tela Processos, confira se ela não mostra programas que você prefere manter privados.

Dúvidas de uso e ideias ainda soltas vão melhor nas [discussões](https://github.com/MatheusANBS/mare/discussions).

## Enviar código

1. Para mudanças grandes, abra uma issue primeiro. Assim combinamos o caminho antes do trabalho.
2. Crie um branch a partir de `main`.
3. Antes de enviar, rode o mesmo que o CI:

   ```powershell
   cargo fmt --all --check
   cargo clippy --all-targets -- -D warnings
   cargo test
   ```

4. Descreva no pull request o que muda para o usuário e como você testou.

Leia a [arquitetura](docs/ARQUITETURA.md) para saber onde cada coisa mora.

## Convenções

- Textos da interface, comentários e documentação em português do Brasil. Nomes no código em inglês.
- `src/core` não depende de `src/ui`.
- Todo bloco `unsafe` leva um comentário `SAFETY` com o motivo de estar correto.
- Regras de decisão ficam em funções puras, com teste.
- Todo movimento respeita "Reduzir animações", e todo controle funciona pelo teclado.
- O app não acessa a rede e não encerra programas. Mudanças nisso não serão aceitas.

Se você mudou dependências, rode `python scripts/licencas.py`. Se mudou o visual, rode `scripts\gravar-midia.ps1`.

## Publicar uma versão

Para quem mantém o projeto:

1. Atualize `version` em `Cargo.toml` e `installer/Cargo.toml`, e o `CHANGELOG.md`.
2. Crie e envie a tag: `git tag v1.2.3` e `git push origin v1.2.3`.

O GitHub Actions testa, compila e publica o instalador com o SHA-256.
