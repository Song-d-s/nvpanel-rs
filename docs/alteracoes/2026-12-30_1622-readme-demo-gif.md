# Inclusão do GIF de demonstração no README.md

Data: 2026-12-30 16:22

## Resumo
- Inspecionado `/tmp/nvpanel-demo/nvpanel-readme.gif` (`778,553` bytes / ~`0.74 MiB`, `900x561`, `16 fps`, `11.0s`, `176` frames).
- Como o arquivo está bem abaixo do limite de 8 a 10 MB, foi copiado diretamente sem reotimização (`cmp -s` idêntico).
- Reutilizada a pasta de mídia já usada pelo repositório (`docs/assets/`) em vez de criar uma pasta `assets/` paralela na raiz.
- Adicionado `docs/assets/demo.gif`.
- Atualizado `README.md` para exibir o GIF centralizado logo abaixo do bloco inicial de título, descrição e badges (`width="800"`, `alt` descritivo em inglês).

## Escopo e restrições
- Nenhum código-fonte Rust ou `Cargo.toml` foi alterado.
- Nenhum commit ou push foi executado.
- A imagem estática `docs/assets/overview.png` foi mantida intacta logo abaixo para manter o diff restrito e facilitar a revisão.
