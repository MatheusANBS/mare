# Política de segurança

## Versões com suporte

Só a versão mais recente recebe correções.

## Relatar uma falha

Não abra uma issue pública. Use o [relato privado de vulnerabilidade](https://github.com/MatheusANBS/mare/security/advisories/new) e inclua a versão do Maré e do Windows, os passos para reproduzir e o impacto que você enxerga.

Este é um projeto mantido no tempo livre. A resposta vem assim que possível, e a falha só é divulgada depois da correção, com crédito a você, se quiser.

## O que merece atenção especial

- O auxiliar elevado da limpeza profunda (`src/core/cleaner.rs`), que roda como administrador.
- A instalação e a remoção de arquivos (`src/setup`).

## Conferir um download

Compare o resultado com o SHA-256 da página da versão:

```powershell
Get-FileHash .\Instalar-Mare-1.0.0.exe
```
