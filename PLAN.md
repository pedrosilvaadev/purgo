# Plano de desenvolvimento

Documento de execução para um agente de IA (ou pessoa) construir o **Purgo**: um limpador de
disco open-source para Windows, feito com Tauri 2 + React + TypeScript e backend em Rust. Leia o
documento inteiro antes de começar. Execute as fases em ordem. Cada passo termina com um commit no
padrão Conventional Commits indicado.

## 0. Instruções para o agente

- Trabalhe passo a passo. Não pule fases. Um passo só termina quando todos os critérios de aceite
  dele passam.
- Um commit por passo, usando a mensagem sugerida. Ajuste o texto se o escopo mudar, mas mantenha
  `tipo(escopo): descrição`.
- Antes de cada commit, rode: `pnpm lint`, `pnpm typecheck`, `pnpm test`, `cargo fmt --check`,
  `cargo clippy -- -D warnings` e `cargo test` (todos dentro de `src-tauri/` para os comandos
  Rust).
- Nunca apague arquivos reais da máquina em testes. Testes que apagam usam `tempfile::TempDir`
  (Rust) ou mocks (frontend). O app tem um modo `--dry-run` que precisa funcionar desde a Fase 3.
- Segurança vem antes de funcionalidade. Qualquer código que apague arquivos passa pelo módulo
  `safety` (seção 4). Não há exceções.
- Se algum requisito estiver ambíguo, escolha a opção mais segura (não apagar), registre a decisão
  em `docs/decisions/NNNN-titulo.md` e siga.
- Não copie marca, nome, textos ou visual de outros produtos. O projeto se inspira em limpadores de
  Mac, mas a identidade é própria.
- Mantenha o `CHANGELOG.md` gerado automaticamente (release-please). Não edite o changelog à mão.
- Ao final de cada fase, atualize a seção **Status** no fim deste arquivo.

## 1. Visão do produto

**Problema:** no Windows, gigabytes somem em caches de ferramentas de desenvolvimento (npm, pnpm,
pip, NuGet...), de navegadores, de apps Electron (VS Code, Cursor, Claude, Discord), em
`node_modules` esquecidos e em arquivos grandes antigos. As ferramentas nativas (Limpeza de Disco,
Sensor de Armazenamento) não enxergam a maior parte disso.

**Solução:** um app desktop leve que:

- faz uma Varredura Inteligente só de leitura e mostra quanto dá para recuperar, por categoria;
- deixa o usuário revisar e escolher o que limpar;
- limpa com proteções fortes (lista de pastas permitidas, Lixeira por padrão, confirmação
  segurando o botão para apagar de vez).

**Público:** desenvolvedores e usuários avançados de Windows 10/11.

### Objetivos

- Recuperar espaço com segurança e transparência: o usuário sempre sabe o que sai e para onde vai.
- Ser rápido: varredura completa do perfil do usuário em menos de 30 s num SSD com cerca de
  1 milhão de arquivos.
- Ser leve: instalador com menos de 15 MB e uso de RAM em repouso abaixo de 120 MB.
- Ser extensível: novas categorias entram editando um JSON, sem mexer no código.

### Fora do escopo (v1)

- macOS e Linux (a arquitetura não deve impedir isso no futuro).
- "Otimizar" registro, "acelerar" PC, limpar memória RAM ou qualquer funcionalidade de eficácia
  duvidosa.
- Telemetria e envio de qualquer dado para a rede, com exceção da checagem de atualização, que
  pode ser desligada.
- Conta de usuário ou licença paga.

Depois da v0.1.0, o módulo de jogos (seção 12) revisa os dois primeiros itens só para ele, com as
regras da ADR 0009: entra apenas o que for medido ou for diagnóstico, e as sondas de rede são
explícitas e desligáveis.

## 2. Stack e requisitos técnicos

| Camada               | Escolha                                                                 | Observação                                         |
| -------------------- | ----------------------------------------------------------------------- | -------------------------------------------------- |
| Shell desktop        | Tauri 2.x                                                               | WebView2, já presente no Windows 11                |
| Frontend             | React 19 + TypeScript 5 (strict)                                        | Vite como bundler                                  |
| Estilo               | Tailwind CSS 4                                                          | Tokens de cor em CSS vars, com tema claro e escuro |
| Estado/dados         | Zustand (estado da UI) + TanStack Query (chamadas aos comandos Tauri)   |                                                    |
| Listas grandes       | @tanstack/react-virtual                                                 | Obrigatório para listas com mais de 200 itens      |
| Gráficos             | d3-hierarchy + d3-shape                                                 | Mapa do disco (sunburst)                           |
| i18n                 | i18next + react-i18next                                                 | Idiomas pt-BR e en, seguindo o idioma do sistema   |
| Backend              | Rust stable (edition 2021)                                              |                                                    |
| Varredura            | jwalk (paralela), rayon                                                 |                                                    |
| Lixeira              | trash                                                                   |                                                    |
| Processos            | sysinfo                                                                 |                                                    |
| Hash (duplicados)    | blake3                                                                  |                                                    |
| Registro/Windows API | windows (crate oficial), winreg                                         |                                                    |
| Serialização         | serde, serde_json                                                       |                                                    |
| Erros                | thiserror (lib), anyhow (bins)                                          |                                                    |
| Logs                 | tracing + tracing-appender, log rotativo em `%LOCALAPPDATA%\Purgo\logs` |                                                    |
| Testes Rust          | cargo test, tempfile, insta (snapshots)                                 |                                                    |
| Testes frontend      | Vitest + Testing Library                                                |                                                    |
| Testes E2E           | WebdriverIO + tauri-driver                                              | Fase 7                                             |
| Gerenciador JS       | pnpm                                                                    |                                                    |
| Lint/format          | ESLint (flat config) + Prettier; rustfmt + clippy                       |                                                    |
| Commits              | commitlint (@commitlint/config-conventional) + lefthook                 | Hooks commit-msg e pre-commit                      |
| Release              | release-please (GitHub Action)                                          | Versão e CHANGELOG a partir dos commits            |
| Licença              | MIT                                                                     |                                                    |

**Requisitos de ambiente:** Windows 10 22H2+ ou Windows 11, Node 22 LTS, pnpm 9+, Rust stable com
toolchain `x86_64-pc-windows-msvc`, Visual Studio Build Tools (C++).

## 3. Arquitetura

```
purgo/
├─ .github/
│  ├─ workflows/ci.yml            # lint, typecheck, testes, build
│  ├─ workflows/release.yml       # release-please + build e upload do instalador
│  ├─ ISSUE_TEMPLATE/{bug,feature,category}.yml
│  └─ pull_request_template.md
├─ docs/
│  ├─ decisions/                  # ADRs
│  ├─ categories.md               # como adicionar categorias
│  └─ screenshots/
├─ src/                           # React
│  ├─ app/                        # App.tsx, rotas, providers
│  ├─ pages/                      # SmartScan, Categories, LargeFiles, NodeModules,
│  │                              # Duplicates, SpaceLens, Startup, Recycle, Settings
│  ├─ components/                 # Sidebar, ItemList, SizeBadge, HoldButton, ConfirmDialog...
│  ├─ features/scan/              # hooks e store da varredura
│  ├─ lib/tauri.ts                # wrappers tipados de invoke/listen
│  ├─ lib/format.ts               # formatSize, formatDate
│  ├─ i18n/{pt-BR,en}.json
│  └─ styles/
├─ src-tauri/
│  ├─ src/
│  │  ├─ main.rs / lib.rs         # setup do Tauri, registro de comandos
│  │  ├─ commands/                # camada fina: valida a entrada e chama os domínios
│  │  ├─ safety.rs                # ÚNICA porta para apagar (seção 4)
│  │  ├─ scanner/{mod,size,large_files,node_modules,duplicates,tree}.rs
│  │  ├─ cleaner.rs               # executa planos de limpeza
│  │  ├─ categories/{mod.rs, catalog.json}
│  │  ├─ processes.rs             # detectar apps abertos
│  │  ├─ startup.rs               # itens de inicialização
│  │  ├─ elevation.rs             # helper elevado para tarefas de admin
│  │  ├─ history.rs               # registro do que foi limpo
│  │  └─ settings.rs
│  ├─ tests/                      # testes de integração com TempDir
│  └─ tauri.conf.json
├─ CHANGELOG.md  CONTRIBUTING.md  CODE_OF_CONDUCT.md  SECURITY.md  LICENSE  README.md
└─ PLAN.md (este arquivo)
```

### Fluxo de dados

1. A UI chama `invoke('scan_categories')`.
2. O Rust varre em paralelo e emite eventos `scan://progress { categoryId, bytes, files }` e, no
   fim, `scan://done`.
3. A UI monta a lista com os itens e os tamanhos. O usuário marca o que quer.
4. A UI chama `invoke('build_clean_plan', { selection })`. O Rust devolve um `CleanPlan` já
   validado pelo `safety`: caminhos, total de bytes, destino (Lixeira ou definitivo) e avisos.
5. A UI mostra o resumo do plano. O usuário confirma (clique para Lixeira, segurar o botão para
   apagar de vez).
6. A UI chama `invoke('execute_clean_plan', { planId })`. O Rust executa, emite `clean://progress`
   e devolve `CleanReport` (bytes liberados, falhas e motivos).
7. `history.rs` grava o relatório em `%LOCALAPPDATA%\Purgo\history.jsonl`.

O plano é gerado e validado no Rust, e a execução só aceita um `planId` gerado pelo próprio
backend. A UI nunca manda caminhos soltos para apagar.

### Contratos (tipos compartilhados)

Gere os tipos TS a partir do Rust com `specta` + `tauri-specta`, para não haver divergência entre
os dois lados.

```rust
struct CategoryResult { id: String, group: Group, name_key: String, bytes: u64, files: u64,
                        paths: Vec<PathBuf>, default_checked: bool, requires_admin: bool,
                        blocked_by_process: Option<String>, note_key: Option<String> }
enum CleanMode { Contents, Files, RecycleBin, Command }
enum Destination { RecycleBin, Permanent }
struct CleanPlan { id: Uuid, items: Vec<PlanItem>, total_bytes: u64, destination: Destination,
                   warnings: Vec<String>, dry_run: bool }
struct CleanReport { plan_id: Uuid, freed_bytes: u64, deleted: u64, skipped: Vec<SkipReason> }
```

## 4. Requisitos de segurança (obrigatórios)

O módulo `safety.rs` expõe uma função `fn authorize(path, ctx) -> Result<AuthorizedPath, Denied>`.
Todo `remove_*` e `trash::delete` do projeto recebe apenas `AuthorizedPath`, um newtype sem
construtor público. Um teste de arquitetura (grep no CI) falha se aparecer `std::fs::remove` ou
`trash::` fora de `safety.rs` ou `cleaner.rs`.

Regras de `authorize`:

1. Canonicalizar o caminho (`dunce::canonicalize`) e recusar se ele não existir.
2. Recusar links simbólicos e junctions em qualquer ponto do caminho (atributo
   `FILE_ATTRIBUTE_REPARSE_POINT`). A varredura também não segue reparse points.
3. Raízes permitidas: `%USERPROFILE%`, `%LOCALAPPDATA%`, `%APPDATA%`, `%TEMP%`, `C:\Windows\Temp`,
   `C:\Windows\SoftwareDistribution\Download` e `C:\$Recycle.Bin` (este último só via API da
   Lixeira).
4. Nunca apagar a própria raiz permitida, só o conteúdo dela.
5. Pastas protegidas (recusadas mesmo dentro das raízes): `Documents`, `Desktop`, `Pictures`,
   `Videos`, `Music`, `OneDrive*`, `.ssh`, `.gnupg`, `.aws`, `.azure`, `.kube`,
   `AppData\Roaming\Microsoft\Credentials`, `AppData\Local\Microsoft\Credentials`,
   `AppData\Roaming\Microsoft\Protect`, perfis de navegador exceto as subpastas de cache listadas
   no catálogo, a pasta do próprio Purgo e qualquer pasta de outro usuário.
6. Exceções: arquivos individuais escolhidos na tela Arquivos grandes e pastas chamadas exatamente
   `node_modules` (contexto `LargeFile` ou `NodeModules`). Mesmo nesses casos o destino padrão de
   arquivos grandes é a Lixeira.
7. Recusar unidades de rede, unidades removíveis em modo somente leitura e caminhos UNC.
8. Arquivos recentes: na categoria Temp, pular arquivos modificados nas últimas 24 h.
9. Apps abertos: se o processo dono da categoria estiver rodando, a categoria vem desmarcada e
   mostra um aviso. Se mesmo assim o usuário marcar, arquivos travados são pulados sem erro.
10. Modo `--dry-run` (flag de linha de comando e opção nas Configurações): executa tudo, mas não
    apaga nada, e o relatório indica "simulação".
11. Toda ação de limpeza gera uma linha em `history.jsonl` com data, categorias, bytes e destino.
    Os caminhos individuais só são gravados se o log detalhado estiver ligado.

Regras de interface:

- Varredura nunca apaga nada.
- Destino padrão: Lixeira para arquivos do usuário (Arquivos grandes, Duplicados) e definitivo
  para caches regeneráveis (porque mandar cache para a Lixeira não libera espaço). O destino
  aparece sempre no resumo antes da ação.
- Apagar de vez exige segurar o botão por 1,5 s (`HoldButton`, com barra de progresso). Esc
  cancela. Teclado: segurar Espaço ou Enter. Um clique simples não apaga nada.
- Categorias marcadas "revisar antes" (ex.: `~/.cache`, NuGet, Gradle) vêm desmarcadas.

**Critério de aceite da segurança:** existe uma suíte `tests/safety.rs` com no mínimo 30 casos
(raiz do disco, `C:\Windows`, `System32`, perfil, Documentos, junction apontando para Documentos,
symlink, caminho com `..`, UNC, outro usuário, `node_modules` dentro de Documentos permitido,
etc.), e todos passam.

## 5. Catálogo de categorias (v1)

Arquivo `src-tauri/src/categories/catalog.json`. Cada entrada tem: `id`, `group` (`system`, `dev`,
`apps`, `browsers`), `nameKey`, `noteKey?`, `paths` (com variáveis `%USERPROFILE%`,
`%LOCALAPPDATA%`, `%APPDATA%`, `%TEMP%` e globs `*` em um nível), `mode`, `defaultChecked`,
`requiresAdmin`, `processNames[]`, `minAgeHours?`, `exclude[]` e `autoSafe` (pode entrar na
limpeza automática da Fase 6; `true` só para caches que os apps recriam sozinhos).

| id             | Grupo    | Caminhos                                                                                                             | Padrão | Obs.                                                                                                                   |
| -------------- | -------- | -------------------------------------------------------------------------------------------------------------------- | ------ | ---------------------------------------------------------------------------------------------------------------------- |
| user-temp      | system   | `%TEMP%\*`                                                                                                           | ✔      | minAgeHours: 24                                                                                                        |
| windows-temp   | system   | `C:\Windows\Temp\*`                                                                                                  | ✔      | admin                                                                                                                  |
| windows-update | system   | `C:\Windows\SoftwareDistribution\Download\*`                                                                         | ✔      | admin; pausar o serviço wuauserv durante a limpeza                                                                     |
| crash-dumps    | system   | `%LOCALAPPDATA%\CrashDumps`                                                                                          | ✔      |                                                                                                                        |
| wer            | system   | `%LOCALAPPDATA%\Microsoft\Windows\WER`                                                                               | ✔      |                                                                                                                        |
| thumbcache     | system   | `%LOCALAPPDATA%\Microsoft\Windows\Explorer\thumbcache_*.db`                                                          | ✘      | mode: Files                                                                                                            |
| shader-cache   | system   | D3DSCache, NVIDIA\DXCache, NVIDIA\GLCache, AMD\DxCache                                                               | ✘      | caution (ADR 0010): jogos travam enquanto os shaders recompilam                                                        |
| inet-cache     | system   | `%LOCALAPPDATA%\Microsoft\Windows\INetCache`                                                                         | ✔      |                                                                                                                        |
| recycle-bin    | system   | API SHEmptyRecycleBinW                                                                                               | ✘      | mode: RecycleBin; tamanho via SHQueryRecycleBinW                                                                       |
| npm            | dev      | `%LOCALAPPDATA%\npm-cache\_cacache`, `\_npx`, `%APPDATA%\npm-cache\_cacache`                                         | ✔      |                                                                                                                        |
| pnpm           | dev      | `%LOCALAPPDATA%\pnpm\store`, `%LOCALAPPDATA%\pnpm-cache`                                                             | ✔      | se o pnpm estiver no PATH, oferecer `pnpm store prune` como opção mais leve                                            |
| yarn           | dev      | `%LOCALAPPDATA%\Yarn\Cache`, `\Yarn\Berry\cache`                                                                     | ✔      |                                                                                                                        |
| bun            | dev      | `%USERPROFILE%\.bun\install\cache`                                                                                   | ✔      |                                                                                                                        |
| python         | dev      | pip\cache, uv\cache, pypoetry\Cache                                                                                  | ✔      |                                                                                                                        |
| nuget          | dev      | `%USERPROFILE%\.nuget\packages`                                                                                      | ✘      |                                                                                                                        |
| gradle         | dev      | `%USERPROFILE%\.gradle\caches`                                                                                       | ✘      |                                                                                                                        |
| go-cargo       | dev      | `%LOCALAPPDATA%\go-build`, `%USERPROFILE%\.cargo\registry\cache`                                                     | ✔      |                                                                                                                        |
| dot-cache      | dev      | `%USERPROFILE%\.cache`                                                                                               | ✘      | "revisar antes"                                                                                                        |
| docker         | dev      | —                                                                                                                    | ✘      | mode: Command: só mostra `docker system df` e oferece `docker system prune` com confirmação; nunca apaga o VHDX direto |
| vscode         | apps     | `%APPDATA%\Code\{Cache,CachedData,Code Cache,GPUCache,logs,CachedExtensionVSIXs,Crashpad\completed}`                 | ✔      | processo Code                                                                                                          |
| cursor         | apps     | mesma lista em `%APPDATA%\Cursor`                                                                                    | ✔      | processo Cursor                                                                                                        |
| claude         | apps     | mesma lista em `%APPDATA%\Claude`                                                                                    | ✔      | processo Claude                                                                                                        |
| chat-apps      | apps     | Discord, Slack, Teams (mesma lista)                                                                                  | ✔      | processos Discord, slack, ms-teams                                                                                     |
| chrome         | browsers | `%LOCALAPPDATA%\Google\Chrome\User Data\{Default,Profile *}\{Cache,Code Cache,GPUCache,Service Worker\CacheStorage}` | ✔      | processo chrome; nunca tocar em Cookies, Login Data, History                                                           |
| edge           | browsers | idem, em `Microsoft\Edge\User Data`                                                                                  | ✔      | processo msedge                                                                                                        |
| brave          | browsers | idem, em `BraveSoftware\Brave-Browser\User Data`                                                                     | ✔      | processo brave                                                                                                         |
| firefox        | browsers | `%LOCALAPPDATA%\Mozilla\Firefox\Profiles\*\cache2`                                                                   | ✔      | processo firefox                                                                                                       |

O protótipo em PowerShell (`prototype/LimpaWin.ps1`) implementa a maior parte deste catálogo e
serve como referência de comportamento.

## 6. Requisitos de interface (UX)

- **Layout:** barra lateral fixa com "canais" numerados e atalhos Ctrl+0..9: 0 Varredura
  Inteligente · 1 Sistema · 2 Desenvolvimento · 3 Apps e IA · 4 Navegadores · 5 Arquivos grandes ·
  6 node_modules · 7 Duplicados · 8 Mapa do disco · 9 Inicialização, além de Lixeira e
  Configurações no rodapé.
- **Cabeçalho:** espaço livre e total do disco C: com barra de uso, atualizado depois de cada
  limpeza.
- **Varredura Inteligente:** um botão grande "Analisar". Durante a varredura, mostra progresso por
  categoria. No fim, mostra o total recuperável e um card por grupo, com link para o canal.
- **Listas:** checkbox, nome, tamanho (alinhado à direita, fonte tabular), observação e ícone de
  aviso (admin, app aberto). Ordenadas por tamanho. Rodapé fixo com "Selecionado: X GB · Destino:
  Lixeira / Definitivo" e o botão de ação.
- Duplo clique em arquivo ou pasta abre no Explorer com o item selecionado.
- **Estados:** vazio ("Nada para limpar aqui"), carregando (skeleton), erro (mensagem e botão
  "Tentar de novo"), sem permissão (botão "Reabrir como administrador").
- **Acessibilidade:** tudo operável por teclado, foco visível, contraste AA, `aria-live` no
  progresso e respeito a `prefers-reduced-motion`.
- **Tema:** claro, escuro e automático (segue o Windows).
- **Idioma:** pt-BR e en, com nenhuma string fixa no código (regra de lint
  `i18next/no-literal-string`).
- **Bandeja (Fase 6):** ícone com "Espaço liberado no total" e "Abrir", "Analisar agora" e "Sair".

## 7. Requisitos não funcionais

| Requisito                                | Meta                                                      | Como medir                                           |
| ---------------------------------------- | --------------------------------------------------------- | ---------------------------------------------------- |
| Varredura Inteligente                    | < 30 s com ~1M arquivos em SSD                            | benchmark `cargo bench` + log de tempo               |
| Medir uma pasta de 25 GB / 500k arquivos | < 8 s                                                     | idem                                                 |
| UI responsiva durante a varredura        | nenhum frame > 100 ms                                     | trabalho pesado só no Rust, fora da thread principal |
| Instalador                               | < 15 MB                                                   | artefato do CI                                       |
| RAM em repouso                           | < 120 MB                                                  | Gerenciador de Tarefas                               |
| Cancelamento                             | qualquer varredura ou limpeza cancelável em < 1 s         | CancellationToken compartilhado                      |
| Rede                                     | nenhuma chamada, exceto a checagem de update (desligável) | revisão + CSP do Tauri restrita                      |
| Privacidade                              | sem telemetria                                            | —                                                    |

## 8. Convenções do repositório

### Conventional Commits

Formato: `tipo(escopo): descrição` no imperativo, em inglês, minúscula, sem ponto final. Commits
em inglês (padrão em projetos open-source); a UI tem pt-BR e en.

- **Tipos:** feat, fix, docs, style, refactor, perf, test, build, ci, chore, revert.
- **Escopos permitidos** (validados pelo commitlint): repo, ui, scanner, cleaner, safety,
  categories, i18n, tray, startup, duplicates, spacelens, settings, history, release, deps, ci,
  docs.
- **Quebra de compatibilidade:** `feat(scanner)!: ...` + rodapé `BREAKING CHANGE: ...`.
- **Corpo:** explica o porquê, quando necessário. **Rodapé:** `Closes #123` ou `Refs #123`.

Exemplo:

```
feat(safety): reject junctions and symlinks before deletion

Reparse points can redirect a cache path into user documents.
authorize() now walks every path component and denies any reparse point.

Closes #14
```

### Branches e PRs

- `main` protegida: só aceita merge via PR com CI verde e squash merge (o título do PR vira o
  commit, então ele também segue Conventional Commits; ação `amannn/action-semantic-pull-request`).
- Branches: `feat/<curto>`, `fix/<curto>`, `docs/<curto>`, `chore/<curto>`.
- Versionamento SemVer automático pelo release-please: feat → minor, fix → patch, ! → major
  (enquanto estiver em 0.x, ! → minor).

### Definição de pronto (vale para todo passo)

- [ ] Critérios de aceite do passo atendidos
- [ ] Lint, typecheck, clippy -D warnings e testes passando
- [ ] Strings novas nos dois idiomas
- [ ] Sem `unwrap()`/`expect()` em código de produção Rust (só em testes)
- [ ] Docs atualizadas, se o comportamento visível mudou
- [ ] Commit no padrão

## 9. Fases e passos

Legenda: **Saída** = resultado entregue · **Aceite** = como verificar · **Commit** = mensagem
sugerida.

### Fase 1 — Fundação do repositório

**1.1 Scaffold do projeto**

- Criar o app com `pnpm create tauri-app` (React + TS + Vite), renomear para limpawin e ajustar
  identifier para `dev.limpawin.app`.
- Ativar `strict`, `noUncheckedIndexedAccess` e `exactOptionalPropertyTypes` no TS.
- Saída: `pnpm tauri dev` abre uma janela "LimpaWin".
- Aceite: build de dev roda no Windows 11 sem warnings.
- Commit: `chore(repo): scaffold tauri 2 app with react and typescript`

**1.2 Lint, format e hooks**

- ESLint flat config (react, react-hooks, jsx-a11y, i18next), Prettier, `rustfmt.toml`,
  `clippy.toml`.
- `lefthook.yml`: pre-commit (lint-staged + `cargo fmt --check`) e commit-msg (commitlint).
- `commitlint.config.ts` com `@commitlint/config-conventional` e a lista de escopos da seção 8.
- Aceite: o commit `teste ruim` é rejeitado; `chore(repo): x` é aceito.
- Commit: `build(repo): add eslint, prettier, commitlint and lefthook`

**1.3 Arquivos de comunidade**

- LICENSE (MIT), README.md (o que é, aviso de segurança, instalação, build, screenshots, roadmap),
  CONTRIBUTING.md (setup, Conventional Commits, como adicionar categorias), CODE_OF_CONDUCT.md
  (Contributor Covenant 2.1), SECURITY.md (como reportar uma falha que apague dados
  indevidamente), templates de issue (bug, feature, nova categoria) e de PR com o checklist da
  definição de pronto.
- Mover o protótipo para `prototype/LimpaWin.ps1` e `prototype/LimpaWin.bat`, com um README curto.
- Commit: `docs(repo): add readme, license and community files`

**1.4 CI**

- `.github/workflows/ci.yml` em `windows-latest`: cache do pnpm e do cargo,
  `pnpm install --frozen-lockfile`, lint, typecheck, vitest, `cargo fmt --check`,
  `clippy -D warnings`, `cargo test` e `pnpm tauri build --debug`.
- Validação do título do PR (semantic PR).
- Passo "architecture guard": falha se `remove_file|remove_dir|trash::` aparecer fora de
  `safety.rs` ou `cleaner.rs`.
- Aceite: CI verde num PR de teste.
- Commit: `ci(repo): add windows ci with lint, tests and build`

**1.5 Release automatizado**

- release-please (tipo rust/node com manifest para manter `package.json`, `Cargo.toml` e
  `tauri.conf.json` na mesma versão).
- Ao publicar a release, `tauri-action` gera os instaladores NSIS e MSI e anexa à GitHub Release.
- Commit: `ci(release): automate versioning and installers with release-please`

### Fase 2 — Motor de varredura (Rust)

**2.1 Medição de pastas**

- `scanner::size::dir_size(path, opts, cancel) -> SizeResult { bytes, files, errors }` com jwalk
  paralelo, sem seguir reparse points e ignorando erros de acesso (eles são contados).
- Aceite: testes com TempDir (árvore conhecida, symlink, junction e pasta sem permissão);
  benchmark de 500k arquivos em < 8 s.
- Commit: `feat(scanner): add parallel directory size calculation`

**2.2 Catálogo de categorias**

- `catalog.json` com todas as categorias da seção 5, mais o carregador, a expansão de variáveis e
  de globs, e a validação de esquema na inicialização (catálogo inválido → erro claro, app não abre
  a categoria).
- Aceite: teste de snapshot (insta) da expansão de caminhos com `%USERPROFILE%` falso.
- Commit: `feat(categories): add category catalog with path expansion`

**2.3 Detecção de processos**

- `processes::running(names) -> Vec<String>` via sysinfo.
- Commit: `feat(scanner): detect running apps that own a category`

**2.4 Comando scan_categories**

- Varre as categorias em paralelo, emite `scan://progress` e `scan://done` e respeita o
  cancelamento (`cancel_scan`).
- Tipos expostos com tauri-specta; gera `src/lib/bindings.ts`.
- Aceite: integração com TempDir simulando o perfil; o evento de progresso chega na ordem
  esperada.
- Commit: `feat(scanner): expose scan_categories command with progress events`

### Fase 3 — Segurança e limpeza

**3.1 Módulo safety**

- Implementar todas as regras da seção 4 e o newtype `AuthorizedPath`.
- Aceite: ≥ 30 testes em `tests/safety.rs`, todos passando.
- Commit: `feat(safety): add path authorization guard`

**3.2 Plano de limpeza**

- `build_clean_plan(selection, context) -> CleanPlan` (valida cada caminho, calcula o total,
  define o destino e lista avisos), guardado em memória por Uuid com validade de 10 min.
- Commit: `feat(cleaner): build validated clean plans`

**3.3 Execução**

- `execute_clean_plan(plan_id)`: modos Contents, Files, RecycleBin (Win32 `SHEmptyRecycleBinW`) e
  Command; destino Lixeira via crate trash; arquivos travados são pulados e reportados;
  minAgeHours; progresso `clean://progress`; cancelamento.
- Bytes liberados medidos de duas formas (soma dos itens e diferença de espaço livre); o relatório
  mostra a primeira e registra as duas.
- Aceite: testes com TempDir para cada modo; teste garantindo que um plano expirado ou com id
  desconhecido é recusado.
- Commit: `feat(cleaner): execute clean plans with progress and cancellation`

**3.4 Modo simulação e histórico**

- Flag `--dry-run` (via tauri-plugin-cli) e opção nas Configurações; `history.jsonl`.
- Aceite: em dry-run, nenhum arquivo do TempDir some e o relatório diz "simulação".
- Commit: `feat(cleaner): add dry-run mode and cleaning history`

### Fase 4 — Interface principal

**4.1 Design system base**

- Tokens (cores, espaçamento, raio, tipografia), tema claro/escuro/automático e componentes
  Button, Checkbox, SizeBadge, Card, Skeleton, EmptyState, Tooltip.
- Commit: `feat(ui): add design tokens and base components`

**4.2 Layout e navegação**

- Sidebar com canais e atalhos, cabeçalho de disco (`get_disk_usage`) e rotas.
- Commit: `feat(ui): add sidebar navigation and disk usage header`

**4.3 i18n**

- i18next com detecção do idioma do sistema e arquivos pt-BR e en completos.
- Commit: `feat(i18n): add portuguese and english translations`

**4.4 Varredura Inteligente**

- Tela do canal 0 com progresso, total recuperável e cards por grupo.
- Commit: `feat(ui): add smart scan screen`

**4.5 Listas de categorias e confirmação**

- ItemList virtualizada, rodapé com "Selecionado / Destino", ConfirmDialog com o resumo do
  CleanPlan, HoldButton para apagar de vez e tela de resultado ("X GB liberados", itens pulados
  com motivo).
- Canais 1 a 4 usam o mesmo componente filtrado por grupo.
- Aceite: testes Vitest do HoldButton (clique simples não dispara; segurar 1,5 s dispara; Esc
  cancela) e do rodapé de seleção.
- Commit: `feat(ui): add category lists with clean confirmation flow`

**4.6 Elevação de privilégios**

- Categorias com requiresAdmin: botão "Reabrir como administrador" (relança via `ShellExecuteW`
  com `runas`) ou helper elevado só para aquela tarefa. Decidir e registrar num ADR.
- Commit: `feat(cleaner): support admin-only categories via elevation`

### Fase 5 — Ferramentas avançadas

**5.1 Arquivos grandes (canal 5)**

- Varredura de `%USERPROFILE%` ignorando AppData, node_modules e .git; tamanho mínimo
  configurável (padrão 300 MB); colunas tamanho e último acesso; nada vem marcado; destino
  Lixeira.
- Commit: `feat(scanner): add large files finder`

**5.2 node_modules antigos (canal 6)**

- Encontra node_modules de nível superior; "último uso" é a data mais recente entre a pasta do
  projeto, package.json e lockfiles; padrão 30 dias; vem marcado; apaga de vez (aviso: "recupere
  com pnpm install").
- Suporte a caminhos longos (`\\?\`).
- Commit: `feat(scanner): find stale node_modules folders`

**5.3 Duplicados (canal 7)**

- Arquivos ≥ 1 MB em Downloads, Documentos, Área de Trabalho e pastas adicionadas. Pipeline:
  agrupar por tamanho → hash dos primeiros 64 KB → blake3 completo. Mantém uma cópia por grupo (a
  mais antiga, por padrão). Destino Lixeira.
- Commit: `feat(duplicates): add content-based duplicate finder`

**5.4 Mapa do disco (canal 8)**

- Comando `build_tree(path, depth)` que gera uma árvore agregada (itens < 0,5% são agrupados em
  "Outros"); sunburst com d3, clique para descer de nível, breadcrumb e "Mostrar no Explorer".
- Commit: `feat(spacelens): add sunburst disk map`

**5.5 Lixeira**

- Canal próprio: tamanho, quantidade de itens e "Esvaziar" com HoldButton.
- Commit: `feat(cleaner): add recycle bin screen`

### Fase 6 — Sistema e conveniência

**6.1 Itens de inicialização (canal 9)**

- Lista `HKCU\...\Run`, `HKLM\...\Run` (só leitura sem admin), a pasta Startup e tarefas agendadas
  com gatilho de logon. Marca órfãos (executável inexistente). Desativar é reversível (usa
  StartupApproved, igual ao Gerenciador de Tarefas); nunca apaga entradas.
- Commit: `feat(startup): list and toggle startup items`

**6.2 Bandeja e varredura agendada**

- Ícone na bandeja; varredura semanal ou mensal opcional que só notifica ("Você pode liberar
  12 GB"); "Limpeza automática" desligada por padrão, e quando ligada limpa apenas as categorias
  marcadas como autoSafe no catálogo (caches que os apps recriam).
- Commit: `feat(tray): add tray icon and scheduled scan notifications`

**6.3 Configurações**

- Idioma, tema, tamanho mínimo de arquivo grande, dias para node_modules, pastas extras de
  duplicados, dry-run, log detalhado, checagem de atualização e "Restaurar padrões". Persistência
  em `%APPDATA%\Purgo\settings.json`.
- Commit: `feat(settings): add settings screen with persistence`

**6.4 Atualização automática**

- tauri-plugin-updater com assinatura; checagem desligável.
- Commit: `feat(release): add signed auto-updater`

### Fase 7 — Qualidade e lançamento

**7.1 Testes E2E**

- WebdriverIO + tauri-driver: varredura em dry-run sobre um perfil falso (variáveis de ambiente
  apontando para um TempDir), seleção, confirmação e relatório.
- Commit: `test(ui): add end-to-end smart scan flow`

**7.2 Performance**

- Benchmarks e ajustes até atingir as metas da seção 7; documentar os resultados em
  `docs/performance.md`.
- Commit: `perf(scanner): tune parallel walk for large profiles`

**7.3 Acessibilidade e revisão de textos**

- axe nos testes de componente, navegação 100% por teclado e revisão de todos os textos nos dois
  idiomas.
- Commit: `fix(ui): address accessibility audit findings`

**7.4 Documentação final**

- README com GIF de demonstração, `docs/categories.md` (como contribuir com uma categoria), FAQ
  ("por que cache vai direto e não para a Lixeira?", "é seguro?") e aviso do SmartScreen para
  instaladores não assinados.
- Commit: `docs(repo): add user guide, faq and category contribution guide`

**7.5 Primeira release**

- Fazer merge do PR do release-please → v0.1.0 com instaladores anexados; testar a instalação
  limpa em uma VM Windows 10 e outra Windows 11.
- Commit: gerado pelo release-please (`chore(main): release 0.1.0`).

### Fase 8 — Refinamentos de UX (feedback de uso)

Pedidos feitos depois de usar o app rodando. Vêm antes da 7.5 (primeira release). Ordem: do mais
simples para o mais complexo. Cada passo é feito por um sub-agent implementador, revisado por um
sub-agent revisor (critérios de aceite, regressões, segurança, testes) e vira um commit só. Os
passos são sequenciais: quase todos mexem em `en.json`/`pt-BR.json` e em componentes
compartilhados, então rodar em paralelo daria conflito.

**8.1 Total limpo na sessão**

- Contador no `clean/store.ts`, somado em `confirm()` só quando `report.dryRun === false`. Soma
  `freedBytes + recycledBytes` (o que saiu do lugar) e guarda os dois separados para o detalhe.
- Mostrado no `DiskHeader`: "Limpo nesta sessão: 3,2 GB", com tooltip "2,1 GB apagados · 1,1 GB
  na Lixeira". Sessão = execução do app (zera ao fechar; o app fica na bandeja, então pode durar
  dias).
- Testes: soma de duas limpezas, dry-run não conta, cancelada conta o que foi liberado.
- Commit: `feat(cleaner): show total cleaned in the current session`

**8.2 Ordenação nas listas**

- O estado de ordenação fica no `ItemList` (usado por Categorias, Arquivos grandes e
  node_modules). Cabeçalhos Nome e Tamanho viram botões com seta e `aria-sort`; a coluna
  `detail` ganha um `sortValue` numérico opcional (ex.: último acesso). Padrão continua tamanho
  decrescente.
- Duplicados, Inicialização e Lixeira têm markup próprio: ficam fora deste passo.
- Testes: alternar asc/desc, ordenar por nome com acentos (`localeCompare` com a locale atual).
- Commit: `feat(ui): sort item lists by name, size and detail`

**8.3 Tooltip**

- `Tooltip` passa a renderizar em portal com `position: fixed`, calcula a posição pelo
  `getBoundingClientRect`, vira para baixo se não cabe em cima e encosta na borda da janela em
  vez de sair dela. Atraso curto ao entrar (~300 ms), some ao rolar.
- Corrige os casos de hoje: cortado pelo `overflow` da lista virtualizada, coberto pela linha
  seguinte (stacking context do `transform`) e saindo pela direita no botão de pasta.
- Nomes e caminhos truncados no `ItemList` ganham tooltip com o texto completo.
- Testes: abre no hover e no foco, Esc fecha, texto completo do item truncado.
- Commit: `fix(ui): keep tooltips inside the window and above list rows`

**8.4 Renomear para Purgo**

- `productName`, título da janela, `index.html`, `package.json`, crate (`purgo`, lib
  `purgo_lib` e todos os `use limpawin_lib::` nos testes, examples e benches), variáveis
  `PURGO_UPDATE_BINDINGS` / `PURGO_BENCH_FILES`, release-please (`package-name` e o jsonpath do
  Cargo.lock), `release.yml`, textos i18n, tooltip da bandeja, README, SECURITY, CONTRIBUTING,
  LICENSE e templates de issue. ADRs ficam como estão (são históricos).
- Identifier `dev.limpawin.app` → `dev.purgo.app`. Seguro agora porque nenhuma versão foi
  publicada (a chave pública do updater ainda é placeholder). Efeito colateral aceito: tema,
  idioma e agenda guardados no localStorage do WebView2 voltam ao padrão uma vez.
- Pastas de dados `%APPDATA%\LimpaWin` e `%LOCALAPPDATA%\LimpaWin` → `Purgo`, com migração na
  inicialização (renomeia a pasta antiga se a nova não existe). `safety.rs` continua protegendo
  as duas (antiga e nova) em `own_app`.
- Chaves do localStorage `limpawin.*` → `purgo.*`.
- Regerar `bindings.ts`. Testes de settings, history e safety atualizados; teste novo da migração.
- Commit: `refactor(repo): rename app to purgo`

**8.5 Progresso real durante a exclusão**

- Hoje o `done/total` conta alvos (filhos diretos da pasta da categoria): um alvo grande, como o
  `Cache` do Chrome, é uma chamada só de `delete_tree` e a barra fica parada; Lixeira e
  categorias de comando só avançam no fim.
- Rust: `delete_tree`/`delete_dir_contents` recebem um callback de progresso; o emitter do
  `execute_clean_plan` passa a ser limitado (~100 ms). `CleanProgress` ganha `bytesDone`,
  `bytesTotal` (já conhecido pelo plano), `filesDone`, `currentName` e `step`
  (`deleting` | `emptyingBin` | `runningCommand` | `stoppingService`).
- UI: barra por bytes, nome do item atual, arquivos removidos, tempo decorrido. Estado
  indeterminado (animado) antes do primeiro evento, nos passos que não dá para medir (Lixeira,
  comando, serviço) e se nada mudar por 2 s. Extrair um `ProgressBar` único (hoje são três
  cópias: SmartScan, DiskHeader, CleanDialog).
- Testes: Rust (callback chamado, throttle, bytes somam o total do plano, tests/tree.rs e
  tests/clean.rs ajustados); Vitest (indeterminado sem evento, texto do item atual).
- Commit: `feat(cleaner): report byte-level progress while deleting`

**8.6 Níveis de varredura e indicação de perigo**

- Campo novo obrigatório `risk: safe | caution | advanced` em cada categoria do `catalog.json`
  (`RawCategory`, `Category`, `CategoryResult`, `PlanItemSummary`). Mapeamento inicial:
  - safe: tudo que hoje é `autoSafe` (temporários do usuário, caches de shader e internet,
    caches de pacotes, editores, navegadores);
  - caution: crash dumps, WER, thumbcache, nuget, gradle, `.cache`, apps de chat, Lixeira;
  - advanced: tudo que pede admin ou roda comando (Windows Update, Temp do Windows, Docker).
- Nível `simples | médio | completo` = safe / safe+caution / tudo. Escolhido no herói do Smart
  Scan antes de varrer e com padrão nas Configurações (`scan_level`, padrão `simples`). O nível
  filtra quais categorias são varridas e mostradas.
- Indicação de perigo: selo por categoria na lista (cor + ícone + texto, não só cor) e, no
  diálogo de confirmação, aviso destacado quando a seleção tem item `advanced`. Itens `advanced`
  nunca vêm marcados por padrão.
- O nível é só metadado de UI e plano: não relaxa nenhuma regra do `Authorizer` (ADR 0003).
  Registrar em uma ADR curta (0008).
- Testes: validação do catálogo (todo item tem `risk`), filtro por nível, settings carrega
  arquivo antigo sem `scan_level`, selo e aviso no diálogo.
- Commit: `feat(categories): add scan levels and risk badges`

**8.7 Visual futurista**

- Direção: escuro como tema principal (azul-marinho profundo), destaque ciano elétrico com
  secundário violeta, painéis de vidro (`backdrop-blur`, bordas translúcidas), brilho suave,
  números em fonte mono, fundo com grade e brilhos radiais só em CSS.
- Etapa 1, só tokens em `src/styles/index.css`: novas cores, `--lw-accent-2`, `--lw-glow`,
  `--lw-grad`, `--font-mono`, sombra nova, fundo do `body`. Intensidade de brilho, blur e grade
  em tokens, para o tema claro ficar suave (sem texto neon).
- Etapa 2, componentes de maior impacto: `Card`/painéis (vidro), herói do Smart Scan (orbe com
  anel animado), botão primário (gradiente + brilho), `ProgressBar` (gradiente + brilho
  deslizante), `Sidebar` (item ativo com barra neon), total do resultado (número mono grande),
  `Sunburst` (brilho no hover), `HoldButton` (preenchimento na cor de perigo).
- Acessibilidade: revalidar contraste AA nos dois temas (texto `muted` sobre vidro, ciano sobre
  claro), `--lw-on-accent` escuro sobre ciano, anel de foco visível sobre brilho, perigo e aviso
  distinguíveis do ciano/violeta, animações infinitas com `motion-reduce:animate-none`.
- Antes do commit: capturas das telas principais nos dois temas para aprovação.
- Commit: `feat(ui): restyle with a futuristic dark-first theme`

**8.8 Detalhes dentro da categoria**

- Comando novo `list_category_children(categoryId)` (spawn_blocking + CancelToken): lista os
  filhos diretos de cada raiz da categoria com tamanho, arquivos e data, passando cada caminho
  pelo `Authorizer` com `DeleteContext::Category` (o que for negado nem aparece). Só para
  categorias em modo Contents; Files, Lixeira e Comando não expandem. Limite de 500 linhas por
  tamanho + linha "Outros".
- `CleanSelection` ganha `excludedPaths` por categoria. O `plan_category` remove esses caminhos
  dos candidatos antes de autorizar; o backend valida que cada caminho é filho direto de uma raiz
  resolvida. Execução não muda (já trabalha por alvo).
- UI: linha da categoria vira expansível (seta + carregamento preguiçoso), filhos com checkbox,
  categoria fica parcialmente marcada; confirmação mostra "Cache do Chrome — 9 de 12 itens".
- ADR 0003 continua valendo: a UI só manda caminhos, nunca autorização; dados de navegador fora
  das pastas de cache seguem negados.
- Testes: Rust (filhos listados, negados escondidos, exclusão respeitada no plano, caminho fora
  da raiz rejeitado, junction ignorada); Vitest (expandir, desmarcar filho, resumo na
  confirmação).
- Commit: `feat(categories): drill into category contents before cleaning`

## 10. Resultados esperados (v0.1.0)

- Repositório público no GitHub, licença MIT, CI verde, histórico 100% em Conventional Commits e
  CHANGELOG automático.
- Instaladores `.exe` (NSIS) e `.msi` em GitHub Releases, com menos de 15 MB.
- O app:
  - analisa o perfil em menos de 30 s e mostra o total recuperável por categoria;
  - limpa 27 categorias com proteção de caminhos, Lixeira por padrão para arquivos do usuário e
    confirmação segurando o botão para apagar de vez;
  - encontra arquivos grandes, node_modules parados e duplicados;
  - mostra o mapa do disco e os itens de inicialização;
  - tem modo simulação, histórico, pt-BR e en, tema claro e escuro;
  - não envia nenhum dado para a rede (exceto a checagem de atualização, que pode ser desligada).
- Cobertura de testes: safety 100% das linhas; Rust geral ≥ 80%; componentes de UI críticos
  (HoldButton, ConfirmDialog, ItemList) testados.

## 11. Roadmap pós-v1 (não implementar agora)

- Desinstalador com remoção de sobras (Uninstall do registro + pastas em AppData).
- Sobras de apps já removidos.
- Unidades externas (lixo de `$RECYCLE.BIN`, `Thumbs.db`, `desktop.ini`).
- `DISM /Online /Cleanup-Image /StartComponentCleanup` como tarefa de manutenção.
- Atualizações de apps via `winget upgrade`.
- Versões para macOS e Linux.
- Linha de comando (`purgo scan --json`).

## 12. Módulo de jogos (depois da v0.1.0)

Pesquisa, matriz de viabilidade, arquitetura e testes em `docs/gaming/discovery.md`; decisões na
ADR 0009. Só começa depois da 7.5. Tese: dizer o que está segurando o jogo, provar com números e
desfazer tudo depois. Regras que valem para todas as fases:

- Nada toca o processo do jogo, seus filhos, anti-cheat, segurança, sistema, outros usuários ou
  processos desconhecidos. Sem driver de kernel, sem injeção, sem overlay.
- `tweaks/` é a única porta para alterar o sistema (guard de arquitetura estendido), sempre com
  journal: intenção → aplicar → verificar → marcar; restauração em ordem inversa que preserva o
  que o usuário mudou durante a sessão.
- Preferir mudanças voláteis. Sessões automáticas aplicam só voláteis; persistentes pedem
  confirmação sempre.
- Selo de evidência (comprovado, depende do cenário, experimental, diagnóstico) só com resultado
  do laboratório ABAB em `docs/gaming/evidence.md`.
- Orçamento do próprio Purgo (discovery, seção 7) verificado por teste.

| Fase                     | Entrega                                                                                                                                                                                                           |
| ------------------------ | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| G0 — Spike (descartável) | ~1 semana: PresentMon sidecar e ETW com e sem admin/Performance Log Users, overhead, 5–8 jogos com anti-cheat, EcoQoS em Intel híbrido e Ryzen, overlay de energia, tamanho do instalador. Resultados viram ADRs. |
| G1 — Fundação            | Supervisor, `probes/hardware` + `sampler`, `tweaks/` com journal (sem tweaks), guard estendido, settings `gaming`, scope `gaming` no commitlint, seletor de modo na barra lateral.                                |
| G2 — Biblioteca/sessões  | Steam, Epic, Xbox, Riot e manual (depois Battle.net, EA, Ubisoft, GOG); watcher por polling; sessões com métricas do sistema.                                                                                     |
| G3 — Check-up            | Advisor com regras (monitor abaixo da taxa máxima, jogo na iGPU, monitor na placa-mãe, bateria, XMP, HDD, disco cheio, Game Mode, HAGS, X3D, gravação em segundo plano).                                          |
| G4 — Frames e relatório  | PresentMon, percentis por histograma, stutter, throttling, correlação de picos, relatório de sessão.                                                                                                              |
| G5 — Tweaks voláteis     | EcoQoS/prioridade em concorrentes aprovados, preferência de GPU, perfis, plano + confirmação, "Restaurar tudo".                                                                                                   |
| G6 — Rede diagnóstica    | Latência em sessão (gateway, provedor, público, servidor do jogo) com rótulos honestos, interface, Wi-Fi com correlação de varreduras, bufferbloat passivo.                                                       |
| G7 — Tweaks persistentes | Modo de energia, gravação em segundo plano, restauração ao abrir e no desinstalador (`purgo --restore`).                                                                                                          |
| G8 — Avançado            | Benchmark A/B, comparação de sessões, servidor do jogo via ETW, bufferbloat ativo sob demanda, traceroute, QoS de upload, Network Health Score, teste "um booster ajudaria?".                                     |

Descartados (ADR 0009): DNS Benchmark, limitar download por app, alterar o adaptador de rede,
temperatura da CPU, overlay in-game, prioridade/afinidade no jogo, limpeza de RAM, rede de rotas
própria.

## Status

| Fase                        | Estado            | Notas                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| --------------------------- | ----------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1 — Fundação do repositório | Concluída (local) | Passos 1.1–1.5 commitados. CI e release-please ainda não rodaram no GitHub (repositório só local). Protótipo PowerShell ausente: ver ADR 0001.                                                                                                                                                                                                                                                                                                                                                                                  |
| 2 — Motor de varredura      | Concluída         | Passos 2.1–2.4 commitados. Walker em std::fs + rayon (ADR 0002). 500k arquivos: 80 ms (cache quente). Perfil real (~2,1M arquivos): 6,5 s quente, 402 s com cache frio: ajuste de threads de I/O fica para o 7.2.                                                                                                                                                                                                                                                                                                               |
| 3 — Segurança e limpeza     | Concluída         | Passos 3.1–3.4 commitados (suíte de segurança: 42 casos). `--dry-run` via tauri-plugin-cli força a simulação até reiniciar; toggle por `set_dry_run` (persistência fica para o 6.3). `history.jsonl` em `%LOCALAPPDATA%\LimpaWin`.                                                                                                                                                                                                                                                                                              |
| 4 — Interface principal     | Concluída         | Passos 4.1–4.6 commitados (4.3 antes do 4.2: o layout já precisava de i18n, e o lint proíbe textos literais). Uma tela mínima de Configurações (tema, idioma, simulação) entrou cedo; tema e idioma ficam no localStorage, persistência completa fica para o 6.3. Elevação reabre o app inteiro como administrador (ADR 0004). 50 testes Vitest. Ainda não testada no app rodando.                                                                                                                                              |
| 5 — Ferramentas avançadas   | Concluída         | Passos 5.1–5.5 commitados. Duplicados: tamanho → BLAKE3 dos primeiros 64 KB → BLAKE3 completo; a cópia mais antiga fica e a UI nunca deixa marcar todas. Pastas extras para duplicados ficam para o 6.3. Mapa do disco: 4 níveis por chamada, só caminhos de disco local, itens < 0,5% viram "Outros"; paleta categórica validada (claro e escuro) e lista ranqueada como versão acessível. Lixeira esvazia pelo plano de limpeza (permanente, segurar para confirmar). 67 testes Vitest; nada verificado ainda no app rodando. |
| 6 — Sistema e conveniência  | Concluída         | Passos 6.1–6.4 commitados (6.3 antes do 6.2). Inicialização via StartupApproved, tarefas agendadas só leitura (ADR 0005); agenda dentro do app, na bandeja (ADR 0006); updater assinado (ADR 0007), mas a chave pública em `tauri.conf.json` ainda é placeholder: a 7.5 depende dela.                                                                                                                                                                                                                                           |
| 7 — Qualidade e lançamento  | Não iniciada      |                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| 8 — Refinamentos de UX      | Concluída         | Passos 8.1–8.8 commitados. App renomeado para Purgo (pastas de dados migram de LimpaWin na inicialização). Níveis de varredura na ADR 0008. Nada verificado ainda no app rodando além do visual (8.7).                                                                                                                                                                                                                                                                                                                          |
| 12 — Módulo de jogos        | Planejada         | Discovery em `docs/gaming/discovery.md`, decisões na ADR 0009. Já aplicado: `shader-cache` virou `caution`, sem `autoSafe` (ADR 0010). Próximo passo: terminar a Fase 7 (v0.1.0) e depois o spike G0.                                                                                                                                                                                                                                                                                                                           |
