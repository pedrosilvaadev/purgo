# Purgo Gaming — Discovery e planejamento técnico

- Status: aprovado (decisões na ADR 0009; nada implementado)
- Data: 2026-12-15
- Escopo: Game Boost e Network Boost

Este documento responde aos 15 entregáveis pedidos. Onde discordo da proposta original, digo
isso explicitamente e explico por quê. Fatos marcados com **(validar)** vieram de memória técnica
ou de fontes secundárias e precisam ser conferidos no spike G0 antes de virar requisito.

---

## Sumário executivo (leia isto primeiro)

1. **Há um conflito com a visão atual do produto.** O `PLAN.md` coloca "acelerar PC, limpar RAM
   ou qualquer funcionalidade de eficácia duvidosa" e "enviar dados para a rede" **fora do
   escopo**. As duas features esbarram nisso. Dá para fazer de um jeito coerente com o espírito
   do Purgo (baseado em evidência, transparente, reversível), mas isso precisa ser uma decisão
   explícita, registrada em ADR, e não um desvio silencioso.
2. **Medir vem antes de otimizar.** Você pede "benefícios reais e mensuráveis", mas coloca FPS e
   frame time em P1. Sem medição, a otimização adaptativa vira chute e os relatórios viram
   placebo. Proponho subir a captura de frame time (PresentMon) para P0 e construir o resto em
   volta dela.
3. **Mexer nos vizinhos, nunca no jogo.** A otimização mais segura e com evidência real é
   reduzir a competição **dos outros processos** (EcoQoS / "Modo de eficiência" do Gerenciador de
   Tarefas, prioridade mais baixa), sem abrir handle de escrita no processo do jogo. Isso também
   resolve boa parte do risco com anti-cheat.
4. **A maior parte do valor está em diagnóstico, não em tweak.** Os ganhos grandes e comuns são
   problemas de configuração que o usuário não sabe que tem: monitor a 60 Hz num painel de
   144 Hz, jogo rodando na GPU integrada, cabo do monitor na placa-mãe, notebook na bateria,
   RAM sem XMP ou em canal único, Wi-Fi com picos causados por varredura de rede, link Ethernet
   negociado a 100 Mbps. Nenhum "booster" concorrente foca nisso. Esse é o diferencial
   adaptativo que você descreveu.
5. **Network Boost deve ser 80% diagnóstico honesto.** Do lado do PC, quase nada melhora a rota
   na internet. O que dá para fazer: achar a causa (Wi-Fi, bufferbloat, upload concorrente) e
   recomendar a correção certa (Ethernet, SQM no roteador, pausar o backup). Descarto DNS
   Benchmark e Route Optimization (ExitLag) do roadmap atual, e explico por quê.
6. **Sem driver de kernel, sem injeção, sem overlay in-game no MVP.** Isso tira temperatura de
   CPU (exigiria WinRing0, que está na blocklist de drivers vulneráveis da Microsoft e é
   bloqueado por anti-cheats), limitação de download por app (exigiria driver WFP) e overlay
   (exigiria hook gráfico).
7. **Uma descoberta específica deste repositório:** a categoria `shader-cache` está como
   `safe`/`autoSafe` e marcada por padrão. Para quem joga, limpar o cache de shaders causa
   _stutter_ de recompilação na próxima partida. O módulo gaming precisa mudar isso (ver §6).

---

## 1. Arquitetura atual e oportunidades de reutilização

### O que existe hoje

| Peça                                                 | Onde                                                                                            | Reuso no gaming                                                                                                                                               |
| ---------------------------------------------------- | ----------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Tauri 2 + React 19 + TS, specta/tauri-specta         | `lib.rs`, `src/lib/bindings.ts`                                                                 | Mesmo padrão de comandos tipados e eventos (`*_PROGRESS_EVENT`).                                                                                              |
| Padrão **plano → confirmação → execução por planId** | `plan.rs`, `cleaner.rs`, `commands/clean`                                                       | **O modelo para tweaks.** O backend monta e valida o `BoostPlan`; a UI só confirma um id. A UI nunca manda "o que mudar".                                     |
| Porta única para operação perigosa                   | `safety.rs` + `scripts/architecture-guard.mjs`                                                  | Criar `tweaks/` como **única porta para alterar o sistema** e estender o guard (proibir `SetPriorityClass`, `RegSetValue`, `PowerSetActive*` etc. fora dele). |
| Snapshot de processos (sysinfo)                      | `processes.rs`                                                                                  | Base do detector de jogo e da lista de processos concorrentes (precisa ganhar PID, caminho do exe, CPU, memória).                                             |
| Elevação relançando o app (ADR 0004)                 | `elevation.rs`                                                                                  | Algumas coletas (ETW) e tweaks (QoS policy) exigem admin. Ver decisão em §15.                                                                                 |
| Bandeja e execução em segundo plano (ADR 0006)       | `features/schedule`, tray                                                                       | O watcher de jogos roda com o app na bandeja. Mantém a regra "nada de tarefa agendada / item de inicialização".                                               |
| Mudança reversível sem tocar a entrada (ADR 0005)    | `startup.rs`                                                                                    | Mesma filosofia: preferir mecanismos laterais e reversíveis.                                                                                                  |
| Níveis de risco `safe/caution/advanced` (ADR 0008)   | `catalog.json`, `RiskBadge`                                                                     | Reusar para tweaks, somado a um selo de **evidência** (comprovado, depende do cenário, experimental).                                                         |
| Catálogo em JSON validado                            | `categories/catalog.json`                                                                       | Mesmo padrão para `gaming/catalog.json`: apps concorrentes conhecidos, lista protegida (antivírus, anti-cheat) e regras.                                      |
| Escrita atômica (tmp + rename)                       | `settings.rs`                                                                                   | Base do **journal** de alterações (recuperação após crash).                                                                                                   |
| `history.jsonl`                                      | `history.rs`                                                                                    | Estender com entradas `kind: "boost"` (o que foi aplicado e restaurado).                                                                                      |
| Throttle de eventos, CancelToken                     | `progress.rs`, `cancel.rs`                                                                      | Telemetria ao vivo para a UI a ~1 Hz, cancelamento de testes de rede.                                                                                         |
| Modo `--dry-run`                                     | `commands/clean.rs`                                                                             | "Simulação" vale também para tweaks: monta o plano, verifica, não escreve.                                                                                    |
| Componentes UI                                       | `Card`, `ItemList`, `Dialog`, `HoldButton`, `ProgressBar`, `Tooltip`, `AdminBanner`, `Sunburst` | Biblioteca, listas de processos, banner "alterações ativas", diálogos de confirmação.                                                                         |
| Skill/paleta de dataviz validada                     | 5.4 (mapa do disco)                                                                             | Gráficos de frame time e latência.                                                                                                                            |

### O que não existe e vai ser preciso

- **Um motor de longa duração.** Hoje tudo é comando request/response com `spawn_blocking`. O
  gaming precisa de um supervisor que vive enquanto o app está na bandeja: watcher de processos,
  máquina de estados da sessão, amostrador de métricas, consumidor ETW.
- **Coleta de métricas do sistema** (PDH, DXGI, D3DKMT, IP Helper, Native Wi-Fi).
- **Armazenamento de séries temporais** por sessão.
- **Navegação:** os atalhos Ctrl+0..9 já estão todos ocupados pelos canais de limpeza (ver §13).

### Restrições herdadas que valem para o gaming

- Instalador < 15 MB, RAM em repouso < 120 MB, UI sem frame > 100 ms.
- Nada de telemetria. Nada de conta. Licença MIT.
- `asInvoker`: o app começa sem admin.

---

## 2. Pesquisa técnica

### 2.1 Game Boost

#### Detecção de jogos instalados

Cada loja guarda o catálogo local em arquivos legíveis sem admin. O Playnite (MIT) tem plugins de
biblioteca para quase todas e é a melhor referência de formatos.

| Loja            | Fonte local                                                                                  | Observação                                                                                                    |
| --------------- | -------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------- |
| Steam           | `libraryfolders.vdf` + `steamapps/appmanifest_*.acf` (KeyValues)                             | Ícones/capas em `appcache/librarycache`. Exe não vem no manifesto: heurística por pasta + execução observada. |
| Epic            | `%ProgramData%\Epic\EpicGamesLauncher\Data\Manifests\*.item` (JSON)                          | Tem `LaunchExecutable`.                                                                                       |
| Riot            | `%ProgramData%\Riot Games\RiotClientInstalls.json` e `Metadata\*\*.product_settings.yaml`    | O exe real (ex.: `VALORANT-Win64-Shipping.exe`) é filho do cliente Riot.                                      |
| Battle.net      | `%ProgramData%\Battle.net\Agent\product.db` (protobuf) ou chaves Uninstall                   | Preferir Uninstall (mais estável). **(validar)**                                                              |
| EA App          | Chaves Uninstall / `installerdata.xml` na pasta do jogo                                      | Formato mudou com a troca do Origin. **(validar)**                                                            |
| Ubisoft Connect | `HKLM\SOFTWARE\WOW6432Node\Ubisoft\Launcher\Installs\<id>\InstallDir`                        |                                                                                                               |
| Xbox / MS Store | `Windows.Management.Deployment.PackageManager` + `MicrosoftGame.config`                      | Pacotes protegidos (pasta `WindowsApps`); exe por manifesto.                                                  |
| GOG (extra)     | `HKLM\SOFTWARE\WOW6432Node\GOG.com\Games`                                                    | Barato de incluir.                                                                                            |
| Windows (sinal) | `HKCU\System\GameConfigStore\Children` (jogos que o Game Bar reconheceu, com caminho do exe) | Bom sinal extra para mapear exe → jogo. Não documentado. **(validar)**                                        |

**Início e fim da partida.** Três opções:

- _Polling_ do snapshot de processos a cada 3–5 s (sysinfo, já usado): sem admin, custo baixo,
  latência de detecção de até 5 s. **Recomendo para o MVP.**
- ETW `Microsoft-Windows-Kernel-Process`: evento imediato, exige admin ou o grupo Performance Log
  Users.
- WMI `Win32_ProcessStartTrace`: exige admin e é mais pesado. Descartar.

"Jogo rodando" não é "partida": o cliente pode ficar no menu por horas. A sessão começa quando o
exe do jogo aparece; fases de partida não são detectáveis de forma genérica (só por heurística de
frame rate / tráfego). Não prometer "detectar partida".

#### Coleta de métricas do sistema (sem driver, sem injeção)

| Métrica                       | API                                                                                                         | Admin? |
| ----------------------------- | ----------------------------------------------------------------------------------------------------------- | ------ |
| CPU total e por processo      | PDH `Processor Information`, `Process(*)` ou `GetProcessTimes`                                              | Não    |
| Limite de desempenho da CPU   | PDH `Processor Information\% Performance Limit` e `% of Maximum Frequency`                                  | Não    |
| GPU por engine e por processo | PDH `GPU Engine(*)\Utilization Percentage` (o mesmo que o Gerenciador de Tarefas usa)                       | Não    |
| VRAM por adaptador e processo | PDH `GPU Adapter Memory`, `GPU Process Memory(*)`; DXGI `QueryVideoMemoryInfo` (só do próprio processo)     | Não    |
| Temperatura da GPU            | D3DKMT (`D3DKMTQueryAdapterInfo`, dados de desempenho do WDDM 2.4+); NVML (NVIDIA); ADLX (AMD)              | Não    |
| Temperatura da CPU            | Só com driver de kernel (WinRing0/PawnIO). WMI `MSAcpi_ThermalZoneTemperature` não é confiável.             | —      |
| RAM, commit, paginação        | `GlobalMemoryStatusEx`, `GetPerformanceInfo`, PDH `Memory\Page Reads/sec`, `Pages Input/sec`                | Não    |
| Disco                         | PDH `PhysicalDisk(*)\% Idle Time`, `Avg. Disk sec/Transfer`, bytes/s                                        | Não    |
| Topologia (P/E-cores, CCDs)   | `GetLogicalProcessorInformationEx` (`EfficiencyClass`), `GetSystemCpuSetInformation`                        | Não    |
| GPUs                          | DXGI `EnumAdapters1` / `EnumAdapterByGpuPreference`                                                         | Não    |
| Energia                       | `GetSystemPowerStatus`, `PowerGetEffectiveOverlayScheme`, `PowerRegisterForEffectivePowerModeNotifications` | Não    |
| Monitor                       | `EnumDisplaySettingsEx` (modo atual × modos suportados), DXGI output                                        | Não    |

Conclusão: **temperatura da CPU fica fora**. No lugar, detectamos _throttling_ (térmico ou de
energia) pelo `% Performance Limit`, que é o que importa para o jogador.

#### Frame time (PresentMon)

- PresentMon é da Intel (GameTechDev), licença MIT, baseado em ETW (DxgKrnl, DXGI, D3D9, Win32k),
  sem injeção. Suporta DX9–12, Vulkan e OpenGL via DXGI interop. É a base do CapFrameX e de
  vários outros.
- Tem um app de console que grava CSV (inclusive em stdout). A versão 2.x tem também serviço +
  SDK (`PresentMonAPI2`), mas o serviço precisa ser instalado (admin).
- **Permissão:** o README pede admin ou o grupo **Performance Log Users** (com logoff para valer).
  Há relatos de que versões recentes relaxaram isso **(validar na versão que formos fixar)**.
- A 2.6.0 anunciou corte grande de overhead de CPU, o que conversa com nosso orçamento (§7).
- Métricas disponíveis incluem frame time, `MsBetweenPresents`, latência de display, _GPU busy_
  e erro de animação. Isso permite separar gargalo de CPU de gargalo de GPU (GPU busy ≈ frame
  time → limitado por GPU; GPU busy bem menor → limitado por CPU/engine).

Duas formas de integrar:

1. **Sidecar** (`bundle.externalBin` do Tauri): rodar o console fixado numa versão, ler o CSV
   pelo stdout. Custo baixo, comportamento já validado pela comunidade. **Recomendo.**
2. Consumir ETW direto em Rust (`ferrisetw`) e reimplementar o rastreamento de presents. A
   máquina de estados do PresentMon é complexa (flip model, composição, MPO). Só vale se o
   sidecar não atender.

Definições que precisam ser fixadas (há confusão no mercado):

- _1% low_: usar **percentil 99 do frame time convertido em FPS** e, separado, "média do pior
  1%". Mostrar qual é qual, como o CapFrameX faz.
- _Stutter_: frame time > max(2 × mediana móvel, mediana + 8 ms) com janela de ~1 s. Parâmetros
  calibrados no G0.
- Percentis por histograma (`hdrhistogram`), sem guardar cada frame em memória.

#### Otimização de CPU

| Mecanismo                                                                            | Evidência e efeito                                                                                                                                                                                         | Decisão                                                                                                                 |
| ------------------------------------------------------------------------------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------- |
| **EcoQoS** (`SetProcessInformation`, `ProcessPowerThrottling` com `EXECUTION_SPEED`) | API documentada (Win 11). Em CPU híbrida, o escalonador prefere E-cores e baixa frequência para o processo. É exatamente o "Modo de eficiência" do Gerenciador de Tarefas. Some quando o processo termina. | **Aplicar em processos concorrentes aprovados.**                                                                        |
| Prioridade `BELOW_NORMAL`/`IDLE` em concorrentes                                     | Ajuda quando a CPU está saturada (o caso do ProBalance do Process Lasso). Sem saturação, efeito nulo. Volátil.                                                                                             | Aplicar **só quando houver contenção medida**.                                                                          |
| Prioridade `ABOVE_NORMAL`/`HIGH` no jogo                                             | Ganho pequeno e raro; exige `PROCESS_SET_INFORMATION` no jogo. Anti-cheats (Vanguard, EAC, BattlEye) filtram handles para o processo protegido; abrir handle de escrita é sinal suspeito.                  | **Não fazer.**                                                                                                          |
| Realtime                                                                             | Pode travar input e o sistema.                                                                                                                                                                             | Nunca.                                                                                                                  |
| Afinidade / CPU Sets no jogo                                                         | O Thread Director (Intel) e o driver da AMD já fazem isso; errar custa FPS. Mesmo problema de handle.                                                                                                      | Não. Só diagnóstico.                                                                                                    |
| CPU Sets em concorrentes (empurrar para E-cores)                                     | Possível com `SetProcessDefaultCpuSets`, mas o EcoQoS já obtém isso de forma suportada.                                                                                                                    | Experimental, fora do MVP.                                                                                              |
| Ryzen X3D com dois CCDs                                                              | O driver da AMD estaciona o CCD sem V-Cache **quando o Game Bar reconhece o jogo**. Jogo não reconhecido perde FPS de verdade (TechSpot, fóruns da EA; ver Fontes)                                         | **Diagnóstico de alto valor:** checar driver de chipset, Game Mode e Game Bar, e orientar "Lembrar que isto é um jogo". |

Consequência importante: **desligar o Xbox Game Bar, uma das "otimizações" mais populares, piora
o desempenho em Ryzen X3D.** Esse é o exemplo perfeito do porquê de otimização adaptativa.

#### Memória

- Limpador de RAM e purga da standby list: o ISLC nasceu para contornar um bug do Windows 10 1803. Hoje a standby list é cache que o sistema já libera sob demanda. **Não recomendado**
  (alinhado com seu pedido).
- O que medir: commit charge / commit limit, memória disponível, _hard faults_/s e leituras de
  página/s durante a sessão, compressão de memória. Paginação alta com o jogo rodando é o sinal
  real.
- O que recomendar: "Chrome com 40 abas usa 6 GB; você tem 16 GB e o jogo pagina" → fechar, com
  autorização. Hardware: 8 GB, canal único, XMP/EXPO desligado (velocidade configurada < nominal
  em `Win32_PhysicalMemory`) — tudo só como recomendação.

#### Energia

- Windows 11 moderno: em muitos notebooks (Modern Standby) só existe o plano Equilibrado, e o que
  vale é o **modo de energia** (overlay: Eficiência / Equilibrado / Melhor desempenho), que o
  firmware do fabricante traduz em limites de potência. Em notebooks, a diferença é grande e
  mensurável. Em desktops, trocar Equilibrado por Alto desempenho tem efeito pequeno ou nulo.
- Ler: `PowerGetEffectiveOverlayScheme` (documentado). Escrever o overlay:
  `PowerSetActiveOverlayScheme` **não é documentado** **(validar estabilidade)**. Trocar o plano:
  `PowerSetActiveScheme` (documentado).
- Regras: notebook na tomada + modo ≠ Melhor desempenho → sugerir/aplicar durante a sessão;
  notebook na bateria → avisar (o maior gargalo possível) e não forçar desempenho; desktop → só
  diagnóstico. "Ultimate Performance" não traz ganho mensurável em jogos e aumenta consumo:
  **não recomendado**.

#### GPU

- Preferência gráfica por app: `HKCU\Software\Microsoft\DirectX\UserGpuPreferences`, valor por
  caminho do exe (`GpuPreference=2;`). É o mesmo armazenamento da tela Configurações > Gráficos.
  Ganho enorme quando o jogo roda na iGPU por engano em notebook híbrido. **Comprovado (quando o
  problema existe).**
- Detectar o problema: o PDH `GPU Engine` traz o LUID do adaptador por PID. Jogo com uso de 3D na
  iGPU tendo dGPU disponível → achado.
- Desktop com dGPU e monitor ligado na saída da placa-mãe → achado (comum em iniciantes).
- Sem overclock, voltagem ou alteração de driver (alinhado).

#### Configurações de jogos do Windows

| Configuração                         | O que se sabe                                                                                                                                                                             | Reinício | Classificação                                                                    |
| ------------------------------------ | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------- | -------------------------------------------------------------------------------- |
| Game Mode                            | Ligado por padrão. Evita instalação de driver e avisos de reinício do Windows Update durante o jogo e dá preferência ao jogo. Problemas antigos (2017) resolvidos. Necessário para o X3D. | Não      | Manter ligado; diagnóstico se desligado.                                         |
| HAGS                                 | Exige WDDM 2.7+. Ganho variável. **Obrigatório para Frame Generation (DLSS 3+)**.                                                                                                         | Sim      | Diagnóstico/recomendação. Não é tweak de sessão (exige reboot).                  |
| Game DVR / gravação em segundo plano | Gravar continuamente custa GPU (encoder) e disco. Desligar a gravação em segundo plano é ganho real quando estava ligada.                                                                 | Não      | Depende do cenário. Aplicável com rollback.                                      |
| Xbox Game Bar                        | Overhead pequeno; desligar quebra a detecção de jogo do X3D e de alguns recursos.                                                                                                         | Não      | Não desligar.                                                                    |
| Otimizações de tela cheia (FSO)      | Com flip model, janela sem borda ≈ tela cheia. Desligar FSO por exe já ajudou títulos DX9/DX11 antigos.                                                                                   | Não      | Experimental, por jogo, manual.                                                  |
| Otimizações para jogos em janela     | Converte DX10/11 em janela para flip model (latência menor, VRR). Win 11.                                                                                                                 | Não      | Recomendar ligado. **(validar default no 24H2/25H2)**                            |
| VRR                                  | Útil com monitor FreeSync/G-Sync.                                                                                                                                                         | Não      | Recomendação contextual.                                                         |
| Taxa de atualização                  | Monitor de 144/165/240 Hz configurado em 60 Hz é extremamente comum.                                                                                                                      | Não      | **Diagnóstico de alto valor.** Abrir a tela de configuração; não trocar sozinho. |

#### Placebo e tweaks perigosos que vamos rejeitar explicitamente

Nagle/`TcpAckFrequency`/`TCPNoDelay` (jogos competitivos usam UDP), `NetworkThrottlingIndex` e
`SystemResponsiveness`, `bcdedit useplatformclock`/HPET, resolução de timer global, limpeza de
RAM, purga de standby, desligar pagefile, "unpark" de núcleos via registro, desligar VBS/HVCI,
Defender ou mitigações de Spectre, MSI mode em massa, "Ultimate Performance" em notebook, trocar
DNS "para baixar o ping", marcação DSCP esperando prioridade na internet. Listá-los numa página
"O que não fazemos e por quê" é marketing honesto e diferencia o Purgo.

### 2.2 Network Boost

#### Medição de latência

- `IcmpSendEcho2` / `Icmp6SendEcho2` funcionam **sem admin**. Traceroute com TTL crescente via
  mesma API.
- Três classes de destino, sempre rotuladas na UI:
  1. **Gateway** (rede local / Wi-Fi). Jitter aqui é problema seu.
  2. **Primeiro salto do provedor e um anycast público** (1.1.1.1, 8.8.8.8). Indica o provedor.
  3. **Servidor do jogo, quando identificável e quando responde ICMP.** Muitos servidores de jogo
     não respondem; Valve usa relays (Steam Datagram Relay), então o destino é um relay.
- Jogos com TCP: `GetPerTcpConnectionEStats` dá o RTT suavizado que o **próprio kernel** mede na
  conexão do jogo — esse é o "ping real" para jogos TCP (exige admin para ligar a coleta).
- Para UDP não existe "ping real" medido de fora sem falar o protocolo do jogo. **Nunca mostrar
  ping de servidor público como ping do jogo** (alinhado com seu requisito).
- Jitter: definir e documentar. Proposta: média da diferença absoluta entre RTTs consecutivos
  (estilo RFC 3550) e, separado, P95 − P50.

#### Identificar o tráfego do jogo

- `GetExtendedTcpTable` (com PID e remoto) funciona sem admin. `GetExtendedUdpTable` só traz o
  endpoint local — sua observação está certa.
- **ETW `Microsoft-Windows-Kernel-Network`** traz, por evento, PID, endereços e portas de origem
  e destino e tamanho, **inclusive UDP**. É o que o Monitor de Recursos usa. Passivo, sem tocar
  nos pacotes, compatível com anti-cheat. Exige admin ou Performance Log Users (mesma decisão do
  PresentMon).
- O maior fluxo UDP do PID do jogo é o candidato a servidor. Rótulo de dono (Valve, Riot, AWS,
  Google) por base ASN offline (ex.: IPinfo Lite / DB-IP em mmdb, licença CC-BY **(validar)**),
  sem chamar serviço externo.
- Consumo por aplicação: o mesmo ETW, agregado por PID. Sem conteúdo de pacote.

#### Bufferbloat

- Teste clássico: latência ociosa → latência durante download saturado → durante upload
  saturado. Precisa de um servidor que aguente a carga. Opções:
  - Endpoints do Cloudflare Speed Test: amplamente usados por ferramentas open source, mas sem
    termo formal de uso por terceiros **(validar termos)**.
  - M-Lab ndt7: aberto e feito para isso, mas **publica os resultados (inclusive IP) como dado
    aberto**. Exige aviso claro.
  - Servidor próprio: custo e operação.
- **Alternativa passiva (recomendo como padrão):** durante a sessão, cruzar o RTT para o gateway
  e para o primeiro salto do provedor com a ocupação da interface (contadores de `GetIfEntry2`) e
  com o consumo por app. Se a latência sobe toda vez que o upload passa de 80% da capacidade,
  temos bufferbloat sem precisar saturar nada. Atende "nunca saturar durante partidas".
- Correção real fica no roteador (SQM com CAKE ou FQ-CoDel, disponível em OpenWrt, alguns
  Asus/Ubiquiti/MikroTik). O Purgo explica e indica; não consegue resolver no PC.

#### Tráfego concorrente

| Mecanismo                                                                                       | Upload          | Download                                         | Admin | Volátil?                                    | Observação                                                                                                                            |
| ----------------------------------------------------------------------------------------------- | --------------- | ------------------------------------------------ | ----- | ------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------- |
| Policy-based QoS com `ThrottleRateAction` por exe (`New-NetQosPolicy -PolicyStore ActiveStore`) | Sim             | **Não**                                          | Sim   | **Sim, ActiveStore some no reboot**         | Bom para OneDrive/backup/Steam upload.                                                                                                |
| Marcação DSCP                                                                                   | —               | —                                                | Sim   | —                                           | Roteadores domésticos e ISPs ignoram ou zeram. Não recomendado.                                                                       |
| WFP sessão dinâmica (`FWPM_SESSION_FLAG_DYNAMIC`)                                               | Bloqueia        | Bloqueia                                         | Sim   | **Sim, filtros somem se o processo morrer** | Só bloqueia, não limita. Útil para "bloquear o Windows Update durante a partida" — mas bloquear tem efeitos colaterais. Experimental. |
| Limitar download por app                                                                        | —               | Só com driver WFP de callout (como o NetLimiter) | —     | —                                           | Driver de kernel: assinatura EV, risco com anti-cheat. **Descartar.**                                                                 |
| Delivery Optimization (limites de banda)                                                        | Sim             | Sim                                              | Sim   | Não (política)                              | Mecanismo oficial. Game Mode já reduz parte disso.                                                                                    |
| Pausar Steam/Epic/OneDrive                                                                      | Sem API pública |                                                  |       |                                             | Detectar e recomendar ("pause o download na Steam"). Não suspender processos (`NtSuspendProcess`) — quebra apps e é invasivo.         |

#### Wi-Fi

- Native Wi-Fi API (`wlanapi`): sinal (RSSI, qualidade), canal, banda, PHY, velocidade
  negociada; `WlanRegisterNotification` para desconexões e **varreduras**.
- **Achado de alto valor:** a varredura de redes em segundo plano do Windows causa picos de
  latência periódicos em muitos adaptadores. Cruzar os eventos de varredura com os picos de RTT
  para o gateway gera um diagnóstico concreto ("seus picos de 120 ms coincidem com varreduras de
  Wi-Fi"). Mitigação: `wlan_intf_opcode_background_scan_enabled = FALSE` e
  `media_streaming_mode` durante a sessão (opcodes documentados; volta ao reconectar). Benefício
  dependente do cenário, **experimental até medirmos** em adaptadores Intel, Realtek, MediaTek e
  Qualcomm.

#### Adaptador de rede

- Leitura das _standardized INF keywords_ (`*EEE`, `*InterruptModeration`, `*RSS`, `*FlowControl`,
  `*SpeedDuplex`) em `HKLM\SYSTEM\CurrentControlSet\Control\Class\{4d36e972-...}`. Alterar exige
  admin e reinicia o adaptador (cai a conexão) → **nunca durante a sessão.**
- O que realmente aparece em campo: link Ethernet negociado a 100 Mbps num gigabit (cabo ruim),
  erros CRC / `InErrors` subindo, economia de energia do Wi-Fi em notebook, driver muito antigo.
  Tudo isso é **diagnóstico com recomendação**, não tweak automático.
- RSS, RSC, interrupt moderation: efeito em latência de jogo é marginal e dependente do driver.
  Não aplicar universalmente (alinhado).

#### Rotas e "booster" (ExitLag e similares)

- Esses serviços funcionam encaminhando o tráfego do jogo por relays próprios, às vezes por
  múltiplos caminhos. Ajudam **quando a rota do provedor até a região do jogo é ruim** (comum em
  algumas regiões do Brasil). Quando a rota é boa, não ajudam, e podem piorar.
- O Purgo pode responder honestamente "um booster ajudaria você?" com traceroute + latência para
  a região do servidor: se a maior parte da latência e da variação aparece num trecho do provedor
  fora da sua casa, sim, talvez. Isso é diagnóstico, barato, e diferencia (ver §6).

### 2.3 Anti-cheat

| Ação do Purgo                                | Risco                                           | Motivo                                                                                                                    |
| -------------------------------------------- | ----------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------- |
| Ler lista de processos, caminho e uso de CPU | Baixo                                           | O Gerenciador de Tarefas faz o mesmo. Usar `PROCESS_QUERY_LIMITED_INFORMATION`.                                           |
| ETW (PresentMon, Kernel-Network)             | Baixo                                           | Sem acesso ao processo do jogo. CapFrameX, FrameView e PresentMon são usados com jogos protegidos. **(validar por jogo)** |
| Alterar concorrentes (EcoQoS, prioridade)    | Baixo                                           | Não toca no jogo. Nunca mexer em processo de anti-cheat.                                                                  |
| Abrir handle de escrita no jogo              | **Médio/alto**                                  | Handles são filtrados por drivers de anti-cheat; padrão comum de cheats. **Proibido.**                                    |
| Driver de kernel (WinRing0 e afins)          | **Alto**                                        | Vanguard e outros bloqueiam drivers vulneráveis; a Microsoft os inclui na blocklist. **Proibido.**                        |
| Overlay com injeção/hook                     | **Alto**                                        | Proibido.                                                                                                                 |
| Janela "sempre no topo" sobre o jogo         | Baixo, mas não funciona em tela cheia exclusiva | Fora do MVP.                                                                                                              |
| VPN/túnel (fase futura de rotas)             | Médio                                           | Alguns jogos e torneios restringem; precisa de validação jogo a jogo.                                                     |

Regra para o código: uma lista protegida no catálogo (`vgc`, `vgk`, `EasyAntiCheat*`,
`BEService`, `faceit*`, processos de antivírus e de segurança do Windows, o próprio jogo e seus
filhos, qualquer processo de outro usuário ou do sistema, e qualquer processo desconhecido)
validada no backend, com testes, como o `safety.rs`. Não assumimos compatibilidade: matriz de
validação manual por release (§11).

---

## 3. Concorrentes

| Produto                               | Como funciona                                                                                                            | O que aproveitar                                    | O que evitar                                                 |
| ------------------------------------- | ------------------------------------------------------------------------------------------------------------------------ | --------------------------------------------------- | ------------------------------------------------------------ |
| Razer Cortex                          | "Boost" fecha processos, limpa RAM, troca plano de energia; ofertas e loja embutidas                                     | Biblioteca unificada de jogos                       | Limpeza de RAM, ganho não comprovado, publicidade            |
| Process Lasso                         | ProBalance (baixa prioridade de quem domina a CPU, dinâmico), regras persistentes por processo, plano de energia por app | **Restrição dinâmica só sob contenção**             | Centenas de opções, regras persistentes difíceis de desfazer |
| MSI Afterburner + RTSS                | Overclock e overlay por hook (RTSS injeta)                                                                               | Métricas na tela                                    | OC, injeção                                                  |
| CapFrameX                             | Captura via PresentMon, análise estatística, comparação entre execuções                                                  | **Metodologia, definições de métricas, comparação** | UI densa para leigos                                         |
| Intelligent Standby List Cleaner      | Purga a standby list, timer resolution                                                                                   | Nada                                                | É contorno de bug antigo                                     |
| NVIDIA App / AMD Adrenalin / Game Bar | Overlay de FPS, métricas, gravação                                                                                       | Já resolvem "mostrar FPS"                           | Não competir em overlay                                      |
| ExitLag / NoPing / WTFast / GearUP    | GPN: relays, múltiplos caminhos, assinatura                                                                              | Mostrar a rota de forma visual                      | Promessas de "reduz ping" universais                         |
| NetLimiter                            | Driver WFP de callout: limita e bloqueia por app                                                                         | UX de limite por app                                | Driver de kernel                                             |
| PingPlotter                           | Traceroute contínuo com gráfico por salto                                                                                | **Referência de diagnóstico de rota**               | —                                                            |
| GlassWire                             | Consumo de rede por app (ETW/WFP), alertas                                                                               | Visual de "quem está usando a rede"                 | —                                                            |

**Posicionamento sugerido:** "o check-up que diz o que realmente está segurando seu jogo, mede e
desfaz tudo". Nenhum dos concorrentes combina diagnóstico de configuração + medição de frame
time + rollback garantido + honestidade sobre o que não funciona.

---

## 4. Matriz de viabilidade

Legenda de evidência: **C** comprovado · **D** depende do cenário · **E** experimental ·
**Dx** apenas diagnóstico · **N** não recomendado. Complexidade: B baixa, M média, A alta, MA
muito alta.

| #   | Funcionalidade                                      | Evidência              | Complexidade | Admin               | Risco anti-cheat | Proposta de prioridade          | Sua prioridade   |
| --- | --------------------------------------------------- | ---------------------- | ------------ | ------------------- | ---------------- | ------------------------------- | ---------------- |
| 1   | Detecção de jogos (lojas + manual)                  | Dx                     | M            | Não                 | Nenhum           | **P0**                          | P0               |
| 2   | Detecção de início/fim por processo                 | Dx                     | B            | Não                 | Nenhum           | **P0**                          | P0               |
| 3   | Análise do sistema (check-up de configuração)       | C/Dx                   | M            | Não                 | Nenhum           | **P0**                          | P0               |
| 4   | **Frame time / FPS (PresentMon)**                   | Dx                     | M (sidecar)  | PLU ou admin        | Baixo            | **P0** (subiu)                  | P1               |
| 5   | Rollback, journal e recuperação                     | —                      | A            | —                   | —                | **P0**                          | P0               |
| 6   | Perfis (Equilibrado / Desempenho / Personalizado)   | —                      | B            | —                   | —                | **P0**                          | P0               |
| 7   | EcoQoS + prioridade baixa em concorrentes aprovados | D                      | M            | Não (mesmo usuário) | Baixo            | **P0**                          | P0 (gerenciador) |
| 8   | Fechar apps concorrentes (gracioso, autorizado)     | D                      | M            | Não                 | Baixo            | P1                              | P0               |
| 9   | Preferência de GPU por jogo                         | C (quando há problema) | B            | Não                 | Nenhum           | **P0**                          | —                |
| 10  | Modo de energia temporário (notebook na tomada)     | D                      | M            | Não **(validar)**   | Nenhum           | P1                              | —                |
| 11  | Desligar gravação em segundo plano (Game DVR)       | D                      | B            | Não                 | Nenhum           | P1                              | —                |
| 12  | Relatório de sessão                                 | Dx                     | M            | —                   | —                | **P0** (versão simples)         | P1               |
| 13  | Comparação de sessões / modo benchmark A/B          | Dx                     | M            | —                   | —                | P1                              | —                |
| 14  | Diagnóstico de rede (gateway, ISP, público)         | Dx                     | M            | Não                 | Nenhum           | **P0**                          | P0               |
| 15  | Monitor de latência em sessão                       | Dx                     | M            | Não                 | Nenhum           | **P0**                          | P0               |
| 16  | Servidor do jogo e consumo por app (ETW)            | Dx                     | A            | PLU ou admin        | Baixo            | P1                              | —                |
| 17  | Bufferbloat passivo (em sessão)                     | Dx                     | M            | Não                 | Nenhum           | P1                              | P1               |
| 18  | Bufferbloat ativo (teste sob demanda)               | Dx                     | M            | Não                 | Nenhum           | P1 (depende de §15)             | P1               |
| 19  | Diagnóstico de Wi-Fi + correlação com varreduras    | Dx/D                   | M            | Não                 | Nenhum           | P1                              | —                |
| 20  | Desligar varredura de Wi-Fi na sessão               | E                      | B            | **(validar)**       | Nenhum           | P2                              | —                |
| 21  | Limitar upload concorrente (QoS ActiveStore)        | D                      | M            | Sim                 | Nenhum           | P2                              | P1 (tráfego)     |
| 22  | Limitar download concorrente                        | —                      | MA (driver)  | Sim                 | Alto             | **Descartar**                   | P1               |
| 23  | Pausar downloads de lojas                           | —                      | —            | —                   | —                | Só recomendação                 | P1               |
| 24  | Diagnóstico de adaptador (link, erros, EEE, driver) | Dx                     | M            | Não (leitura)       | Nenhum           | P2                              | P2               |
| 25  | Alterar configurações do adaptador                  | N/E                    | A            | Sim                 | Nenhum           | **Descartar** (só recomendar)   | P2               |
| 26  | Traceroute / diagnóstico de rota                    | Dx                     | M            | Não                 | Nenhum           | P2                              | P2               |
| 27  | Network Health Score                                | Dx                     | M            | —                   | —                | P1 (com metodologia)            | —                |
| 28  | DNS Benchmark                                       | N para jogo            | B            | Não                 | Nenhum           | **Descartar**                   | P2               |
| 29  | Route Optimization (GPN própria)                    | D                      | MA           | Sim                 | Médio            | **Fora do roadmap**             | P3               |
| 30  | Temperatura da GPU                                  | Dx                     | M            | Não                 | Nenhum           | P1                              | —                |
| 31  | Temperatura da CPU                                  | —                      | Driver       | —                   | Alto             | **Descartar** (usar throttling) | —                |
| 32  | Prioridade/afinidade no próprio jogo                | N                      | B            | —                   | Médio            | **Descartar**                   | —                |
| 33  | CPU Sets em concorrentes                            | E                      | M            | Não                 | Baixo            | P3                              | —                |
| 34  | Limpeza de RAM / standby                            | N                      | —            | —                   | —                | **Descartar**                   | —                |
| 35  | Overlay in-game                                     | —                      | A            | —                   | Alto             | **Descartar** no MVP            | —                |
| 36  | HAGS, VRR, FSO, janela otimizada                    | Dx/E                   | B            | Variado             | Nenhum           | P1 (como recomendação)          | —                |

---

## 5. O que descartar (e por quê)

1. **DNS Benchmark.** A resolução acontece antes da partida; trocar DNS não muda o RTT até o
   servidor. Pode até piorar a escolha de CDN em downloads. Fica apenas uma linha no check-up de
   rede ("seu DNS está falhando ou lento"), sem benchmark nem troca.
2. **Route Optimization (GPN própria) neste roadmap.** Exige PoPs em várias regiões com trânsito
   de qualidade (não basta cloud barata), operação 24×7, suporte, prevenção de abuso (proxy para
   fraude), questões de LGPD, validação jogo a jogo com anti-cheat e um modelo de assinatura —
   que hoje está explicitamente fora do escopo do Purgo ("sem conta, sem licença paga", MIT). O
   mercado brasileiro tem um líder forte e local (ExitLag). Banda de jogo é barata (dezenas a
   poucas centenas de MB por hora), o caro é a qualidade das rotas e a operação. Substituo por um
   **teste "um booster ajudaria você?"** (§6).
3. **Limitar download por app.** Só com driver WFP de callout. Driver de kernel = assinatura EV,
   superfície de ataque, conflito com anti-cheat.
4. **Alterar configurações do adaptador automaticamente.** Reinicia o link, depende do driver e o
   benefício é marginal. Fica como recomendação contextual.
5. **Temperatura da CPU.** Exige driver vulnerável/bloqueado. Substituída por detecção de
   throttling.
6. **Prioridade/afinidade no jogo, Realtime, limpeza de RAM, standby, pagefile, desligar
   segurança.** Evidência fraca ou risco alto.
7. **Overlay in-game no MVP.** Exige hook ou não funciona em tela cheia exclusiva; NVIDIA, AMD e
   Game Bar já mostram FPS. Nosso lugar é antes e depois da partida (e num segundo monitor).
8. **Fechar processos como "otimização" padrão.** Rebaixo para P1: EcoQoS dá a maior parte do
   ganho sem perder trabalho do usuário. Fechar continua disponível, sempre com autorização.
9. **O nome "Boost"** — questiono (ver §15). Ele carrega a reputação de placebo da categoria.

---

## 6. Funcionalidades adicionais que proponho

Todas são baratas, sem admin, com evidência forte **quando o problema existe**:

1. **Check-up de configuração ("Game Ready")**: monitor abaixo da taxa máxima; jogo na iGPU;
   monitor ligado na placa-mãe com dGPU instalada; notebook na bateria ou em modo Eficiência;
   RAM abaixo da velocidade nominal (XMP/EXPO) e possível canal único; jogo instalado em HDD;
   disco do jogo com < 10% livre; Game Mode desligado; HAGS desligado com GPU que usa Frame
   Generation; Ryzen X3D sem driver de chipset ou com Game Bar desligado; gravação em segundo
   plano ligada.
2. **Throttling sem sensor**: `% Performance Limit` da CPU e motivos de limite da GPU (NVML) por
   segundo, cruzados com quedas de FPS. "Seu notebook reduziu a CPU para 60% aos 12 minutos."
3. **Correlação de picos** (o coração do adaptativo): cada stutter e cada pico de latência é
   cruzado com o que aconteceu no mesmo segundo — disco do jogo a 100%, paginação, processo X
   usando CPU, varredura de Wi-Fi, upload saturado. O relatório diz "provável causa", com o
   grau de confiança.
4. **Integração com a limpeza (sinergia com o Purgo atual)**:
   - Mudar `shader-cache` para `caution` e tirar de `autoSafe` (ou ao menos tirar da limpeza
     automática quando o módulo gaming estiver ativo), com nota "limpar causa travadas na
     primeira partida enquanto os shaders recompilam". Mudança no catálogo, merece ADR curta.
   - Disco do jogo quase cheio → atalho para a Varredura Inteligente.
5. **Teste "um booster ajudaria você?"**: traceroute para a região do servidor + latência por
   salto por alguns minutos. Resultado honesto: "o problema está na sua rede local", "no seu
   provedor, perto de você" ou "na rota até a região do jogo — aqui um serviço de rota pode
   ajudar".
6. **Modo benchmark A/B** (ver §11): o jeito de provar benefício para aquele PC.
7. **O próprio Purgo em EcoQoS durante a sessão** — dar o exemplo.
8. **Página "O que não fazemos e por quê"** dentro do app.

---

## 7. Arquitetura proposta

### Princípios

1. **Medir → diagnosticar → propor plano → aplicar com journal → medir de novo → restaurar.**
2. **Volátil antes de persistente.** Preferir mudanças que morrem sozinhas com o processo ou com o
   reboot (EcoQoS, prioridade, QoS `ActiveStore`, WFP dinâmico). Persistentes (registro, energia)
   só com journal e restauração na inicialização.
3. **Uma porta só para alterar o sistema** (`tweaks/`), como o `safety.rs` para apagar, com o
   guard de arquitetura estendido.
4. **O backend decide o que é permitido.** A UI manda ids (jogo, perfil, plano), nunca alvos.
5. **Nada toca o processo do jogo nem a lista protegida.**
6. **Orçamento de desempenho verificado por teste** (abaixo).

### Módulos Rust (proposta)

```
src-tauri/src/gaming/
├─ mod.rs            # Supervisor: tarefa de longa duração, canais, ciclo de vida
├─ library/          # Fontes de biblioteca (trait LibrarySource)
│  ├─ steam.rs  epic.rs  riot.rs  battlenet.rs  ea.rs  ubisoft.rs  xbox.rs  gog.rs  manual.rs
├─ watcher.rs        # Detecta início/fim do exe (polling 3–5 s; ETW depois)
├─ session.rs        # Máquina de estados: Idle → Starting → Active → Restoring → Idle
├─ profiles.rs       # Global + por jogo; quais tweaks cada perfil permite
├─ catalog.json      # Concorrentes conhecidos, lista protegida, regras do advisor
├─ advisor.rs        # Regras (dados + funções puras): Snapshot → Vec<Finding>
├─ probes/           # SÓ LEITURA
│  ├─ hardware.rs    # CPU (híbrida, CCDs), GPUs, RAM, discos, monitor, energia
│  ├─ sampler.rs     # PDH 1 Hz: CPU, GPU, VRAM, disco, memória, paginação, throttling
│  ├─ frames.rs      # Sidecar PresentMon → frame times → histograma, stutter
│  └─ settings.rs    # Game Mode, DVR, HAGS, VRR, preferência de GPU (leitura)
├─ net/              # SÓ LEITURA (exceto testes ativos explícitos)
│  ├─ probe.rs       # IcmpSendEcho2, traceroute
│  ├─ iface.rs       # GetIfEntry2, notificações de mudança
│  ├─ wifi.rs        # wlanapi + eventos de varredura
│  ├─ flows.rs       # GetExtendedTcpTable; ETW Kernel-Network quando permitido
│  └─ bufferbloat.rs # Passivo (correlação) e ativo (sob demanda)
├─ tweaks/           # ÚNICA porta para alterar o sistema
│  ├─ mod.rs         # trait Tweak; BoostPlan; Receipt
│  ├─ journal.rs     # Write-ahead journal, recuperação
│  ├─ process_qos.rs # EcoQoS / prioridade em concorrentes
│  ├─ gpu_pref.rs  power.rs  game_dvr.rs  qos_policy.rs  wifi_scan.rs
└─ reports/
   ├─ store.rs       # sessions/<id>.json (resumo) + <id>.series.bin (séries por segundo)
   └─ compare.rs     # Comparação e estatística A/B
```

### O contrato de um tweak

```rust
trait Tweak {
    fn id(&self) -> &'static str;
    fn meta(&self) -> TweakMeta; // risco, evidência, admin, persistência (Volatile | Persistent | Reboot)
    fn probe(&self, ctx: &Snapshot) -> Applicability;           // faz sentido neste PC/jogo?
    fn plan(&self, ctx: &Snapshot) -> Option<TweakStep>;        // estado atual → alvo
    fn apply(&self, step: &TweakStep) -> Result<Receipt, TweakError>;   // idempotente
    fn verify(&self, receipt: &Receipt) -> Verification;        // relê o estado
    fn revert(&self, receipt: &Receipt) -> Result<RevertOutcome, TweakError>;
}
```

- `Receipt` guarda `before`, `applied` e a identidade do alvo (PID + horário de criação do
  processo, para não confundir com PID reciclado; caminho de registro; GUID do esquema).
- `revert` só restaura se o estado atual ainda for `applied`. Se o usuário mudou durante a sessão,
  `RevertOutcome::KeptUserChange` e o relatório diz isso.

### Fluxo

1. Watcher vê `game.exe` → `session.rs` cria a sessão e começa a medir.
2. `advisor` avalia o snapshot + perfil → `BoostPlan` (como `CleanPlan`).
3. Primeira vez para aquele jogo/perfil: a UI mostra o plano e pede confirmação (notificação da
   bandeja → janela). Depois, o consentimento fica gravado no perfil e o plano aplica sozinho,
   **só com tweaks voláteis** (persistentes sempre pedem de novo? ver §15).
4. `tweaks` aplica com journal, verifica, emite evento.
5. Fim do jogo → restaura em ordem inversa → grava relatório e linha no `history.jsonl`.

### Comandos novos (esboço)

`list_games`, `rescan_library`, `add_manual_game`, `get_system_checkup`, `get_profiles`,
`update_profile`, `build_boost_plan`, `apply_boost_plan`, `restore_all`, `get_active_changes`,
`list_sessions`, `get_session_report`, `compare_sessions`, `run_network_check`,
`run_bufferbloat_test`, `cancel_network_test`. Eventos: `gaming://session`,
`gaming://metrics` (1 Hz, com throttle), `gaming://findings`, `net://probe`.

### Dados em disco

`%LOCALAPPDATA%\Purgo\gaming\`: `library.json` (cache), `profiles.json`, `journal.json`,
`sessions\`. Configurações novas no `settings.json` sob `gaming` (ligado/desligado, retenção,
destinos de rede, permissão de testes ativos). Retenção padrão: 30 sessões ou 90 dias.
Séries por segundo, não por frame (frame a frame só se o usuário pedir exportação CSV).

### Orçamento de desempenho do próprio Purgo

| Estado                             | CPU (média, % de 1 núcleo lógico)                                | RAM do processo Rust | Disco        | Rede                                 |
| ---------------------------------- | ---------------------------------------------------------------- | -------------------- | ------------ | ------------------------------------ |
| Bandeja, sem jogo                  | ≤ 0,1%                                                           | +≤ 10 MB             | 0            | 0                                    |
| Sessão, só sampler + latência      | ≤ 0,5%                                                           | +≤ 30 MB             | ≤ 200 KB/min | ≤ 1 KB/s (ICMP 1 Hz em ≤ 3 destinos) |
| Sessão + PresentMon                | ≤ 1,5% (incluindo o sidecar)                                     | +≤ 60 MB             | ≤ 500 KB/min | idem                                 |
| Janela aberta com gráficos ao vivo | WebView2 fora do orçamento acima, mas sem trabalho quando oculto | —                    | —            | —                                    |

Regras: WebView sem atualização quando oculto; coleta adaptativa (sampler cai para 0,2 Hz no
menu do jogo / sem frames novos); nenhum `sleep` ativo; o relatório registra o consumo do próprio
Purgo na sessão (transparência).

---

## 8. Escopo do MVP

**Tese do MVP:** "Diga o que está segurando meu jogo, prove com números e desfaça tudo depois."

Entra:

- Biblioteca: Steam, Epic, Xbox, Riot, manual (Battle.net, EA, Ubisoft, GOG logo depois).
- Watcher por polling, sessões automáticas.
- Check-up de configuração (lista do §6.1) com achados, evidência e "como corrigir".
- Captura de frame time via PresentMon (se o spike G0 confirmar permissões e compatibilidade).
- Relatório de sessão simples: duração, FPS médio, P1/P0,1 low, stutters, CPU/GPU/VRAM/RAM,
  throttling, latência para gateway/ISP/público, causas prováveis.
- Tweaks voláteis: EcoQoS + prioridade baixa em concorrentes aprovados, preferência de GPU.
- Journal, restauração automática e "Restaurar tudo".
- Perfis Equilibrado (só diagnóstico + tweaks voláteis) e Personalizado. ("Desempenho" vem com os
  tweaks persistentes.)
- Rede: monitor de latência em sessão com rótulos honestos, check-up de interface e Wi-Fi.

Fica fora do MVP: tudo que exige admin além do PresentMon/ETW, QoS, modo de energia, Game DVR,
bufferbloat ativo, servidor do jogo via ETW, traceroute, comparação A/B, Network Health Score.

---

## 9. Roadmap incremental

Mesmo formato do `PLAN.md`: um commit por passo, critérios de aceite, ADR quando houver decisão.

| Fase                         | Entrega                                                                                                                                                                                                                                                   | Por que nesta ordem                                                                  |
| ---------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------ |
| **G0 — Spike (descartável)** | PresentMon sidecar e ETW Kernel-Network sem admin (grupo PLU) e com admin; overhead real; teste em 5–8 jogos com anti-cheat (Valorant, CS2, Fortnite, Apex, R6, LoL); EcoQoS em concorrentes num Intel híbrido e num Ryzen; `PowerSetActiveOverlayScheme` | Derruba as maiores incertezas antes de comprometer arquitetura. Resultado vira ADRs. |
| G1 — Fundação                | ADR "escopo gaming" (revisa o `PLAN.md`), supervisor, `probes/hardware` + `sampler`, `tweaks/` com journal (sem nenhum tweak), guard estendido, settings `gaming`                                                                                         | Base segura antes de qualquer alteração.                                             |
| G2 — Biblioteca e sessões    | Fontes de biblioteca, watcher, sessões gravadas (só métricas de sistema), tela Biblioteca                                                                                                                                                                 | Valor visível, zero risco.                                                           |
| G3 — Check-up                | `advisor` + regras do §6.1, tela Game Ready, selos de evidência, ADR do `shader-cache`                                                                                                                                                                    | Principal diferencial, ainda sem alterar nada.                                       |
| G4 — Frames e relatório      | PresentMon, histograma, stutter, correlação, relatório de sessão                                                                                                                                                                                          | Base para provar qualquer otimização.                                                |
| G5 — Tweaks voláteis         | EcoQoS/prioridade em concorrentes, preferência de GPU, perfis, plano + confirmação, restaurar tudo                                                                                                                                                        | Primeira alteração de sistema, já com medição.                                       |
| G6 — Rede diagnóstica        | Latência em sessão, interface, Wi-Fi + correlação de varreduras, bufferbloat passivo                                                                                                                                                                      |                                                                                      |
| G7 — Tweaks persistentes     | Modo de energia, Game DVR, recuperação após reboot                                                                                                                                                                                                        | Só depois de o journal provar valor em G5.                                           |
| G8 — Avançado                | Benchmark A/B, comparação de sessões, servidor do jogo via ETW, bufferbloat ativo, traceroute, QoS de upload, Health Score, teste "booster ajudaria?"                                                                                                     |                                                                                      |
| Futuro                       | Wi-Fi scan off (se G0/G8 provarem), CPU Sets, GPN (decisão de negócio)                                                                                                                                                                                    |                                                                                      |

Sugestão: **fechar a Fase 7 (v0.1.0) do limpador antes de G1.** O app ainda não foi publicado nem
testado rodando em várias partes; abrir uma frente desse tamanho antes da primeira release
atrasa tudo e mistura riscos.

---

## 10. Dependências e bibliotecas

| Necessidade      | Opção                                                                                                                                                                                                                                                                             | Observação                                                 |
| ---------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------- |
| Win32            | `windows` (já usado): features `Win32_System_Performance` (PDH), `Win32_System_Power`, `Win32_NetworkManagement_IpHelper`, `Win32_NetworkManagement_WiFi`, `Win32_NetworkManagement_QoS`, `Win32_Graphics_Dxgi`, `Win32_System_Diagnostics_Etw`, `Win32_System_SystemInformation` | Cresce o tempo de build, não o binário de forma relevante. |
| ETW consumer     | `ferrisetw` (MIT/Apache)                                                                                                                                                                                                                                                          | Só se o Kernel-Network entrar (G8).                        |
| Frame time       | PresentMon console (MIT) como sidecar, versão fixada                                                                                                                                                                                                                              | Conferir tamanho (orçamento de 15 MB) e assinatura.        |
| VDF da Steam     | `keyvalues-parser` ou parser próprio pequeno                                                                                                                                                                                                                                      | Formato simples.                                           |
| YAML Riot        | `serde_yaml` (ou ler só as chaves necessárias)                                                                                                                                                                                                                                    |                                                            |
| Percentis        | `hdrhistogram`                                                                                                                                                                                                                                                                    | Memória constante.                                         |
| NVIDIA           | `nvml-wrapper` (carrega `nvml.dll` em runtime)                                                                                                                                                                                                                                    | Opcional; temperatura e motivos de throttle.               |
| AMD              | ADLX (C++/COM)                                                                                                                                                                                                                                                                    | Difícil em Rust; começar com D3DKMT/PDH.                   |
| ASN offline      | `maxminddb` + base IPinfo Lite / DB-IP                                                                                                                                                                                                                                            | Licença CC-BY **(validar)**, tamanho da base.              |
| Séries temporais | Arquivo binário próprio (ou `rusqlite`, ~1 MB)                                                                                                                                                                                                                                    | SQLite facilita comparação; decidir no G4.                 |
| Ícones           | `SHGetFileInfo`/`ExtractIconEx` → PNG (já temos COM/Shell)                                                                                                                                                                                                                        |                                                            |
| Frontend         | Sem libs novas de gráfico se a paleta/dataviz atual atender; avaliar uPlot (leve) para séries longas                                                                                                                                                                              | Séries de 2 h a 1 Hz = 7 200 pontos: SVG simples dá conta. |

---

## 11. Estratégia de testes

**Unitários (Rust, sem Windows real):**

- Parsers de biblioteca com fixtures reais anonimizadas + `insta` (como o catálogo hoje).
- Métricas: percentis, 1% low (ambas as definições), detecção de stutter contra séries
  sintéticas e contra CSVs reais de PresentMon com resultado conferido no CapFrameX.
- `advisor`: testes de tabela (snapshot → achados esperados).
- Máquina de estados da sessão: transições, jogo que reinicia rápido, dois jogos ao mesmo tempo,
  launcher que troca o exe.
- **Journal (o mais importante):** injetar falha em cada ponto (antes de gravar intenção, depois
  de aplicar, antes de marcar aplicado, no meio da restauração) e provar que a recuperação
  converge para o estado original sem desfazer mudanças do usuário. Testes de propriedade
  (`proptest`) para sequências aleatórias de aplicar/falhar/restaurar.
- Lista protegida: suíte no estilo `tests/safety.rs` (o jogo, filhos do jogo, `vgc`, `EasyAntiCheat`,
  `MsMpEng`, processo de outro usuário, `System`, desconhecido → todos recusados).

**Integração (Windows real, no CI `windows-latest`, que roda como admin):**

- Criar processo filho de teste → aplicar EcoQoS e prioridade → ler de volta → encerrar →
  verificar que nada vazou.
- QoS `ActiveStore`: criar, verificar, remover; garantir que nada ficou no `PersistentStore`.
- Preferência de GPU: escrever e restaurar numa chave de teste.
- PresentMon: rodar contra um app D3D11 mínimo com WARP (sem GPU no CI) **(validar se o CI captura presents)**; senão, só fixtures.
- Latência: ICMP para `127.0.0.1` e para o gateway do runner.

**E2E (WebdriverIO + tauri-driver, como na 7.1):** exe falso `purgo-fake-game.exe` numa
biblioteca falsa (variáveis de ambiente apontando para TempDir) → detecção → plano → confirmação
→ "alterações ativas" → encerrar o fake → restauração → relatório.

**Benchmarks e validação de benefício:**

- **Overhead do Purgo:** harness que mede CPU/RAM/disco do Purgo durante uma sessão sintética de
  30 min; falha o CI se passar do orçamento do §7.
- **Laboratório de evidência** (manual, por release relevante): 4 máquinas de referência —
  notebook Intel híbrido com dGPU, desktop Ryzen X3D, PC de entrada com 8 GB e iGPU, notebook
  em Wi-Fi. Jogos com benchmark embutido (ex.: Shadow of the Tomb Raider, Cyberpunk 2077, F1,
  mapa de benchmark do CS2). Protocolo **ABAB × 5** (alternar com/sem otimização para anular
  aquecimento e cache), com carga de fundo controlada (navegador com vídeo, OneDrive
  sincronizando). Reportar média, P1 low e intervalo de confiança por bootstrap. Publicar em
  `docs/gaming/evidence.md`. **Uma otimização só ganha selo "comprovado" com esse resultado.**
- **Comparação de sessões reais no app:** sessões ao vivo não são comparáveis (cena, servidor,
  hora). O app mostra a comparação como "observado", nunca "causado", a menos que o usuário use o
  modo benchmark A/B (mesma cena, alternando, várias rodadas) — aí mostra diferença com
  intervalo de confiança e diz "inconclusivo" quando o intervalo cruza zero.

**Anti-cheat:** matriz manual por release (Vanguard, EAC, BattlEye, VAC, RICOCHET, FACEIT) com
cada funcionalidade ligada; conta de teste; registro em `docs/gaming/anticheat.md`.

---

## 12. Segurança, rollback e recuperação

- **Journal write-ahead** (`gaming/journal.json`, escrita atômica como o `settings.rs`):
  1. grava intenção (`planned`, com `before` lido do sistema);
  2. aplica;
  3. verifica (relê);
  4. marca `applied` (ou `failed` com motivo, e reverte o que deu).
- **Restauração:** ordem inversa; só restaura se o estado atual == `applied` (preserva mudanças do
  usuário); marca `restored` / `kept_user_change` / `target_gone` (processo encerrou: nada a
  fazer, mudanças voláteis morrem com ele).
- **Crash do Purgo:** na próxima inicialização, journal com sessão aberta e jogo não rodando →
  restaurar e avisar. Jogo ainda rodando → retomar a sessão.
- **Reboot:** voláteis já sumiram (EcoQoS, prioridade, QoS `ActiveStore`, WFP dinâmico). Persistentes
  (energia, Game DVR, preferência de GPU) são restauradas quando o Purgo abrir. Se o Purgo não
  abrir mais? Opções na §15 (não criar item de inicialização segue a ADR 0006).
- **Idempotência:** `apply` com estado atual == alvo → `already_set`, e a restauração não mexe
  nele (não fomos nós que mudamos).
- **Desinstalação:** o desinstalador (NSIS) chama `purgo --restore` antes de remover.
- **`purgo --restore`** e botão **"Restaurar tudo"** sempre visíveis quando houver alteração ativa
  (banner no estilo `AdminBanner`).
- **Simulação** (`--dry-run`) vale para tweaks.
- **Log:** `history.jsonl` ganha entradas `boost` (o que, antes/depois, resultado), sem caminhos
  pessoais a menos que o log detalhado esteja ligado.
- **Fronteira de privilégio:** mesma decisão da ADR 0004 — nada de helper elevado com canal
  aberto. Tweaks que exigem admin só aparecem quando o app está elevado.
- **Nunca:** desligar Defender, firewall, VBS/HVCI, UAC, SmartScreen, atualizações de segurança;
  tocar em processo protegido; carregar driver.

---

## 13. Proposta de UX/UI

**Navegação.** Os atalhos Ctrl+0..9 estão todos ocupados. Proposta: um seletor de **modo** no topo
da barra lateral (`Limpeza | Jogos`), cada modo com seus canais numerados. Alternativa: seção
"Jogos" no rodapé com Ctrl+Shift+número. Decisão em §15.

Canais do modo Jogos:

0. **Painel** — estado atual ("Pronto para jogar" / "3 coisas seguram seu desempenho"), último
   relatório, alterações ativas, botão "Preparar para jogar".
1. **Biblioteca** — grade com capa/ícone, loja, última sessão, perfil; adicionar jogo manual.
2. **Check-up** — achados agrupados (Tela, GPU, Energia, Memória, Windows, Rede), cada um com
   selo de evidência, impacto estimado e "Corrigir" ou "Como corrigir".
3. **Sessão ao vivo** — para segundo monitor: frame time, CPU/GPU, latência, eventos marcados.
4. **Relatórios** — lista de sessões, relatório, comparação.
5. **Rede** — check-up, latência por classe de destino, Wi-Fi, teste de bufferbloat (sob
   demanda, com aviso de consumo de dados).
6. **Alterações** — histórico e "Restaurar tudo".

**Padrões:**

- "Um clique" = **"Preparar para jogar"** mostra o plano antes (como o `CleanPlan`): o que muda,
  por quê, evidência, volátil/persistente. Depois do primeiro consentimento, aplica sozinho ao
  abrir o jogo, com notificação discreta.
- Selo de evidência ao lado do selo de risco (texto + ícone, nunca só cor).
- Cada número diz **contra o quê** foi medido ("Gateway: 2 ms · Provedor: 9 ms · Servidor do jogo:
  indisponível (não responde ICMP)").
- Relatório com linguagem causal cuidadosa: "provável causa", "observado", "inconclusivo".
- Avançado escondido em "Configurações avançadas" por perfil.
- Mesmo design system (vidro, ciano/violeta, mono para números, AA nos dois temas), mesmas regras
  de i18n e acessibilidade.

---

## 14. Riscos

**Técnicos**

| Risco                                                             | Prob.    | Impacto                 | Mitigação                                                                                  |
| ----------------------------------------------------------------- | -------- | ----------------------- | ------------------------------------------------------------------------------------------ |
| Falso positivo de anti-cheat (ban ou jogo não abre)               | Baixa    | **Crítico** (reputação) | Sem handle no jogo, sem driver, sem injeção; matriz por release; desligar módulo por jogo. |
| ETW exige admin/PLU e o usuário não aceita                        | Média    | Alto                    | Modo degradado: métricas de sistema sem FPS; explicar o porquê.                            |
| PresentMon quebra numa atualização do Windows/driver              | Média    | Médio                   | Versão fixada, teste de fumaça, fallback sem frames.                                       |
| APIs não documentadas mudam (overlay de energia, GameConfigStore) | Média    | Médio                   | Isolar em tweaks opcionais; detectar falha de verificação e desligar.                      |
| Overhead do Purgo virar o problema                                | Baixa    | Alto                    | Orçamento testado no CI.                                                                   |
| Correlação vira afirmação causal errada                           | Média    | Médio                   | Linguagem de confiança, modo A/B.                                                          |
| Tamanho do instalador e RAM (metas atuais)                        | Média    | Médio                   | Medir no G0; sidecar e bases opcionais por download? (contraria "sem rede")                |
| Escopo explode e atrasa a v0.1.0 do limpador                      | **Alta** | Alto                    | Fechar a Fase 7 primeiro; G0 time-boxed.                                                   |

**Comerciais/produto**

- A categoria "booster" tem má fama (placebo, adware). Pode contaminar a confiança no limpador.
  Mitigação: posicionamento por evidência, página "o que não fazemos", nada ligado por padrão.
- Público muda (de dev/avançado para gamer leigo): suporte maior, expectativas de "ganhar FPS".
- Concorrência gratuita forte para "mostrar FPS" (NVIDIA, AMD, Game Bar).
- Sem modelo de receita (MIT, sem conta). GPN exigiria assinatura e empresa por trás.
- Responsabilidade percebida: usuário culpa o app por crash ou ban mesmo sem relação. Logs e
  "Restaurar tudo" ajudam a provar o contrário.

---

## 15. Perguntas e decisões antes de começar

1. **Visão do produto:** aceitamos revisar o "fora do escopo" do `PLAN.md` (acelerar PC, rede)?
   Proposta: ADR "Gaming baseado em evidência", com a regra "só entra o que tem selo C/D medido
   ou é diagnóstico".
2. **Rede saindo do PC:** o monitor de latência envia ICMP para gateway, provedor, um anycast
   público e o servidor do jogo. Isso é aceitável sob a regra "sem enviar dados para a rede"?
   (Não é telemetria, mas é tráfego.) E o teste ativo de bufferbloat com terceiros (Cloudflare ou
   M-Lab, que publica os resultados)?
3. **Permissões para ETW (FPS e tráfego por app):** (a) pedir uma vez para adicionar o usuário ao
   grupo **Performance Log Users** (mudança permanente de segurança da conta, exige logoff), (b)
   rodar a sessão com o app elevado (ADR 0004), ou (c) aceitar sem FPS para quem não quiser
   nenhuma das duas?
4. **Ordem:** concorda em fechar a Fase 7 / v0.1.0 do limpador antes de iniciar G1? E em fazer o
   spike G0 time-boxed (ex.: 1 semana) primeiro?
5. **Prioridades:** concorda em subir frame time e relatório para P0 e rebaixar "fechar
   processos" para P1, descartar DNS Benchmark e tirar GPN do roadmap?
6. **Consentimento automático:** depois do primeiro "sim" num perfil, o Purgo aplica sozinho ao
   abrir o jogo? Só voláteis, ou também persistentes?
7. **Persistentes sem o Purgo aberto:** se o PC reiniciar e o Purgo nunca mais abrir, a mudança
   persistente fica. Aceitamos isso para itens inofensivos (preferência de GPU, Game DVR), ou
   criamos um `RunOnce` temporário só enquanto houver mudança persistente ativa (contraria a ADR
   0006)?
8. **Shader cache:** mudar `shader-cache` para `caution` e tirar do `autoSafe` para todos, ou só
   quando o modo jogos estiver ligado?
9. **Navegação:** seletor de modo (Limpeza | Jogos) ou seção de rodapé com Ctrl+Shift?
10. **Nome:** "Game Boost / Network Boost" ou algo que não prometa ganho (ex.: "Modo Jogo",
    "Game Ready", "Check-up de jogo / Check-up de rede")?
11. **Tamanho e dependências:** aceitamos passar de 15 MB no instalador se o PresentMon e a base
    ASN não couberem? Ou baixamos esses componentes sob demanda (exige rede)?
12. **Público e idioma:** o módulo mira o jogador brasileiro (rotas de provedor, ExitLag como
    referência) — isso muda prioridades do teste "booster ajudaria?" e dos textos.
13. **Hardware de laboratório:** temos acesso às 4 máquinas de referência (Intel híbrido, Ryzen
    X3D, PC de entrada com iGPU, notebook em Wi-Fi)? Sem isso, nenhuma otimização ganha selo
    "comprovado".
14. **Relatórios compartilháveis:** queremos exportar relatório (imagem/CSV) para o usuário postar
    em fórum/suporte? Exige cuidado com dados pessoais (IP, nomes de processos).

---

## Fontes consultadas nesta etapa

- [PresentMon — README (permissões, licença)](https://raw.githubusercontent.com/GameTechDev/PresentMon/main/README.md)
- [PresentMon — releases](https://github.com/GameTechDev/PresentMon/releases)
- [PresentMon 2.6.0 e redução de overhead (Wccftech)](https://wccftech.com/intel-rolls-out-presentmon-2-6-0-cutting-cpu-overhead-significantly/)
- [CapFrameX (repositório/wiki)](https://github.com/CXWorld/CapFrameX/wiki) — licença não confirmada; não reutilizar código sem checar.
- [TechSpot — review do Ryzen 9 9950X3D (estacionamento de CCD)](https://www.techspot.com/review/2965-amd-ryzen-9-9950X3D/)
- [Fórum da EA — jogo não detectado pelo Game Bar no 9950X3D (anedótico)](https://forums.ea.com/discussions/battlefield-6-technical-issues-en/9950x3d-core-parking/12741808)
- [Hardware Busters — core parking no 7950X3D](https://hwbusters.com/cpu/amd-ryzen-9-7950x3d-core-parking-problem-solution/)

O restante (APIs Win32, ETW, QoS, WFP, wlanapi, formatos de biblioteca) vem de documentação da
Microsoft e de projetos conhecidos (Playnite, Process Lasso, PingPlotter) e está marcado
**(validar)** onde há incerteza. Validar tudo isso é o objetivo do spike G0.
